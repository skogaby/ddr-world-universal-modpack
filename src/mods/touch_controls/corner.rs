//! The hot-corner long-presses (design R33, R70, R71; D17, D35, D36): a
//! contact that goes down inside a [`CORNER_PX`]×[`CORNER_PX`] corner of
//! the visible canvas and stays a still press for [`HOLD_MS`] fires once.
//! Either **upper** corner toggles the mod menu (the touch twin of the
//! pinpad 0-0-0); the **lower-left** / **lower-right** corner toggles the
//! P1 / P2 touch pad (`pad`), only where [`Zones::pads`] allows it — never
//! in gameplay, where (while `training-mode` is enabled) the router arms
//! them for the training-marker pad (`training_pad`) instead.
//!
//! The corners sit at the edges of the *visible* canvas columns
//! ([`Zones::visible_x`]): at the SD 4:3 crop only x 160..1120 reach the
//! screen, so the zones move inward with it.
//!
//! It observes every contact the router sees, in every scene, whatever
//! shapes the active controller requested. The press ends with any motion
//! (`DragStart` / `Drag` / `Swipe` / a moved contact's `Cancel`) or its end
//! (`Tap`, `DragEnd`); a `LongPress` does not end it (the router withholds
//! a pending corner contact's `LongPress` from the controllers). Consumers
//! only see a lift one lift grace later (as the Tap), so a touch lifted
//! less than one grace before the hold time still fires. One pending
//! contact per corner (the first wins), so both players can hold theirs.
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// Size of a corner square (canvas px).
pub const CORNER_PX: f32 = 64.0;
/// Hold time before the toggle (ms).
pub const HOLD_MS: u64 = 1000;
/// Canvas height.
pub const CANVAS_H: f32 = 720.0;

/// One of the four hot corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    fn slot(self) -> usize {
        match self {
            Corner::TopLeft => 0,
            Corner::TopRight => 1,
            Corner::BottomLeft => 2,
            Corner::BottomRight => 3,
        }
    }

    /// The upper corners toggle the mod menu.
    pub fn is_menu(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::TopRight)
    }

    /// The side whose touch pad a lower corner toggles.
    pub fn pad_side(self) -> Option<usize> {
        match self {
            Corner::BottomLeft => Some(0),
            Corner::BottomRight => Some(1),
            _ => None,
        }
    }
}

/// Where the corners are this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zones {
    /// The visible canvas columns `(x0, x1)`.
    pub visible_x: (f32, f32),
    /// The lower (pad) corners are armed.
    pub pads: bool,
}

impl Zones {
    /// The whole canvas, pad corners armed.
    pub const FULL: Zones = Zones {
        visible_x: (0.0, 1280.0),
        pads: true,
    };

    /// The corner `(x, y)` is in, if any.
    pub fn corner_at(&self, x: f32, y: f32) -> Option<Corner> {
        let (vx0, vx1) = self.visible_x;
        let left = x >= vx0 && x < vx0 + CORNER_PX;
        let right = x >= vx1 - CORNER_PX && x < vx1;
        let top = (0.0..CORNER_PX).contains(&y);
        let bottom = y >= CANVAS_H - CORNER_PX && y < CANVAS_H;
        let c = match (left, right, top, bottom) {
            (true, _, true, _) => Corner::TopLeft,
            (_, true, true, _) => Corner::TopRight,
            (true, _, _, true) => Corner::BottomLeft,
            (_, true, _, true) => Corner::BottomRight,
            _ => return None,
        };
        (c.is_menu() || self.pads).then_some(c)
    }
}

/// A fired corner hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub contact: u32,
    pub corner: Corner,
    /// Canvas x of the Down (for side attribution).
    pub x: f32,
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    contact: u32,
    down_ms: u64,
    x: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CornerHold {
    pending: [Option<Pending>; 4],
}

impl CornerHold {
    /// A contact went down at canvas (`x`, `y`) at `now_ms`. Only the first
    /// pending contact of each corner is tracked.
    pub fn down(&mut self, contact: u32, x: f32, y: f32, zones: &Zones, now_ms: u64) {
        let Some(corner) = zones.corner_at(x, y) else {
            return;
        };
        if let Some(slot) = self.pending.get_mut(corner.slot()) {
            if slot.is_none() {
                *slot = Some(Pending {
                    contact,
                    down_ms: now_ms,
                    x,
                });
            }
        }
    }

    /// The contact moved or ended.
    pub fn end(&mut self, contact: u32) {
        for slot in self.pending.iter_mut() {
            if slot.is_some_and(|p| p.contact == contact) {
                *slot = None;
            }
        }
    }

    /// Whether `contact` is an armed corner press.
    pub fn is_pending(&self, contact: u32) -> bool {
        self.pending
            .iter()
            .any(|p| p.is_some_and(|p| p.contact == contact))
    }

    /// Disarm the pad corners (the scene stopped allowing pads).
    pub fn disarm_pads(&mut self) {
        for c in [Corner::BottomLeft, Corner::BottomRight] {
            if let Some(slot) = self.pending.get_mut(c.slot()) {
                *slot = None;
            }
        }
    }

    /// Once per frame: the holds that have lasted [`HOLD_MS`] (each fires
    /// once), in corner order.
    pub fn poll(&mut self, now_ms: u64) -> Vec<Fired> {
        let mut out = Vec::new();
        for corner in Corner::ALL {
            let Some(slot) = self.pending.get_mut(corner.slot()) else {
                continue;
            };
            let Some(p) = *slot else {
                continue;
            };
            if now_ms.saturating_sub(p.down_ms) >= HOLD_MS {
                *slot = None;
                out.push(Fired {
                    contact: p.contact,
                    corner,
                    x: p.x,
                });
            }
        }
        out
    }

    pub fn reset(&mut self) {
        self.pending = [None; 4];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const Z: Zones = Zones::FULL;

    fn fired(contact: u32, corner: Corner, x: f32) -> Vec<Fired> {
        vec![Fired { contact, corner, x }]
    }

    #[test]
    fn fires_once_at_the_hold_time() {
        let mut c = CornerHold::default();
        c.down(7, 32.0, 32.0, &Z, 1000);
        assert!(c.is_pending(7));
        assert!(c.poll(1500).is_empty());
        assert!(c.poll(1999).is_empty());
        assert_eq!(c.poll(2000), fired(7, Corner::TopLeft, 32.0));
        assert!(c.poll(2016).is_empty());
        assert!(c.poll(9000).is_empty());
        // A late first poll still fires (frame hitch).
        c.down(8, 1.0, 1.0, &Z, 0);
        assert_eq!(c.poll(5000), fired(8, Corner::TopLeft, 1.0));
    }

    #[test]
    fn four_corners_and_edges() {
        assert_eq!(Z.corner_at(0.0, 0.0), Some(Corner::TopLeft));
        assert_eq!(Z.corner_at(63.9, 63.9), Some(Corner::TopLeft));
        assert_eq!(Z.corner_at(1216.0, 0.0), Some(Corner::TopRight));
        assert_eq!(Z.corner_at(1279.9, 63.9), Some(Corner::TopRight));
        assert_eq!(Z.corner_at(0.0, 656.0), Some(Corner::BottomLeft));
        assert_eq!(Z.corner_at(63.9, 719.9), Some(Corner::BottomLeft));
        assert_eq!(Z.corner_at(1216.0, 719.0), Some(Corner::BottomRight));
        for (x, y) in [
            (64.0, 10.0),
            (10.0, 64.0),
            (-1.0, 10.0),
            (1215.9, 10.0),
            (1280.0, 10.0),
            (10.0, 655.9),
            (10.0, 720.0),
            (640.0, 360.0),
            (640.0, 700.0),
        ] {
            assert_eq!(Z.corner_at(x, y), None, "({x}, {y})");
        }
        let mut c = CornerHold::default();
        c.down(1, 64.0, 10.0, &Z, 0);
        c.down(2, 640.0, 360.0, &Z, 0);
        assert!(c.poll(2000).is_empty());
    }

    #[test]
    fn zones_follow_the_visible_columns() {
        // SD 4:3 crop: only x 160..1120 reach the screen.
        let sd = Zones {
            visible_x: (160.0, 1120.0),
            pads: true,
        };
        assert_eq!(sd.corner_at(32.0, 32.0), None);
        assert_eq!(sd.corner_at(170.0, 10.0), Some(Corner::TopLeft));
        assert_eq!(sd.corner_at(1100.0, 10.0), Some(Corner::TopRight));
        assert_eq!(sd.corner_at(1100.0, 700.0), Some(Corner::BottomRight));
        assert_eq!(sd.corner_at(1230.0, 700.0), None);
        assert_eq!(sd.corner_at(224.0, 700.0), None);
    }

    #[test]
    fn pad_corners_only_where_allowed() {
        let no_pads = Zones {
            visible_x: (0.0, 1280.0),
            pads: false,
        };
        assert_eq!(no_pads.corner_at(10.0, 700.0), None);
        assert_eq!(no_pads.corner_at(1270.0, 700.0), None);
        assert_eq!(no_pads.corner_at(10.0, 10.0), Some(Corner::TopLeft));
        assert_eq!(no_pads.corner_at(1270.0, 10.0), Some(Corner::TopRight));
        // A pad press armed before the scene stopped allowing pads is dropped.
        let mut c = CornerHold::default();
        c.down(1, 10.0, 700.0, &Z, 0);
        c.down(2, 10.0, 10.0, &Z, 0);
        c.disarm_pads();
        assert!(!c.is_pending(1));
        assert_eq!(c.poll(1000), fired(2, Corner::TopLeft, 10.0));
    }

    #[test]
    fn corner_roles() {
        assert!(Corner::TopLeft.is_menu() && Corner::TopRight.is_menu());
        assert!(!Corner::BottomLeft.is_menu() && !Corner::BottomRight.is_menu());
        assert_eq!(Corner::BottomLeft.pad_side(), Some(0));
        assert_eq!(Corner::BottomRight.pad_side(), Some(1));
        assert_eq!(Corner::TopLeft.pad_side(), None);
        assert_eq!(Corner::TopRight.pad_side(), None);
    }

    #[test]
    fn an_ended_or_moved_press_never_fires() {
        let mut c = CornerHold::default();
        c.down(3, 10.0, 10.0, &Z, 0);
        c.end(3);
        assert!(c.poll(2000).is_empty());
        // Another contact's end leaves the armed press alone.
        c.down(4, 10.0, 710.0, &Z, 0);
        c.end(5);
        assert_eq!(c.poll(1000), fired(4, Corner::BottomLeft, 10.0));
    }

    #[test]
    fn first_contact_per_corner_wins_and_reset_disarms() {
        let mut c = CornerHold::default();
        c.down(1, 10.0, 10.0, &Z, 0);
        c.down(2, 20.0, 20.0, &Z, 500);
        assert!(!c.is_pending(2));
        // Both players hold their pad corner at once.
        c.down(3, 10.0, 700.0, &Z, 100);
        c.down(4, 1270.0, 700.0, &Z, 200);
        assert_eq!(c.poll(1000), fired(1, Corner::TopLeft, 10.0));
        assert_eq!(
            c.poll(1200),
            vec![
                Fired {
                    contact: 3,
                    corner: Corner::BottomLeft,
                    x: 10.0
                },
                Fired {
                    contact: 4,
                    corner: Corner::BottomRight,
                    x: 1270.0
                }
            ]
        );
        // After a fire a new corner press arms again.
        c.down(2, 20.0, 20.0, &Z, 1100);
        assert!(c.is_pending(2));
        c.reset();
        assert!(c.poll(5000).is_empty());
    }
}
