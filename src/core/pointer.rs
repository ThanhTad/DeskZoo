//! Turns the mouse position and button into pet interactions: press a pet to
//! hold it, move while pressed to drag it, release without moving to click it.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    /// The button went down on a pet.
    Grab { id: usize, x: f32, y: f32 },
    /// The pet is being dragged; sent every frame once the mouse moved.
    Drag { id: usize, x: f32, y: f32 },
    /// The button came up, ending the hold.
    Drop { id: usize },
    /// The button came up without the mouse having moved: a plain click.
    Click { id: usize },
}

/// How far the mouse must move, in pixels, before a press becomes a drag.
const DRAG_DISTANCE: f32 = 5.0;

#[derive(Default)]
pub struct PointerTracker {
    down: bool,
    grabbed: Option<usize>,
    start: (f32, f32),
    dragging: bool,
}

impl PointerTracker {
    /// True while a pet is held, so the overlay must keep capturing the mouse.
    pub fn busy(&self) -> bool {
        self.grabbed.is_some()
    }

    /// `hit` is the pet under the cursor, if any. Only a press that starts on a
    /// pet counts: dragging the mouse across one from elsewhere does nothing.
    pub fn update(&mut self, pos: (f32, f32), down: bool, hit: Option<usize>) -> Vec<PointerEvent> {
        let mut events = Vec::new();
        if down && !self.down {
            if let Some(id) = hit {
                self.grabbed = Some(id);
                self.start = pos;
                self.dragging = false;
                events.push(PointerEvent::Grab {
                    id,
                    x: pos.0,
                    y: pos.1,
                });
            }
        } else if down {
            if let Some(id) = self.grabbed {
                if !self.dragging
                    && (pos.0 - self.start.0).hypot(pos.1 - self.start.1) > DRAG_DISTANCE
                {
                    self.dragging = true;
                }
                if self.dragging {
                    events.push(PointerEvent::Drag {
                        id,
                        x: pos.0,
                        y: pos.1,
                    });
                }
            }
        } else if self.down {
            if let Some(id) = self.grabbed.take() {
                events.push(PointerEvent::Drop { id });
                if !self.dragging {
                    events.push(PointerEvent::Click { id });
                }
            }
            self.dragging = false;
        }
        self.down = down;
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_and_release_in_place_is_a_click() {
        let mut t = PointerTracker::default();
        assert_eq!(
            t.update((100.0, 100.0), true, Some(4)),
            [PointerEvent::Grab {
                id: 4,
                x: 100.0,
                y: 100.0
            }]
        );
        assert!(t.busy());
        assert!(
            t.update((102.0, 101.0), true, Some(4)).is_empty(),
            "within the click tolerance"
        );
        assert_eq!(
            t.update((102.0, 101.0), false, Some(4)),
            [PointerEvent::Drop { id: 4 }, PointerEvent::Click { id: 4 }]
        );
        assert!(!t.busy());
    }

    #[test]
    fn moving_while_pressed_drags_and_does_not_click() {
        let mut t = PointerTracker::default();
        t.update((0.0, 0.0), true, Some(1));
        assert_eq!(
            t.update((30.0, 0.0), true, None),
            [PointerEvent::Drag {
                id: 1,
                x: 30.0,
                y: 0.0
            }]
        );
        assert_eq!(
            t.update((60.0, 5.0), true, None),
            [PointerEvent::Drag {
                id: 1,
                x: 60.0,
                y: 5.0
            }]
        );
        assert_eq!(
            t.update((60.0, 5.0), false, None),
            [PointerEvent::Drop { id: 1 }]
        );
    }

    #[test]
    fn a_press_that_starts_elsewhere_never_grabs() {
        let mut t = PointerTracker::default();
        assert!(t.update((0.0, 0.0), true, None).is_empty());
        assert!(
            t.update((50.0, 50.0), true, Some(9)).is_empty(),
            "sliding over a pet while pressed"
        );
        assert!(t.update((50.0, 50.0), false, Some(9)).is_empty());
        assert!(!t.busy());
    }

    #[test]
    fn a_new_press_after_release_can_grab_again() {
        let mut t = PointerTracker::default();
        t.update((0.0, 0.0), true, Some(1));
        t.update((0.0, 0.0), false, Some(1));
        assert_eq!(t.update((0.0, 0.0), true, Some(2)).len(), 1);
    }
}
