//! Where pets may walk: the screen minus the taskbar, and minus any taskbar
//! popup (thumbnail previews, flyouts) that is currently covering the floor.

use super::types::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

/// Which side of the monitor a taskbar rectangle sits on, judged from its
/// shape and position. Works for an auto-hide bar that is mostly off screen.
pub fn edge_of(monitor: Rect, bar: Rect) -> Edge {
    let (cx, cy) = (bar.x * 2 + bar.w, bar.y * 2 + bar.h);
    let (mx, my) = (monitor.x * 2 + monitor.w, monitor.y * 2 + monitor.h);
    if bar.w >= bar.h {
        if cy < my {
            Edge::Top
        } else {
            Edge::Bottom
        }
    } else if cx < mx {
        Edge::Left
    } else {
        Edge::Right
    }
}

/// Whether `rect` is up against the taskbar on its inner side, within `slack`
/// pixels: how a jump list, thumbnail preview or flyout is placed.
pub fn touches_bar(edge: Edge, bar: Rect, rect: Rect, slack: i32) -> bool {
    match edge {
        Edge::Bottom => (rect.y + rect.h - bar.y).abs() <= slack,
        Edge::Top => (rect.y - (bar.y + bar.h)).abs() <= slack,
        Edge::Left => (rect.x - (bar.x + bar.w)).abs() <= slack,
        Edge::Right => (rect.x + rect.w - bar.x).abs() <= slack,
    }
}

/// Anything covering less than this many pixels is ignored.
const MIN_COVER: i32 = 6;

/// Removes `amount` pixels from one side, always keeping a sliver of area.
pub fn inset(rect: Rect, edge: Edge, amount: i32) -> Rect {
    let amount = amount.max(0);
    match edge {
        Edge::Left => {
            let a = amount.min(rect.w - 1);
            Rect {
                x: rect.x + a,
                w: rect.w - a,
                ..rect
            }
        }
        Edge::Right => Rect {
            w: (rect.w - amount).max(1),
            ..rect
        },
        Edge::Top => {
            let a = amount.min(rect.h - 1);
            Rect {
                y: rect.y + a,
                h: rect.h - a,
                ..rect
            }
        }
        Edge::Bottom => Rect {
            h: (rect.h - amount).max(1),
            ..rect
        },
    }
}

/// The walkable area: the whole monitor, minus whatever the taskbar and its
/// popups cover right now. Each obstacle is the edge it sits against and its
/// current on-screen rectangle, so a hiding taskbar frees the space again.
pub fn swim_rect(monitor: Rect, obstacles: &[(Edge, Rect)]) -> Rect {
    obstacles.iter().fold(monitor, |area, (edge, rect)| {
        clear_popup(area, *edge, *rect)
    })
}

/// Moves the taskbar-side edge of `swim` so it stops at `popup`, a window that
/// has appeared next to the taskbar. At most 60% of the area is given up.
pub fn clear_popup(swim: Rect, edge: Edge, popup: Rect) -> Rect {
    let amount = match edge {
        Edge::Bottom => swim.y + swim.h - popup.y,
        Edge::Top => popup.y + popup.h - swim.y,
        Edge::Left => popup.x + popup.w - swim.x,
        Edge::Right => swim.x + swim.w - popup.x,
    };
    let limit = match edge {
        Edge::Bottom | Edge::Top => swim.h * 6 / 10,
        Edge::Left | Edge::Right => swim.w * 6 / 10,
    };
    // A few pixels is the sliver a hidden auto-hide taskbar leaves behind.
    if amount <= MIN_COVER {
        swim
    } else {
        inset(swim, edge, amount.min(limit))
    }
}

/// Moves each edge of `current` toward `target` at a limited speed, so the
/// walkable area follows a sliding taskbar smoothly. Edges are
/// `[left, top, right, bottom]`; an edge moving inward (the area shrinking)
/// uses `shrink`, one moving outward uses `grow`, both in pixels per second.
pub fn ease_edges(
    current: [f32; 4],
    target: [f32; 4],
    dt: f32,
    shrink: f32,
    grow: f32,
) -> [f32; 4] {
    let mut out = current;
    for (i, edge) in out.iter_mut().enumerate() {
        let inward = if i < 2 {
            target[i] > *edge
        } else {
            target[i] < *edge
        };
        let speed = if inward { shrink } else { grow };
        let step = (speed * dt.max(0.0)).max(0.0);
        *edge += (target[i] - *edge).clamp(-step, step);
    }
    out
}

pub fn edges_of(rect: Rect) -> [f32; 4] {
    [
        rect.x as f32,
        rect.y as f32,
        (rect.x + rect.w) as f32,
        (rect.y + rect.h) as f32,
    ]
}

pub fn rect_of(edges: [f32; 4]) -> Rect {
    let x = edges[0].round() as i32;
    let y = edges[1].round() as i32;
    Rect {
        x,
        y,
        w: (edges[2].round() as i32 - x).max(1),
        h: (edges[3].round() as i32 - y).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };

    #[test]
    fn taskbar_edge_is_read_from_its_shape_even_when_hidden() {
        let bar = |x, y, w, h| Rect { x, y, w, h };
        assert_eq!(edge_of(MONITOR, bar(0, 1028, 1920, 52)), Edge::Bottom);
        assert_eq!(
            edge_of(MONITOR, bar(0, 1078, 1920, 52)),
            Edge::Bottom,
            "hidden"
        );
        assert_eq!(edge_of(MONITOR, bar(0, 0, 1920, 52)), Edge::Top);
        assert_eq!(edge_of(MONITOR, bar(0, -50, 1920, 52)), Edge::Top, "hidden");
        assert_eq!(edge_of(MONITOR, bar(0, 0, 64, 1080)), Edge::Left);
        assert_eq!(edge_of(MONITOR, bar(1856, 0, 64, 1080)), Edge::Right);
    }

    #[test]
    fn popups_are_recognised_by_sitting_against_the_taskbar() {
        let bottom = Rect {
            x: 0,
            y: 1028,
            w: 1920,
            h: 52,
        };
        let jump_list = Rect {
            x: 48,
            y: 560,
            w: 320,
            h: 466,
        };
        assert!(touches_bar(Edge::Bottom, bottom, jump_list, 24));
        let ordinary = Rect {
            x: 300,
            y: 100,
            w: 800,
            h: 600,
        };
        assert!(!touches_bar(Edge::Bottom, bottom, ordinary, 24));
        let left = Rect {
            x: 0,
            y: 0,
            w: 64,
            h: 1080,
        };
        assert!(touches_bar(
            Edge::Left,
            left,
            Rect {
                x: 66,
                y: 400,
                w: 300,
                h: 200
            },
            24
        ));
    }

    #[test]
    fn no_obstacle_means_the_whole_monitor() {
        assert_eq!(swim_rect(MONITOR, &[]), MONITOR);
    }

    #[test]
    fn a_visible_taskbar_pushes_the_edge_it_sits_on() {
        let cases = [
            (
                Edge::Bottom,
                Rect {
                    x: 0,
                    y: 1028,
                    w: 1920,
                    h: 52,
                },
                Rect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1028,
                },
            ),
            (
                Edge::Top,
                Rect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 52,
                },
                Rect {
                    x: 0,
                    y: 52,
                    w: 1920,
                    h: 1028,
                },
            ),
            (
                Edge::Left,
                Rect {
                    x: 0,
                    y: 0,
                    w: 64,
                    h: 1080,
                },
                Rect {
                    x: 64,
                    y: 0,
                    w: 1856,
                    h: 1080,
                },
            ),
            (
                Edge::Right,
                Rect {
                    x: 1856,
                    y: 0,
                    w: 64,
                    h: 1080,
                },
                Rect {
                    x: 0,
                    y: 0,
                    w: 1856,
                    h: 1080,
                },
            ),
        ];
        for (edge, taskbar, expected) in cases {
            assert_eq!(swim_rect(MONITOR, &[(edge, taskbar)]), expected, "{edge:?}");
        }
    }

    #[test]
    fn a_hidden_taskbar_gives_the_space_back_and_sliding_in_pushes_gradually() {
        let at = |y| {
            (
                Edge::Bottom,
                Rect {
                    x: 0,
                    y,
                    w: 1920,
                    h: 52,
                },
            )
        };
        assert_eq!(swim_rect(MONITOR, &[at(1078)]), MONITOR, "2 px sliver");
        assert_eq!(swim_rect(MONITOR, &[at(1100)]), MONITOR, "fully off screen");
        assert_eq!(swim_rect(MONITOR, &[at(1060)]).h, 1060, "half way in");
        assert_eq!(swim_rect(MONITOR, &[at(1028)]).h, 1028, "fully in");
    }

    #[test]
    fn easing_is_fast_inward_slow_outward_and_never_overshoots() {
        let full = [0.0, 0.0, 1920.0, 1080.0];
        let up = [0.0, 0.0, 1920.0, 1028.0];
        let squeezed = ease_edges(full, up, 0.05, 700.0, 250.0);
        assert_eq!(squeezed[3], 1045.0, "bottom edge rises 35 px in 50 ms");
        let settled = ease_edges(squeezed, up, 1.0, 700.0, 250.0);
        assert_eq!(settled, up);
        let back = ease_edges(up, full, 0.1, 700.0, 250.0);
        assert_eq!(back[3], 1053.0, "growing back is slower: 25 px in 100 ms");
        assert_eq!(rect_of(edges_of(MONITOR)), MONITOR);
    }

    #[test]
    fn popup_stacks_on_top_of_the_taskbar_and_is_capped() {
        let bar = (
            Edge::Bottom,
            Rect {
                x: 0,
                y: 1028,
                w: 1920,
                h: 52,
            },
        );
        let popup = (
            Edge::Bottom,
            Rect {
                x: 600,
                y: 800,
                w: 300,
                h: 228,
            },
        );
        assert_eq!(swim_rect(MONITOR, &[bar, popup]).h, 800);
        let tall = (
            Edge::Bottom,
            Rect {
                x: 600,
                y: 0,
                w: 300,
                h: 1028,
            },
        );
        assert_eq!(swim_rect(MONITOR, &[tall]).h, 1080 - 648);
        let low = (
            Edge::Bottom,
            Rect {
                x: 0,
                y: 1040,
                w: 300,
                h: 40,
            },
        );
        assert_eq!(
            swim_rect(MONITOR, &[bar, low]).h,
            1028,
            "below the floor: no change"
        );
    }
}
