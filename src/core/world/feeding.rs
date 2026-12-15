//! Click-to-feed input and food pellet motion.

use super::*;

impl World {
    pub(super) fn reset_feeding_mode(&mut self) {
        self.feeding_mode = false;
        self.feeding_timeout = 0.;
        self.last_food_click = None;
        self.food_click_streak = 0;
    }

    pub(super) fn background_pool(&self, x: f32, y: f32) -> Option<u64> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let pool = self.pools.iter().rev().find(|pool| {
            !pool.is_minimized
                && self
                    .visible_regions(pool.window_id)
                    .iter()
                    .any(|&region| covers(region, x, y))
        })?;
        if self
            .portals
            .get(&pool.window_id)
            .is_some_and(|portals| portals.iter().any(|portal| portal.bounds.contains(x, y)))
        {
            return None;
        }
        Some(pool.window_id)
    }

    pub(super) fn interaction_target_for(
        &self,
        focused_window: Option<u64>,
        cursor: (f32, f32),
    ) -> Option<InteractionTarget> {
        let pool = self.background_pool(cursor.0, cursor.1)?;
        match focused_window {
            Some(id) if id == pool && id != 0 => Some(InteractionTarget::FocusedWindow(id)),
            Some(id)
                if pool == 0
                    && self.stacking.as_ref().is_some_and(|windows| {
                        windows
                            .iter()
                            .any(|window| window.window_id == id && window.is_desktop)
                    }) =>
            {
                Some(InteractionTarget::Desktop)
            }
            None if pool == 0 => Some(InteractionTarget::Desktop),
            _ => None,
        }
    }

    pub fn set_active_interaction(&mut self, focused_window: Option<u64>, cursor: (f32, f32)) {
        let target = self.interaction_target_for(focused_window, cursor);
        if target != self.active_interaction_target || target.is_none() {
            self.reset_feeding_mode();
        }
        self.active_interaction_target = target;
    }

    pub fn handle_click(&mut self, x: f32, y: f32, _time: u32) {
        self.handle_click_at(x, y, Instant::now());
    }

    pub(super) fn handle_click_at(&mut self, x: f32, y: f32, now: Instant) {
        let clicked = self.background_pool(x, y);
        let eligible = match self.active_interaction_target {
            Some(InteractionTarget::Desktop) => clicked == Some(0),
            Some(InteractionTarget::FocusedWindow(id)) => clicked == Some(id),
            None => false,
        };
        if !eligible || !self.enable_feeding {
            self.reset_feeding_mode();
            return;
        }
        self.food_click_streak = if self
            .last_food_click
            .is_some_and(|last| now.saturating_duration_since(last) <= FOOD_CLICK_INTERVAL)
        {
            (self.food_click_streak + 1).min(MAX_FOOD_BURST)
        } else {
            1
        };
        self.last_food_click = Some(now);
        self.feeding_mode = self.food_click_streak > 1;
        self.feeding_timeout = FEEDING_IDLE_SECONDS;
        for _ in 0..self.food_click_streak {
            self.feed(x, y);
        }
    }

    pub fn advance_feeding(&mut self, elapsed: f32) {
        if self.feeding_timeout > 0. {
            self.feeding_timeout = (self.feeding_timeout - elapsed.max(0.)).max(0.);
            if self.feeding_timeout == 0. {
                self.reset_feeding_mode();
            }
        }
    }

    pub fn feed(&mut self, x: f32, y: f32) {
        if !self.enable_feeding {
            return;
        }
        if let Some(p) = self.pools.iter().rev().find(|p| {
            !p.is_minimized
                && self
                    .visible_regions(p.window_id)
                    .iter()
                    .any(|&r| covers(r, x, y))
        }) {
            let mut rng = rand::thread_rng();
            let (vx, vy) = physics::food_burst_velocity(&mut rng);
            while self.food.len() >= MAX_FOOD_PELLETS {
                self.food.remove(0);
            }
            self.food.push(Food {
                id: self.next_food_id,
                x,
                y,
                vx,
                vy,
                container_path: p.target_path.clone(),
                owner_window_id: (p.window_id != 0).then_some(p.window_id),
                age: 0.,
            });
            self.next_food_id = self.next_food_id.wrapping_add(1);
        }
    }

    pub(super) fn advance_food(&mut self, dt: f32) {
        let pools = &self.pools;
        let desktop_swim_rect = self.desktop_swim_rect();
        self.food.retain_mut(|food| {
            physics::update_food(food, dt);
            if food.age >= physics::FOOD_LIFETIME {
                return false;
            }
            let Some(bounds) = physics::food_bounds(food, pools).map(|bounds| {
                if food.owner_window_id.is_none() {
                    desktop_swim_rect
                } else {
                    bounds
                }
            }) else {
                return false;
            };
            let left = bounds.x as f32 + 3.;
            let right = (bounds.x + bounds.w) as f32 - 3.;
            let top = bounds.y as f32 + 3.;
            let bottom = (bounds.y + bounds.h) as f32 - 3.;
            if right < left {
                food.x = bounds.center().0;
                food.vx = 0.;
            } else if food.x < left || food.x > right {
                food.x = food.x.clamp(left, right);
                food.vx = 0.;
            }
            if bottom < top {
                food.y = bounds.center().1;
                food.vy = 0.;
            } else if food.y < top || food.y > bottom {
                food.y = food.y.clamp(top, bottom);
                food.vy = 0.;
            }
            true
        });
    }
}
