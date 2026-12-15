//! Tracks which parts of an overlay frame were drawn, so a renderer only has
//! to clear and re-present those instead of the whole monitor.

use super::types::Rect;

#[derive(Default)]
pub struct Damage {
    current: Vec<Rect>,
    previous: Vec<Rect>,
}

impl Damage {
    /// Clears, in a 32-bit `width`-wide buffer, everything drawn last frame.
    pub fn begin_frame(&mut self, buffer: &mut [u8], width: i32) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        for rect in &self.previous {
            for y in rect.y..rect.y + rect.h {
                let start = (y as usize * width as usize + rect.x as usize) * 4;
                buffer[start..start + rect.w as usize * 4].fill(0);
            }
        }
    }

    /// Records an area about to be drawn, in buffer coordinates.
    pub fn add(&mut self, x: i32, y: i32, w: i32, h: i32, width: i32, height: i32) {
        let left = x.max(0);
        let top = y.max(0);
        let right = x.saturating_add(w).min(width);
        let bottom = y.saturating_add(h).min(height);
        if right > left && bottom > top {
            self.current.push(Rect {
                x: left,
                y: top,
                w: right - left,
                h: bottom - top,
            });
        }
    }

    /// Smallest rectangle holding every pixel that differs from the last frame,
    /// or `None` when both frames are empty.
    pub fn bounds(&self) -> Option<Rect> {
        self.current
            .iter()
            .chain(&self.previous)
            .copied()
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                Rect {
                    x,
                    y,
                    w: (a.x + a.w).max(b.x + b.w) - x,
                    h: (a.y + a.h).max(b.y + b.h) - y,
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_frame_clears_only_what_was_drawn() {
        let mut damage = Damage::default();
        let mut buffer = vec![0_u8; 4 * 4 * 4];
        damage.begin_frame(&mut buffer, 4);
        damage.add(1, 1, 2, 2, 4, 4);
        buffer.fill(9);
        damage.begin_frame(&mut buffer, 4);
        for (index, pixel) in buffer.chunks(4).enumerate() {
            let drawn = matches!(index, 5 | 6 | 9 | 10);
            assert_eq!(pixel, if drawn { [0; 4] } else { [9; 4] }, "pixel {index}");
        }
    }

    #[test]
    fn bounds_cover_old_and_new_positions_and_are_clipped() {
        let mut damage = Damage::default();
        let mut buffer = vec![0_u8; 100 * 100 * 4];
        assert!(damage.bounds().is_none());
        damage.add(-5, -5, 10, 10, 100, 100);
        damage.begin_frame(&mut buffer, 100);
        damage.add(90, 90, 20, 20, 100, 100);
        let r = damage.bounds().unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (0, 0, 100, 100));
        damage.begin_frame(&mut buffer, 100);
        let r = damage.bounds().unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (90, 90, 10, 10));
    }
}
