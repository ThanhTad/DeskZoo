//! Saving and restoring the fish population.

use super::*;

impl World {
    pub fn restore_state(&mut self, path: &Path) -> Result<bool, Box<dyn std::error::Error>> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let Ok(state) = serde_json::from_slice::<PopulationState>(&bytes) else {
            return Ok(false);
        };
        self.last_visited_unix_secs = state.last_visited_unix_secs.clone();
        self.visit_score = state.visit_score.clone();
        self.usage_dirty = false;
        self.refresh_visit_scores();
        if state.fish.len() != self.fish.len()
            || state
                .fish
                .iter()
                .zip(&self.fish)
                .any(|(saved, fish)| saved.id != fish.id || saved.species_id != fish.species_id)
        {
            return Ok(false);
        }
        self.activity_initialized = true;
        let root = self.pools[0].target_path.clone();
        let home = self.home_directory.as_deref();
        let desktop_bounds = self.desktop_swim_rect();
        let desktop_regions = self.visibility.get(&0).map(Vec::as_slice).unwrap_or(&[]);
        let desktop_portals = self.portals.get(&0).map(Vec::as_slice).unwrap_or(&[]);
        let mut rng = rand::thread_rng();
        self.saved_containers = state
            .fish
            .iter()
            .map(|saved| saved.current_container.clone())
            .collect();
        self.saved_positions = state
            .fish
            .iter()
            .map(|saved| {
                (
                    saved.screen_x.unwrap_or(f32::NAN),
                    saved.screen_y.unwrap_or(f32::NAN),
                )
            })
            .collect();
        for (fish, saved) in self.fish.iter_mut().zip(state.fish) {
            let saved_position = saved
                .screen_x
                .zip(saved.screen_y)
                .filter(|(x, y)| x.is_finite() && y.is_finite());
            let valid = saved.current_container == root
                || self.containers.contains(&saved.current_container)
                || self
                    .pools
                    .iter()
                    .any(|pool| pool.target_path == saved.current_container);
            let target = if valid {
                saved.current_container
            } else {
                root.clone()
            };
            fish.current_container = target.clone();
            let depth = container_depth(&target, &root, home);
            fish.depth = if saved.depth == depth {
                saved.depth
            } else {
                depth
            };
            fish.last_portal = None;
            fish.target_food_id = None;
            fish.state = FishState::SwimIdle;
            fish.transition_cooldown = 2.;
            if target == root {
                fish.owner_window_id = 0;
                fish.dormant = false;
                (fish.screen_x, fish.screen_y) = saved_position
                    .filter(|(x, y)| desktop_bounds.contains(*x, *y))
                    .unwrap_or_else(|| {
                        random_desktop_point(
                            desktop_regions,
                            desktop_bounds,
                            desktop_portals,
                            &mut rng,
                        )
                    });
            } else if let Some(pool) = self.pools.iter().rev().find(|pool| {
                pool.target_path == target
                    && !pool.is_minimized
                    && self
                        .visibility
                        .get(&pool.window_id)
                        .is_some_and(|regions| !regions.is_empty())
            }) {
                fish.owner_window_id = pool.window_id;
                fish.dormant = false;
                (fish.screen_x, fish.screen_y) = saved_position
                    .filter(|(x, y)| pool.bounds.contains(*x, *y))
                    .unwrap_or_else(|| random_point_in_rect(pool.bounds, 12, &mut rng));
            } else {
                fish.owner_window_id = u64::MAX;
                fish.dormant = true;
                let valid_position =
                    saved_position.filter(|(x, y)| desktop_bounds.contains(*x, *y));
                (fish.screen_x, fish.screen_y) = valid_position
                    .unwrap_or_else(|| random_point_in_rect(desktop_bounds, 12, &mut rng));
                self.offscreen.entry(target).or_default().unseen_duration =
                    if valid_position.is_some() {
                        0.
                    } else {
                        OFFSCREEN_TIMEOUT
                    };
            }
            let speed = self
                .species
                .iter()
                .find(|species| species.id == fish.species_id)
                .unwrap()
                .base_speed
                * 25.;
            random_heading(fish, speed, &mut rng);
        }
        self.normalize_fish_aliases();
        Ok(true)
    }

    pub fn save_state_if_changed(
        &mut self,
        path: &Path,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.saved_containers.len() == self.fish.len()
            && self
                .saved_containers
                .iter()
                .zip(&self.fish)
                .all(|(saved, fish)| saved == &fish.current_container)
            && self.saved_positions.len() == self.fish.len()
            && self
                .saved_positions
                .iter()
                .zip(&self.fish)
                .all(|(saved, fish)| *saved == (fish.screen_x, fish.screen_y))
            && !self.usage_dirty
        {
            return Ok(false);
        }
        self.save_state(path)?;
        Ok(true)
    }

    pub fn save_state(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let state = self.population_state();
        let bytes = serde_json::to_vec(&state)?;
        Self::write_state_bytes_atomic(path, &bytes)?;
        self.saved_containers = state
            .fish
            .iter()
            .map(|fish| fish.current_container.clone())
            .collect();
        self.saved_positions = self
            .fish
            .iter()
            .map(|fish| (fish.screen_x, fish.screen_y))
            .collect();
        self.usage_dirty = false;
        Ok(())
    }

    pub(super) fn population_state(&self) -> PopulationState {
        PopulationState {
            fish: self
                .fish
                .iter()
                .map(|fish| FishResidence {
                    id: fish.id,
                    species_id: fish.species_id,
                    current_container: fish.current_container.clone(),
                    depth: fish.depth,
                    screen_x: fish.screen_x.is_finite().then_some(fish.screen_x),
                    screen_y: fish.screen_y.is_finite().then_some(fish.screen_y),
                })
                .collect(),
            last_visited_unix_secs: self.last_visited_unix_secs.clone(),
            visit_score: self.visit_score.clone(),
        }
    }

    pub fn state_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(&self.population_state())
    }

    pub fn write_state_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        crate::core::config::replace(&temporary, path)?;
        Ok(())
    }
}
