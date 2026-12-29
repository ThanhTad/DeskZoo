use deskzoo::core::{
    config::{self, AllowedAppClass, AppConfig, ConfigNotice, WindowMode},
    daemon, physics,
    sprite::{
        mirrored_glyph, upright_glyph_angle, visual_facing_left, visual_heading,
        walk_anchor_offset, wave_anchor_offset,
    },
    types::{BehaviorArchetype, Fish, FishState, Food, HabitatGoal, Rect, Species, WindowPool},
    updater::{self, UpdateOutcome, UpdateStage},
};
use eframe::egui;
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
#[repr(usize)]
#[allow(dead_code)]
enum Key {
    Aquarium,
    Apps,
    Effects,
    System,
    Species,
    Preview,
    SelectedOnly,
    AllSpecies,
    ClearFood,
    FeedHint,
    CloseUp,
    Appearance,
    Tails,
    Bodies,
    Heads,
    Accent,
    Reset,
    AddSpecies,
    AddPet,
    RemoveSpecies,
    Name,
    Count,
    Scale,
    Speed,
    Archetype,
    ActiveFrom,
    ActiveTo,
    TailGlyph,
    BodyGlyph,
    HeadGlyph,
    TailColor,
    BodyColor,
    HeadColor,
    AccentColor,
    Schooling,
    Graceful,
    Territorial,
    Bottom,
    Walker,
    Predator,
    DetectedApps,
    CustomClass,
    AddApp,
    AddFolder,
    Remove,
    FullWindow,
    TitlebarOnly,
    Fps,
    IdleSleep,
    Feeding,
    Bubbles,
    ResizeEjection,
    Autostart,
    CheckUpdates,
    SaveApply,
    Saved,
    Error,
    Language,
    DesktopPath,
    CursorRadius,
    FoodSmellRadius,
    DiveProbability,
    PriorityFolders,
    NoApps,
    Unsaved,
    FishLimit,
    UpdateHint,
    ConfirmTitle,
    ConfirmMessage,
    ConfirmApply,
    Cancel,
    Running,
    Stopped,
    StartAquarium,
    StopAquarium,
    SaveConfig,
    Paused,
    Pause,
    Resume,
    ConfigMigrated,
    ConfigBackedUp,
    PrioritizeFrequent,
    Updating,
    UpToDate,
    UpdateInstalled,
    CurrentVersion,
    LatestVersion,
    UpdateNow,
    CheckingRelease,
    DownloadingInstaller,
    InstallingUpdate,
    Restarting,
}

const TEXT: &[(&str, &str)] = &[
    ("Animals", "Thú"),
    ("Apps & Folders", "Ứng Dụng & Thư Mục"),
    ("Effects", "Hiệu Ứng"),
    ("System & Updates", "Hệ Thống & Cập Nhật"),
    ("Species", "Loài"),
    ("Live preview", "Xem trước trực tiếp"),
    ("Selected pet", "Thú đang chọn"),
    ("Whole desktop", "Toàn màn hình"),
    ("Clear food", "Xóa thức ăn"),
    ("Click the preview to drop food", "Nhấp vào khung để thả thức ăn"),
    ("Close-up", "Cận cảnh"),
    ("Appearance", "Ngoại hình"),
    ("Tails", "Đuôi"),
    ("Bodies", "Thân"),
    ("Heads", "Đầu"),
    ("Accent", "Nhấn"),
    ("Reset", "Đặt lại"),
    ("Add character pet", "Thêm thú ký tự"),
    ("Add pet (PNG)", "Thêm thú (PNG)"),
    ("Remove pet", "Xóa thú"),
    ("Name", "Tên"),
    ("Count", "Số lượng"),
    ("Size scale", "Kích thước"),
    ("Speed", "Tốc độ"),
    ("Behavior", "Tập tính"),
    ("Active from", "Hoạt động từ"),
    ("Active until", "Hoạt động đến"),
    ("Tail glyph", "Ký tự đuôi"),
    ("Body glyphs", "Ký tự thân"),
    ("Head glyph", "Ký tự đầu"),
    ("Tail color", "Màu đuôi"),
    ("Body color", "Màu thân"),
    ("Head color", "Màu đầu"),
    ("Accent color", "Màu nhấn"),
    ("Schooling", "Bơi theo đàn"),
    ("Graceful cruiser", "Bơi uyển chuyển"),
    ("Territorial", "Giữ lãnh thổ"),
    ("Bottom dweller", "Sống đáy"),
    ("Walker", "Đi bộ"),
    ("Patrol predator", "Săn mồi tuần tra"),
    ("Detected window classes", "Lớp cửa sổ đã phát hiện"),
    ("Custom app class", "Lớp ứng dụng tùy chỉnh"),
    ("Add app", "Thêm ứng dụng"),
    ("Add priority folder", "Thêm thư mục ưu tiên"),
    ("Remove", "Xóa"),
    ("Full window", "Toàn cửa sổ"),
    ("Titlebar only", "Chỉ thanh tiêu đề"),
    ("Frames per second", "Khung hình mỗi giây"),
    ("Idle delay (seconds)", "Thời gian chờ (giây)"),
    ("Enable feeding", "Bật cho ăn"),
    ("Fish bubbles", "Bong bóng của cá"),
    ("Move pets out when a window resizes", "Đẩy thú ra khi cửa sổ đổi cỡ"),
    ("Start with session", "Khởi động cùng phiên"),
    ("Check for updates", "Kiểm tra cập nhật"),
    ("Save & Apply", "Lưu & Áp dụng"),
    ("Saved to", "Đã lưu vào"),
    ("Error", "Lỗi"),
    ("Language", "Ngôn ngữ"),
    ("Desktop folder", "Thư mục Màn hình nền"),
    ("Cursor flee radius", "Bán kính tránh con trỏ"),
    ("Food smell radius (px)", "Bán kính đánh hơi thức ăn (px)"),
    ("Dive probability", "Xác suất lặn"),
    ("Priority folders", "Thư mục ưu tiên"),
    (
        "No window classes found. Add one below.",
        "Không thấy lớp cửa sổ. Hãy thêm bên dưới.",
    ),
    (
        "Changes are applied when saved.",
        "Thay đổi có hiệu lực sau khi lưu.",
    ),
    ("Maximum total: 1000 pets", "Tối đa: 1000 con"),
    (
        "Installs the latest native release package.",
        "Cài đặt gói phát hành mới nhất.",
    ),
    ("Confirm reset", "Xác nhận đặt lại"),
    (
        "Saving and applying will clear all current pets and their state, then start the new set. Continue?",
        "Lưu và áp dụng sẽ xóa toàn bộ thú hiện tại cùng trạng thái cũ và khởi chạy bộ thú mới. Bạn có muốn tiếp tục không?",
    ),
    ("Confirm & Apply", "Xác nhận & Áp dụng"),
    ("Cancel", "Hủy"),
    ("Running", "Đang chạy"),
    ("Stopped", "Đã dừng"),
    ("Start DeskZoo", "Khởi chạy DeskZoo"),
    ("Stop DeskZoo", "Dừng DeskZoo"),
    ("Save Config", "Lưu cấu hình"),
    ("Paused", "Tạm dừng"),
    ("Pause", "Tạm dừng"),
    ("Resume", "Tiếp tục"),
    (
        "Configuration migrated to the current version.",
        "Đã chuyển cấu hình sang phiên bản hiện tại.",
    ),
    (
        "Old configuration was backed up to",
        "Đã sao lưu cấu hình cũ vào",
    ),
    ("Prioritize recently visited apps & folders", "Ưu tiên ứng dụng & thư mục vừa truy cập"),
    ("Updating", "Đang cập nhật"),
    ("Already up to date", "Đã là phiên bản mới nhất"),
    ("Update installed", "Đã cài đặt bản cập nhật"),
    ("Current version", "Phiên bản hiện tại"),
    ("Latest version", "Phiên bản mới nhất"),
    ("Update Now", "Cập nhật ngay"),
    ("Checking release...", "Đang kiểm tra bản phát hành..."),
    ("Downloading installer...", "Đang tải trình cài đặt..."),
    ("Installing update...", "Đang cài đặt bản cập nhật..."),
    ("Restarting...", "Đang khởi động lại..."),
];

struct I18n<'a>(&'a str);
impl I18n<'_> {
    fn tr(&self, key: Key) -> &'static str {
        let (en, vi) = TEXT[key as usize];
        if self.0 == "en" {
            en
        } else {
            vi
        }
    }
}

fn archetype_name(lang: &str, archetype: BehaviorArchetype) -> &'static str {
    let key = match archetype {
        BehaviorArchetype::Schooling => Key::Schooling,
        BehaviorArchetype::GracefulCruiser => Key::Graceful,
        BehaviorArchetype::Territorial => Key::Territorial,
        BehaviorArchetype::BottomDweller => Key::Bottom,
        BehaviorArchetype::Walker => Key::Walker,
        BehaviorArchetype::PatrolPredator => Key::Predator,
    };
    I18n(lang).tr(key)
}

#[cfg(target_os = "linux")]
fn scan_font(name: &str) -> Option<PathBuf> {
    let mut directories = vec![PathBuf::from("/usr/share/fonts")];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                directories.push(path);
            } else if path.file_name().is_some_and(|file| file == name) {
                return Some(path);
            }
        }
    }
    None
}

fn install_font(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    let primary_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    #[cfg(not(target_os = "windows"))]
    let primary_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    #[cfg(not(target_os = "windows"))]
    let matched = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "Noto Sans:lang=vi"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    #[cfg(target_os = "windows")]
    let matched = None;

    let primary = matched.or_else(|| {
        primary_candidates
            .iter()
            .map(PathBuf::from)
            .find(|path| path.is_file())
    });
    #[cfg(target_os = "windows")]
    let fallback_paths: Vec<PathBuf> = [
        r"C:\Windows\Fonts\seguisym.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    #[cfg(target_os = "linux")]
    let fallback_paths: Vec<PathBuf> = [
        (
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "DejaVuSans.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
            "NotoSansSymbols-Regular.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
            "NotoSansSymbols2-Regular.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "NotoSansMono-Regular.ttf",
        ),
    ]
    .into_iter()
    .filter_map(|(path, name)| {
        let path = PathBuf::from(path);
        if path.is_file() {
            Some(path)
        } else if matches!(name, "DejaVuSans.ttf" | "NotoSansSymbols2-Regular.ttf") {
            scan_font(name)
        } else {
            None
        }
    })
    .collect();
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let fallback_paths: Vec<PathBuf> = Vec::new();

    let mut fonts = egui::FontDefinitions::default();
    let mut loaded = false;
    let mut seen = BTreeSet::new();
    if let Some(path) = primary {
        if let Ok(bytes) = std::fs::read(&path) {
            fonts.font_data.insert(
                "unicode_ui".into(),
                egui::FontData::from_owned(bytes).into(),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "unicode_ui".into());
            }
            seen.insert(path);
            loaded = true;
        }
    }
    for (index, path) in fallback_paths.into_iter().enumerate() {
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("symbol_{index}");
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.clone());
            }
            loaded = true;
        }
    }
    if loaded {
        ctx.set_fonts(fonts);
    }
}

#[derive(Clone, Copy)]
struct PreviewPose {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    facing_left: bool,
    phase: f32,
}

impl From<&Fish> for PreviewPose {
    fn from(fish: &Fish) -> Self {
        Self {
            x: fish.screen_x,
            y: fish.screen_y,
            vx: fish.vx,
            vy: fish.vy,
            facing_left: fish.facing_left,
            phase: fish.visual_phase,
        }
    }
}

fn paint_preview_fish(
    painter: &egui::Painter,
    origin: egui::Pos2,
    pose: PreviewPose,
    species: &config::SpeciesConfig,
    runtime: &Species,
    zoom: f32,
) {
    let facing_left = visual_facing_left(pose.vx, pose.facing_left);
    if let Some(pack) = deskzoo::core::pack::get(species.pet_key()) {
        if let Some(action) = pack.action(0, pose.phase, None) {
            let [w, h] = pack.manifest.frame;
            let mut tall = pack.size(species.scale).1 as f32 * zoom.min(1.0);
            // The close-up box is 105 px high.
            if zoom > 1.0 {
                tall = (tall * zoom).min(90.0);
            }
            let size = tall / h as f32;
            let corner = origin + egui::vec2(pose.x - w as f32 * size / 2.0, pose.y - tall / 2.0);
            for y in 0..h {
                for x in 0..w {
                    let [r, g, b, a] = pack.pixel(action, pose.phase, x, y, facing_left);
                    if a > 0 {
                        let min = corner + egui::vec2(x as f32, y as f32) * size;
                        painter.rect_filled(
                            egui::Rect::from_min_size(min, egui::Vec2::splat(size)),
                            0.0,
                            egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                        );
                    }
                }
            }
        }
        return;
    }
    let walker = species.archetype == BehaviorArchetype::Walker;
    let heading = if walker {
        (if facing_left { -1.0 } else { 1.0 }, 0.0)
    } else {
        visual_heading(pose.vx, pose.vy, facing_left)
    };
    let angle = upright_glyph_angle(heading, facing_left);
    let advance = 9.0 * species.scale * zoom;
    let font = egui::FontId::proportional(15.0 * species.scale * zoom);
    let rows = std::iter::once((0_i8, runtime.sprite.as_str(), runtime.roles.as_str())).chain(
        runtime
            .extra_rows
            .iter()
            .map(|row| (row.offset, row.glyphs.as_str(), row.roles.as_str())),
    );
    for (row, glyphs, roles) in rows {
        let len = glyphs.chars().count();
        let head_index = (row == 0)
            .then(|| {
                glyphs
                    .chars()
                    .enumerate()
                    .filter(|(_, glyph)| !glyph.is_whitespace())
                    .map(|(index, _)| index)
                    .last()
            })
            .flatten();
        for (index, glyph) in glyphs.chars().enumerate() {
            if glyph.is_whitespace() {
                continue;
            }
            let head = head_index == Some(index);
            let displayed = mirrored_glyph(glyph, facing_left);
            let (mut dx, mut dy) = if walker {
                walk_anchor_offset(
                    index,
                    len,
                    advance,
                    row as f32 * 8.0 * species.scale * zoom,
                    facing_left,
                )
            } else {
                wave_anchor_offset(
                    index,
                    len,
                    advance,
                    row as f32 * 8.0 * species.scale * zoom,
                    pose.phase,
                    heading,
                )
            };
            if head {
                dx += heading.0 * advance * 0.25;
                dy += heading.1 * advance * 0.25;
            }
            let rgba = match roles.as_bytes().get(index).copied().unwrap_or(b'B') {
                b'T' => species.tail_color,
                b'A' => species.accent_color,
                b'E' => species.head_color,
                _ => species.body_color,
            };
            let color = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
            let center = egui::pos2(origin.x + pose.x + dx, origin.y + pose.y + dy);
            let galley = painter.layout_no_wrap(displayed.to_string(), font.clone(), color);
            let top_left = center - galley.size() * 0.5;
            painter.add(
                egui::epaint::TextShape::new(top_left, galley, color)
                    .with_angle_and_anchor(angle, egui::Align2::CENTER_CENTER),
            );
        }
    }
}

fn form_label(ui: &mut egui::Ui, text: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(126.0, 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).color(onyx::MUTED)).truncate());
        },
    );
}

const TAIL_GLYPHS: &[&str] = &["◢", "◣", "◀", "◁", "«", "<", ">", "⮜", "⯇", "~", "≈"];
const BODY_GLYPHS: &[&str] = &[
    "◈", "◇", "◆", "●", "•", "≈", "≡", "═", "▓", "▒", "░", "○", "◌",
];
const HEAD_GLYPHS: &[&str] = &[">", "›", "»", "▶", "▷", "➤", "➔", "►", "▸", "D", ")"];

/// Edits the hours a pet is awake. Start equal to end means always awake, and
/// a start after the end wraps past midnight.
fn hours_editor(ui: &mut egui::Ui, hours: &mut [u8; 2], vietnamese: bool) {
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut hours[0])
                .range(0..=23)
                .suffix(":00"),
        );
        ui.label(egui::RichText::new("→").color(onyx::MUTED));
        ui.add(
            egui::DragValue::new(&mut hours[1])
                .range(0..=23)
                .suffix(":00"),
        );
        ui.menu_button("···", |ui| {
            if ui
                .button(if vietnamese { "Cả ngày" } else { "All day" })
                .clicked()
            {
                *hours = [0, 0];
                ui.close();
            }
            if ui
                .button(if vietnamese {
                    "Ban ngày (6 → 18)"
                } else {
                    "Daytime (6 → 18)"
                })
                .clicked()
            {
                *hours = [6, 18];
                ui.close();
            }
            if ui
                .button(if vietnamese {
                    "Ban đêm (18 → 6)"
                } else {
                    "Night (18 → 6)"
                })
                .clicked()
            {
                *hours = [18, 6];
                ui.close();
            }
        });
    });
    let (rect, _) = ui.allocate_exact_size(egui::vec2(240.0, 14.0), egui::Sense::hover());
    let cell = rect.width() / 24.0;
    for hour in 0..24_u8 {
        let awake = match hours[0].cmp(&hours[1]) {
            std::cmp::Ordering::Less => hour >= hours[0] && hour < hours[1],
            std::cmp::Ordering::Greater => hour >= hours[0] || hour < hours[1],
            std::cmp::Ordering::Equal => true,
        };
        let cell_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(hour as f32 * cell, 0.0),
            egui::vec2(cell - 1.5, rect.height()),
        );
        ui.painter().rect_filled(
            cell_rect,
            2.0,
            if awake { onyx::ACCENT } else { onyx::RAISED },
        );
    }
    ui.label(
        egui::RichText::new(if vietnamese {
            "0 giờ ... 24 giờ"
        } else {
            "0:00 ... 24:00"
        })
        .size(11.0)
        .color(onyx::MUTED),
    );
}

const PREVIEW_CONTAINER: &str = "__deskzoo_preview__";

struct AquariumSandbox {
    fish: Vec<Fish>,
    food: Vec<Food>,
    counts: Vec<usize>,
    selected_only: bool,
    shown_selected: usize,
    last_size: egui::Vec2,
    last_step: Instant,
    smell_hint_until: Instant,
    next_food_id: u64,
    rng: StdRng,
}

impl AquariumSandbox {
    fn new() -> Self {
        Self {
            fish: Vec::new(),
            food: Vec::new(),
            counts: Vec::new(),
            selected_only: true,
            shown_selected: 0,
            last_size: egui::Vec2::ZERO,
            last_step: Instant::now(),
            smell_hint_until: Instant::now(),
            next_food_id: 0,
            rng: StdRng::from_entropy(),
        }
    }

    fn reset(&mut self) {
        self.fish.clear();
        self.food.clear();
        self.counts.clear();
        self.last_step = Instant::now();
    }

    fn bounds(size: egui::Vec2) -> Rect {
        Rect {
            x: 12,
            y: 12,
            w: (size.x as i32 - 24).max(1),
            h: (size.y as i32 - 24).max(1),
        }
    }

    fn sync(&mut self, species: &[config::SpeciesConfig], selected: usize, size: egui::Vec2) {
        if self.last_size.x > 0.0 && self.last_size.y > 0.0 && self.last_size != size {
            let sx = size.x / self.last_size.x;
            let sy = size.y / self.last_size.y;
            for fish in &mut self.fish {
                fish.screen_x *= sx;
                fish.screen_y *= sy;
            }
            for food in &mut self.food {
                food.x *= sx;
                food.y *= sy;
            }
        }
        self.last_size = size;
        let desired: Vec<usize> = species
            .iter()
            .enumerate()
            .map(|(index, item)| {
                if !self.selected_only || index == selected {
                    item.count
                } else {
                    0
                }
            })
            .collect();
        if desired == self.counts && self.shown_selected == selected {
            return;
        }
        self.fish.retain(|fish| {
            desired
                .get(fish.species_id)
                .is_some_and(|count| fish.id % 1001 < *count)
        });
        let bounds = Self::bounds(size);
        for (index, count) in desired.iter().copied().enumerate() {
            let existing = self
                .fish
                .iter()
                .filter(|fish| fish.species_id == index)
                .count();
            for ordinal in existing..count {
                let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
                let speed = species[index].speed * 25.0;
                let x = self
                    .rng
                    .gen_range(bounds.x as f32..=(bounds.x + bounds.w) as f32);
                let y = self
                    .rng
                    .gen_range(bounds.y as f32..=(bounds.y + bounds.h) as f32);
                self.fish.push(Fish {
                    id: index * 1001 + ordinal,
                    species_id: index,
                    screen_x: x,
                    screen_y: y,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    state: FishState::SwimIdle,
                    owner_window_id: 0,
                    current_container: PathBuf::from(PREVIEW_CONTAINER),
                    depth: 0,
                    dormant: false,
                    transition_cooldown: 0.0,
                    last_portal: None,
                    decision_timer: 0.0,
                    dwell_timer: 0.0,
                    facing_left: angle.cos() < 0.0,
                    visual_phase: self.rng.gen_range(0.0..10.0),
                    flare_timer: 0.0,
                    bubble_timer: 0.0,
                    habitat_goal: HabitatGoal::Stay,
                    held: false,
                    grab_offset: (0.0, 0.0),
                    click_until: 0.0,
                    target_food_id: None,
                    was_active: true,
                    decision_delay: None,
                });
            }
        }
        self.counts = desired;
        self.shown_selected = selected;
    }

    fn feed(&mut self, x: f32, y: f32) {
        for _ in 0..6 {
            let (vx, vy) = physics::food_burst_velocity(&mut self.rng);
            self.food.push(Food {
                id: self.next_food_id,
                x,
                y,
                vx,
                vy,
                container_path: PathBuf::from(PREVIEW_CONTAINER),
                owner_window_id: None,
                age: 0.0,
            });
            self.next_food_id += 1;
        }
        if self.food.len() > 120 {
            self.food.drain(..self.food.len() - 120);
        }
    }

    fn step(
        &mut self,
        species: &[config::SpeciesConfig],
        runtime: &[Species],
        smell: f32,
        size: egui::Vec2,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_step).as_secs_f32().min(0.05);
        self.last_step = now;
        if dt <= 0.0 || size.x < 30.0 || size.y < 30.0 {
            return;
        }
        let bounds = Self::bounds(size);
        let pool = WindowPool {
            window_id: 0,
            target_path: PathBuf::from(PREVIEW_CONTAINER),
            bounds,
            is_minimized: false,
        };
        let peers = self.fish.clone();
        for fish in &mut self.fish {
            let item = &species[fish.species_id];
            physics::steer(
                fish,
                &runtime[fish.species_id],
                &physics::Neighbors {
                    fish: &peers,
                    species: runtime,
                    food: &self.food,
                    tanks: &[0],
                    pools: std::slice::from_ref(&pool),
                },
                bounds,
                None,
                0.0,
                item.food_smell_radius.unwrap_or(smell),
                item.speed * 25.0,
                None,
                dt,
            );
            physics::contain(fish, bounds);
        }
        for food in &mut self.food {
            physics::update_food(food, dt);
            food.x = food.x.clamp(bounds.x as f32, (bounds.x + bounds.w) as f32);
            food.y = food.y.clamp(bounds.y as f32, (bounds.y + bounds.h) as f32);
        }
        self.food.retain(|food| {
            food.age < physics::FOOD_LIFETIME
                && !self.fish.iter().any(|fish| {
                    fish.target_food_id == Some(food.id)
                        && (fish.screen_x - food.x).hypot(fish.screen_y - food.y) < 12.0
                })
        });
    }
}

enum Status {
    Saved,
    State(Key),
    Error(String),
    SavedWithError(String),
    Migrated,
    BackedUp(PathBuf),
}

enum UpdateEvent {
    Progress(UpdateStage),
    Done(Result<UpdateOutcome, String>),
}

enum VersionStatus {
    Idle,
    Checking,
    Current,
    Available(String),
    Error(String),
}

/// Draws one frame of a library animal at `size` screen pixels per art pixel.
fn paint_library_frame(
    painter: &egui::Painter,
    origin: egui::Pos2,
    animal: &deskzoo::core::library::Builtin,
    frame: usize,
    size: f32,
) {
    for y in 0..12 {
        for x in 0..16 {
            if let Some([r, g, b]) = animal.pixel(frame, x, y) {
                let min = origin + egui::vec2(x as f32, y as f32) * size;
                painter.rect_filled(
                    egui::Rect::from_min_size(min, egui::Vec2::splat(size)),
                    0.0,
                    egui::Color32::from_rgb(r, g, b),
                );
            }
        }
    }
}

/// Onyx: near-black surfaces, one cool silver-blue accent, no glow, no motion.
mod onyx {
    use eframe::egui::Color32;
    pub const RAIL: Color32 = Color32::from_rgb(10, 10, 12);
    pub const BG: Color32 = Color32::from_rgb(15, 15, 18);
    pub const SURFACE: Color32 = Color32::from_rgb(23, 23, 27);
    pub const RAISED: Color32 = Color32::from_rgb(32, 32, 38);
    pub const LINE: Color32 = Color32::from_rgb(40, 40, 47);
    pub const TEXT: Color32 = Color32::from_rgb(232, 232, 236);
    pub const MUTED: Color32 = Color32::from_rgb(139, 139, 150);
    pub const ACCENT: Color32 = Color32::from_rgb(167, 177, 214);
    pub const ERROR: Color32 = Color32::from_rgb(229, 114, 111);
    pub const WARN: Color32 = Color32::from_rgb(217, 164, 65);
}

fn apply_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            style.animation_time = 0.0;
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.button_padding = egui::vec2(14.0, 7.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.slider_width = 160.0;
            for (kind, size) in [
                (egui::TextStyle::Heading, 20.0),
                (egui::TextStyle::Body, 14.0),
                (egui::TextStyle::Button, 14.0),
                (egui::TextStyle::Small, 12.0),
            ] {
                if let Some(font) = style.text_styles.get_mut(&kind) {
                    font.size = size;
                }
            }
            let v = &mut style.visuals;
            v.dark_mode = true;
            v.override_text_color = Some(onyx::TEXT);
            v.panel_fill = onyx::BG;
            v.window_fill = onyx::SURFACE;
            v.extreme_bg_color = onyx::SURFACE;
            v.faint_bg_color = onyx::SURFACE;
            v.window_stroke = egui::Stroke::new(1.0_f32, onyx::LINE);
            v.window_shadow = egui::Shadow::NONE;
            v.popup_shadow = egui::Shadow::NONE;
            v.hyperlink_color = onyx::ACCENT;
            v.error_fg_color = onyx::ERROR;
            v.warn_fg_color = onyx::WARN;
            v.selection.bg_fill = onyx::ACCENT.gamma_multiply(0.28);
            v.selection.stroke = egui::Stroke::new(1.0_f32, onyx::ACCENT);
            v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, onyx::LINE);
            v.widgets.noninteractive.fg_stroke.color = onyx::TEXT;
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = 8.into();
                w.bg_fill = onyx::SURFACE;
                w.weak_bg_fill = onyx::SURFACE;
                w.fg_stroke.color = onyx::TEXT;
                w.expansion = 0.0;
            }
            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, onyx::LINE);
            v.widgets.hovered.bg_fill = onyx::RAISED;
            v.widgets.hovered.weak_bg_fill = onyx::RAISED;
            v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, onyx::MUTED);
            v.widgets.active.bg_fill = onyx::RAISED;
            v.widgets.active.weak_bg_fill = onyx::RAISED;
        });
    }
}

/// A small picture of an animal for the list: its sprite when it has one,
/// otherwise a dot in its color.
fn paint_species_thumb(
    painter: &egui::Painter,
    area: egui::Rect,
    species: &deskzoo::core::config::SpeciesConfig,
) {
    painter.rect_filled(area, 6.0, onyx::BG);
    if let Some(pack) = deskzoo::core::pack::get(species.pet_key()) {
        if let Some(action) = pack.action(0, 0.0, None) {
            let [w, h] = pack.manifest.frame;
            let size = (area.width() / w as f32)
                .min(area.height() / h as f32)
                .max(1.0);
            let origin = area.center() - egui::vec2(w as f32, h as f32) * size / 2.0;
            for y in 0..h {
                for x in 0..w {
                    let [r, g, b, a] = pack.pixel(action, 0.0, x, y, false);
                    if a > 0 {
                        painter.rect_filled(
                            egui::Rect::from_min_size(
                                origin + egui::vec2(x as f32, y as f32) * size,
                                egui::Vec2::splat(size.ceil()),
                            ),
                            0.0,
                            egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                        );
                    }
                }
            }
            return;
        }
    }
    let [r, g, b, _] = species.body_color;
    painter.circle_filled(area.center(), 7.0, egui::Color32::from_rgb(r, g, b));
}

/// A small, muted, upper-case label that opens a group of settings.
fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(12.0)
            .color(onyx::MUTED)
            .strong(),
    );
    ui.add_space(2.0);
}

/// One row of the navigation rail.
fn nav_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            8.0,
            if selected {
                onyx::RAISED
            } else {
                onyx::SURFACE
            },
        );
    }
    if selected {
        let bar = egui::Rect::from_min_size(
            rect.left_center() + egui::vec2(0.0, -9.0),
            egui::vec2(3.0, 18.0),
        );
        ui.painter().rect_filled(bar, 2.0, onyx::ACCENT);
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(18.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(15.0),
        if selected { onyx::TEXT } else { onyx::MUTED },
    );
    response
}

struct PetDraft {
    pet: String,
    actions: Vec<(String, deskzoo::core::pack::Action)>,
    height: u32,
}

struct FishUi {
    config: AppConfig,
    sandbox: AquariumSandbox,
    path: PathBuf,
    tab: usize,
    selected: usize,
    custom_class: String,
    detected_classes: Vec<deskzoo::platform::AppWindowInfo>,
    status: Option<Status>,
    last_notice_check: Instant,
    last_detection_refresh: Instant,
    confirm_apply: bool,
    /// Unsaved action edits for one image pet.
    pet_draft: Option<PetDraft>,
    inspector_tab: usize,
    /// Config as last saved, to tell whether there is anything to save.
    saved_json: String,
    update_rx: Option<Receiver<UpdateEvent>>,
    update_stage: Option<UpdateStage>,
    version_rx: Option<Receiver<Result<Option<String>, String>>>,
    version_status: VersionStatus,
}

impl FishUi {
    fn new(ctx: &egui::Context) -> Result<Self, Box<dyn std::error::Error>> {
        install_font(ctx);
        apply_style(ctx);
        let path = config::config_path()?;
        if let Some(parent) = path.parent() {
            deskzoo::core::pack::set_directory(parent.join("pets"));
        }
        #[cfg(target_os = "windows")]
        {
            std::fs::create_dir_all(path.parent().ok_or("Invalid config path")?)?;
            std::fs::create_dir_all(daemon::state_dir()?)?;
        }
        let mut config = config::load_or_create(&path)?;
        // Older entries were linked by name only; pin the folder before any rename.
        for species in &mut config.species {
            if species.pet.is_none() && deskzoo::core::pack::get(&species.name).is_some() {
                species.pet = Some(species.name.clone());
            }
        }
        let status = match config::take_notice(&path) {
            Ok(Some(ConfigNotice::Migrated)) => Some(Status::Migrated),
            Ok(Some(ConfigNotice::BackedUp(backup))) => Some(Status::BackedUp(backup)),
            Ok(None) => None,
            Err(error) => Some(Status::Error(error.to_string())),
        };
        Ok(Self {
            config,
            sandbox: AquariumSandbox::new(),
            path,
            tab: 0,
            selected: 0,
            custom_class: String::new(),
            detected_classes: detect_window_classes(),
            status,
            last_notice_check: Instant::now(),
            last_detection_refresh: Instant::now(),
            update_rx: None,
            update_stage: None,
            version_rx: None,
            version_status: VersionStatus::Idle,
            confirm_apply: false,
            pet_draft: None,
            inspector_tab: 0,
            saved_json: String::new(),
        })
    }

    fn pet_actions(&mut self, ui: &mut egui::Ui, name: &str) {
        let Some(pack) = deskzoo::core::pack::get(name) else {
            return;
        };
        if self.pet_draft.as_ref().is_none_or(|d| d.pet != name) {
            self.pet_draft = Some(PetDraft {
                pet: name.to_string(),
                actions: {
                    let mut list: Vec<_> = pack.manifest.actions.clone().into_iter().collect();
                    list.sort_by_key(|(name, action)| (action.row, name.clone()));
                    list
                },
                height: pack.size(1.0).1 as u32,
            });
        }
        let vi = self.config.language == "vi";
        let text = |v: &'static str, e: &'static str| if vi { v } else { e };
        let (rows, columns) = pack.grid();
        let Some(draft) = self.pet_draft.as_mut() else {
            return;
        };
        let (mut add, mut save, mut remove) = (false, false, None);
        ui.horizontal(|ui| {
            form_label(ui, text("Chiều cao (px)", "Height (px)"));
            let slider = ui.add(egui::Slider::new(&mut draft.height, 16..=256));
            save |= slider.drag_stopped() || slider.lost_focus();
        });
        ui.add_space(4.0);
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Grid::new("actions_table")
                    .striped(true)
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for head in [
                            text("Tên", "Name"),
                            text("Hàng", "Row"),
                            text("Khung", "Frames"),
                            "FPS",
                            text("Giây", "Sec"),
                            text("Tần suất", "Weight"),
                            text("Khi nào", "When"),
                            text("Đi", "Moves"),
                            "",
                        ] {
                            ui.weak(head);
                        }
                        ui.end_row();
                        for (index, (label, action)) in draft.actions.iter_mut().enumerate() {
                            ui.add_sized([72.0, 28.0], egui::TextEdit::singleline(label));
                            ui.add(
                                egui::DragValue::new(&mut action.row)
                                    .range(0..=rows.saturating_sub(1)),
                            );
                            ui.add(egui::DragValue::new(&mut action.frames).range(1..=columns));
                            ui.add(egui::DragValue::new(&mut action.fps).range(0.5..=30.0));
                            ui.add(egui::DragValue::new(&mut action.seconds).range(1.0..=60.0));
                            ui.add(
                                egui::DragValue::new(&mut action.weight)
                                    .range(0.1..=10.0)
                                    .speed(0.1),
                            );
                            let shown = |w: Option<&str>| match w {
                                Some("cursor") => text("Chuột lại gần", "Cursor near"),
                                Some("food") => text("Có thức ăn", "Food"),
                                Some("click") => text("Khi bấm vào", "Clicked"),
                                Some("held") => text("Khi bị nhấc", "Picked up"),
                                _ => text("Ngẫu nhiên", "Random"),
                            };
                            egui::ComboBox::from_id_salt(("when", index))
                                .width(92.0)
                                .selected_text(shown(action.when.as_deref()))
                                .show_ui(ui, |ui| {
                                    for value in [
                                        None,
                                        Some("cursor"),
                                        Some("food"),
                                        Some("click"),
                                        Some("held"),
                                    ] {
                                        ui.selectable_value(
                                            &mut action.when,
                                            value.map(String::from),
                                            shown(value),
                                        );
                                    }
                                });
                            ui.checkbox(&mut action.moving, "");
                            if ui
                                .add(
                                    egui::Button::new("✕")
                                        .frame(false)
                                        .min_size(egui::vec2(22.0, 22.0)),
                                )
                                .on_hover_text(text("Xoá", "Remove"))
                                .clicked()
                            {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                    });
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            add = ui
                .button(text("Thêm hành động (PNG)", "Add action (PNG)"))
                .clicked();
            save = ui.button(text("Lưu hành động", "Save actions")).clicked();
        });
        if let Some(index) = remove {
            draft.actions.remove(index);
        }
        if add {
            if let Some(strip) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .pick_file()
            {
                match deskzoo::core::pack::add_rows(name, &strip) {
                    Ok(rows) => {
                        for (row, frames) in rows {
                            let mut number = row;
                            while draft
                                .actions
                                .iter()
                                .any(|a| a.0 == format!("action{number}"))
                            {
                                number += 1;
                            }
                            let action = deskzoo::core::pack::Action {
                                row,
                                frames,
                                fps: 6.0,
                                moving: false,
                                weight: 1.0,
                                seconds: 5.0,
                                when: None,
                            };
                            draft.actions.push((format!("action{number}"), action));
                        }
                        save = true;
                    }
                    Err(error) => self.status = Some(Status::Error(error.to_string())),
                }
            }
        }
        if save {
            let actions: std::collections::BTreeMap<_, _> = draft.actions.iter().cloned().collect();
            let result = if actions.len() != draft.actions.len()
                || actions.keys().any(|k| k.trim().is_empty())
            {
                Err(text(
                    "Tên hành động bị trống hoặc trùng",
                    "Empty or duplicate action name",
                )
                .into())
            } else {
                deskzoo::core::pack::save_manifest(
                    name,
                    &deskzoo::core::pack::Manifest {
                        frame: pack.manifest.frame,
                        height: Some(draft.height),
                        faces_left: pack.manifest.faces_left,
                        actions,
                    },
                )
            };
            if let Err(error) = result {
                self.status = Some(Status::Error(error.to_string()));
            }
        }
    }

    /// Adds (or selects) the animal whose sprite pack lives in `folder`.
    fn register_pet(&mut self, display: String, folder: String) {
        // Adding again only replaces the art.
        if let Some(i) = self
            .config
            .species
            .iter()
            .position(|s| s.pet_key() == folder)
        {
            self.selected = i;
            return;
        }
        let mut pet = AppConfig::default().species[0].clone();
        pet.pet = Some(folder);
        pet.name = display;
        pet.count = 1;
        pet.scale = 1.0;
        pet.speed = 1.0;
        pet.extra_rows.clear();
        pet.active_hours = [0, 0];
        pet.archetype = BehaviorArchetype::Walker;
        self.config.species.push(pet);
        self.selected = self.config.species.len() - 1;
        self.inspector_tab = 0;
    }

    fn add_library_pet(&mut self, index: usize) {
        let Some(pets) = self.path.parent().map(|p| p.join("pets")) else {
            return;
        };
        let Some(animal) = deskzoo::core::library::all().get(index) else {
            return;
        };
        match deskzoo::core::library::install(&pets, animal) {
            Ok(folder) => {
                let vi = self.config.language == "vi";
                self.register_pet(animal.name(vi).to_string(), folder);
            }
            Err(error) => self.status = Some(Status::Error(error.to_string())),
        }
    }

    fn add_pet(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .pick_file();
        let pets = self.path.parent().map(|p| p.join("pets"));
        let (Some(sheet), Some(pets)) = (picked, pets) else {
            return;
        };
        match deskzoo::core::pack::import(&pets, &sheet) {
            Ok(name) => self.register_pet(name.clone(), name),
            Err(error) => self.status = Some(Status::Error(error.to_string())),
        }
    }

    fn aquarium_controls(&mut self, ui: &mut egui::Ui) {
        if self.config.species.is_empty() {
            let language = self.config.language.clone();
            if ui.button(I18n(&language).tr(Key::AddPet)).clicked() {
                self.add_pet();
            }
            return;
        }
        let lang = self.config.language.as_str();
        let t = I18n(lang);
        ui.spacing_mut().item_spacing.y = 4.0;
        let tab = self.inspector_tab;
        let species = &mut self.config.species[self.selected];
        ui.spacing_mut().slider_width = 160.0;
        egui::Grid::new("species_behavior_grid")
            .num_columns(2)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                if tab == 0 {
                    form_label(ui, t.tr(Key::Name));
                    ui.add_sized([118.0, 22.0], egui::TextEdit::singleline(&mut species.name));
                    ui.end_row();
                    form_label(ui, t.tr(Key::Count));
                    ui.add(egui::DragValue::new(&mut species.count).range(0..=1000))
                        .on_hover_text(t.tr(Key::FishLimit));
                    ui.end_row();
                    form_label(ui, t.tr(Key::Scale));
                    ui.add(egui::Slider::new(&mut species.scale, 0.5..=2.0));
                    ui.end_row();
                    form_label(ui, t.tr(Key::Speed));
                    ui.add(egui::Slider::new(&mut species.speed, 0.1..=10.0));
                    ui.end_row();
                }
            });
        if tab == 2 {
            ui.add_space(6.0);
            let default_radius = self.config.food_smell_radius;
            egui::Grid::new("behavior_rows")
                .num_columns(2)
                .spacing([14.0, 14.0])
                .show(ui, |ui| {
                    form_label(ui, t.tr(Key::Archetype));
                    egui::ComboBox::from_id_salt("archetype")
                        .selected_text(archetype_name(lang, species.archetype))
                        .show_ui(ui, |ui| {
                            for archetype in [
                                BehaviorArchetype::Schooling,
                                BehaviorArchetype::GracefulCruiser,
                                BehaviorArchetype::Territorial,
                                BehaviorArchetype::BottomDweller,
                                BehaviorArchetype::Walker,
                                BehaviorArchetype::PatrolPredator,
                            ] {
                                ui.selectable_value(
                                    &mut species.archetype,
                                    archetype,
                                    archetype_name(lang, archetype),
                                );
                            }
                        });
                    ui.end_row();
                    form_label(
                        ui,
                        if lang == "vi" {
                            "Khứu giác (px)"
                        } else {
                            "Smell radius (px)"
                        },
                    );
                    // Show the inherited default without storing it, so merely
                    // opening this tab never counts as a change.
                    let mut radius = species.food_smell_radius.unwrap_or(default_radius);
                    if ui
                        .add(egui::Slider::new(&mut radius, 1.0..=1000.0))
                        .changed()
                    {
                        species.food_smell_radius = Some(radius);
                        self.sandbox.smell_hint_until = Instant::now() + Duration::from_secs(2);
                    }
                    ui.end_row();
                    form_label(
                        ui,
                        if lang == "vi" {
                            "Giờ hoạt động"
                        } else {
                            "Active hours"
                        },
                    );
                    ui.vertical(|ui| {
                        hours_editor(ui, &mut species.active_hours, lang == "vi");
                    });
                    ui.end_row();
                });
        }
        if tab != 1 {
            return;
        }
        if deskzoo::core::pack::get(species.pet_key()).is_some() {
            let name = species.pet_key().to_string();
            self.pet_actions(ui, &name);
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 80.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, ui.visuals().faint_bg_color);
        painter.text(
            rect.left_top() + egui::vec2(9.0, 7.0),
            egui::Align2::LEFT_TOP,
            t.tr(Key::CloseUp),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(150),
        );
        let time = ui.input(|input| input.time) as f32;
        let pose = PreviewPose {
            x: rect.width() * 0.5,
            y: rect.height() * 0.5 + (time * 1.7).sin() * 3.0,
            vx: 30.0,
            vy: (time * 0.7).sin() * 7.0,
            facing_left: false,
            phase: time * 5.0,
        };
        let runtime = species.to_runtime(self.selected);
        paint_preview_fish(&painter, rect.min, pose, species, &runtime, 2.5);
        ui.add_space(2.0);
        egui::Grid::new("appearance_rows")
            .num_columns(4)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                for (title, hint, glyph, color, palette) in [
                    (
                        t.tr(Key::Tails),
                        t.tr(Key::TailGlyph),
                        &mut species.tail_glyph,
                        &mut species.tail_color,
                        TAIL_GLYPHS,
                    ),
                    (
                        t.tr(Key::Bodies),
                        t.tr(Key::BodyGlyph),
                        &mut species.body_glyph,
                        &mut species.body_color,
                        BODY_GLYPHS,
                    ),
                    (
                        t.tr(Key::Heads),
                        t.tr(Key::HeadGlyph),
                        &mut species.head_glyph,
                        &mut species.head_color,
                        HEAD_GLYPHS,
                    ),
                ] {
                    form_label(ui, title);
                    ui.add_sized([110.0, 28.0], egui::TextEdit::singleline(glyph))
                        .on_hover_text(hint);
                    ui.menu_button("···", |ui| {
                        for row in palette.chunks(6) {
                            ui.horizontal(|ui| {
                                for symbol in row {
                                    if ui.small_button(*symbol).clicked() {
                                        *glyph = (*symbol).to_owned();
                                        ui.close();
                                    }
                                }
                            });
                        }
                    });
                    ui.color_edit_button_srgba_unmultiplied(color);
                    ui.end_row();
                }
                form_label(ui, t.tr(Key::Accent));
                ui.label("");
                ui.label("");
                ui.color_edit_button_srgba_unmultiplied(&mut species.accent_color)
                    .on_hover_text(t.tr(Key::AccentColor));
                ui.end_row();
            });
    }

    fn aquarium_preview(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(t.tr(Key::Preview)).color(onyx::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("preview_species_mode")
                    .width(110.0)
                    .selected_text(if self.sandbox.selected_only {
                        t.tr(Key::SelectedOnly)
                    } else {
                        t.tr(Key::AllSpecies)
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.sandbox.selected_only,
                            true,
                            t.tr(Key::SelectedOnly),
                        );
                        ui.selectable_value(
                            &mut self.sandbox.selected_only,
                            false,
                            t.tr(Key::AllSpecies),
                        );
                    });
                if ui.button(t.tr(Key::ClearFood)).clicked() {
                    self.sandbox.food.clear();
                }
            });
        });
        let size = egui::vec2(
            ui.available_width().max(1.0),
            ui.available_height().max(100.0),
        );
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.sandbox.sync(&self.config.species, self.selected, size);
        if response.clicked() {
            if let Some(position) = response.interact_pointer_pos() {
                self.sandbox
                    .feed(position.x - rect.min.x, position.y - rect.min.y);
            }
        }
        let runtime: Vec<Species> = self
            .config
            .species
            .iter()
            .enumerate()
            .map(|(index, item)| item.to_runtime(index))
            .collect();
        self.sandbox.step(
            &self.config.species,
            &runtime,
            self.config.food_smell_radius,
            size,
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, ui.visuals().faint_bg_color);
        painter.rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0_f32, onyx::LINE),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.left_top() + egui::vec2(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            t.tr(Key::FeedHint),
            egui::FontId::proportional(12.0),
            onyx::MUTED,
        );
        for food in &self.sandbox.food {
            painter.circle_filled(
                rect.min + egui::vec2(food.x, food.y),
                2.5,
                egui::Color32::from_rgb(255, 203, 115),
            );
        }
        for fish in &self.sandbox.fish {
            if self.sandbox.smell_hint_until > Instant::now() && fish.species_id == self.selected {
                let radius = self.config.species[fish.species_id]
                    .food_smell_radius
                    .unwrap_or(self.config.food_smell_radius);
                painter.circle_stroke(
                    rect.min + egui::vec2(fish.screen_x, fish.screen_y),
                    radius,
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(140, 210, 225, 38),
                    ),
                );
            }
            paint_preview_fish(
                &painter,
                rect.min,
                PreviewPose::from(fish),
                &self.config.species[fish.species_id],
                &runtime[fish.species_id],
                1.0,
            );
        }
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    fn aquarium(&mut self, ui: &mut egui::Ui) {
        if self.config.species.is_empty() {
            self.empty_state(ui);
            return;
        }
        egui::SidePanel::left("animals")
            .exact_width(180.0)
            .resizable(false)
            .show_inside(ui, |ui| self.species_list(ui));
        if self.config.species.is_empty() {
            return;
        }
        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::TopBottomPanel::top("stage")
                .exact_height(300.0)
                .frame(egui::Frame::NONE)
                .show_inside(ui, |ui| self.aquarium_preview(ui));
            ui.add_space(4.0);
            self.inspector_tabs(ui);
            egui::ScrollArea::vertical()
                .id_salt("species_controls_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| self.aquarium_controls(ui));
        });
    }

    fn inspector_tabs(&mut self, ui: &mut egui::Ui) {
        let vi = self.config.language == "vi";
        let image = self
            .config
            .species
            .get(self.selected)
            .is_some_and(|s| deskzoo::core::pack::get(s.pet_key()).is_some());
        let names = [
            if vi { "Chung" } else { "General" },
            match (image, vi) {
                (true, true) => "Hành động",
                (true, false) => "Actions",
                (false, true) => "Ngoại hình",
                (false, false) => "Look",
            },
            if vi { "Hành vi" } else { "Behavior" },
        ];
        let mut remove = false;
        ui.horizontal(|ui| {
            for (index, name) in names.iter().enumerate() {
                if ui
                    .selectable_label(self.inspector_tab == index, *name)
                    .clicked()
                {
                    self.inspector_tab = index;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = egui::RichText::new(if vi { "Xoá thú" } else { "Remove pet" })
                    .color(onyx::ERROR);
                remove = ui.add(egui::Button::new(label).frame(false)).clicked();
            });
        });
        if remove && self.selected < self.config.species.len() {
            self.config.species.remove(self.selected);
            self.selected = self
                .selected
                .min(self.config.species.len().saturating_sub(1));
        }
        ui.separator();
    }

    fn add_character_species(&mut self) {
        // Always start from a plain template, never from the selected pet.
        let mut species = AppConfig::default().species[0].clone();
        let base = if self.config.language == "vi" {
            "Thú mới"
        } else {
            "New pet"
        };
        let mut name = base.to_string();
        let mut number = 1;
        while self.config.species.iter().any(|s| s.name == name) {
            number += 1;
            name = format!("{base} {number}");
        }
        species.name = name;
        species.pet = None;
        species.archetype = BehaviorArchetype::Walker;
        species.count = 1;
        species.scale = 1.0;
        species.speed = 1.0;
        species.active_hours = [0, 0];
        species.extra_rows.clear();
        species.head_glyph = "●".into();
        species.body_glyph = "▓".into();
        species.tail_glyph = "~".into();
        self.config.species.push(species);
        self.selected = self.config.species.len() - 1;
        self.inspector_tab = 0;
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let vi = self.config.language == "vi";
        let text = |v: &'static str, e: &'static str| if vi { v } else { e };
        let (mut library, mut png, mut characters) = (None, false, false);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.06).max(8.0));
            ui.heading(text("Chọn bạn đồng hành đầu tiên", "Pick your first pet"));
            ui.label(text(
                "Thêm bằng một cú bấm. Đổi hoặc thêm con khác sau cũng được.",
                "One click to add. You can change it or add more later.",
            ));
            ui.add_space(16.0);
            let animals = deskzoo::core::library::all();
            let card = 140.0;
            for (row, chunk) in animals.chunks(3).enumerate() {
                ui.horizontal(|ui| {
                    let total = chunk.len() as f32 * (card + 14.0);
                    ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    for (offset, animal) in chunk.iter().enumerate() {
                        let index = row * 3 + offset;
                        ui.group(|ui| {
                            ui.set_width(card);
                            ui.vertical_centered(|ui| {
                                let size = 6.0;
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(16.0 * size, 12.0 * size),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    rect.expand(6.0),
                                    8.0,
                                    ui.visuals().faint_bg_color,
                                );
                                paint_library_frame(ui.painter(), rect.min, animal, 0, size);
                                ui.label(animal.name(vi));
                                if ui.button(text("Thêm", "Add")).clicked() {
                                    library = Some(index);
                                }
                            });
                        });
                    }
                });
            }
            ui.add_space(18.0);
            ui.weak(text("Hoặc", "Or"));
            if ui
                .link(text("dùng ảnh PNG của bạn", "use your own PNG sheet"))
                .clicked()
            {
                png = true;
            }
            if ui
                .link(text("tạo thú từ ký tự", "build one from characters"))
                .clicked()
            {
                characters = true;
            }
        });
        if let Some(index) = library {
            self.add_library_pet(index);
        }
        if png {
            self.add_pet();
        }
        if characters {
            self.add_character_species();
        }
    }

    fn species_list(&mut self, ui: &mut egui::Ui) {
        let language = self.config.language.clone();
        let t = I18n(&language);
        let full = egui::vec2(ui.available_width(), 30.0);
        let vi = language == "vi";
        let (mut library, mut png, mut characters) = (None, false, false);
        ui.scope(|ui| {
            ui.set_min_width(full.x);
            ui.menu_button(if vi { "+  Thêm thú" } else { "+  Add pet" }, |ui| {
                ui.set_min_width(170.0);
                for (index, animal) in deskzoo::core::library::all().iter().enumerate() {
                    if ui.button(animal.name(vi)).clicked() {
                        library = Some(index);
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(t.tr(Key::AddPet)).clicked() {
                    png = true;
                    ui.close();
                }
                if ui.button(t.tr(Key::AddSpecies)).clicked() {
                    characters = true;
                    ui.close();
                }
            });
        });
        if let Some(index) = library {
            self.add_library_pet(index);
        }
        if png {
            self.add_pet();
        }
        if characters {
            self.add_character_species();
        }
        ui.separator();
        let rows = ui.available_height().max(60.0);
        egui::ScrollArea::vertical()
            .max_height(rows)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, species) in self.config.species.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 46.0),
                        egui::Sense::click(),
                    );
                    let selected = self.selected == index;
                    if selected || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            8.0,
                            if selected {
                                onyx::RAISED
                            } else {
                                onyx::SURFACE
                            },
                        );
                    }
                    paint_species_thumb(
                        ui.painter(),
                        egui::Rect::from_min_size(
                            rect.min + egui::vec2(8.0, 7.0),
                            egui::vec2(40.0, 32.0),
                        ),
                        species,
                    );
                    ui.painter().text(
                        rect.left_center() + egui::vec2(58.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &species.name,
                        egui::FontId::proportional(14.0),
                        if selected { onyx::TEXT } else { onyx::MUTED },
                    );
                    ui.painter().text(
                        rect.right_center() - egui::vec2(10.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        format!("×{}", species.count),
                        egui::FontId::proportional(12.0),
                        onyx::MUTED,
                    );
                    if response.clicked() {
                        self.selected = index;
                    }
                }
            });
    }

    fn apps(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.checkbox(
            &mut self.config.prioritize_frequent_targets,
            t.tr(Key::PrioritizeFrequent),
        );
        ui.separator();
        ui.label(
            egui::RichText::new(t.tr(Key::DetectedApps))
                .size(15.0)
                .strong(),
        );
        if self.detected_classes.is_empty() {
            ui.label(t.tr(Key::NoApps));
        }
        for app in &self.detected_classes {
            let class = &app.class;
            let index = self
                .config
                .allowed_app_classes
                .iter()
                .position(|app| app.class.eq_ignore_ascii_case(class));
            let mut enabled = index.is_some();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut enabled, &app.label).changed() {
                    if enabled {
                        self.config.allowed_app_classes.push(AllowedAppClass {
                            class: class.clone(),
                            mode: WindowMode::FullWindow,
                        });
                    } else if let Some(index) = index {
                        self.config.allowed_app_classes.remove(index);
                    }
                }
                if let Some(index) = self
                    .config
                    .allowed_app_classes
                    .iter()
                    .position(|app| app.class.eq_ignore_ascii_case(class))
                {
                    mode_combo(
                        ui,
                        &self.config.language,
                        class,
                        &mut self.config.allowed_app_classes[index].mode,
                    );
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::CustomClass));
            ui.text_edit_singleline(&mut self.custom_class);
            if ui.button(t.tr(Key::AddApp)).clicked() {
                let class = self.custom_class.trim();
                if !class.is_empty()
                    && !self
                        .config
                        .allowed_app_classes
                        .iter()
                        .any(|app| app.class.eq_ignore_ascii_case(class))
                {
                    self.config.allowed_app_classes.push(AllowedAppClass {
                        class: class.into(),
                        mode: WindowMode::FullWindow,
                    });
                    self.custom_class.clear();
                }
            }
        });
        let mut remove = None;
        for (index, app) in self
            .config
            .allowed_app_classes
            .iter_mut()
            .enumerate()
            .filter(|(_, app)| {
                !self
                    .detected_classes
                    .iter()
                    .any(|detected| detected.class.eq_ignore_ascii_case(&app.class))
            })
        {
            ui.horizontal(|ui| {
                ui.label(&app.class);
                mode_combo(ui, &self.config.language, &app.class, &mut app.mode);
                if ui.button(t.tr(Key::Remove)).clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.config.allowed_app_classes.remove(index);
        }
        ui.separator();
        ui.label(
            egui::RichText::new(t.tr(Key::PriorityFolders))
                .size(15.0)
                .strong(),
        );
        if ui.button(t.tr(Key::AddFolder)).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(t.tr(Key::AddFolder))
                .pick_folder()
            {
                if !self.config.priority_folders.contains(&path) {
                    self.config.priority_folders.push(path);
                }
            }
        }
        let mut remove = None;
        for (index, path) in self.config.priority_folders.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(path.display().to_string());
                if ui.button(t.tr(Key::Remove)).clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.config.priority_folders.remove(index);
        }
    }

    fn effects(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::Fps));
            ui.add(egui::Slider::new(&mut self.config.fps, 1..=120));
        });
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::IdleSleep));
            ui.add(egui::Slider::new(
                &mut self.config.idle_sleep_secs,
                0.05..=60.0,
            ));
        });
        ui.checkbox(&mut self.config.enable_feeding, t.tr(Key::Feeding));
        ui.checkbox(&mut self.config.enable_bubbles, t.tr(Key::Bubbles));
        ui.checkbox(
            &mut self.config.enable_resize_ejection,
            t.tr(Key::ResizeEjection),
        );
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::CursorRadius));
            ui.add(egui::Slider::new(
                &mut self.config.cursor_flee_radius,
                0.0..=300.0,
            ));
        });
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::DiveProbability));
            ui.add(egui::Slider::new(
                &mut self.config.base_dive_probability,
                0.0..=1.0,
            ));
        });
    }

    fn system(&mut self, ui: &mut egui::Ui) {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        let language = self.config.language.clone();
        let t = I18n(&language);
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::DesktopPath));
            ui.text_edit_singleline(&mut self.config.desktop_path);
        });
        ui.checkbox(&mut self.config.autostart, t.tr(Key::Autostart));
        let running = daemon::running_pid();
        let paused = config::load_or_create(&self.path).map(|config| config.paused);
        let is_running = matches!(running.as_ref(), Ok(Some(_)));
        let is_paused = paused.as_ref().copied().unwrap_or(self.config.paused);
        ui.horizontal(|ui| {
            let label = if !is_running {
                t.tr(Key::Stopped)
            } else if is_paused {
                t.tr(Key::Paused)
            } else {
                t.tr(Key::Running)
            };
            ui.label(label);
            if ui.button(t.tr(Key::SaveConfig)).clicked() {
                if let Err(error) = self.save_config() {
                    self.set_error(error);
                }
            }
            let pause_key = if is_paused { Key::Resume } else { Key::Pause };
            if ui
                .add_enabled(is_running, egui::Button::new(t.tr(pause_key)))
                .clicked()
            {
                if let Err(error) = self.toggle_pause() {
                    self.set_error(error);
                }
            }
            let button = if is_running {
                Key::StopAquarium
            } else {
                Key::StartAquarium
            };
            if ui.button(t.tr(button)).clicked() {
                match self.save_config().and_then(|_| {
                    if is_running {
                        daemon::stop()?;
                    } else {
                        daemon::start()?;
                    }
                    Ok(())
                }) {
                    Ok(()) => {
                        self.status = Some(Status::State(if is_running {
                            Key::Stopped
                        } else if self.config.paused {
                            Key::Paused
                        } else {
                            Key::Running
                        }));
                    }
                    Err(error) => self.set_error(error),
                }
            }
        });
        if let Err(error) = running {
            ui.label(format!("{}: {error}", t.tr(Key::Error)));
        }
        if let Err(error) = paused {
            ui.label(format!("{}: {error}", t.tr(Key::Error)));
        }
        ui.separator();
        ui.label(format!(
            "{}: {}",
            t.tr(Key::CurrentVersion),
            env!("CARGO_PKG_VERSION")
        ));
        if !updater::enabled() {
            let vi = self.config.language == "vi";
            ui.colored_label(
                onyx::MUTED,
                if vi {
                    "Tự cập nhật đang tắt. Tải bản mới ở trang Releases trên GitHub."
                } else {
                    "Auto-update is off. Get new versions from the Releases page on GitHub."
                },
            );
            return;
        }
        match &self.version_status {
            VersionStatus::Idle => {}
            VersionStatus::Checking => {
                ui.label(t.tr(Key::CheckingRelease));
            }
            VersionStatus::Current => {
                ui.label(t.tr(Key::UpToDate));
            }
            VersionStatus::Available(version) => {
                ui.label(format!("{}: {version}", t.tr(Key::LatestVersion)));
            }
            VersionStatus::Error(error) => {
                ui.label(format!("{}: {error}", t.tr(Key::Error)));
            }
        }
        ui.horizontal(|ui| {
            if ui.button(t.tr(Key::CheckUpdates)).clicked() {
                self.check_version();
            }
            if ui
                .add_enabled(
                    matches!(self.version_status, VersionStatus::Available(_)),
                    egui::Button::new(t.tr(Key::UpdateNow)).min_size(egui::vec2(160.0, 34.0)),
                )
                .on_hover_text(t.tr(Key::UpdateHint))
                .clicked()
            {
                self.start_update();
            }
        });
    }

    fn check_version(&mut self) {
        if self.version_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.version_rx = Some(rx);
        self.version_status = VersionStatus::Checking;
        std::thread::spawn(move || {
            let result = updater::check_latest().map_err(|error| error.to_string());
            let _ = tx.send(result);
        });
    }

    fn start_update(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_stage = Some(UpdateStage::Checking);
        std::thread::spawn(move || {
            let result = updater::update(|stage| {
                let _ = tx.send(UpdateEvent::Progress(stage));
            });
            let _ = tx.send(UpdateEvent::Done(result.map_err(|error| error.to_string())));
        });
    }

    fn set_error(&mut self, error: impl std::fmt::Display) {
        self.status = Some(Status::Error(error.to_string()));
    }

    fn save_config(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Ok(persisted) = config::load_or_create(&self.path) {
            self.config.paused = persisted.paused;
        }
        config::save_atomic(&self.path, &self.config)?;
        self.status = Some(Status::Saved);
        self.saved_json = serde_json::to_string(&self.config).unwrap_or_default();
        Ok(())
    }

    fn toggle_pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let mut persisted = config::load_or_create(&self.path)?;
        persisted.paused = !persisted.paused;
        config::save_atomic(&self.path, &persisted)?;
        self.config.paused = persisted.paused;
        self.status = Some(Status::State(if persisted.paused {
            Key::Paused
        } else {
            Key::Running
        }));
        Ok(())
    }

    fn apply_confirmed(&mut self) {
        let mut reset = self.config.clone();
        reset.paused = false;
        if let Err(error) = config::save_atomic(&self.path, &reset) {
            self.set_error(error);
            return;
        }
        self.config.paused = false;
        self.status = Some(Status::Saved);
        if let Err(error) = daemon::stop() {
            self.status = Some(Status::SavedWithError(error.to_string()));
            return;
        }
        match daemon::state_path().and_then(|path| std::fs::remove_file(path)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                self.status = Some(Status::SavedWithError(error.to_string()));
                return;
            }
        }
        let autostart_error = sync_autostart(self.config.autostart).err();
        let start_error = daemon::start().err();
        if autostart_error.is_some() || start_error.is_some() {
            let mut errors = Vec::new();
            if let Some(error) = autostart_error {
                errors.push(format!(
                    "{}: {error}",
                    I18n(&self.config.language).tr(Key::Autostart)
                ));
            }
            if let Some(error) = start_error {
                errors.push(format!(
                    "{}: {error}",
                    I18n(&self.config.language).tr(Key::StartAquarium)
                ));
            }
            self.status = Some(Status::SavedWithError(errors.join("; ")));
        }
    }
}

fn mode_combo(ui: &mut egui::Ui, lang: &str, class: &str, mode: &mut WindowMode) {
    let t = I18n(lang);
    egui::ComboBox::from_id_salt(("mode", class))
        .selected_text(match mode {
            WindowMode::FullWindow => t.tr(Key::FullWindow),
            WindowMode::TitlebarOnly => t.tr(Key::TitlebarOnly),
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(mode, WindowMode::FullWindow, t.tr(Key::FullWindow));
            ui.selectable_value(mode, WindowMode::TitlebarOnly, t.tr(Key::TitlebarOnly));
        });
}

impl eframe::App for FishUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.saved_json.is_empty() {
            self.saved_json = serde_json::to_string(&self.config).unwrap_or_default();
        }
        let dirty = serde_json::to_string(&self.config).is_ok_and(|now| now != self.saved_json);
        if dirty && matches!(self.status, Some(Status::Saved)) {
            self.status = None;
        }
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = &self.update_rx {
            loop {
                match receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            match event {
                UpdateEvent::Progress(stage) => self.update_stage = Some(stage),
                UpdateEvent::Done(result) => {
                    self.update_rx = None;
                    self.update_stage = None;
                    match result {
                        Ok(UpdateOutcome::Current) => {
                            self.status = Some(Status::State(Key::UpToDate));
                            self.version_status = VersionStatus::Current;
                        }
                        Ok(UpdateOutcome::Installed) => {
                            self.status = Some(Status::State(Key::UpdateInstalled));
                            #[cfg(target_os = "linux")]
                            match updater::relaunch_ui() {
                                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                Err(error) => self.set_error(error),
                            }
                            #[cfg(target_os = "windows")]
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(error) => self.set_error(error),
                    }
                }
            }
        }
        if disconnected && self.update_rx.is_some() {
            self.update_rx = None;
            self.update_stage = None;
            self.set_error("Update process stopped");
        }
        if self.update_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(receiver) = &self.version_rx {
            match receiver.try_recv() {
                Ok(result) => {
                    self.version_rx = None;
                    self.version_status = match result {
                        Ok(Some(version)) => VersionStatus::Available(version),
                        Ok(None) => VersionStatus::Current,
                        Err(error) => VersionStatus::Error(error),
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    self.version_rx = None;
                    self.version_status = VersionStatus::Error("Release check stopped".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.tab == 2 && updater::enabled() && matches!(self.version_status, VersionStatus::Idle)
        {
            self.check_version();
        }
        if self.version_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(stage) = self.update_stage {
            let t = I18n(&self.config.language);
            let (value, key) = match stage {
                UpdateStage::Checking => (0.10, Key::CheckingRelease),
                UpdateStage::Downloading => (0.35, Key::DownloadingInstaller),
                UpdateStage::Installing => (0.75, Key::InstallingUpdate),
                UpdateStage::Restarting => (0.95, Key::Restarting),
            };
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(180.0);
                    ui.add(egui::Spinner::new().size(36.0));
                    ui.heading(t.tr(Key::Updating));
                    ui.add(
                        egui::ProgressBar::new(value)
                            .desired_width(420.0)
                            .animate(true),
                    );
                    ui.label(t.tr(key));
                });
            });
            return;
        }
        if self.tab == 1 && self.last_detection_refresh.elapsed() >= Duration::from_secs(5) {
            self.detected_classes = detect_window_classes();
            self.last_detection_refresh = Instant::now();
        }
        if self.last_notice_check.elapsed() >= Duration::from_millis(500) {
            if let Ok(Some(notice)) = config::take_notice(&self.path) {
                self.status = Some(match notice {
                    ConfigNotice::Migrated => Status::Migrated,
                    ConfigNotice::BackedUp(path) => Status::BackedUp(path),
                });
            }
            self.last_notice_check = Instant::now();
        }
        let vi = self.config.language == "vi";
        let pages = [
            if vi { "Thú" } else { "Pets" },
            if vi { "Thế giới" } else { "World" },
            if vi { "Hệ thống" } else { "System" },
        ];
        egui::SidePanel::left("rail")
            .exact_width(212.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(onyx::RAIL)
                    .inner_margin(egui::Margin::symmetric(14, 18))
                    .stroke(egui::Stroke::new(1.0_f32, onyx::LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                    for y in 0..16 {
                        for x in 0..16 {
                            if let Some([r, g, b]) = deskzoo::core::pixel::icon_pixel(x, y) {
                                let cell = egui::Rect::from_min_size(
                                    rect.min + egui::vec2(x as f32, y as f32) * 1.75,
                                    egui::Vec2::splat(1.75),
                                );
                                ui.painter().rect_filled(
                                    cell,
                                    0.0,
                                    egui::Color32::from_rgb(r, g, b),
                                );
                            }
                        }
                    }
                    ui.heading("DeskZoo");
                });
                ui.add_space(22.0);
                for (index, name) in pages.iter().enumerate() {
                    if nav_item(ui, self.tab == index, name).clicked() {
                        self.tab = index;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        for (code, label) in [("vi", "VI"), ("en", "EN")] {
                            if ui
                                .selectable_label(self.config.language == code, label)
                                .clicked()
                            {
                                self.config.language = code.into();
                            }
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("header")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(onyx::BG)
                    .inner_margin(egui::Margin::symmetric(24, 14))
                    .stroke(egui::Stroke::NONE),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.heading(pages[self.tab.min(pages.len() - 1)]);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let language = self.config.language.clone();
                        let t = I18n(&language);
                        if dirty {
                            let save = egui::RichText::new(t.tr(Key::SaveApply)).color(onyx::BG);
                            if ui.add(egui::Button::new(save).fill(onyx::TEXT)).clicked() {
                                self.confirm_apply = true;
                            }
                            if ui.button(t.tr(Key::Reset)).clicked() {
                                match config::load_or_create(&self.path) {
                                    Ok(saved) => {
                                        self.config = saved;
                                        self.selected = self
                                            .selected
                                            .min(self.config.species.len().saturating_sub(1));
                                        self.saved_json =
                                            serde_json::to_string(&self.config).unwrap_or_default();
                                        self.sandbox.reset();
                                        self.status = None;
                                    }
                                    Err(error) => self.set_error(error.to_string()),
                                }
                            }
                            ui.colored_label(
                                onyx::WARN,
                                if vi {
                                    "● Có thay đổi chưa lưu"
                                } else {
                                    "● Unsaved changes"
                                },
                            );
                        } else if let Some(status) = &self.status {
                            let message = match status {
                                Status::Saved => t.tr(Key::Saved).to_owned(),
                                Status::State(key) => t.tr(*key).to_owned(),
                                Status::Error(error) => format!("{}: {error}", t.tr(Key::Error)),
                                Status::SavedWithError(error) => {
                                    format!("{}; {}: {error}", t.tr(Key::Saved), t.tr(Key::Error))
                                }
                                Status::Migrated => t.tr(Key::ConfigMigrated).to_owned(),
                                Status::BackedUp(path) => {
                                    format!("{} {}", t.tr(Key::ConfigBackedUp), path.display())
                                }
                            };
                            let color = match status {
                                Status::Error(_) | Status::SavedWithError(_) => onyx::ERROR,
                                Status::BackedUp(_) => onyx::WARN,
                                _ => onyx::MUTED,
                            };
                            ui.add(
                                egui::Label::new(egui::RichText::new(&message).color(color))
                                    .truncate(),
                            )
                            .on_hover_text(&message);
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(onyx::BG)
                    .inner_margin(egui::Margin::symmetric(24, 0)),
            )
            .show(ctx, |ui| match self.tab {
                0 => self.aquarium(ui),
                1 => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(8.0);
                            section_title(
                                ui,
                                if vi {
                                    "Nơi thú đi qua"
                                } else {
                                    "Where pets go"
                                },
                            );
                            self.apps(ui);
                            ui.add_space(28.0);
                            section_title(ui, if vi { "Hiệu ứng" } else { "Effects" });
                            self.effects(ui);
                        });
                }
                _ => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(8.0);
                            self.system(ui)
                        });
                }
            });
        if self.confirm_apply {
            let mut confirm = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("confirm_aquarium_reset")).show(ctx, |ui| {
                let t = I18n(&self.config.language);
                ui.set_max_width(440.0);
                ui.heading(t.tr(Key::ConfirmTitle));
                ui.add_space(12.0);
                ui.label(t.tr(Key::ConfirmMessage));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    confirm = ui.button(t.tr(Key::ConfirmApply)).clicked();
                    cancel = ui.button(t.tr(Key::Cancel)).clicked();
                });
            });
            if confirm || cancel {
                self.confirm_apply = false;
                if confirm {
                    self.apply_confirmed();
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn detect_window_classes() -> Vec<deskzoo::platform::AppWindowInfo> {
    deskzoo::platform::linux::visible_applications().unwrap_or_default()
}

#[cfg(target_os = "windows")]
fn detect_window_classes() -> Vec<deskzoo::platform::AppWindowInfo> {
    deskzoo::platform::windows::visible_applications()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn detect_window_classes() -> Vec<deskzoo::platform::AppWindowInfo> {
    Vec::new()
}

#[cfg(target_os = "linux")]
fn sync_autostart(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let old_unit = home.join(".config/systemd/user/deskzoo.service");
    let old_link = home.join(".config/systemd/user/default.target.wants/deskzoo.service");
    let had_old_unit = old_unit.exists();
    if had_old_unit {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "disable", "--now", "deskzoo.service"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    remove_if_present(&old_link)?;
    remove_if_present(&old_unit)?;
    if had_old_unit {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    let directory = home.join(".config/autostart");
    let entry = directory.join("deskzoo.desktop");
    if enabled {
        std::fs::create_dir_all(&directory)?;
        let daemon = deskzoo::platform::linux::autostart_daemon_path()?;
        let escaped = daemon
            .display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('%', "%%")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`");
        std::fs::write(
            &entry,
            format!("[Desktop Entry]\nType=Application\nName=deskzoo\nExec=\"{escaped}\" --daemon\nHidden=false\nNoDisplay=false\nX-GNOME-Autostart-enabled=true\n"),
        )?;
    } else if entry.exists() {
        std::fs::remove_file(entry)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn sync_autostart(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    let startup = PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA is not set")?)
        .join("Microsoft/Windows/Start Menu/Programs/Startup");
    let script = startup.join("deskzoo.bat");
    remove_if_present(&startup.join("deskzoo.cmd"))?;
    if enabled {
        std::fs::create_dir_all(&startup)?;
        std::fs::create_dir_all(
            config::config_path()?
                .parent()
                .ok_or("Invalid config path")?,
        )?;
        std::fs::create_dir_all(daemon::state_dir()?)?;
        let daemon = daemon::binary_path()?;
        std::fs::write(
            script,
            format!(
                "@echo off\r\nstart \"\" \"{}\" --daemon\r\n",
                daemon.display().to_string().replace('%', "%%")
            ),
        )?;
    } else if script.exists() {
        std::fs::remove_file(script)?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn sync_autostart(_enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

/// The cat-face icon for the window and taskbar button.
fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../packaging/windows/deskzoo-64.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
        .read_info()
        .ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    rgba.truncate(info.buffer_size());
    Some(egui::IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

pub fn run() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("DeskZoo")
        .with_inner_size([980.0, 720.0])
        .with_min_inner_size([760.0, 560.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "DeskZoo",
        options,
        Box::new(|cc| {
            FishUi::new(&cc.egui_ctx)
                .map(|app| Box::new(app) as Box<dyn eframe::App>)
                .map_err(|error| error.to_string().into())
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_tracks_unsaved_counts_and_food_detection() {
        let mut first = config::SpeciesConfig::default();
        first.count = 2;
        first.food_smell_radius = Some(80.0);
        let mut second = first.clone();
        second.count = 3;
        let species = vec![first, second];
        let size = egui::vec2(500.0, 300.0);
        let mut sandbox = AquariumSandbox::new();
        sandbox.sync(&[], 0, size);
        assert!(sandbox.fish.is_empty());
        sandbox.sync(&species, 0, size);
        assert_eq!(sandbox.fish.len(), 2);
        sandbox.selected_only = false;
        sandbox.sync(&species, 0, size);
        assert_eq!(sandbox.fish.len(), 5);
        sandbox.selected_only = true;
        sandbox.sync(&species, 0, size);
        sandbox.fish[0].screen_x = 50.0;
        sandbox.fish[0].screen_y = 50.0;
        sandbox.food.push(Food {
            id: 42,
            x: 80.0,
            y: 50.0,
            vx: 0.0,
            vy: 0.0,
            container_path: PathBuf::from(PREVIEW_CONTAINER),
            owner_window_id: None,
            age: 0.0,
        });
        sandbox.last_step -= Duration::from_millis(50);
        let runtime: Vec<_> = species
            .iter()
            .enumerate()
            .map(|(index, item)| item.to_runtime(index))
            .collect();
        sandbox.step(&species, &runtime, 20.0, size);
        assert_eq!(sandbox.fish[0].target_food_id, Some(42));
    }

    #[test]
    fn both_languages_have_every_translation() {
        assert_eq!(TEXT.len(), Key::Restarting as usize + 1);
        for index in 0..TEXT.len() {
            assert!(!TEXT[index].0.trim().is_empty(), "English key {index}");
            assert!(!TEXT[index].1.trim().is_empty(), "Vietnamese key {index}");
        }
        assert_eq!(I18n("en").tr(Key::Aquarium), "Animals");
        assert_eq!(I18n("vi").tr(Key::Aquarium), "Thú");
        assert_eq!(
            I18n("en").tr(Key::PrioritizeFrequent),
            "Prioritize recently visited apps & folders"
        );
        assert_eq!(
            I18n("vi").tr(Key::PrioritizeFrequent),
            "Ưu tiên ứng dụng & thư mục vừa truy cập"
        );
    }
}
