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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taskbar {
    pub edge: Edge,
    /// Height (bottom/top) or width (left/right) of the bar.
    pub thickness: i32,
    pub autohide: bool,
}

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

/// The walkable area. Windows already leaves out a taskbar that stays visible,
/// but ignores one that auto-hides, so that one is cut out here.
pub fn swim_rect(monitor: Rect, work: Rect, taskbar: Option<Taskbar>) -> Rect {
    let left = work.x.max(monitor.x);
    let top = work.y.max(monitor.y);
    let right = (work.x + work.w).min(monitor.x + monitor.w);
    let bottom = (work.y + work.h).min(monitor.y + monitor.h);
    let area = if right > left && bottom > top {
        Rect {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    } else {
        monitor
    };
    match taskbar {
        Some(bar) if bar.autohide => inset(area, bar.edge, bar.thickness),
        _ => area,
    }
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
    if amount <= 0 {
        swim
    } else {
        inset(swim, edge, amount.min(limit))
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

    fn bar(edge: Edge, autohide: bool) -> Option<Taskbar> {
        Some(Taskbar {
            edge,
            thickness: 52,
            autohide,
        })
    }

    #[test]
    fn visible_taskbar_on_any_edge_is_left_out_via_the_work_area() {
        let work = Rect {
            x: 64,
            y: 0,
            w: 1856,
            h: 1080,
        };
        assert_eq!(swim_rect(MONITOR, work, bar(Edge::Left, false)), work);
        let work = Rect {
            x: 0,
            y: 40,
            w: 1920,
            h: 1040,
        };
        assert_eq!(swim_rect(MONITOR, work, bar(Edge::Top, false)), work);
    }

    #[test]
    fn hidden_taskbar_is_cut_out_on_its_own_edge() {
        let r = swim_rect(MONITOR, MONITOR, bar(Edge::Bottom, true));
        assert_eq!(
            r,
            Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1028
            }
        );
        let r = swim_rect(MONITOR, MONITOR, bar(Edge::Left, true));
        assert_eq!(
            r,
            Rect {
                x: 52,
                y: 0,
                w: 1868,
                h: 1080
            }
        );
        let r = swim_rect(MONITOR, MONITOR, bar(Edge::Right, true));
        assert_eq!(
            r,
            Rect {
                x: 0,
                y: 0,
                w: 1868,
                h: 1080
            }
        );
        let r = swim_rect(MONITOR, MONITOR, bar(Edge::Top, true));
        assert_eq!(
            r,
            Rect {
                x: 0,
                y: 52,
                w: 1920,
                h: 1028
            }
        );
    }

    #[test]
    fn bad_work_area_falls_back_to_the_monitor() {
        let off = Rect {
            x: 5000,
            y: 5000,
            w: 10,
            h: 10,
        };
        assert_eq!(swim_rect(MONITOR, off, None), MONITOR);
    }

    #[test]
    fn popup_raises_the_floor_to_its_top_and_never_past_sixty_percent() {
        let swim = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1028,
        };
        let popup = Rect {
            x: 600,
            y: 800,
            w: 300,
            h: 228,
        };
        assert_eq!(clear_popup(swim, Edge::Bottom, popup).h, 800);
        let tall = Rect {
            x: 600,
            y: 0,
            w: 300,
            h: 1028,
        };
        assert_eq!(clear_popup(swim, Edge::Bottom, tall).h, 1028 - 616);
        let beside = Rect {
            x: 0,
            y: 1040,
            w: 300,
            h: 40,
        };
        assert_eq!(
            clear_popup(swim, Edge::Bottom, beside),
            swim,
            "below the floor: no change"
        );
        let left = Rect {
            x: 52,
            y: 300,
            w: 260,
            h: 200,
        };
        let swim_left = Rect {
            x: 52,
            y: 0,
            w: 1868,
            h: 1080,
        };
        assert_eq!(clear_popup(swim_left, Edge::Left, left).x, 312);
    }
}
