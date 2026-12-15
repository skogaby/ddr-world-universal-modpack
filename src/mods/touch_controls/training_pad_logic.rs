//! The training-marker pad, pure part (sweep G-P1-10): while
//! `training-mode` is enabled, a lower hot corner held in canonical
//! GAMEPLAY (28; matching gameplay 52 stays excluded) toggles a 3-key pad
//! beside it — A (pinpad 4), RESET (5), B (6), Training Mode's marker keys.
//!
//! **Layout.** One column of small keys (A on top, B at the bottom) on the
//! visible canvas edge of the corner's side, just above the corner square,
//! away from the lanes.
//!
//! **Show / hide.** Per corner (0 = lower-left, 1 = lower-right): a toggle
//! shows the pad for the presser — the only entered human side, else the
//! corner's side (never the multiplayer bot's phantom side; no presser =
//! stays hidden) — or hides a shown one. Everything is forgotten whenever
//! the pad is not allowed (another scene, training disabled, the mod menu
//! or operator menu open), so a scene exit hides it. A pad whose presser
//! became the bot side hides.
//!
//! The marker keys' own gates stay Training Mode's (in-song only, loop
//! latched or a one-per-song hint toast; score taint is its own).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::attribution::{self, SideState};
use super::widgets_logic::Rect;

/// Canonical GAMEPLAY.
pub const GAMEPLAY: i32 = 28;
/// Widget ids: `ID_BASE + corner * 0x10 + key index`.
pub const ID_BASE: u32 = 0x5000;
pub const KEY_W: f32 = 72.0;
pub const KEY_H: f32 = 44.0;
pub const GAP: f32 = 6.0;
/// Distance from the visible canvas edge.
pub const EDGE_MARGIN: f32 = 4.0;
/// The column's bottom sits this far above the canvas bottom (the 64 px
/// corner square + 8).
pub const CORNER_CLEARANCE: f32 = 64.0 + 8.0;
pub const CANVAS_H: f32 = 720.0;

/// A training pad key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainingKey {
    A,
    Reset,
    B,
}

impl TrainingKey {
    /// Top to bottom.
    pub const ALL: [TrainingKey; 3] = [TrainingKey::A, TrainingKey::Reset, TrainingKey::B];

    fn index(self) -> u32 {
        match self {
            TrainingKey::A => 0,
            TrainingKey::Reset => 1,
            TrainingKey::B => 2,
        }
    }

    /// Training Mode's pinpad key.
    pub fn pinpad(self) -> usize {
        match self {
            TrainingKey::A => 4,
            TrainingKey::Reset => 5,
            TrainingKey::B => 6,
        }
    }
}

pub fn widget_id(corner: usize, key: TrainingKey) -> u32 {
    ID_BASE + (corner.min(1) as u32) * 0x10 + key.index()
}

/// The corner and key of a training pad widget id.
pub fn decode_id(id: u32) -> Option<(usize, TrainingKey)> {
    let rel = id.checked_sub(ID_BASE)?;
    let corner = (rel / 0x10) as usize;
    if corner > 1 {
        return None;
    }
    let key = *TrainingKey::ALL.get((rel % 0x10) as usize)?;
    Some((corner, key))
}

/// May the training pad (and its lower corners) act on `scene`?
pub fn allowed(scene: Option<i32>, training: bool) -> bool {
    training && scene == Some(GAMEPLAY)
}

/// The keys of `corner`'s pad, top to bottom, for the visible canvas
/// columns `visible_x`.
pub fn layout(corner: usize, visible_x: (f32, f32)) -> [(TrainingKey, Rect); 3] {
    let x0 = if corner == 0 {
        visible_x.0 + EDGE_MARGIN
    } else {
        visible_x.1 - EDGE_MARGIN - KEY_W
    };
    let top = CANVAS_H - CORNER_CLEARANCE - 3.0 * KEY_H - 2.0 * GAP;
    TrainingKey::ALL.map(|k| {
        let y0 = top + k.index() as f32 * (KEY_H + GAP);
        (k, (x0, y0, x0 + KEY_W, y0 + KEY_H))
    })
}

/// Both corners' pads: the presser of each shown one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrainingPadState {
    shown: [Option<usize>; 2],
}

impl TrainingPadState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply this frame's facts; returns each corner's presser while shown.
    pub fn update(&mut self, allowed: bool, sides: SideState) -> [Option<usize>; 2] {
        if !allowed {
            self.shown = [None; 2];
        }
        for s in self.shown.iter_mut() {
            if s.is_some_and(|side| sides.bot.get(side).copied().unwrap_or(true)) {
                *s = None;
            }
        }
        self.shown
    }

    /// `corner`'s hot corner fired: hide a shown pad, show a hidden one.
    /// Returns whether it is shown now.
    pub fn toggle(&mut self, corner: usize, allowed: bool, sides: SideState) -> bool {
        let Some(slot) = self.shown.get_mut(corner) else {
            return false;
        };
        if !allowed {
            *slot = None;
            return false;
        }
        if slot.is_some() {
            *slot = None;
            return false;
        }
        let x = if corner == 0 {
            0.0
        } else {
            attribution::HALF_X
        };
        *slot = attribution::swipe_side(sides, x);
        slot.is_some()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::super::attribution::{P1, P2};
    use super::*;

    fn sides(entered: [bool; 2], bot: [bool; 2]) -> SideState {
        SideState { entered, bot }
    }

    #[test]
    fn keys_are_training_modes_marker_keys() {
        assert_eq!(TrainingKey::A.pinpad(), 4);
        assert_eq!(TrainingKey::Reset.pinpad(), 5);
        assert_eq!(TrainingKey::B.pinpad(), 6);
    }

    #[test]
    fn ids_round_trip_and_stay_apart() {
        for corner in 0..2 {
            for k in TrainingKey::ALL {
                assert_eq!(decode_id(widget_id(corner, k)), Some((corner, k)));
            }
        }
        assert_eq!(decode_id(ID_BASE - 1), None);
        assert_eq!(decode_id(ID_BASE + 3), None);
        assert_eq!(decode_id(ID_BASE + 0x20), None);
        // Clear of the touch pad (0x1000..), payment (0x2000..), operator
        // (0x3000..) and BACK (0x4000) ids.
        for id in [0x1000, 0x1104, 0x2000, 0x3000, 0x4000, 1] {
            assert_eq!(decode_id(id), None, "{id:#x}");
        }
    }

    #[test]
    fn gameplay_with_training_only() {
        assert!(allowed(Some(GAMEPLAY), true));
        assert!(!allowed(Some(GAMEPLAY), false));
        for scene in [None, Some(27), Some(29), Some(30), Some(52), Some(25)] {
            assert!(!allowed(scene, true), "{scene:?}");
        }
    }

    #[test]
    fn layout_is_a_small_column_above_the_corner() {
        for visible in [(0.0, 1280.0), (160.0, 1120.0)] {
            for corner in 0..2 {
                let l = layout(corner, visible);
                assert_eq!(l.map(|(k, _)| k), TrainingKey::ALL);
                for (i, (_, r)) in l.iter().enumerate() {
                    // On the visible columns, at the corner's edge.
                    assert!(r.0 >= visible.0 && r.2 <= visible.1, "{r:?}");
                    if corner == 0 {
                        assert!(r.2 <= visible.0 + 64.0 + 16.0, "{r:?}");
                    } else {
                        assert!(r.0 >= visible.1 - 64.0 - 16.0, "{r:?}");
                    }
                    // Above the corner square, below the upper corners.
                    assert!(r.3 <= CANVAS_H - 64.0 && r.1 >= 64.0, "{r:?}");
                    assert!(r.2 - r.0 <= 80.0 && r.3 - r.1 <= 48.0, "small: {r:?}");
                    if let Some((_, below)) = l.get(i + 1) {
                        assert!(r.3 < below.1, "A over RESET over B");
                    }
                }
            }
        }
    }

    #[test]
    fn toggle_shows_for_the_presser() {
        let p1 = sides([true, false], [false; 2]);
        let mut s = TrainingPadState::new();
        assert_eq!(s.update(true, p1), [None, None]);
        // Single player: either corner presses for the only human side.
        assert!(s.toggle(1, true, p1));
        assert_eq!(s.update(true, p1), [None, Some(P1)]);
        assert!(s.toggle(0, true, p1));
        assert_eq!(s.update(true, p1), [Some(P1), Some(P1)]);
        assert!(!s.toggle(1, true, p1));
        assert_eq!(s.update(true, p1), [Some(P1), None]);
        // Versus: the corner's side.
        let versus = sides([true, true], [false; 2]);
        let mut v = TrainingPadState::new();
        v.toggle(0, true, versus);
        v.toggle(1, true, versus);
        assert_eq!(v.update(true, versus), [Some(P1), Some(P2)]);
        // The bot's corner never shows a pad; a bot presser hides.
        let p1_vs_bot = sides([true, true], [false, true]);
        let mut b = TrainingPadState::new();
        assert!(b.toggle(1, true, p1_vs_bot), "the only human side presses");
        assert_eq!(b.update(true, p1_vs_bot), [None, Some(P1)]);
        let mut b = TrainingPadState::new();
        b.toggle(1, true, versus);
        assert_eq!(b.update(true, p1_vs_bot), [None, None]);
        // Bad corner.
        assert!(!s.toggle(2, true, p1));
    }

    #[test]
    fn hidden_whenever_not_allowed() {
        let p1 = sides([true, false], [false; 2]);
        let mut s = TrainingPadState::new();
        assert!(!s.toggle(0, false, p1));
        assert_eq!(s.update(true, p1), [None, None]);
        s.toggle(0, true, p1);
        assert_eq!(s.update(true, p1), [Some(P1), None]);
        // Scene exit / training off / a menu: forgotten, not just hidden.
        assert_eq!(s.update(false, p1), [None, None]);
        assert_eq!(s.update(true, p1), [None, None]);
        s.toggle(0, true, p1);
        s.reset();
        assert_eq!(s.update(true, p1), [None, None]);
    }
}
