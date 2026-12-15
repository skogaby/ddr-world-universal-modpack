//! Side attribution — which player a touch acts for (`mods::touch_controls`).
//!
//! - [`attribute`] (every screen but gameplay): the touched element's own
//!   side → else the only entered human side → else the screen half
//!   (x < 640 = P1).
//! - [`swipe_side`] (gameplay): the only entered human side, else the half
//!   where the swipe started — Quick Fail reads the presser's per-player
//!   "skip results" option.
//! - [`double_tap_side`] (gameplay): the only entered human side, else P1
//!   (training mode's versus policy is "P1 governs").
//!
//! During a multiplayer-bot song both sides read as entered; the bot's
//! phantom side is never human and never returned — a touch that would
//! resolve to it resolves to nothing.
//!
//! [`admit_contact`] is the primary-contact rule: in versus one contact per
//! screen half may be active, elsewhere a second contact is ignored.
//!
//! Pure and `crate::`-free; the router fills [`SideState`] from
//! `stage_records::side_entered` and `multiplayer_bot::is_bot_side`.
//! Mounted by `scripts/validate_touch_controls.sh`.

pub const P1: usize = 0;
pub const P2: usize = 1;
/// The canvas x splitting the P1 and P2 halves.
pub const HALF_X: f32 = 640.0;

/// Who is playing, per side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideState {
    pub entered: [bool; 2],
    /// The multiplayer bot's phantom side.
    pub bot: [bool; 2],
}

impl SideState {
    pub fn is_human(&self, side: usize) -> bool {
        let entered = self.entered.get(side).copied().unwrap_or(false);
        let bot = self.bot.get(side).copied().unwrap_or(true);
        entered && !bot
    }

    /// The one side a human is playing on, when exactly one is.
    pub fn only_human(&self) -> Option<usize> {
        match (self.is_human(P1), self.is_human(P2)) {
            (true, false) => Some(P1),
            (false, true) => Some(P2),
            _ => None,
        }
    }

    /// Two human players.
    pub fn is_versus(&self) -> bool {
        self.is_human(P1) && self.is_human(P2)
    }

    fn not_bot(&self, side: usize) -> Option<usize> {
        let bot = self.bot.get(side).copied()?;
        (!bot).then_some(side)
    }
}

/// The half of the canvas `x` lies in.
pub fn half(x: f32) -> usize {
    if x < HALF_X {
        P1
    } else {
        P2
    }
}

/// The side a touch at canvas `x` on an element owned by `element_side`
/// (if any) acts for.
pub fn attribute(state: SideState, element_side: Option<usize>, x: f32) -> Option<usize> {
    if let Some(side) = element_side {
        return state.not_bot(side);
    }
    state.only_human().or_else(|| state.not_bot(half(x)))
}

/// The side a gameplay swipe that started at canvas `start_x` acts for.
pub fn swipe_side(state: SideState, start_x: f32) -> Option<usize> {
    state.only_human().or_else(|| state.not_bot(half(start_x)))
}

/// The side a gameplay double-tap acts for.
pub fn double_tap_side(state: SideState) -> Option<usize> {
    state.only_human().or_else(|| state.not_bot(P1))
}

/// Whether a new primary contact at canvas `x` may become active, given
/// which halves already hold one.
pub fn admit_contact(versus: bool, live_halves: [bool; 2], x: f32) -> bool {
    if versus {
        !live_halves.get(half(x)).copied().unwrap_or(true)
    } else {
        !live_halves.iter().any(|&live| live)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(entered: [bool; 2], bot: [bool; 2]) -> SideState {
        SideState { entered, bot }
    }

    /// Every entered / bot combination the game can show (a bot side always
    /// reads as entered).
    fn all_states() -> Vec<SideState> {
        let mut v = Vec::new();
        for e1 in [false, true] {
            for e2 in [false, true] {
                for b in [None, Some(P1), Some(P2)] {
                    let mut bot = [false; 2];
                    if let Some(s) = b {
                        if ![e1, e2][s] {
                            continue;
                        }
                        bot[s] = true;
                    }
                    v.push(state([e1, e2], bot));
                }
            }
        }
        v
    }

    #[test]
    fn halves_split_at_the_canvas_middle() {
        assert_eq!(half(0.0), P1);
        assert_eq!(half(639.9), P1);
        assert_eq!(half(640.0), P2);
        assert_eq!(half(1279.0), P2);
    }

    #[test]
    fn human_sides_exclude_the_bot() {
        let s = state([true, true], [false, true]);
        assert!(s.is_human(P1));
        assert!(!s.is_human(P2));
        assert_eq!(s.only_human(), Some(P1));
        assert!(!s.is_versus());
        assert!(state([true, true], [false, false]).is_versus());
        assert_eq!(state([false, false], [false, false]).only_human(), None);
        assert_eq!(state([true, true], [false, false]).only_human(), None);
        assert!(!s.is_human(7), "out-of-range sides are never human");
    }

    #[test]
    fn attribute_rule_table() {
        let none = state([false, false], [false, false]);
        let p1 = state([true, false], [false, false]);
        let p2 = state([false, true], [false, false]);
        let versus = state([true, true], [false, false]);
        let bot2 = state([true, true], [false, true]);
        let bot1 = state([true, true], [true, false]);
        // The element's own side wins.
        assert_eq!(attribute(p1, Some(P2), 100.0), Some(P2));
        assert_eq!(attribute(versus, Some(P1), 1000.0), Some(P1));
        // … unless it is the bot's.
        assert_eq!(attribute(bot2, Some(P2), 1000.0), None);
        // Else the only entered human side, wherever the touch lands.
        assert_eq!(attribute(p1, None, 1000.0), Some(P1));
        assert_eq!(attribute(p2, None, 100.0), Some(P2));
        assert_eq!(attribute(bot2, None, 1000.0), Some(P1));
        assert_eq!(attribute(bot1, None, 100.0), Some(P2));
        // Else the screen half.
        assert_eq!(attribute(versus, None, 100.0), Some(P1));
        assert_eq!(attribute(versus, None, 1000.0), Some(P2));
        assert_eq!(attribute(none, None, 100.0), Some(P1));
        assert_eq!(attribute(none, None, 1000.0), Some(P2));
        assert_eq!(attribute(none, Some(9), 100.0), None, "invalid side");
    }

    #[test]
    fn the_bot_side_is_never_chosen() {
        for s in all_states() {
            for element in [None, Some(P1), Some(P2)] {
                for x in [0.0, 639.0, 640.0, 1279.0] {
                    for side in [
                        attribute(s, element, x),
                        swipe_side(s, x),
                        double_tap_side(s),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        assert!(!s.bot[side], "{s:?} element {element:?} x {x} → {side}");
                    }
                }
            }
        }
    }

    #[test]
    fn gameplay_sides() {
        let versus = state([true, true], [false, false]);
        let p2 = state([false, true], [false, false]);
        let bot1 = state([true, true], [true, false]);
        assert_eq!(swipe_side(p2, 100.0), Some(P2));
        assert_eq!(swipe_side(versus, 100.0), Some(P1));
        assert_eq!(swipe_side(versus, 900.0), Some(P2));
        assert_eq!(swipe_side(bot1, 100.0), Some(P2));
        assert_eq!(double_tap_side(p2), Some(P2));
        assert_eq!(
            double_tap_side(versus),
            Some(P1),
            "training mode: P1 governs"
        );
        assert_eq!(double_tap_side(bot1), Some(P2));
        assert_eq!(
            double_tap_side(state([false, false], [false, false])),
            Some(P1)
        );
    }

    #[test]
    fn one_contact_per_half_in_versus_else_one_contact() {
        // Versus: each half admits one primary contact.
        assert!(admit_contact(true, [false, false], 100.0));
        assert!(admit_contact(true, [true, false], 900.0));
        assert!(!admit_contact(true, [true, false], 100.0));
        assert!(!admit_contact(true, [true, true], 900.0));
        // Elsewhere a second contact is ignored wherever it lands.
        assert!(admit_contact(false, [false, false], 900.0));
        assert!(!admit_contact(false, [true, false], 900.0));
        assert!(!admit_contact(false, [false, true], 100.0));
    }
}
