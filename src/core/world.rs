use super::{circadian, physics, types::*, usage};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod persistence;

mod feeding;

static PROCESS_START: OnceLock<Instant> = OnceLock::new();

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

pub const MAX_CONTAINER_DEPTH: u32 = 4;
const OFFSCREEN_TIMEOUT: f32 = 10.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionTarget {
    Desktop,
    FocusedWindow(u64),
}

#[derive(Default)]
struct OffscreenState {
    unseen_duration: f32,
    last_bounds: Option<Rect>,
}

#[derive(Serialize, Deserialize)]
struct FishResidence {
    id: usize,
    species_id: usize,
    current_container: PathBuf,
    depth: u32,
    #[serde(default)]
    screen_x: Option<f32>,
    #[serde(default)]
    screen_y: Option<f32>,
}

#[derive(Serialize, Deserialize)]
struct PopulationState {
    fish: Vec<FishResidence>,
    #[serde(default)]
    last_visited_unix_secs: HashMap<String, u64>,
    #[serde(default)]
    visit_score: HashMap<String, VisitScore>,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct VisitScore {
    score: f32,
    updated_at: i64,
}

impl VisitScore {
    fn at(self, now: i64) -> f32 {
        self.score.max(0.0)
            * 0.95_f32.powf(now.saturating_sub(self.updated_at).max(0) as f32 / 86400.0)
    }
}

const MAX_CONTAINER_CAPACITY: usize = 64;

struct MigrationModel {
    scores: HashMap<String, VisitScore>,
    last: HashMap<String, u64>,
    identities: HashMap<PathBuf, String>,
    window_classes: HashMap<u64, String>,
    populations: HashMap<String, usize>,
    window_populations: HashMap<u64, usize>,
    positions: HashMap<PathBuf, (f32, f32)>,
    root: PathBuf,
    enabled: bool,
    now: i64,
}

impl MigrationModel {
    fn path_key(&self, path: &Path) -> String {
        self.identities
            .get(path)
            .cloned()
            .unwrap_or_else(|| usage::canonical_folder_id(path))
    }

    fn window_key(&self, pool: &WindowPool) -> String {
        if pool.target_path == self.root {
            self.window_classes
                .get(&pool.window_id)
                .map(|class| usage::app_key(class))
                .unwrap_or_else(|| format!("app:window-{}", pool.window_id))
        } else {
            self.path_key(&pool.target_path)
        }
    }

    fn path_count(&self, path: &Path) -> usize {
        self.populations
            .get(&self.path_key(path))
            .copied()
            .unwrap_or(0)
    }

    fn window_count(&self, pool: &WindowPool) -> usize {
        if pool.target_path == self.root {
            self.window_populations
                .get(&pool.window_id)
                .copied()
                .unwrap_or(0)
        } else {
            self.path_count(&pool.target_path)
        }
    }

    fn path_distance(&self, from: (f32, f32), path: &Path) -> f32 {
        self.positions
            .get(path)
            .map_or(450.0, |point| (point.0 - from.0).hypot(point.1 - from.1))
    }

    fn evidence(&self, candidates: &[(String, f32, usize)]) -> Vec<physics::PosteriorEvidence> {
        let mut visited: Vec<_> = candidates
            .iter()
            .filter_map(|(key, _, _)| self.last.get(key).map(|time| (key, *time)))
            .collect();
        visited.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        visited.dedup_by(|a, b| a.0 == b.0);
        candidates
            .iter()
            .map(|(key, distance, count)| {
                let rank = visited
                    .iter()
                    .position(|(visited_key, _)| *visited_key == key);
                physics::PosteriorEvidence {
                    visit_score: if self.enabled {
                        self.scores.get(key).map_or(0.0, |score| score.at(self.now))
                    } else {
                        0.0
                    },
                    recency_rank: if self.enabled { rank } else { None },
                    current_fish: *count,
                    max_capacity: MAX_CONTAINER_CAPACITY,
                    distance: *distance,
                }
            })
            .collect()
    }

    fn select(&self, candidates: &[(String, f32, usize)], roll: f32) -> Option<usize> {
        physics::weighted_index(
            &physics::normalized_posteriors(&self.evidence(candidates)),
            roll,
        )
    }

    fn select_habitat(
        &self,
        candidates: &[(String, f32, usize)],
        active: bool,
        roll: f32,
    ) -> usize {
        physics::weighted_index(
            &physics::habitat_posteriors(&self.evidence(candidates), active),
            roll,
        )
        .unwrap_or(0)
    }

    fn select_local_folder(&self, children: &[(String, f32, usize)], roll: f32) -> usize {
        physics::weighted_index(
            &physics::local_folder_posteriors(&self.evidence(children)),
            roll,
        )
        .unwrap_or(0)
    }
}
pub const STARRED_COLLECTION: &str = "starred:///";
pub const RECENT_COLLECTION: &str = "recent:///";
const FEEDING_IDLE_SECONDS: f32 = 1.8;
const FOOD_CLICK_INTERVAL: Duration = Duration::from_millis(350);
const MAX_FOOD_BURST: usize = 5;
const MAX_FOOD_PELLETS: usize = 100;
const STARTUP_WARMUP: f32 = 60.0;
const WARMUP_DECISION_INTERVAL: f32 = 12.0;

struct DecisionSchedule {
    due: Vec<bool>,
    local: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portal {
    pub target: PathBuf,
    pub bounds: Rect,
}

pub fn encounter_probability(base: f32, depth: u32, active: bool) -> f32 {
    (circadian::dive_probability(base, depth) * if active { 1. } else { 2. }).clamp(0., 1.)
}

pub fn dive_probability_for_dt(base: f32, depth: u32, active: bool, dt: f32) -> f32 {
    let per_second = encounter_probability(base, depth, active);
    if dt <= 0. {
        0.
    } else {
        1. - (1. - per_second).powf(dt)
    }
}

fn open_window_gateway<'a>(
    from: (f32, f32),
    pools: &'a [WindowPool],
    visibility: &HashMap<u64, Vec<Rect>>,
    model: &MigrationModel,
    preferred_window: Option<u64>,
    roll: f32,
) -> Option<(&'a WindowPool, (f32, f32), (f32, f32))> {
    let desktop = visibility.get(&0)?;
    let mut candidates = Vec::new();
    for pool in pools
        .iter()
        .filter(|pool| pool.window_id != 0 && !pool.is_minimized)
    {
        let Some(regions) = visibility.get(&pool.window_id) else {
            continue;
        };
        let rect = pool.bounds;
        if rect.w <= 0 || rect.h <= 0 || regions.is_empty() {
            continue;
        }
        let left = rect.x as f32;
        let right = (rect.x + rect.w - 1) as f32;
        let top = rect.y as f32;
        let bottom = (rect.y + rect.h - 1) as f32;
        let inset_x = 8.0_f32.min((rect.w - 1) as f32 * 0.5);
        let inset_y = 8.0_f32.min((rect.h - 1) as f32 * 0.5);
        let x = from.0.clamp(left + inset_x, right - inset_x);
        let y = from.1.clamp(top + inset_y, bottom - inset_y);
        let mut nearest = None;
        for (inside, outside) in [
            ((left + inset_x, y), (left - 8., y)),
            ((right - inset_x, y), (right + 8., y)),
            ((x, top + inset_y), (x, top - 8.)),
            ((x, bottom - inset_y), (x, bottom + 8.)),
        ] {
            if !regions
                .iter()
                .any(|&region| covers(region, inside.0, inside.1))
                || !desktop
                    .iter()
                    .any(|&region| covers(region, outside.0, outside.1))
            {
                continue;
            }
            let distance = (from.0 - outside.0).hypot(from.1 - outside.1);
            if nearest
                .as_ref()
                .is_none_or(|(_, _, best_distance)| distance < *best_distance)
            {
                nearest = Some((inside, outside, distance));
            }
        }
        if let Some((inside, outside, distance)) = nearest {
            candidates.push((pool, inside, outside, distance));
        }
    }
    if let Some(window_id) = preferred_window {
        if let Some((pool, inside, outside, _)) = candidates.iter().find(|candidate| {
            candidate.0.window_id == window_id
                && model.window_count(candidate.0) < MAX_CONTAINER_CAPACITY
        }) {
            return Some((pool, *inside, *outside));
        }
    }
    let evidence: Vec<_> = candidates
        .iter()
        .map(|(pool, _, _, distance)| (model.window_key(pool), *distance, model.window_count(pool)))
        .collect();
    let index = model.select(&evidence, roll)?;
    let (pool, inside, outside, _) = candidates[index];
    Some((pool, inside, outside))
}

fn is_visible_child(parent: &Path, path: &Path) -> bool {
    path.parent() == Some(parent)
        && path
            .file_name()
            .is_some_and(|name| !name.to_string_lossy().starts_with('.'))
}

#[cfg(test)]
fn has_visible_child(parent: &Path, candidates: &[PathBuf]) -> bool {
    candidates.iter().any(|path| is_visible_child(parent, path))
}

fn choose_visible_portal<'a>(
    portals: &'a [Portal],
    regions: &[Rect],
    from: (f32, f32),
    model: &MigrationModel,
    selected: Option<&Path>,
    roll: f32,
) -> Option<&'a Portal> {
    let candidates: Vec<_> = portals
        .iter()
        .filter(|portal| {
            let (x, y) = portal.bounds.center();
            regions.iter().any(|region| covers(*region, x, y))
        })
        .collect();
    if let Some(path) = selected {
        if let Some(portal) = candidates.iter().find(|portal| {
            portal.target == path && model.path_count(&portal.target) < MAX_CONTAINER_CAPACITY
        }) {
            return Some(portal);
        }
    }
    let evidence: Vec<_> = candidates
        .iter()
        .map(|portal| {
            let center = portal.bounds.center();
            let distance = (center.0 - from.0).hypot(center.1 - from.1);
            (
                model.path_key(&portal.target),
                distance,
                model.path_count(&portal.target),
            )
        })
        .collect();
    model.select(&evidence, roll).map(|index| candidates[index])
}

enum DesktopDestination<'a> {
    Desktop,
    Portal(&'a Portal),
    Window(&'a WindowPool, (f32, f32), (f32, f32)),
}

fn choose_desktop_destination<'a>(
    from: (f32, f32),
    portals: &'a [Portal],
    pools: &'a [WindowPool],
    visibility: &HashMap<u64, Vec<Rect>>,
    model: &MigrationModel,
    selected_portal: Option<&Path>,
    selected_window: Option<u64>,
    active: bool,
    include_desktop: bool,
    roll: f32,
) -> DesktopDestination<'a> {
    let mut destinations = Vec::new();
    let mut evidence = Vec::new();
    for portal in portals {
        let center = portal.bounds.center();
        if !visibility.get(&0).is_some_and(|regions| {
            regions
                .iter()
                .any(|region| covers(*region, center.0, center.1))
        }) || pools.iter().any(|pool| {
            pool.target_path == portal.target
                && open_window_gateway(
                    from,
                    std::slice::from_ref(pool),
                    visibility,
                    model,
                    None,
                    0.0,
                )
                .is_some()
        }) {
            continue;
        }
        evidence.push((
            model.path_key(&portal.target),
            (center.0 - from.0).hypot(center.1 - from.1),
            model.path_count(&portal.target),
        ));
        destinations.push(DesktopDestination::Portal(portal));
    }
    for pool in pools.iter().filter(|pool| pool.window_id != 0) {
        if let Some((_, inside, outside)) = open_window_gateway(
            from,
            std::slice::from_ref(pool),
            visibility,
            model,
            None,
            0.0,
        ) {
            evidence.push((
                model.window_key(pool),
                (outside.0 - from.0).hypot(outside.1 - from.1),
                model.window_count(pool),
            ));
            destinations.push(DesktopDestination::Window(pool, inside, outside));
        }
    }
    if let Some(index) = destinations.iter().position(|target| match target {
        DesktopDestination::Desktop => false,
        DesktopDestination::Portal(portal) => {
            selected_portal == Some(portal.target.as_path())
                && model.path_count(&portal.target) < MAX_CONTAINER_CAPACITY
        }
        DesktopDestination::Window(pool, _, _) => {
            selected_window == Some(pool.window_id)
                && model.window_count(pool) < MAX_CONTAINER_CAPACITY
        }
    }) {
        return destinations.swap_remove(index);
    }
    if !include_desktop {
        return model
            .select(&evidence, roll)
            .map_or(DesktopDestination::Desktop, |index| {
                destinations.swap_remove(index)
            });
    }
    match model.select_habitat(&evidence, active, roll) {
        0 => DesktopDestination::Desktop,
        index => destinations.swap_remove(index - 1),
    }
}

fn desktop_portals(
    bounds: Rect,
    paths: &[PathBuf],
    positions: &HashMap<PathBuf, (i32, i32)>,
) -> Vec<Portal> {
    paths
        .iter()
        .enumerate()
        .map(|(index, target)| {
            let (x, y) = positions
                .get(target)
                .copied()
                .unwrap_or((48, 48 + index as i32 * 100));
            Portal {
                target: target.clone(),
                bounds: Rect {
                    x: bounds.x + x - 42,
                    y: bounds.y + y - 42,
                    w: 84,
                    h: 84,
                },
            }
        })
        .collect()
}

fn portal_grid(bounds: Rect, paths: &[PathBuf]) -> Vec<Portal> {
    if paths.is_empty() || bounds.w <= 0 || bounds.h <= 0 {
        return Vec::new();
    }
    let width = (bounds.w - 76).max(1);
    let height = (bounds.h - 32).max(1);
    let rows = ((height / 80).max(1) as usize).min(paths.len());
    let cols = paths.len().div_ceil(rows);
    let cell_w = (width as f32 / cols as f32).min(80.);
    let cell_h = (height as f32 / rows as f32).min(80.);
    paths
        .iter()
        .enumerate()
        .map(|(index, target)| Portal {
            target: target.clone(),
            bounds: Rect {
                x: bounds.x + 12.min(bounds.w - 1) + ((index / rows) as f32 * cell_w) as i32,
                y: bounds.y + 16.min(bounds.h - 1) + ((index % rows) as f32 * cell_h) as i32,
                w: (cell_w * 0.7).clamp(1., 56.) as i32,
                h: (cell_h * 0.6).clamp(1., 48.) as i32,
            },
        })
        .collect()
}

// Visible client windows in bottom-to-top stacking order, including occluders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenWindow {
    pub window_id: u64,
    pub bounds: Rect,
    pub is_desktop: bool,
}

pub fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    (right > x && bottom > y).then_some(Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

fn subtract(regions: Vec<Rect>, cover: Rect) -> Vec<Rect> {
    let mut result = Vec::new();
    for r in regions {
        let Some(i) = intersection(r, cover) else {
            result.push(r);
            continue;
        };
        for part in [
            Rect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: i.y - r.y,
            },
            Rect {
                x: r.x,
                y: i.y + i.h,
                w: r.w,
                h: r.y + r.h - i.y - i.h,
            },
            Rect {
                x: r.x,
                y: i.y,
                w: i.x - r.x,
                h: i.h,
            },
            Rect {
                x: i.x + i.w,
                y: i.y,
                w: r.x + r.w - i.x - i.w,
                h: i.h,
            },
        ] {
            if part.w > 0 && part.h > 0 {
                result.push(part);
            }
        }
    }
    result
}

fn covers(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x as f32 && x < (r.x + r.w) as f32 && y >= r.y as f32 && y < (r.y + r.h) as f32
}

fn random_point_in_rect(r: Rect, margin: i32, rng: &mut impl Rng) -> (f32, f32) {
    let inset_x = margin.min((r.w - 1).max(0) / 2);
    let inset_y = margin.min((r.h - 1).max(0) / 2);
    let left = (r.x + inset_x) as f32;
    let right = (r.x + r.w - inset_x).max(r.x + inset_x + 1) as f32;
    let top = (r.y + inset_y) as f32;
    let bottom = (r.y + r.h - inset_y).max(r.y + inset_y + 1) as f32;
    (rng.gen_range(left..right), rng.gen_range(top..bottom))
}

fn random_heading(fish: &mut Fish, speed: f32, rng: &mut impl Rng) {
    let angle = rng.gen_range(0.0..std::f32::consts::TAU);
    fish.vx = angle.cos() * speed;
    fish.vy = angle.sin() * speed;
    fish.facing_left = fish.vx < -12.;
}

fn random_desktop_point(
    regions: &[Rect],
    screen: Rect,
    portals: &[Portal],
    rng: &mut impl Rng,
) -> (f32, f32) {
    let allowed = if regions.is_empty() {
        vec![screen]
    } else {
        regions.to_vec()
    };
    let mut allowed: Vec<_> = allowed
        .into_iter()
        .filter_map(|r| intersection(r, screen))
        .collect();
    for portal in portals {
        allowed = subtract(allowed, portal.bounds);
    }
    if allowed.is_empty() {
        return random_point_in_rect(screen, 0, rng);
    }
    let area: i64 = allowed
        .iter()
        .map(|rect| i64::from(rect.w) * i64::from(rect.h))
        .sum();
    if area <= 0 {
        return screen.center();
    }
    let mut draw = rng.gen_range(0..area);
    for rect in allowed {
        let size = i64::from(rect.w) * i64::from(rect.h);
        if draw < size {
            return random_point_in_rect(rect, 0, rng);
        }
        draw -= size;
    }
    unreachable!()
}

fn container_depth(path: &Path, root: &Path, home: Option<&Path>) -> u32 {
    if let Ok(relative) = path.strip_prefix(root) {
        return relative.components().count() as u32;
    }
    if let Some(home) = home {
        if let Ok(relative) = path.strip_prefix(home) {
            return 1 + relative.components().count() as u32;
        }
    }
    path.components().count() as u32
}

fn container_parent(path: &Path, root: &Path, home: Option<&Path>, home_portal: bool) -> PathBuf {
    if path == root {
        return root.to_path_buf();
    }
    if home == Some(path) && home_portal {
        root.to_path_buf()
    } else if home == Some(path) {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(path).to_path_buf()
    }
}

fn fish_bounds(
    fish: &Fish,
    pools: &[WindowPool],
    offscreen: &HashMap<PathBuf, OffscreenState>,
) -> Rect {
    pools
        .iter()
        .find(|pool| pool.window_id == fish.owner_window_id)
        .map(|pool| pool.bounds)
        .or_else(|| {
            offscreen
                .get(&fish.current_container)
                .and_then(|state| state.last_bounds)
        })
        .unwrap_or(pools[0].bounds)
}

fn eject_overflow(
    fish: &mut Fish,
    shrunk_bounds: Rect,
    pools: &[WindowPool],
    root: &Path,
    home: Option<&Path>,
    home_portal: bool,
) {
    let parent = container_parent(&fish.current_container, root, home, home_portal);
    physics::overflow_impulse(fish, shrunk_bounds);
    if parent == fish.current_container {
        fish.owner_window_id = u64::MAX;
        fish.dormant = true;
        return;
    }
    fish.current_container = parent.clone();
    fish.depth = fish.depth.saturating_sub(1);
    fish.owner_window_id = if parent == root {
        0
    } else {
        pools
            .iter()
            .rev()
            .find(|pool| {
                !pool.is_minimized
                    && pool.target_path == parent
                    && pool.bounds.contains(fish.screen_x, fish.screen_y)
            })
            .map_or(u64::MAX, |pool| pool.window_id)
    };
    fish.dormant = fish.owner_window_id == u64::MAX;
    fish.state = FishState::Evacuate;
    fish.habitat_goal = HabitatGoal::Stay;
    fish.transition_cooldown = 1.;
    fish.last_portal = None;
    fish.target_food_id = None;
}

pub struct World {
    pub fish: Vec<Fish>,
    pub food: Vec<Food>,
    pub bubbles: Vec<Bubble>,
    next_food_id: u64,
    pub feeding_mode: bool,
    pub feeding_timeout: f32,
    last_food_click: Option<Instant>,
    food_click_streak: usize,
    pub active_interaction_target: Option<InteractionTarget>,
    pub pools: Vec<WindowPool>,
    pub species: Vec<Species>,
    pub config: Config,
    pub enable_feeding: bool,
    pub enable_bubbles: bool,
    pub enable_resize_ejection: bool,
    pub containers: Vec<PathBuf>,
    pub portals: HashMap<u64, Vec<Portal>>,
    desktop_icon_positions: HashMap<PathBuf, (i32, i32)>,
    preferred_weights: HashMap<PathBuf, f32>,
    window_classes: HashMap<u64, String>,
    gateway_targets: HashMap<usize, u64>,
    portal_targets: HashMap<usize, PathBuf>,
    last_visited_unix_secs: HashMap<String, u64>,
    visit_score: HashMap<String, VisitScore>,
    folder_identities: HashMap<PathBuf, String>,
    explicit_folder_identities: HashMap<PathBuf, String>,
    folder_representatives: HashMap<String, PathBuf>,
    activity_initialized: bool,
    startup_elapsed: f32,
    usage_dirty: bool,
    prioritize_frequent_targets: bool,
    virtual_home: Option<PathBuf>,
    home_directory: Option<PathBuf>,
    stacking: Option<Vec<ScreenWindow>>,
    visibility: HashMap<u64, Vec<Rect>>,
    offscreen: HashMap<PathBuf, OffscreenState>,
    desktop_unseen_duration: f32,
    desktop_work_rect: Rect,
    obstacles: Vec<Rect>,
    saved_containers: Vec<PathBuf>,
    saved_positions: Vec<(f32, f32)>,
}
impl World {
    pub fn mark_process_start() {
        PROCESS_START.get_or_init(Instant::now);
    }

    pub fn new(
        config: Config,
        species: Vec<Species>,
        desktop: PathBuf,
        bounds: Rect,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_with_counts(config, species, &[], desktop, bounds)
    }

    pub fn new_with_counts(
        config: Config,
        species: Vec<Species>,
        counts: &[usize],
        desktop: PathBuf,
        bounds: Rect,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        config.validate()?;
        if !counts.is_empty()
            && (counts.len() != species.len() || counts.iter().sum::<usize>() != config.total_fish)
        {
            return Err("Species counts do not match total fish".into());
        }
        let mut ids = std::collections::HashSet::new();
        for s in &species {
            if !ids.insert(s.id)
                || s.name.is_empty()
                || !s.base_speed.is_finite()
                || s.base_speed <= 0.
                || s.active_start_hour > 23
                || s.active_end_hour > 23
                || s.color > 0xffffff
                || s.sprite.is_empty()
                || s.sprite.chars().count() > 12
                || (!s.roles.is_empty() && s.roles.chars().count() != s.sprite.chars().count())
                || !s.visual_scale.is_finite()
                || !(0.5..=2.).contains(&s.visual_scale)
                || s.accent_color.is_some_and(|color| color > 0xffffff)
                || s.eye_color.is_some_and(|color| color > 0xffffff)
                || s.extra_rows.len() > 2
                || s.extra_rows.iter().any(|row| {
                    row.glyphs.chars().count() > 12
                        || (!row.roles.is_empty()
                            && row.roles.chars().count() != row.glyphs.chars().count())
                        || row.offset.unsigned_abs() > 2
                })
                || s.flare_sprite
                    .as_ref()
                    .is_some_and(|sprite| sprite.chars().count() != s.sprite.chars().count())
            {
                return Err("Invalid species definition".into());
            }
        }
        if !species.is_empty()
            && species
                .iter()
                .all(|species| species.behavior == BehaviorArchetype::PatrolPredator)
        {
            return Err("At least one non-predator species is required".into());
        }
        let startup_elapsed = PROCESS_START
            .get()
            .map_or(0.0, |start| start.elapsed().as_secs_f32());
        let initial_interval = if startup_elapsed < STARTUP_WARMUP {
            WARMUP_DECISION_INTERVAL
        } else {
            circadian::HABITAT_DECISION_INTERVAL
        };
        let mut rng = rand::thread_rng();
        let mut predators = 0;
        let fish = (0..config.total_fish)
            .map(|id| {
                let mut s = if counts.is_empty() {
                    &species[id % species.len()]
                } else {
                    let mut slot = id;
                    let mut selected = &species[0];
                    for (index, count) in counts.iter().enumerate() {
                        if slot < *count {
                            selected = &species[index];
                            break;
                        }
                        slot -= count;
                    }
                    selected
                };
                if counts.is_empty() && s.behavior == BehaviorArchetype::PatrolPredator {
                    if predators == 2 {
                        s = species
                            .iter()
                            .find(|species| species.behavior != BehaviorArchetype::PatrolPredator)
                            .unwrap();
                    } else {
                        predators += 1;
                    }
                }
                let (x, y) = bounds.center();
                // Walkers roam the whole screen, so start them spread over it
                // instead of in one clump.
                let walker = s.behavior == BehaviorArchetype::Walker;
                let start_x = if walker {
                    bounds.x as f32 + rng.gen_range(0.0..bounds.w.max(1) as f32)
                } else {
                    x + rng.gen_range(-100.0..100.0)
                };
                let start_y = if walker {
                    bounds.y as f32 + rng.gen_range(0.0..bounds.h.max(1) as f32)
                } else {
                    y + rng.gen_range(-100.0..100.0)
                };
                Fish {
                    id,
                    species_id: s.id,
                    screen_x: start_x,
                    screen_y: start_y,
                    vx: s.base_speed * 25.,
                    vy: rng.gen_range(-15.0..15.0),
                    state: FishState::SwimIdle,
                    owner_window_id: 0,
                    current_container: desktop.clone(),
                    depth: 0,
                    dormant: false,
                    transition_cooldown: 0.,
                    last_portal: None,
                    decision_timer: rng.gen_range(0.0..initial_interval),
                    dwell_timer: rng.gen_range(180.0..420.0),
                    facing_left: false,
                    visual_phase: rng.gen_range(0.0..std::f32::consts::TAU),
                    flare_timer: 0.,
                    bubble_timer: rng.gen_range(0.0..12.),
                    habitat_goal: HabitatGoal::Stay,
                    held: false,
                    grab_offset: (0.0, 0.0),
                    click_until: 0.0,
                    target_food_id: None,
                    was_active: false,
                    decision_delay: None,
                }
            })
            .collect();
        let home_directory = desktop
            .parent()
            .filter(|path| *path != Path::new("/"))
            .map(Path::to_path_buf);
        Ok(Self {
            fish,
            food: vec![],
            bubbles: vec![],
            next_food_id: 0,
            feeding_mode: false,
            feeding_timeout: 0.,
            last_food_click: None,
            food_click_streak: 0,
            active_interaction_target: None,
            pools: vec![WindowPool {
                window_id: 0,
                target_path: desktop.clone(),
                bounds,
                is_minimized: false,
            }],
            species,
            config,
            enable_feeding: true,
            enable_bubbles: true,
            enable_resize_ejection: true,
            containers: vec![],
            portals: HashMap::new(),
            desktop_icon_positions: HashMap::new(),
            preferred_weights: HashMap::new(),
            window_classes: HashMap::new(),
            gateway_targets: HashMap::new(),
            portal_targets: HashMap::new(),
            last_visited_unix_secs: HashMap::new(),
            visit_score: HashMap::new(),
            folder_identities: HashMap::from([(
                desktop.clone(),
                usage::canonical_folder_id(&desktop),
            )]),
            explicit_folder_identities: HashMap::new(),
            folder_representatives: HashMap::new(),
            activity_initialized: false,
            startup_elapsed,
            usage_dirty: false,
            prioritize_frequent_targets: true,
            virtual_home: None,
            home_directory,
            stacking: None,
            visibility: HashMap::from([(0, vec![bounds])]),
            offscreen: HashMap::new(),
            desktop_unseen_duration: 0.,
            desktop_work_rect: bounds,
            obstacles: Vec::new(),
            saved_containers: Vec::new(),
            saved_positions: Vec::new(),
        })
    }
    /// Solid blocks on the desktop, such as a taskbar thumbnail preview.
    /// Desktop animals do not walk into them and slide out if one appears on top of them.
    /// Applies a mouse interaction with a pet.
    pub fn apply_pointer(&mut self, event: super::pointer::PointerEvent) {
        use super::pointer::PointerEvent::*;
        let walkers = self.walker_ids();
        let work = self.desktop_work_rect;
        let Some(id) = (match event {
            Grab { id, .. } | Drag { id, .. } | Drop { id } | Click { id } => Some(id),
        }) else {
            return;
        };
        let Some(fish) = self.fish.iter_mut().find(|fish| fish.id == id) else {
            return;
        };
        match event {
            Grab { x, y, .. } => {
                fish.held = true;
                fish.grab_offset = (fish.screen_x - x, fish.screen_y - y);
                fish.vx = 0.0;
                fish.vy = 0.0;
            }
            Drag { x, y, .. } if fish.held => {
                fish.screen_x = x + fish.grab_offset.0;
                fish.screen_y = y + fish.grab_offset.1;
                physics::contain_sprite(fish, work, walkers.contains(&fish.species_id));
            }
            Drop { .. } => fish.held = false,
            Click { .. } => fish.click_until = fish.visual_phase + physics::CLICK_SECONDS,
            _ => {}
        }
    }

    fn walker_ids(&self) -> Vec<usize> {
        self.species
            .iter()
            .filter(|s| s.behavior == BehaviorArchetype::Walker)
            .map(|s| s.id)
            .collect()
    }

    pub fn set_obstacles(&mut self, obstacles: Vec<Rect>) {
        self.obstacles = obstacles;
    }

    fn push_out_of_obstacles(&mut self, dt: f32) {
        let work = self.desktop_work_rect;
        let half = 40.0;
        for block in &self.obstacles {
            let left = block.x as f32 - half;
            let right = (block.x + block.w) as f32 + half;
            // A sprite spans 36 px above its anchor and 24 below. It is only
            // covered when that span overlaps the block, so an animal whose feet
            // are on the block's top edge can stand there.
            let top = block.y as f32 - 18.0;
            let bottom = (block.y + block.h) as f32 + 36.0;
            for fish in self
                .fish
                .iter_mut()
                .filter(|fish| fish.depth == 0 && !fish.held)
            {
                if fish.screen_y < top
                    || fish.screen_y > bottom
                    || fish.screen_x <= left
                    || fish.screen_x >= right
                {
                    continue;
                }
                let can_left = left >= work.x as f32;
                let can_right = right <= (work.x + work.w) as f32;
                let go_left = match (can_left, can_right) {
                    (true, false) => true,
                    (false, true) => false,
                    _ => fish.screen_x - left <= right - fish.screen_x,
                };
                let step = 500.0 * dt.max(0.0);
                if go_left {
                    fish.screen_x = (fish.screen_x - step).max(left);
                    fish.vx = -fish.vx.abs();
                } else {
                    fish.screen_x = (fish.screen_x + step).min(right);
                    fish.vx = fish.vx.abs();
                }
            }
        }
    }

    pub fn set_desktop_work_rect(&mut self, rect: Rect) {
        let screen = self.pools[0].bounds;
        let next = intersection(rect, screen).unwrap_or(screen);
        if self.desktop_work_rect == next {
            return;
        }
        self.desktop_work_rect = next;
        let swim = next;
        let walkers = self.walker_ids();
        for fish in self.fish.iter_mut().filter(|fish| fish.depth == 0) {
            physics::contain_sprite(fish, swim, walkers.contains(&fish.species_id));
        }
        self.rebuild_visibility();
    }

    fn desktop_swim_rect(&self) -> Rect {
        self.desktop_work_rect
    }
    pub fn set_virtual_home(&mut self, home: Option<PathBuf>) {
        if self.virtual_home != home {
            if let Some(path) = &home {
                self.home_directory = Some(path.clone());
            }
            self.virtual_home = home;
            self.rebuild_portals();
        }
    }
    pub fn set_home_directory(&mut self, home: PathBuf) {
        self.home_directory = Some(home);
    }
    pub fn set_usage_rules(
        &mut self,
        prioritize_frequent_targets: bool,
        _priority_keywords: &[String],
        _ignored_keywords: &[String],
    ) {
        self.prioritize_frequent_targets = prioritize_frequent_targets;
        self.refresh_visit_scores();
    }

    pub fn inherit_usage(&mut self, old: &Self) {
        self.last_visited_unix_secs = old.last_visited_unix_secs.clone();
        self.visit_score = old.visit_score.clone();
        self.folder_identities = old.folder_identities.clone();
        self.explicit_folder_identities = old.explicit_folder_identities.clone();
        self.folder_representatives = old.folder_representatives.clone();
        self.usage_dirty = true;
        self.refresh_visit_scores();
    }

    pub fn set_window_classes(&mut self, classes: HashMap<u64, String>) {
        if self.window_classes != classes {
            self.window_classes = classes;
            self.refresh_visit_scores();
        }
    }

    pub fn record_app_usage(&mut self, class: &str, now: i64) {
        self.record_visit_score(usage::app_key(class), now);
    }

    pub fn record_folder_usage(&mut self, path: &Path, now: i64) {
        let id = self.folder_id(path);
        self.record_visit_score(id, now);
    }

    fn record_visit_score(&mut self, key: String, now: i64) {
        if key.ends_with(':') {
            return;
        }
        let score = self
            .visit_score
            .get(&key)
            .copied()
            .unwrap_or_default()
            .at(now);
        self.visit_score.insert(
            key.clone(),
            VisitScore {
                score: score + 1.0,
                updated_at: now,
            },
        );
        self.last_visited_unix_secs.insert(key, now.max(0) as u64);
        self.usage_dirty = true;
    }

    fn migration_model(&self) -> MigrationModel {
        let mut populations = HashMap::new();
        let mut window_populations = HashMap::new();
        let mut positions: HashMap<PathBuf, (f32, f32)> = HashMap::new();
        for portal in self.portals.get(&0).into_iter().flatten() {
            positions.insert(portal.target.clone(), portal.bounds.center());
        }
        for (path, &(x, y)) in &self.desktop_icon_positions {
            positions
                .entry(path.clone())
                .or_insert((x as f32, y as f32));
        }
        for fish in &self.fish {
            *populations
                .entry(self.folder_id(&fish.current_container))
                .or_insert(0) += 1;
            *window_populations.entry(fish.owner_window_id).or_insert(0) += 1;
        }
        MigrationModel {
            scores: self.visit_score.clone(),
            last: self.last_visited_unix_secs.clone(),
            identities: self.folder_identities.clone(),
            window_classes: self.window_classes.clone(),
            populations,
            window_populations,
            positions,
            root: self.pools[0].target_path.clone(),
            enabled: self.prioritize_frequent_targets,
            now: now_epoch(),
        }
    }

    fn folder_id(&self, path: &Path) -> String {
        self.folder_identities
            .get(path)
            .cloned()
            .unwrap_or_else(|| usage::canonical_folder_id(path))
    }

    pub fn set_folder_identities(&mut self, identities: HashMap<PathBuf, String>) {
        if self.explicit_folder_identities == identities {
            return;
        }
        self.explicit_folder_identities = identities;
        self.rebuild_folder_identities();
        self.refresh_visit_scores();
        self.rebuild_portals();
    }

    fn representative_for(&self, path: &Path) -> PathBuf {
        let id = self.folder_id(path);
        self.folder_representatives
            .get(&id)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }

    fn rebuild_folder_identities(&mut self) {
        self.folder_identities = self
            .containers
            .iter()
            .map(|path| {
                let id = self
                    .explicit_folder_identities
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| usage::canonical_folder_id(path));
                (path.clone(), id)
            })
            .collect();
        let root = self.pools[0].target_path.clone();
        self.folder_identities
            .insert(root.clone(), usage::canonical_folder_id(&root));
        self.folder_representatives.clear();
        for path in &self.containers {
            let id = &self.folder_identities[path];
            let replace = self
                .folder_representatives
                .get(id)
                .is_none_or(|existing| !existing.is_dir() && path.is_dir());
            if replace {
                self.folder_representatives.insert(id.clone(), path.clone());
            }
        }
        self.normalize_fish_aliases();
    }

    fn normalize_fish_aliases(&mut self) {
        let root = self.pools[0].target_path.clone();
        let home = self.home_directory.as_deref();
        for fish in &mut self.fish {
            if fish.depth == 0 {
                continue;
            }
            let id = self
                .folder_identities
                .get(&fish.current_container)
                .cloned()
                .unwrap_or_else(|| usage::canonical_folder_id(&fish.current_container));
            if let Some(path) = self.folder_representatives.get(&id) {
                if fish.current_container != *path {
                    fish.current_container = path.clone();
                    fish.depth = container_depth(path, &root, home);
                    if let Some(pool) = self
                        .pools
                        .iter()
                        .rev()
                        .find(|pool| pool.target_path == *path && !pool.is_minimized)
                    {
                        fish.owner_window_id = pool.window_id;
                        fish.dormant = false;
                        physics::place_inside(fish, pool.bounds);
                    } else {
                        fish.owner_window_id = u64::MAX;
                        fish.dormant = true;
                    }
                }
            }
        }
    }

    pub fn refresh_visit_scores(&mut self) {
        let now = now_epoch();
        self.visit_score.retain(|_, score| score.at(now) >= 0.02);
    }

    pub fn set_preferred_folders(&mut self, bookmarks: &[PathBuf], starred: &[PathBuf]) {
        let mut weights = HashMap::new();
        for path in bookmarks {
            weights.insert(path.clone(), 4.);
        }
        for path in starred {
            weights.insert(path.clone(), 5.);
        }
        if self.preferred_weights != weights {
            self.preferred_weights = weights;
            self.refresh_visit_scores();
            self.rebuild_portals();
        }
    }

    pub fn set_containers(&mut self, mut paths: Vec<PathBuf>) {
        let root = &self.pools[0].target_path;
        let home = self.virtual_home.as_deref();
        paths.extend(self.preferred_weights.keys().cloned());
        paths.retain(|p| {
            let desktop_child = p.strip_prefix(root).is_ok_and(|relative| {
                let depth = relative.components().count();
                (1..=MAX_CONTAINER_DEPTH as usize).contains(&depth)
                    && relative
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
            });
            let home_child = !p.starts_with(root)
                && home.is_some_and(|home| {
                    p.strip_prefix(home).is_ok_and(|relative| {
                        relative.components().count() < MAX_CONTAINER_DEPTH as usize
                            && relative
                                .components()
                                .all(|c| matches!(c, std::path::Component::Normal(_)))
                    })
                });
            desktop_child || home_child || self.preferred_weights.contains_key(p)
        });
        if let Some(home) = home {
            paths.push(home.to_path_buf());
        }
        paths.push(STARRED_COLLECTION.into());
        paths.push(RECENT_COLLECTION.into());
        paths.sort();
        paths.dedup();
        if self.containers == paths {
            let previous = self.folder_identities.clone();
            self.rebuild_folder_identities();
            if self.folder_identities != previous {
                self.refresh_visit_scores();
                self.rebuild_portals();
            }
            return;
        }
        let missing: Vec<_> = self
            .containers
            .iter()
            .filter(|p| paths.binary_search(p).is_err())
            .cloned()
            .collect();
        let next_ids: HashSet<_> = paths
            .iter()
            .map(|path| {
                self.explicit_folder_identities
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| usage::canonical_folder_id(path))
            })
            .collect();
        for path in missing {
            if !next_ids.contains(&self.folder_id(&path)) {
                self.removed(&path);
            }
        }
        self.containers = paths;
        self.rebuild_folder_identities();
        self.refresh_visit_scores();
        let tracked: HashSet<_> = self
            .containers
            .iter()
            .chain(
                self.fish
                    .iter()
                    .filter(|fish| fish.depth > 0)
                    .map(|fish| &fish.current_container),
            )
            .cloned()
            .collect();
        self.offscreen.retain(|path, _| tracked.contains(path));
        for path in tracked {
            if path != self.pools[0].target_path {
                self.offscreen.entry(path).or_default();
            }
        }
        self.desktop_icon_positions
            .retain(|path, _| self.containers.contains(path));
        self.rebuild_portals();
    }

    pub fn set_desktop_icon_positions(&mut self, positions: HashMap<PathBuf, (i32, i32)>) {
        let desktop = &self.pools[0].target_path;
        let positions: HashMap<_, _> = positions
            .into_iter()
            .filter(|(path, _)| {
                path.parent() == Some(desktop.as_path()) && self.containers.contains(path)
                    || self.virtual_home.as_deref() == Some(path.as_path())
            })
            .collect();
        if self.desktop_icon_positions != positions {
            self.desktop_icon_positions = positions;
            self.rebuild_portals();
        }
    }

    fn rebuild_portals(&mut self) {
        self.portals.clear();
        for pool in self.pools.iter().filter(|p| !p.is_minimized) {
            let mut children: Vec<_> = if pool.target_path == Path::new(STARRED_COLLECTION) {
                self.preferred_weights
                    .iter()
                    .filter(|(_, &weight)| weight == 5.)
                    .map(|(path, _)| path.clone())
                    .collect()
            } else {
                self.containers
                    .iter()
                    .filter(|p| is_visible_child(&pool.target_path, p))
                    .cloned()
                    .collect()
            };
            children.sort();
            if pool.window_id == 0 {
                if let Some(home) = &self.virtual_home {
                    children.retain(|path| path != home);
                    children.insert(0, home.clone());
                }
            }
            let mut portals = if pool.window_id == 0 {
                desktop_portals(pool.bounds, &children, &self.desktop_icon_positions)
            } else {
                portal_grid(pool.bounds, &children)
            };
            for portal in &mut portals {
                portal.target = self.representative_for(&portal.target);
            }
            self.portals.insert(pool.window_id, portals);
        }
    }

    pub fn sync_pools(&mut self, mut pools: Vec<WindowPool>, bounds: Rect) {
        for pool in &mut pools {
            if pool.target_path != self.pools[0].target_path {
                pool.target_path = self.representative_for(&pool.target_path);
            }
        }
        if self.pools[0].bounds == bounds && self.pools[1..] == pools {
            return;
        }
        let root = self.pools[0].target_path.clone();
        let home = self.home_directory.clone();
        let home_portal = self.virtual_home.is_some();
        self.pools[0].bounds = bounds;
        for pool in self.pools.iter().skip(1) {
            self.offscreen
                .entry(pool.target_path.clone())
                .or_default()
                .last_bounds = Some(pool.bounds);
        }
        for f in &mut self.fish {
            if f.owner_window_id == 0 {
                continue;
            }
            let old = self
                .pools
                .iter()
                .find(|p| p.window_id == f.owner_window_id && p.target_path == f.current_container);
            let available =
                |p: &&WindowPool| p.target_path == f.current_container && !p.is_minimized;
            let new = pools
                .iter()
                .filter(available)
                .find(|p| p.window_id == f.owner_window_id)
                .or_else(|| pools.iter().rev().find(available));
            if let Some(new) = new {
                if !f.dormant && f.owner_window_id == new.window_id && old.is_some() {
                    if let Some(old) = old {
                        let resized = old.bounds.w != new.bounds.w || old.bounds.h != new.bounds.h;
                        if resized && self.enable_resize_ejection {
                            if old.bounds.contains(f.screen_x, f.screen_y)
                                && !new.bounds.contains(f.screen_x, f.screen_y)
                            {
                                eject_overflow(
                                    f,
                                    new.bounds,
                                    &pools,
                                    &root,
                                    home.as_deref(),
                                    home_portal,
                                );
                                continue;
                            }
                        } else {
                            f.screen_x += (new.bounds.x - old.bounds.x) as f32;
                            f.screen_y += (new.bounds.y - old.bounds.y) as f32;
                        }
                    }
                } else {
                    if f.owner_window_id != u64::MAX || !new.bounds.contains(f.screen_x, f.screen_y)
                    {
                        physics::place_inside(f, new.bounds);
                    }
                    f.transition_cooldown = 2.;
                    f.last_portal = None;
                    f.target_food_id = None;
                }
                f.owner_window_id = new.window_id;
                f.dormant = false;
            } else {
                f.dormant = true;
                f.target_food_id = None;
            }
        }
        self.food.retain_mut(|food| {
            let Some(id) = food.owner_window_id else {
                return true;
            };
            let Some(next) = pools.iter().find(|pool| {
                pool.window_id == id
                    && pool.target_path == food.container_path
                    && !pool.is_minimized
            }) else {
                return false;
            };
            if let Some(old) = self.pools.iter().find(|pool| pool.window_id == id) {
                food.x += (next.bounds.x - old.bounds.x) as f32;
                food.y += (next.bounds.y - old.bounds.y) as f32;
            }
            true
        });
        self.pools.truncate(1);
        self.pools.append(&mut pools);
        self.refresh_visit_scores();
        self.rebuild_visibility();
        self.rebuild_portals();
        self.normalize_fish_aliases();
        self.mark_hidden_fish_dormant();
    }
    pub fn sync_visibility(&mut self, windows: &[ScreenWindow]) {
        if self.stacking.as_deref() == Some(windows) {
            return;
        }
        self.stacking = Some(windows.to_vec());
        self.rebuild_visibility();
        self.mark_hidden_fish_dormant();
    }

    fn rebuild_visibility(&mut self) {
        let fallback: Vec<_> = self
            .pools
            .iter()
            .filter(|p| p.window_id != 0 && !p.is_minimized)
            .map(|p| ScreenWindow {
                window_id: p.window_id,
                bounds: p.bounds,
                is_desktop: false,
            })
            .collect();
        let stack = self.stacking.as_deref().unwrap_or(&fallback);
        let screen = self.pools[0].bounds;
        self.visibility.clear();
        for pool in self.pools.iter().filter(|p| !p.is_minimized) {
            let mut regions = Vec::new();
            let above = if pool.window_id == 0 {
                // Multiple desktop surfaces can cover separate monitors.
                for desktop in stack.iter().filter(|w| w.is_desktop) {
                    if let Some(r) = intersection(self.desktop_work_rect, desktop.bounds) {
                        let mut addition = vec![r];
                        for &old in &regions {
                            addition = subtract(addition, old);
                        }
                        regions.extend(addition);
                    }
                }
                if !stack.iter().any(|w| w.is_desktop) {
                    regions.push(self.desktop_work_rect);
                }
                stack
            } else {
                let Some(index) = stack.iter().position(|w| w.window_id == pool.window_id) else {
                    continue;
                };
                regions.extend(intersection(screen, pool.bounds));
                &stack[index + 1..]
            };
            for window in above.iter().filter(|w| !w.is_desktop) {
                regions = subtract(regions, window.bounds);
            }
            self.visibility.insert(pool.window_id, regions);
        }
    }

    fn mark_hidden_fish_dormant(&mut self) {
        if self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT {
            for fish in self.fish.iter_mut().filter(|fish| fish.depth == 0) {
                fish.dormant = true;
                fish.target_food_id = None;
            }
        }
        let visible: HashMap<_, _> = self
            .pools
            .iter()
            .filter(|pool| {
                pool.window_id != 0
                    && !pool.is_minimized
                    && !self.visible_regions(pool.window_id).is_empty()
            })
            .map(|pool| (pool.window_id, pool.target_path.as_path()))
            .collect();
        for fish in self.fish.iter_mut().filter(|fish| fish.depth > 0) {
            if visible.get(&fish.owner_window_id).copied() != Some(fish.current_container.as_path())
            {
                fish.dormant = true;
                fish.target_food_id = None;
            }
        }
    }

    pub fn visible_regions(&self, owner: u64) -> &[Rect] {
        self.visibility
            .get(&owner)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn fish_visible_regions(&self, fish: &Fish) -> &[Rect] {
        if fish.dormant {
            return &[];
        }
        if fish.depth == 0 {
            return if fish.owner_window_id == 0
                && fish.current_container == self.pools[0].target_path
            {
                self.visible_regions(0)
            } else {
                &[]
            };
        }
        let Some(pool) = self.pools.iter().find(|pool| {
            pool.window_id == fish.owner_window_id
                && pool.target_path == fish.current_container
                && !pool.is_minimized
        }) else {
            return &[];
        };
        self.visible_regions(pool.window_id)
    }

    pub fn needs_active_frame(&self) -> bool {
        self.fish
            .iter()
            .any(|fish| !self.fish_visible_regions(fish).is_empty())
    }

    pub fn desktop_closed_portals(&self) -> Vec<PathBuf> {
        let mut targets: Vec<_> = self
            .portals
            .get(&0)
            .into_iter()
            .flatten()
            .map(|portal| portal.target.clone())
            .collect();
        targets.extend(
            self.preferred_weights
                .keys()
                .filter(|path| {
                    path.as_path() != self.pools[0].target_path.as_path()
                        && self.containers.contains(*path)
                })
                .cloned(),
        );
        targets.sort();
        targets.dedup();
        targets
    }

    #[cfg(test)]
    fn move_to(f: &mut Fish, path: &Path, pools: &[WindowPool], root: &Path) {
        Self::move_to_with_home(f, path, pools, root, None);
    }
    fn move_to_with_home(
        f: &mut Fish,
        path: &Path,
        pools: &[WindowPool],
        root: &Path,
        home: Option<&Path>,
    ) {
        f.current_container = path.to_path_buf();
        f.depth = container_depth(path, root, home);
        if let Some(p) = pools.iter().rev().find(|p| {
            p.target_path == path && !p.is_minimized && (path != root || p.window_id == 0)
        }) {
            f.owner_window_id = p.window_id;
            f.dormant = false;
            physics::place_inside(f, p.bounds);
        } else {
            f.owner_window_id = u64::MAX;
            f.dormant = true;
        }
        f.transition_cooldown = 2.;
        f.last_portal = None;
        f.target_food_id = None;
    }
    fn emerge_at_parent_portal(f: &mut Fish, child: &Path, portals: &HashMap<u64, Vec<Portal>>) {
        if f.dormant {
            return;
        }
        if let Some(portal) = portals
            .get(&f.owner_window_id)
            .and_then(|portals| portals.iter().find(|portal| portal.target == child))
        {
            (f.screen_x, f.screen_y) = portal.bounds.center();
            f.last_portal = Some(child.to_path_buf());
            f.state = FishState::Evacuate;
            f.vx = if f.id & 1 == 0 { -45. } else { 45. };
            f.vy = -35.;
        }
    }
    pub fn opened(&mut self, path: &Path) {
        let root = self.pools[0].target_path.clone();
        let home = self.home_directory.as_deref();
        let home_portal = self.virtual_home.is_some();
        for f in &mut self.fish {
            if f.current_container == path && path != root {
                let parent = container_parent(path, &root, home, home_portal);
                Self::move_to_with_home(f, &parent, &self.pools, &root, home);
                if !f.dormant {
                    if let Some(portal) = self
                        .portals
                        .get(&f.owner_window_id)
                        .and_then(|portals| portals.iter().find(|p| p.target == path))
                    {
                        (f.screen_x, f.screen_y) = portal.bounds.center();
                        f.last_portal = Some(path.to_path_buf());
                    }
                }
                f.state = FishState::Evacuate;
                f.vx = if f.id % 2 == 0 { -100. } else { 100. };
                f.vy = -100.;
            }
        }
    }
    pub fn removed(&mut self, path: &Path) {
        let root = self.pools[0].target_path.clone();
        let home = self.home_directory.as_deref();
        let home_portal = self.virtual_home.is_some();
        self.pools
            .retain(|p| p.window_id == 0 || !p.target_path.starts_with(path));
        for f in &mut self.fish {
            if !f.current_container.starts_with(path) {
                continue;
            }
            let mut parent = f.current_container.clone();
            while parent.starts_with(path) && parent != root {
                let next = container_parent(&parent, &root, home, home_portal);
                if next == parent {
                    break;
                }
                parent = next;
            }
            Self::move_to_with_home(f, &parent, &self.pools, &root, home);
            f.state = FishState::Evacuate;
            f.vy = -80.;
        }
        self.containers.retain(|p| !p.starts_with(path));
        self.rebuild_portals();
        self.rebuild_visibility();
    }

    #[cfg(test)]
    fn advance_offscreen(&mut self, dt: f32, hour: u32, rng: &mut impl Rng) {
        let decisions = self.schedule_bayesian_decisions(dt, hour, rng);
        self.advance_offscreen_with_decisions(dt, hour, &decisions, rng);
    }

    fn advance_offscreen_with_decisions(
        &mut self,
        dt: f32,
        hour: u32,
        decisions: &DecisionSchedule,
        rng: &mut impl Rng,
    ) {
        let root = self.pools[0].target_path.clone();
        let desktop_swim_rect = self.desktop_swim_rect();
        for fish in self.fish.iter().filter(|fish| fish.depth > 0) {
            if !self.offscreen.contains_key(&fish.current_container) {
                self.offscreen
                    .entry(fish.current_container.clone())
                    .or_default();
            }
        }
        for pool in self.pools.iter().filter(|pool| pool.window_id != 0) {
            self.offscreen
                .entry(pool.target_path.clone())
                .or_default()
                .last_bounds = Some(pool.bounds);
        }
        let visible_pools: HashMap<_, _> = self
            .pools
            .iter()
            .filter(|pool| {
                pool.window_id != 0
                    && !pool.is_minimized
                    && !self.visible_regions(pool.window_id).is_empty()
            })
            .map(|pool| (pool.target_path.clone(), pool.clone()))
            .collect();
        let visible_owners: HashMap<_, _> = self
            .pools
            .iter()
            .filter(|pool| {
                pool.window_id != 0
                    && !pool.is_minimized
                    && !self.visible_regions(pool.window_id).is_empty()
            })
            .map(|pool| (pool.window_id, pool.target_path.as_path()))
            .collect();
        let mut hydrate = Vec::new();
        let desktop_regions = self.visibility.get(&0).map(Vec::as_slice).unwrap_or(&[]);
        let desktop_portals = self.portals.get(&0).map(Vec::as_slice).unwrap_or(&[]);
        let desktop_was_asleep = self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT;
        if !desktop_regions.is_empty() {
            self.desktop_unseen_duration = 0.;
            if desktop_was_asleep {
                for fish in self.fish.iter_mut().filter(|fish| fish.depth == 0) {
                    (fish.screen_x, fish.screen_y) =
                        random_desktop_point(&[], desktop_swim_rect, desktop_portals, rng);
                    let speed = self
                        .species
                        .iter()
                        .find(|species| species.id == fish.species_id)
                        .unwrap()
                        .base_speed
                        * 25.;
                    random_heading(fish, speed, rng);
                    fish.owner_window_id = 0;
                    fish.dormant = false;
                    fish.state = FishState::SwimIdle;
                    fish.habitat_goal = HabitatGoal::Stay;
                    fish.target_food_id = None;
                    fish.last_portal = None;
                    fish.transition_cooldown = 2.;
                }
            }
        } else {
            self.desktop_unseen_duration += dt.max(0.);
        }
        for (path, state) in &mut self.offscreen {
            if path == &root {
                continue;
            }
            if let Some(pool) = visible_pools.get(path) {
                if state.unseen_duration >= OFFSCREEN_TIMEOUT {
                    hydrate.push(pool.clone());
                }
                state.unseen_duration = 0.;
                state.last_bounds = Some(pool.bounds);
            } else {
                state.unseen_duration += dt.max(0.);
            }
        }
        for fish in &mut self.fish {
            fish.dormant = if fish.depth == 0 {
                self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT
            } else {
                visible_owners.get(&fish.owner_window_id).copied()
                    != Some(fish.current_container.as_path())
            };
        }
        for pool in hydrate {
            for fish in self
                .fish
                .iter_mut()
                .filter(|fish| fish.current_container == pool.target_path)
            {
                (fish.screen_x, fish.screen_y) = random_point_in_rect(pool.bounds, 12, rng);
                let speed = self
                    .species
                    .iter()
                    .find(|species| species.id == fish.species_id)
                    .unwrap()
                    .base_speed
                    * 25.;
                random_heading(fish, speed, rng);
                fish.owner_window_id = pool.window_id;
                fish.dormant = false;
                fish.state = FishState::SwimIdle;
                fish.habitat_goal = HabitatGoal::Stay;
                fish.target_food_id = None;
                fish.transition_cooldown = 2.;
            }
        }
        for fish in self.fish.iter_mut().filter(|fish| fish.dormant) {
            fish.transition_cooldown = (fish.transition_cooldown - dt.max(0.0)).max(0.0);
            if fish.habitat_goal == HabitatGoal::AscendToDesktop
                && fish.transition_cooldown == 0.0
                && fish.depth > 0
            {
                let parent = container_parent(
                    &fish.current_container,
                    &root,
                    self.home_directory.as_deref(),
                    self.virtual_home.is_some(),
                );
                if parent != fish.current_container {
                    if parent == root && self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT {
                        fish.current_container = root.clone();
                        fish.depth = 0;
                        fish.owner_window_id = 0;
                        fish.dormant = true;
                        fish.transition_cooldown = 2.0;
                    } else {
                        Self::move_to_with_home(
                            fish,
                            &parent,
                            &self.pools,
                            &root,
                            self.home_directory.as_deref(),
                        );
                    }
                    if fish.depth == 0 {
                        fish.habitat_goal = HabitatGoal::Stay;
                    } else {
                        fish.habitat_goal = HabitatGoal::AscendToDesktop;
                    }
                }
            }
        }
        let due: Vec<_> = self
            .fish
            .iter()
            .enumerate()
            .filter_map(|(index, fish)| (decisions.due[index] && fish.dormant).then_some(index))
            .collect();
        if due.is_empty() {
            return;
        }
        let closed_portals = self.desktop_closed_portals();
        let model = self.migration_model();
        for index in due {
            let fish = &self.fish[index];
            let path = fish.current_container.clone();
            let species = self
                .species
                .iter()
                .find(|species| species.id == fish.species_id)
                .unwrap();
            let active = circadian::is_species_active(species, hour);
            let candidates: Vec<PathBuf> = if path == root {
                closed_portals.clone()
            } else {
                std::iter::once(path.clone())
                    .chain(
                        self.containers
                            .iter()
                            .filter(|child| {
                                fish.depth < MAX_CONTAINER_DEPTH && is_visible_child(&path, child)
                            })
                            .cloned(),
                    )
                    .collect()
            };
            let evidence: Vec<_> = candidates
                .iter()
                .map(|target| {
                    (
                        model.path_key(target),
                        model.path_distance((fish.screen_x, fish.screen_y), target),
                        model.path_count(target),
                    )
                })
                .collect();
            let local_choice = decisions.local[index] && path != root;
            let choice = if local_choice {
                model.select_local_folder(&evidence[1..], rng.gen())
            } else {
                model.select_habitat(&evidence, active, rng.gen())
            };
            let target = if local_choice && choice == 1 {
                path.clone()
            } else if choice == 0 {
                if path == root {
                    root.clone()
                } else {
                    container_parent(
                        &path,
                        &root,
                        self.home_directory.as_deref(),
                        self.virtual_home.is_some(),
                    )
                }
            } else {
                candidates[choice - 1].clone()
            };
            if target == path && !(path == root && fish.owner_window_id != 0 && choice == 0) {
                continue;
            }
            let fish = &mut self.fish[index];
            if target == root && self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT {
                fish.current_container = root.clone();
                fish.depth = 0;
                fish.owner_window_id = 0;
                fish.dormant = true;
                fish.transition_cooldown = 2.;
                fish.last_portal = None;
                fish.target_food_id = None;
            } else {
                Self::move_to_with_home(
                    fish,
                    &target,
                    &self.pools,
                    &root,
                    self.home_directory.as_deref(),
                );
            }
            fish.state = FishState::SwimIdle;
            fish.habitat_goal = if choice == 0 && fish.depth > 0 && !local_choice {
                HabitatGoal::AscendToDesktop
            } else {
                HabitatGoal::Stay
            };
            if target == root {
                fish.dormant = self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT;
                if !fish.dormant {
                    (fish.screen_x, fish.screen_y) =
                        random_desktop_point(&[], desktop_swim_rect, desktop_portals, rng);
                }
            } else if let Some(pool) = visible_pools.get(&target) {
                (fish.screen_x, fish.screen_y) = random_point_in_rect(pool.bounds, 12, rng);
                fish.owner_window_id = pool.window_id;
                fish.dormant = false;
            } else {
                fish.dormant = true;
            }
            let speed = self
                .species
                .iter()
                .find(|species| species.id == fish.species_id)
                .unwrap()
                .base_speed
                * 25.;
            random_heading(fish, speed, rng);
        }
    }

    pub fn step(&mut self, dt: f32, hour: u32, cursor: (f32, f32)) {
        self.step_with_rng(dt, hour, cursor, &mut rand::thread_rng());
    }

    fn schedule_bayesian_decisions(
        &mut self,
        dt: f32,
        hour: u32,
        rng: &mut impl Rng,
    ) -> DecisionSchedule {
        self.startup_elapsed = PROCESS_START.get().map_or_else(
            || self.startup_elapsed + dt.max(0.0),
            |start| start.elapsed().as_secs_f32(),
        );
        let warming = self.startup_elapsed < STARTUP_WARMUP;
        let interval = if warming {
            WARMUP_DECISION_INTERVAL
        } else {
            circadian::HABITAT_DECISION_INTERVAL
        };
        let mut due = vec![false; self.fish.len()];
        let mut local = vec![false; self.fish.len()];
        for (index, fish) in self.fish.iter_mut().enumerate() {
            let active = self
                .species
                .iter()
                .find(|species| species.id == fish.species_id)
                .is_some_and(|species| circadian::is_species_active(species, hour));
            let boundary = self.activity_initialized && active != fish.was_active;
            fish.was_active = active;
            fish.decision_timer += dt.max(0.0);
            fish.dwell_timer -= dt.max(0.0);
            if (boundary || fish.decision_timer >= interval || fish.dwell_timer <= 0.0)
                && fish.decision_delay.is_none()
            {
                fish.decision_delay = Some(rng.gen_range(0.0..if warming { 2.0 } else { 3.0 }));
            }
            if let Some(delay) = fish.decision_delay.as_mut() {
                *delay -= dt.max(0.0);
                if *delay <= 0.0 {
                    due[index] = true;
                    local[index] = fish.dwell_timer <= 0.0 && !active && !boundary;
                    fish.decision_delay = None;
                    if fish.decision_timer >= interval {
                        fish.decision_timer %= interval;
                    }
                    if fish.dwell_timer <= 0.0 {
                        fish.dwell_timer = rng.gen_range(180.0..420.0);
                    }
                }
            }
        }
        self.activity_initialized = true;
        DecisionSchedule { due, local }
    }

    fn step_with_rng(&mut self, dt: f32, hour: u32, cursor: (f32, f32), rng: &mut impl Rng) {
        self.push_out_of_obstacles(dt);
        let decisions = self.schedule_bayesian_decisions(dt, hour, rng);
        self.advance_offscreen_with_decisions(dt, hour, &decisions, rng);
        for bubble in &mut self.bubbles {
            bubble.age += dt.max(0.);
            bubble.screen_y -= 18. * dt.max(0.);
        }
        self.bubbles.retain(|bubble| bubble.age < 2.4);
        if self.fish.iter().all(|fish| fish.dormant) {
            self.advance_food(dt);
            return;
        }
        let root = self.pools[0].target_path.clone();
        let desktop_swim_rect = self.desktop_swim_rect();
        let walkers = self.walker_ids();
        let home = self.home_directory.as_deref();
        let home_portal = self.virtual_home.is_some();
        let peers = self.fish.clone();
        let model = self.migration_model();
        for (index, f) in self.fish.iter_mut().enumerate() {
            if (f.depth == 0 && self.desktop_unseen_duration >= OFFSCREEN_TIMEOUT)
                || (f.depth > 0
                    && self
                        .offscreen
                        .get(&f.current_container)
                        .is_some_and(|state| state.unseen_duration >= OFFSCREEN_TIMEOUT))
            {
                continue;
            }
            f.transition_cooldown = (f.transition_cooldown - dt).max(0.0);
            if f.state == FishState::Evacuate && f.transition_cooldown == 0.0 {
                f.state = FishState::SwimIdle;
            }
            let s = self
                .species
                .iter()
                .find(|species| species.id == f.species_id)
                .unwrap();
            let active = circadian::is_species_active(s, hour);
            let decision_due = decisions.due[index];
            if decision_due {
                self.gateway_targets.remove(&f.id);
                self.portal_targets.remove(&f.id);
                if f.current_container == root && f.owner_window_id != 0 {
                    let evidence = self
                        .pools
                        .iter()
                        .find(|pool| pool.window_id == f.owner_window_id)
                        .map(|pool| (model.window_key(pool), 0.0, model.window_count(pool)));
                    let choice = evidence.as_ref().map_or(0, |candidate| {
                        model.select_habitat(std::slice::from_ref(candidate), active, rng.gen())
                    });
                    if choice == 0 {
                        f.owner_window_id = 0;
                        f.current_container = root.clone();
                        f.depth = 0;
                        f.habitat_goal = HabitatGoal::Stay;
                        f.transition_cooldown = 2.0;
                        (f.screen_x, f.screen_y) = random_desktop_point(
                            self.visibility.get(&0).map(Vec::as_slice).unwrap_or(&[]),
                            desktop_swim_rect,
                            self.portals.get(&0).map(Vec::as_slice).unwrap_or(&[]),
                            rng,
                        );
                    } else {
                        f.habitat_goal = HabitatGoal::Stay;
                    }
                } else if f.depth == 0 {
                    match choose_desktop_destination(
                        (f.screen_x, f.screen_y),
                        self.portals.get(&0).map(Vec::as_slice).unwrap_or(&[]),
                        &self.pools,
                        &self.visibility,
                        &model,
                        None,
                        None,
                        active,
                        true,
                        rng.gen(),
                    ) {
                        DesktopDestination::Desktop => {
                            f.habitat_goal = HabitatGoal::Stay;
                        }
                        DesktopDestination::Portal(portal) => {
                            f.habitat_goal = HabitatGoal::DiveToChild;
                            self.portal_targets.insert(f.id, portal.target.clone());
                        }
                        DesktopDestination::Window(pool, _, _) => {
                            f.habitat_goal = HabitatGoal::DiveToChild;
                            self.gateway_targets.insert(f.id, pool.window_id);
                        }
                    }
                } else {
                    let mut candidates = vec![(f.current_container.clone(), 0.0)];
                    if f.depth < MAX_CONTAINER_DEPTH {
                        if let Some(portals) = self.portals.get(&f.owner_window_id) {
                            for portal in portals {
                                let center = portal.bounds.center();
                                if self
                                    .visibility
                                    .get(&f.owner_window_id)
                                    .is_some_and(|regions| {
                                        regions
                                            .iter()
                                            .any(|region| covers(*region, center.0, center.1))
                                    })
                                {
                                    candidates.push((
                                        portal.target.clone(),
                                        (center.0 - f.screen_x).hypot(center.1 - f.screen_y),
                                    ));
                                }
                            }
                        }
                    }
                    let evidence: Vec<_> = candidates
                        .iter()
                        .map(|(path, distance)| {
                            (model.path_key(path), *distance, model.path_count(path))
                        })
                        .collect();
                    let local_choice = decisions.local[index] && !active;
                    let choice = if local_choice {
                        model.select_local_folder(&evidence[1..], rng.gen())
                    } else {
                        model.select_habitat(&evidence, active, rng.gen())
                    };
                    if choice == 0 {
                        f.habitat_goal = if local_choice {
                            HabitatGoal::ExitToParent
                        } else {
                            HabitatGoal::AscendToDesktop
                        };
                    } else if local_choice && choice == 1 {
                        f.habitat_goal = HabitatGoal::Stay;
                    } else if candidates[choice - 1].0 == f.current_container {
                        f.habitat_goal = HabitatGoal::Stay;
                    } else {
                        f.habitat_goal = HabitatGoal::DiveToChild;
                        self.portal_targets
                            .insert(f.id, candidates[choice - 1].0.clone());
                    }
                }
            }
            if f.habitat_goal != HabitatGoal::DiveToChild {
                self.gateway_targets.remove(&f.id);
                self.portal_targets.remove(&f.id);
            }
            if f.dormant {
                if f.habitat_goal.is_exit() && f.depth > 0 && f.transition_cooldown == 0. {
                    let child = f.current_container.clone();
                    let parent = container_parent(&f.current_container, &root, home, home_portal);
                    if parent == f.current_container {
                        continue;
                    }
                    Self::move_to_with_home(f, &parent, &self.pools, &root, home);
                    Self::emerge_at_parent_portal(f, &child, &self.portals);
                    if f.depth == 0 || f.habitat_goal == HabitatGoal::ExitToParent {
                        f.habitat_goal = HabitatGoal::Stay;
                    }
                } else if decision_due
                    && f.habitat_goal == HabitatGoal::DiveToChild
                    && f.depth < MAX_CONTAINER_DEPTH
                {
                    if let Some(child) = self.portal_targets.remove(&f.id) {
                        Self::move_to_with_home(f, &child, &self.pools, &root, home);
                        f.habitat_goal = HabitatGoal::Stay;
                    }
                }
                continue;
            }
            let tank_bounds = if f.depth == 0 {
                desktop_swim_rect
            } else {
                fish_bounds(f, &self.pools, &self.offscreen)
            };
            let desktop_target = if f.depth == 0 && f.habitat_goal == HabitatGoal::DiveToChild {
                Some(choose_desktop_destination(
                    (f.screen_x, f.screen_y),
                    self.portals.get(&0).map(Vec::as_slice).unwrap_or(&[]),
                    &self.pools,
                    &self.visibility,
                    &model,
                    self.portal_targets.get(&f.id).map(PathBuf::as_path),
                    self.gateway_targets.get(&f.id).copied(),
                    active,
                    false,
                    rng.gen(),
                ))
            } else {
                None
            };
            if matches!(desktop_target, Some(DesktopDestination::Desktop)) {
                f.habitat_goal = HabitatGoal::Stay;
            }
            let portal_target = if let Some(destination) = &desktop_target {
                match destination {
                    DesktopDestination::Portal(portal) => Some(*portal),
                    _ => None,
                }
            } else if f.habitat_goal == HabitatGoal::DiveToChild {
                self.portals
                    .get(&f.owner_window_id)
                    .zip(self.visibility.get(&f.owner_window_id))
                    .and_then(|(portals, regions)| {
                        choose_visible_portal(
                            portals,
                            regions,
                            (f.screen_x, f.screen_y),
                            &model,
                            self.portal_targets.get(&f.id).map(PathBuf::as_path),
                            rng.gen(),
                        )
                    })
            } else {
                None
            };
            if let Some(portal) = portal_target {
                self.portal_targets.insert(f.id, portal.target.clone());
            } else {
                self.portal_targets.remove(&f.id);
            }
            let gateway = match desktop_target {
                Some(DesktopDestination::Window(pool, inside, outside)) => {
                    Some((pool, inside, outside))
                }
                _ => None,
            };
            if let Some((pool, _, _)) = gateway {
                self.gateway_targets.insert(f.id, pool.window_id);
            } else {
                self.gateway_targets.remove(&f.id);
            }
            if f.habitat_goal.is_exit()
                && f.owner_window_id != 0
                && f.transition_cooldown == 0.
                && f.state != FishState::Evacuate
            {
                physics::steer_to_exit(f, tank_bounds, dt);
            }
            let attraction = if f.habitat_goal.is_exit() && f.owner_window_id != 0 {
                let (x, y) = physics::exit_target(f, tank_bounds);
                Some((x, y, 1.))
            } else if f.habitat_goal == HabitatGoal::DiveToChild && f.owner_window_id == 0 {
                let icon = portal_target.map(|portal| {
                    let center = portal.bounds.center();
                    (center.0, center.1, 1.0)
                });
                let window = gateway.map(|(_, inside, _)| (inside.0, inside.1, 1.0));
                icon.or(window)
            } else if f.habitat_goal == HabitatGoal::DiveToChild {
                portal_target.map(|portal| {
                    let center = portal.bounds.center();
                    (center.0, center.1, 1.0)
                })
            } else if s.behavior == BehaviorArchetype::BottomDweller
                && f.habitat_goal == HabitatGoal::Stay
            {
                self.portals
                    .get(&f.owner_window_id)
                    .into_iter()
                    .flatten()
                    .map(|portal| {
                        (
                            portal.bounds.center().0,
                            (portal.bounds.y + portal.bounds.h + 8) as f32,
                        )
                    })
                    .min_by(|a, b| {
                        (a.0 - f.screen_x)
                            .hypot(a.1 - f.screen_y)
                            .total_cmp(&(b.0 - f.screen_x).hypot(b.1 - f.screen_y))
                    })
                    .filter(|&(x, y)| (x - f.screen_x).hypot(y - f.screen_y) < 150.)
                    .map(|(x, y)| (x, y, 0.18))
            } else {
                None
            };
            let connected = physics::connected_windows(f.owner_window_id, &self.pools);
            let focused_cursor = match self.active_interaction_target {
                Some(InteractionTarget::Desktop) if f.depth == 0 && f.owner_window_id == 0 => {
                    Some(cursor)
                }
                Some(InteractionTarget::FocusedWindow(id)) if f.owner_window_id == id => {
                    Some(cursor)
                }
                _ => None,
            };
            let previous = (f.screen_x, f.screen_y);
            physics::steer(
                f,
                s,
                &physics::Neighbors {
                    fish: &peers,
                    species: &self.species,
                    food: &self.food,
                    tanks: &connected,
                    pools: &self.pools,
                },
                tank_bounds,
                focused_cursor,
                self.config.cursor_flee_radius,
                s.food_smell_radius.unwrap_or(self.config.food_smell_radius),
                s.base_speed * 25.,
                attraction,
                dt,
            );
            f.bubble_timer += dt.max(0.);
            if f.bubble_timer >= 10. {
                f.bubble_timer = 0.;
                if self.enable_bubbles && self.bubbles.len() < 48 && rng.gen::<f32>() < 0.3 {
                    self.bubbles.push(Bubble {
                        screen_x: f.screen_x,
                        screen_y: f.screen_y - 8.,
                        age: 0.,
                        owner_window_id: f.owner_window_id,
                        current_container: f.current_container.clone(),
                    });
                }
            }
            if let Some((pool, inside, outside)) = gateway {
                if f.depth == 0
                    && f.habitat_goal == HabitatGoal::DiveToChild
                    && f.transition_cooldown == 0.
                    && !pool.bounds.contains(previous.0, previous.1)
                    && pool.bounds.contains(f.screen_x, f.screen_y)
                    && (previous.0 - outside.0).hypot(previous.1 - outside.1) <= 24.
                    && (f.screen_x - inside.0).hypot(f.screen_y - inside.1) <= 32.
                {
                    f.current_container = pool.target_path.clone();
                    f.depth = container_depth(&pool.target_path, &root, home).max(1);
                    f.owner_window_id = pool.window_id;
                    f.dormant = false;
                    f.habitat_goal = HabitatGoal::Stay;
                    f.transition_cooldown = 2.;
                    f.last_portal = None;
                    f.target_food_id = None;
                    physics::contain_sprite(f, pool.bounds, walkers.contains(&f.species_id));
                    continue;
                }
            }
            let owner_before_transfer = f.owner_window_id;
            transfer_owner_with_home(f, &self.pools, &root, home);
            let tank_bounds = fish_bounds(f, &self.pools, &self.offscreen);
            if f.depth > 0
                && f.owner_window_id == owner_before_transfer
                && !tank_bounds.contains(previous.0, previous.1)
            {
                eject_overflow(f, tank_bounds, &self.pools, &root, home, home_portal);
                continue;
            }
            if f.depth == 0 {
                physics::contain_sprite(f, desktop_swim_rect, walkers.contains(&f.species_id));
            } else {
                physics::reflect_if_inside(f, tank_bounds, previous);
                let screen = self.pools[0].bounds;
                physics::reflect_if_inside(f, screen, previous);
            }
            let exposed = self
                .visibility
                .get(&f.owner_window_id)
                .is_some_and(|regions| regions.iter().any(|&r| covers(r, f.screen_x, f.screen_y)));
            let portal = self.portals.get(&f.owner_window_id).and_then(|portals| {
                portals.iter().find(|p| {
                    if f.depth == 0 {
                        physics::portal_capture(previous, (f.screen_x, f.screen_y), p.bounds)
                    } else {
                        p.bounds.contains(f.screen_x, f.screen_y)
                    }
                })
            });
            if f.last_portal.as_ref() != portal.map(|p| &p.target) {
                f.last_portal = None;
            }
            if f.transition_cooldown == 0. && exposed {
                if let Some(portal) = portal.filter(|p| {
                    f.habitat_goal == HabitatGoal::DiveToChild
                        && portal_target.is_some_and(|target| target.target == p.target)
                        && model.path_count(&p.target) < MAX_CONTAINER_CAPACITY
                        && f.last_portal.as_ref() != Some(&p.target)
                }) {
                    if f.depth < MAX_CONTAINER_DEPTH
                        && rng.gen::<f32>()
                            < dive_probability_for_dt(
                                if home == Some(portal.target.as_path()) {
                                    self.config.base_dive_probability.max(0.85)
                                } else {
                                    self.config.base_dive_probability
                                },
                                f.depth,
                                active,
                                dt,
                            )
                    {
                        Self::move_to_with_home(f, &portal.target, &self.pools, &root, home);
                        f.habitat_goal = HabitatGoal::Stay;
                        continue;
                    }
                }
                if f.habitat_goal.is_exit()
                    && f.owner_window_id != 0
                    && physics::at_exit(f, tank_bounds)
                {
                    let child = f.current_container.clone();
                    let parent = container_parent(&child, &root, home, home_portal);
                    if parent == child {
                        continue;
                    }
                    Self::move_to_with_home(f, &parent, &self.pools, &root, home);
                    Self::emerge_at_parent_portal(f, &child, &self.portals);
                    if f.depth == 0 || f.habitat_goal == HabitatGoal::ExitToParent {
                        f.habitat_goal = HabitatGoal::Stay;
                    }
                    continue;
                }
            }
            self.food.retain(|p| {
                !physics::can_access_food(f, p, &connected)
                    || (p.x - f.screen_x).hypot(p.y - f.screen_y) > 14.
            });
        }
        self.normalize_fish_aliases();
        self.mark_hidden_fish_dormant();
        self.advance_food(dt);
    }
}

#[cfg(test)]
pub fn transfer_owner(f: &mut Fish, pools: &[WindowPool], root: &Path) {
    transfer_owner_with_home(f, pools, root, None);
}

fn transfer_owner_with_home(f: &mut Fish, pools: &[WindowPool], root: &Path, home: Option<&Path>) {
    // Desktop is a separate tank, never a bridge between disjoint windows.
    if f.owner_window_id == 0 {
        return;
    }
    let connected = physics::connected_windows(f.owner_window_id, pools);
    if let Some(next) = pools
        .iter()
        .filter(|p| {
            p.window_id != 0
                && !p.is_minimized
                && connected.contains(&p.window_id)
                && p.bounds.contains(f.screen_x, f.screen_y)
        })
        .min_by(|a, b| {
            let distance = |p: &WindowPool| {
                let (x, y) = p.bounds.center();
                (x - f.screen_x).powi(2) + (y - f.screen_y).powi(2)
            };
            distance(a).total_cmp(&distance(b))
        })
    {
        if f.owner_window_id != next.window_id {
            f.last_portal = None;
            f.target_food_id = None;
        }
        f.owner_window_id = next.window_id;
        f.current_container = next.target_path.clone();
        f.depth = container_depth(&next.target_path, root, home).max(1);
    }
}
#[cfg(test)]
mod tests;
