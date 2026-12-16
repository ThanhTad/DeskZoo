use super::*;
use std::path::Path;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deskzoo-t-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a PNG whose red channel is the x position and green the y position.
fn png_file(path: &Path, w: u32, h: u32, color: png::ColorType) {
    let channels = color.samples() as u32;
    let data: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| match channels {
            4 => vec![x as u8, y as u8, 0, 255],
            _ => vec![x as u8, y as u8, 0],
        })
        .collect();
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), w, h);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
}

fn sheet(root: &Path, file: &str, w: u32, h: u32) -> PathBuf {
    let path = root.join(file);
    png_file(&path, w, h, png::ColorType::Rgba);
    path
}

fn action(row: u32, frames: u32, when: Option<&str>, weight: f32, seconds: f32) -> Action {
    Action {
        row,
        frames,
        fps: 1.0,
        moving: false,
        weight,
        seconds,
        when: when.map(String::from),
    }
}

fn pack(actions: Vec<(&str, Action)>) -> Pack {
    let actions = actions
        .into_iter()
        .map(|(n, a)| (n.to_string(), a))
        .collect();
    // 2x2 frames on a 4x2 sheet; pixel value = index.
    Pack {
        manifest: Manifest {
            frame: [2, 2],
            height: None,
            faces_left: false,
            actions,
        },
        width: 4,
        rgba: (0..8_u8).flat_map(|i| [i, i, i, 255]).collect(),
    }
}

#[test]
fn import_reads_size_suffix_and_square_default() {
    let root = temp("size");
    let pets = root.join("pets");
    assert_eq!(
        import(&pets, &sheet(&root, "duck_8x4.png", 16, 12)).unwrap(),
        "duck"
    );
    let duck = Pack::load(&pets.join("duck")).unwrap();
    assert_eq!(duck.manifest.frame, [8, 4]);
    assert_eq!(duck.grid(), (3, 2));
    let names: Vec<&str> = duck.manifest.actions.keys().map(String::as_str).collect();
    assert_eq!(names, ["sit", "sleep", "walk"]);
    assert!(duck.manifest.actions["walk"].moving);
    assert!(!duck.manifest.actions["sit"].moving);
    assert_eq!(
        import(&pets, &sheet(&root, "frog.png", 24, 8)).unwrap(),
        "frog"
    );
    assert_eq!(
        Pack::load(&pets.join("frog")).unwrap().manifest.frame,
        [8, 8]
    );
}

#[test]
fn import_rejects_bad_input() {
    let root = temp("bad");
    let pets = root.join("pets");
    for (file, w, h) in [
        ("odd_5x5.png", 16, 16),
        ("big_200x200.png", 200, 200),
        ("zero_0x0.png", 8, 8),
        ("wide.png", 2049, 1),
        ("_4x4.png", 8, 8),
        (".._4x4.png", 8, 8),
    ] {
        assert!(import(&pets, &sheet(&root, file, w, h)).is_err(), "{file}");
    }
    let long = format!("{}_4x4.png", "a".repeat(81));
    assert!(import(&pets, &sheet(&root, &long, 8, 8)).is_err());
    std::fs::write(root.join("text.png"), "not a png").unwrap();
    assert!(import(&pets, &root.join("text.png")).is_err());
    assert!(import(&pets, &root.join("missing.png")).is_err());
}

#[test]
fn reimport_keeps_edited_actions_and_own_sheet_is_not_destroyed() {
    let root = temp("again");
    let pets = root.join("pets");
    let source = sheet(&root, "duck_4x4.png", 8, 8);
    import(&pets, &source).unwrap();
    let dir = pets.join("duck");
    let mut manifest = Pack::load(&dir).unwrap().manifest;
    manifest.height = Some(96);
    manifest
        .actions
        .insert("quack".into(), action(1, 2, Some("food"), 1.0, 2.0));
    std::fs::write(dir.join("pet.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    import(&pets, &source).unwrap();
    let again = Pack::load(&dir).unwrap().manifest;
    assert_eq!(again.height, Some(96));
    assert!(again.actions.contains_key("quack"));
    // Picking the pet's own sheet.png must not truncate it.
    let before = std::fs::read(dir.join("sheet.png")).unwrap();
    let copy = root.join("duck.png");
    std::fs::copy(dir.join("sheet.png"), &copy).unwrap();
    assert!(copy_sheet(&dir.join("sheet.png"), &dir.join("sheet.png")).is_ok());
    assert_eq!(std::fs::read(dir.join("sheet.png")).unwrap(), before);
}

#[test]
fn broken_packs_are_ignored() {
    let root = temp("broken");
    assert!(Pack::load(&root).is_none());
    std::fs::write(root.join("pet.json"), "{").unwrap();
    assert!(Pack::load(&root).is_none());
    std::fs::write(root.join("pet.json"), r#"{"frame":[4,4],"actions":{}}"#).unwrap();
    assert!(Pack::load(&root).is_none(), "no sheet");
    png_file(&root.join("sheet.png"), 8, 8, png::ColorType::Rgb);
    let rgb = Pack::load(&root).unwrap();
    assert_eq!(rgb.rgba[3], 255, "RGB sheets gain opaque alpha");
    assert!(
        rgb.action(0, 0.0, None).is_none(),
        "no actions, nothing to draw"
    );
    std::fs::write(root.join("pet.json"), r#"{"frame":[0,4],"actions":{}}"#).unwrap();
    assert!(Pack::load(&root).is_none());
}

#[test]
fn events_override_and_fall_back() {
    let p = pack(vec![
        ("walk", action(0, 1, None, 1.0, 5.0)),
        ("run", action(1, 1, Some("cursor"), 1.0, 5.0)),
    ]);
    assert_eq!(p.action(0, 0.0, Some("cursor")).unwrap().row, 1);
    assert_eq!(p.action(0, 0.0, Some("food")).unwrap().row, 0);
    assert_eq!(p.action(0, 0.0, None).unwrap().row, 0);
}

#[test]
fn schedule_follows_weight_times_seconds_and_loops() {
    let p = pack(vec![
        ("a", action(0, 1, None, 3.0, 2.0)),
        ("b", action(1, 1, None, 1.0, 4.0)),
        ("off", action(2, 1, None, 0.0, 4.0)),
    ]);
    let rows: Vec<u32> = (0..20)
        .map(|t| p.action(0, t as f32 + 0.5, None).unwrap().row)
        .collect();
    assert_eq!(rows[..10], [0, 0, 0, 0, 0, 0, 1, 1, 1, 1]);
    assert_eq!(rows[..10], rows[10..]);
}

#[test]
fn pixels_flip_animate_and_stay_in_bounds() {
    let p = pack(vec![]);
    let two = action(0, 2, None, 1.0, 5.0);
    assert_eq!(p.pixel(&two, 0.0, 0, 0, false)[0], 0);
    assert_eq!(p.pixel(&two, 0.0, 0, 0, true)[0], 1);
    assert_eq!(p.pixel(&two, 1.0, 0, 0, false)[0], 2);
    assert_eq!(p.pixel(&two, 2.0, 0, 0, false)[0], 0);
    // Hand-edited values beyond the sheet are transparent, never a wrap or panic.
    let too_many = action(0, 9, None, 1.0, 5.0);
    assert_eq!(p.pixel(&too_many, 2.0, 0, 0, false), [0; 4]);
    let bad_row = action(u32::MAX, 1, None, 1.0, 5.0);
    assert_eq!(p.pixel(&bad_row, 0.0, 0, 0, false), [0; 4]);
    assert_eq!(p.pixel(&two, 0.0, 2, 0, false), [0; 4]);
    assert_eq!(p.pixel(&two, 0.0, 0, 2, true), [0; 4]);
}

#[test]
fn sizes_and_old_manifests() {
    for (frame, tall) in [(1, 56), (12, 60), (16, 64), (32, 64), (64, 64), (128, 64)] {
        assert_eq!(default_height(frame), tall, "{frame}");
    }
    let old: Manifest =
        serde_json::from_str(r#"{"frame":[16,12],"actions":{"walk":{"row":0,"frames":2}}}"#)
            .unwrap();
    assert!(old.height.is_none() && !old.faces_left);
    let mut p = pack(vec![]);
    p.manifest.frame = [16, 12];
    assert_eq!(p.size(1.0), (80, 60));
    assert_eq!(p.size(0.5), (40, 30));
    p.manifest.height = Some(100_000);
    assert_eq!(p.size(1.0).1, 512);
}

/// The only test touching the global pet folder, so tests can run in parallel.
#[test]
fn folder_cache_save_and_add_row() {
    let root = temp("global");
    let pets = root.join("pets");
    import(&pets, &sheet(&root, "duck_4x4.png", 8, 8)).unwrap();
    set_directory(pets.clone());
    assert!(get("nobody").is_none());
    assert_eq!(get("duck").unwrap().grid(), (2, 2));
    // A wider strip widens the sheet and keeps existing pixels in place.
    assert_eq!(
        add_rows("duck", &sheet(&root, "strip.png", 12, 4)).unwrap(),
        vec![(2, 3)]
    );
    let duck = get("duck").unwrap();
    assert_eq!(duck.grid(), (3, 3));
    assert_eq!(
        duck.pixel(&action(1, 2, None, 1.0, 1.0), 0.0, 1, 1, false),
        [1, 5, 0, 255]
    );
    // A taller sheet adds only its new rows: rows 0 and 1 equal the pet's own.
    assert_eq!(
        add_rows("duck", &sheet(&root, "taller.png", 8, 16)).unwrap(),
        vec![(3, 2), (4, 2)]
    );
    assert!(
        add_rows("duck", &sheet(&root, "again.png", 8, 8)).is_err(),
        "nothing new"
    );
    assert!(add_rows("duck", &sheet(&root, "uneven.png", 6, 4)).is_err());
    assert!(add_rows("duck", &sheet(&root, "short.png", 8, 6)).is_err());
    assert!(add_rows("nobody", &root.join("strip.png")).is_err());
    let mut manifest = Pack::load(&pets.join("duck")).unwrap().manifest;
    manifest.height = Some(40);
    save_manifest("duck", &manifest).unwrap();
    assert_eq!(
        get("duck").unwrap().size(1.0),
        (40, 40),
        "cache refreshed on save"
    );
}
