//! Renders a README preview from the real world simulation and the real sprite
//! packs. Only the desktop behind the pets is faked.
use deskzoo::core::{
    config::AppConfig,
    library, pack,
    physics::{pet_click_age, pet_event},
    pointer::PointerEvent,
    sprite::visual_facing_left,
    types::{BehaviorArchetype, Rect},
    world::World,
};
use std::path::PathBuf;

const W: usize = 640;
const H: usize = 360;

struct Canvas(Vec<u8>);

impl Canvas {
    fn put(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 || c[3] == 0 {
            return;
        }
        let i = (y as usize * W + x as usize) * 4;
        let a = c[3] as u32;
        for k in 0..3 {
            self.0[i + k] = ((c[k] as u32 * a + self.0[i + k] as u32 * (255 - a)) / 255) as u8;
        }
        self.0[i + 3] = 255;
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, [c[0], c[1], c[2], 255]);
            }
        }
    }
}

fn background(c: &mut Canvas) {
    for y in 0..H {
        let t = y as f32 / H as f32;
        let row = [(26.0 - 12.0 * t) as u8, (30.0 - 14.0 * t) as u8, (46.0 - 22.0 * t) as u8];
        for x in 0..W {
            c.put(x as i32, y as i32, [row[0], row[1], row[2], 255]);
        }
    }
    // A window with a title bar and a few lines of "text".
    c.rect(190, 40, 330, 210, [38, 40, 50]);
    c.rect(190, 40, 330, 22, [50, 53, 66]);
    for (i, col) in [[229, 114, 111], [217, 164, 65], [120, 190, 140]].iter().enumerate() {
        c.rect(200 + i as i32 * 14, 47, 8, 8, *col);
    }
    for (i, wdt) in [240, 190, 260, 150, 220, 170, 250, 120].iter().enumerate() {
        c.rect(206, 80 + i as i32 * 20, *wdt, 6, [62, 66, 82]);
    }
    // Desktop icons.
    for i in 0..4 {
        c.rect(24, 24 + i * 62, 30, 30, [88 + i as u8 * 12, 104, 150]);
        c.rect(20, 58 + i * 62, 38, 4, [96, 100, 118]);
    }
}

fn cursor(c: &mut Canvas, x: i32, y: i32) {
    let shape = ["X.........", "XX........", "XWX.......", "XWWX......", "XWWWX.....", "XWWWWX....", "XWWWXXX...", "XWXWX.....", "XX.XWX....", "X..XWX....", "....XX...."];
    for (dy, row) in shape.iter().enumerate() {
        for (dx, ch) in row.bytes().enumerate() {
            match ch {
                b'X' => c.put(x + dx as i32, y + dy as i32, [10, 10, 12, 255]),
                b'W' => c.put(x + dx as i32, y + dy as i32, [245, 245, 248, 255]),
                _ => {}
            }
        }
    }
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output folder"));
    let pets = out.join("pets");
    std::fs::create_dir_all(&pets).unwrap();
    pack::set_directory(pets.clone());
    let mut app = AppConfig::default();
    let template = app.species[0].clone();
    app.species.clear();
    for (index, (animal, count)) in library::all().iter().zip([2_usize, 1, 2]).enumerate() {
        let folder = library::install(&pets, animal).unwrap();
        let mut s = template.clone();
        s.pet = Some(folder);
        s.name = animal.name(false).to_string();
        s.count = count;
        s.scale = 1.0;
        s.speed = 1.0;
        s.extra_rows.clear();
        s.active_hours = [0, 0];
        s.archetype = BehaviorArchetype::Walker;
        let _ = index;
        app.species.push(s);
    }
    std::fs::write(out.join("config.json"), serde_json::to_vec_pretty(&app).unwrap()).unwrap();
    let (config, species, counts) = app.runtime();
    let bounds = Rect { x: 0, y: 0, w: W as i32, h: H as i32 };
    let mut world = World::new_with_counts(config, species, &counts, "/Desktop".into(), bounds).unwrap();
    let dt = 1.0 / 30.0;
    for _ in 0..180 {
        world.step(dt, 12, (-10_000.0, -10_000.0));
    }
    let frames = 100;
    let frames_dir = out.join("frames");
    std::fs::create_dir_all(&frames_dir).unwrap();
    let mut dragging: Option<(usize, (f32, f32))> = None;
    let mut cursor_at: Option<(i32, i32)> = None;
    for frame in 0..frames {
        // Scripted visitor: pick one up and carry it (frames 20-52), click another (frame 70).
        match frame {
            20 => {
                let f = &world.fish[0];
                let (id, at) = (f.id, (f.screen_x, f.screen_y));
                world.apply_pointer(PointerEvent::Grab { id, x: at.0, y: at.1 });
                dragging = Some((id, at));
            }
            53 => {
                if let Some((id, _)) = dragging.take() {
                    world.apply_pointer(PointerEvent::Drop { id });
                }
                cursor_at = None;
            }
            70 => {
                let (id, x, y) = {
                    let f = &world.fish[2];
                    (f.id, f.screen_x, f.screen_y)
                };
                world.apply_pointer(PointerEvent::Grab { id, x, y });
                world.apply_pointer(PointerEvent::Drop { id });
                world.apply_pointer(PointerEvent::Click { id });
                cursor_at = Some((x as i32, y as i32));
            }
            78 => cursor_at = None,
            _ => {}
        }
        if let Some((id, start)) = dragging {
            let t = ((frame - 20) as f32 / 32.0).clamp(0.0, 1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            let (x, y) = (start.0 + 170.0 * eased, start.1 - 90.0 * (std::f32::consts::PI * eased).sin() - 20.0 * eased);
            world.apply_pointer(PointerEvent::Drag { id, x, y });
            cursor_at = Some((x as i32, y as i32));
        }
        for _ in 0..3 {
            world.step(dt, 12, (-10_000.0, -10_000.0));
        }
        let mut canvas = Canvas(vec![0; W * H * 4]);
        background(&mut canvas);
        let mut order: Vec<usize> = (0..world.fish.len()).collect();
        order.sort_by(|a, b| world.fish[*a].screen_y.partial_cmp(&world.fish[*b].screen_y).unwrap());
        for index in order {
            let fish = &world.fish[index];
            let Some(species) = world.species.iter().find(|s| s.id == fish.species_id) else { continue };
            let Some(pack) = pack::get(species.pet_key()) else { continue };
            let facing_left = visual_facing_left(fish.vx, fish.facing_left);
            let event = pet_event(fish);
            let Some(mut action) = pack.action(fish.id as u64, fish.visual_phase, event) else { continue };
            if event == Some("held") && action.when.as_deref() != Some("held") {
                if let Some(moving) = pack.manifest.actions.values().find(|a| a.moving && a.when.is_none()) {
                    action = moving;
                }
            }
            let (w, h) = pack.size(species.visual_scale);
            let [fw, fh] = pack.manifest.frame.map(|v| v as i32);
            let left = fish.screen_x.round() as i32 - w / 2;
            let mut top = fish.screen_y.round() as i32 + 24 - h;
            if event == Some("click") {
                let age = pet_click_age(fish);
                if age < 0.6 {
                    top -= ((age / 0.6 * std::f32::consts::PI).sin() * h as f32 * 0.25) as i32;
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let c = pack.pixel(action, fish.visual_phase, (x * fw / w) as u32, (y * fh / h) as u32, facing_left);
                    canvas.put(left + x, top + y, c);
                }
            }
        }
        if let Some((x, y)) = cursor_at {
            cursor(&mut canvas, x + 6, y - 6);
        }
        let mut encoder = png::Encoder::new(std::fs::File::create(frames_dir.join(format!("f{frame:03}.png"))).unwrap(), W as u32, H as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&canvas.0).unwrap();
    }
}
