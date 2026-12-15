//! Song-select windows other than the wheel (design R25–R27, R44) — the
//! part of `song_select.rs` that needs no game memory.
//!
//! - **Clip names** ([`difficulty_slot_path`], [`difficulty_current_path`],
//!   [`tenkey_path`]): the AFP clips the difficulty window and the side
//!   panels' ten-key legend are drawn with (no Component geometry exists
//!   for either; research B §3.2, §6).
//! - **Difficulty window** ([`DifficultyTargets`]): a tap on a player's
//!   slot moves that player there with UP/DOWN; a tap on the player's
//!   current slot readies them (START). The current slot comes from the
//!   game's own drawing (the slot whose `current_ef` marker is shown — the
//!   panel shows it only on the selected slot while the player is on the
//!   difficulty list, not the option row), so every action is planned from
//!   what the screen shows *now*: the controller asks [`DifficultyTargets::
//!   next`] once per frame and gets at most one action — the remaining
//!   UP/DOWN steps, or the LEFT/RIGHT that brings a player on the option row
//!   back to the list (P1 RIGHT, P2 LEFT) — spaced [`SETTLE_MS`] after the
//!   previous one went through, so a press the panel swallowed (its 0.3 s
//!   start-up, a coupled-sides step) is simply planned again. Bounded by
//!   [`MAX_ACTIONS`] and [`TARGET_DEADLINE_MS`]. The commit rule is the
//!   shared one (`focus.rs`): tapping the slot a tap is still moving to
//!   (or did < 400 ms ago) readies once it is reached. Ready STARTs of one
//!   side are ≥ [`READY_INTERVAL_MS`] apart.
//! - **Ten-key legend / slots** ([`area_hit`]): the first visible clip
//!   rectangle under the tap, with its owning side.
//! - **Folder window**: cards reuse `song_select_logic::WheelTaps`
//!   (`plan_in(Window::Folder, …)`), hit-tested on
//!   [`folder_card_hit_rect`] (the Component rect runs ≈ 40 px past the
//!   drawn card); while the confirmation frame is armed it is modal and
//!   [`frame_action`] maps tap / swipe to START / LEFT / RIGHT.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

use super::super::focus::{FocusTracker, ItemTap, TapIntent, PENDING_COMMIT_MS};
use super::wheel_math::{plan_step, RowItem};

/// Difficulty slots per player.
pub const DIFFICULTY_SLOTS: usize = 5;
/// Ten-key legend keys per side ("0".."9", "00").
pub const TENKEY_KEYS: usize = 11;
/// Wait after the previous action went through before re-planning (the
/// panel redraws its marker on its next update).
pub const SETTLE_MS: u64 = 120;
/// Actions one target may take.
pub const MAX_ACTIONS: u32 = 6;
/// A target not reached by then is dropped.
pub const TARGET_DEADLINE_MS: u64 = 3000;
/// Minimum time between two ready STARTs of one side.
pub const READY_INTERVAL_MS: u64 = 1000;
/// The drawn part of a folder card: the top 200 of its 242 px rect.
pub const FOLDER_CARD_ART_FRACTION: f64 = 200.0 / 242.0;

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

/// `difficulty<p>p_usr/dif<NN>_usr` for side `side` (0/1), slot `slot`.
pub fn difficulty_slot_path(side: usize, slot: usize) -> Option<String> {
    (side < 2 && slot < DIFFICULTY_SLOTS)
        .then(|| format!("difficulty{}p_usr/dif{:02}_usr", side + 1, slot + 1))
}

/// The slot's drawn card (its `base_usr` background) — the tap target.
pub fn difficulty_card_path(side: usize, slot: usize) -> Option<String> {
    difficulty_slot_path(side, slot).map(|p| format!("{p}/base_usr"))
}

/// The slot's "current" marker (shown on the selected slot while the
/// player is on the difficulty list).
pub fn difficulty_current_path(side: usize, slot: usize) -> Option<String> {
    difficulty_slot_path(side, slot).map(|p| format!("{p}/current_ef1_usr"))
}

/// The legend key names in key-index order (pinpad 10 = "00").
const TENKEY_NAMES: [&str; TENKEY_KEYS] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "00"];

/// `side_<p>p_usr/tenkey<p>p_usr/tenkey<name>_usr`.
pub fn tenkey_path(side: usize, key: usize) -> Option<String> {
    if side >= 2 {
        return None;
    }
    let name = TENKEY_NAMES.get(key)?;
    let n = side + 1;
    Some(format!("side_{n}p_usr/tenkey{n}p_usr/tenkey{name}_usr"))
}

/// The first `(side, index, rect)` whose rectangle holds `at`.
pub fn area_hit(areas: &[(usize, usize, Area)], at: (f64, f64)) -> Option<(usize, usize, Area)> {
    areas.iter().find(|(_, _, r)| contains(*r, at)).copied()
}

/// `side`'s list: the union of its drawn slot rectangles (drags and the
/// mouse wheel over it move that side, D34).
pub fn side_list_area(slots: &[(usize, usize, Area)], side: usize) -> Option<Area> {
    slots
        .iter()
        .filter(|(s, _, r)| {
            *s == side && r.0.is_finite() && r.1.is_finite() && r.2.is_finite() && r.3.is_finite()
        })
        .map(|(_, _, r)| *r)
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// The slot one step from `side`'s slot `from` in `dir` (+1 = the slot
/// drawn below), by the drawn geometry, and the slot pitch (|Δtop|);
/// `None` past either end of the list (D34: motion is clamped to it).
pub fn slot_step(
    slots: &[(usize, usize, Area)],
    side: usize,
    from: usize,
    dir: i32,
) -> Option<(usize, f64)> {
    let items: Vec<RowItem> = slots
        .iter()
        .filter(|(s, _, _)| *s == side)
        .map(|(_, slot, rect)| RowItem {
            index: *slot,
            rect: *rect,
            selectable: true,
        })
        .collect();
    plan_step(&items, from, dir).map(|s| (s.index, s.pitch))
}

/// A folder card's tappable rectangle: its Component rect cut to the
/// drawn card.
pub fn folder_card_hit_rect(r: Area) -> Area {
    let h = (r.3 - r.1).max(0.0);
    (r.0, r.1, r.2, r.1 + h * FOLDER_CARD_ART_FRACTION)
}

/// A menu button, as the controller maps it to the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    Start,
    Up,
    Down,
    Left,
    Right,
}

/// A gesture on the armed folder confirmation frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameGesture {
    Tap,
    SwipeLeft,
    SwipeRight,
    SwipeUp,
    SwipeDown,
}

/// The frame's button for a gesture: tap = START (confirm the shown
/// choice), horizontal swipes = LEFT / RIGHT (choose), vertical = none.
pub fn frame_action(g: FrameGesture) -> Option<Btn> {
    match g {
        FrameGesture::Tap => Some(Btn::Start),
        FrameGesture::SwipeLeft => Some(Btn::Left),
        FrameGesture::SwipeRight => Some(Btn::Right),
        FrameGesture::SwipeUp | FrameGesture::SwipeDown => None,
    }
}

/// UP / DOWN presses from slot `cur` to `target` (`None` when there).
/// Slot order is the list order: UP = the previous slot.
pub fn steps_to(cur: usize, target: usize) -> Option<(Btn, u32)> {
    match target.cmp(&cur) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some((Btn::Down, (target - cur) as u32)),
        std::cmp::Ordering::Less => Some((Btn::Up, (cur - target) as u32)),
    }
}

/// The button that brings `side` from the option row back to the list
/// (the panel mirrors LEFT/RIGHT for P2).
pub fn to_list_button(side: usize) -> Btn {
    if side == 1 {
        Btn::Left
    } else {
        Btn::Right
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifIgnore {
    /// No side to act for.
    NoSide,
    /// That side readied less than [`READY_INTERVAL_MS`] ago.
    ReadyTooSoon,
}

/// What a tap on a difficulty slot does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifTapPlan {
    Ignore(DifIgnore),
    /// START for the side now.
    Ready,
    /// The side moves toward the slot ([`DifficultyTargets::next`]).
    Move,
    /// The slot is being moved to; the side readies once there.
    ReadyWhenThere,
}

/// One action [`DifficultyTargets::next`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DifStep {
    /// `count` presses of `button`.
    Press { button: Btn, count: u32 },
    /// The target slot is current (nothing to press).
    Reached,
    /// The target was dropped (deadline / attempts).
    GaveUp,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    slot: usize,
    ready_when_there: bool,
    started_ms: u64,
    /// When the previous action went through (its presses finished).
    settled_from_ms: Option<u64>,
    /// An action is still being pressed.
    in_flight: bool,
    actions: u32,
}

/// Where the slot a tap is moving to was drawn when it was tapped: the
/// list scrolls under the finger as the player steps, so a quick second
/// tap at the same place means that slot (the wheel's spot rule).
#[derive(Clone, Copy, Debug)]
struct Spot {
    slot: usize,
    rect: Area,
    /// `None` while moving; then [`PENDING_COMMIT_MS`] after arrival.
    until_ms: Option<u64>,
}

/// Per-side difficulty taps and targets (see the module doc).
#[derive(Clone, Copy, Debug, Default)]
pub struct DifficultyTargets {
    focus: [FocusTracker<usize>; 2],
    targets: [Option<Target>; 2],
    spots: [Option<Spot>; 2],
    last_ready_ms: [Option<u64>; 2],
}

impl DifficultyTargets {
    pub const fn new() -> Self {
        Self {
            focus: [FocusTracker::new(), FocusTracker::new()],
            targets: [None, None],
            spots: [None, None],
            last_ready_ms: [None, None],
        }
    }

    /// A tap at `at` on `side`'s slot `slot` drawn at `rect`, with the
    /// spot rule: inside the rectangle the side's pending slot had when it
    /// was tapped (while moving there, or < 400 ms after arriving) it is a
    /// tap on that slot.
    #[allow(clippy::too_many_arguments)]
    pub fn tap_at(
        &mut self,
        side: usize,
        slot: usize,
        rect: Area,
        at: (f64, f64),
        cur: Option<usize>,
        down_ms: u64,
        now_ms: u64,
    ) -> (usize, DifTapPlan) {
        let pending = self.focus.get(side).and_then(|f| f.pending());
        let spot = self.spots.get(side).copied().flatten().filter(|s| {
            pending == Some(s.slot)
                && contains(s.rect, at)
                && s.until_ms.map_or(true, |u| now_ms < u)
        });
        let (slot, rect) = spot.map_or((slot, rect), |s| (s.slot, s.rect));
        let plan = self.tap(side, slot, cur, down_ms, now_ms);
        if let Some(sp) = self.spots.get_mut(side) {
            *sp = match plan {
                DifTapPlan::Move => Some(Spot {
                    slot,
                    rect,
                    until_ms: None,
                }),
                DifTapPlan::ReadyWhenThere => *sp,
                _ => None,
            };
        }
        (slot, plan)
    }

    /// A tap on `side`'s slot `slot`; `cur` = the side's current slot as
    /// drawn (`None` = not on the list row / unknown).
    pub fn tap(
        &mut self,
        side: usize,
        slot: usize,
        cur: Option<usize>,
        down_ms: u64,
        now_ms: u64,
    ) -> DifTapPlan {
        let Some(focus) = self.focus.get_mut(side) else {
            return DifTapPlan::Ignore(DifIgnore::NoSide);
        };
        let intent = focus.on_tap(
            ItemTap {
                item: slot,
                is_current: cur == Some(slot),
                money: false,
                down_ms,
            },
            now_ms,
        );
        let target = self.targets.get_mut(side).and_then(|t| t.as_mut());
        if intent == TapIntent::Commit {
            if let Some(t) = target.filter(|t| t.slot == slot && cur != Some(slot)) {
                t.ready_when_there = true;
                return DifTapPlan::ReadyWhenThere;
            }
            if let Some(t) = self.targets.get_mut(side) {
                *t = None;
            }
            return self.ready(side, now_ms);
        }
        if let Some(t) = self.targets.get_mut(side) {
            *t = Some(Target {
                slot,
                ready_when_there: false,
                started_ms: now_ms,
                settled_from_ms: None,
                in_flight: false,
                actions: 0,
            });
        }
        DifTapPlan::Move
    }

    fn ready(&mut self, side: usize, now_ms: u64) -> DifTapPlan {
        let Some(last) = self.last_ready_ms.get_mut(side) else {
            return DifTapPlan::Ignore(DifIgnore::NoSide);
        };
        if last.is_some_and(|t| now_ms.saturating_sub(t) < READY_INTERVAL_MS) {
            return DifTapPlan::Ignore(DifIgnore::ReadyTooSoon);
        }
        *last = Some(now_ms);
        DifTapPlan::Ready
    }

    /// A drag / flick / wheel step (D34): move `side` toward `slot` with
    /// the same step-and-verify pacing as a tap, never readying there. A
    /// target already being pressed toward keeps its in-flight state and is
    /// re-aimed; the tap focus is dropped (the next tap selects).
    pub fn move_to(&mut self, side: usize, slot: usize, now_ms: u64) {
        let Some(t) = self.targets.get_mut(side) else {
            return;
        };
        let (in_flight, settled_from_ms) =
            t.map_or((false, None), |t| (t.in_flight, t.settled_from_ms));
        *t = Some(Target {
            slot,
            ready_when_there: false,
            started_ms: now_ms,
            settled_from_ms,
            in_flight,
            actions: 0,
        });
        if let Some(sp) = self.spots.get_mut(side) {
            *sp = None;
        }
        if let Some(f) = self.focus.get_mut(side) {
            f.clear();
        }
    }

    /// The slot `side` is moving to.
    pub fn target_slot(&self, side: usize) -> Option<usize> {
        self.targets.get(side).copied().flatten().map(|t| t.slot)
    }

    /// Whether `side` has a target.
    pub fn moving(&self, side: usize) -> bool {
        self.targets.get(side).is_some_and(|t| t.is_some())
    }

    /// The target's ready-when-there START is due (reported once, with
    /// the ready lockout applied).
    fn reached(&mut self, side: usize, now_ms: u64) -> (DifStep, bool) {
        let t = self.targets.get_mut(side).and_then(|t| t.take());
        if let Some(Some(sp)) = self.spots.get_mut(side) {
            sp.until_ms = Some(now_ms.saturating_add(PENDING_COMMIT_MS));
        }
        if let (Some(t), Some(f)) = (t, self.focus.get_mut(side)) {
            f.focus_applied(t.slot, now_ms);
            if t.ready_when_there {
                f.clear();
                if let Some(sp) = self.spots.get_mut(side) {
                    *sp = None;
                }
                return (
                    DifStep::Reached,
                    self.ready(side, now_ms) == DifTapPlan::Ready,
                );
            }
        }
        (DifStep::Reached, false)
    }

    /// At most one action for `side` this frame. `cur` = its current
    /// slot as drawn; `idle` = no press of this side is held or queued.
    /// Returns the step and whether a ready START is due with it.
    pub fn next(
        &mut self,
        side: usize,
        cur: Option<usize>,
        idle: bool,
        now_ms: u64,
    ) -> Option<(DifStep, bool)> {
        let t = self.targets.get_mut(side)?.as_mut()?;
        if t.in_flight {
            if !idle {
                return None;
            }
            t.in_flight = false;
            t.settled_from_ms = Some(now_ms);
        }
        if cur == Some(t.slot) && idle {
            return Some(self.reached(side, now_ms));
        }
        let expired = now_ms.saturating_sub(t.started_ms) >= TARGET_DEADLINE_MS;
        if expired || t.actions >= MAX_ACTIONS {
            if let Some(slot) = self.targets.get_mut(side) {
                *slot = None;
            }
            if let Some(f) = self.focus.get_mut(side) {
                f.clear();
            }
            if let Some(sp) = self.spots.get_mut(side) {
                *sp = None;
            }
            return Some((DifStep::GaveUp, false));
        }
        if !idle
            || t.settled_from_ms
                .is_some_and(|s| now_ms.saturating_sub(s) < SETTLE_MS)
        {
            return None;
        }
        let (button, count) = match cur {
            Some(c) => steps_to(c, t.slot)?,
            None => (to_list_button(side), 1),
        };
        t.actions += 1;
        t.in_flight = true;
        Some((DifStep::Press { button, count }, false))
    }

    /// The press of the last action was refused: forget the target.
    pub fn drop_target(&mut self, side: usize) {
        if let Some(t) = self.targets.get_mut(side) {
            *t = None;
        }
        if let Some(sp) = self.spots.get_mut(side) {
            *sp = None;
        }
        if let Some(f) = self.focus.get_mut(side) {
            f.clear();
        }
    }

    /// Drop everything (window change, scene change).
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_names() {
        assert_eq!(
            difficulty_slot_path(0, 0).as_deref(),
            Some("difficulty1p_usr/dif01_usr")
        );
        assert_eq!(
            difficulty_slot_path(1, 4).as_deref(),
            Some("difficulty2p_usr/dif05_usr")
        );
        assert_eq!(difficulty_slot_path(0, 5), None);
        assert_eq!(difficulty_slot_path(2, 0), None);
        assert_eq!(
            difficulty_card_path(0, 3).as_deref(),
            Some("difficulty1p_usr/dif04_usr/base_usr")
        );
        assert_eq!(difficulty_card_path(1, 5), None);
        assert_eq!(
            difficulty_current_path(1, 2).as_deref(),
            Some("difficulty2p_usr/dif03_usr/current_ef1_usr")
        );
        assert_eq!(
            tenkey_path(0, 6).as_deref(),
            Some("side_1p_usr/tenkey1p_usr/tenkey6_usr")
        );
        assert_eq!(
            tenkey_path(1, 10).as_deref(),
            Some("side_2p_usr/tenkey2p_usr/tenkey00_usr")
        );
        assert_eq!(
            tenkey_path(1, 0).as_deref(),
            Some("side_2p_usr/tenkey2p_usr/tenkey0_usr")
        );
        assert_eq!(tenkey_path(0, 11), None);
        assert_eq!(tenkey_path(2, 1), None);
    }

    #[test]
    fn steps_in_list_order() {
        assert_eq!(steps_to(1, 3), Some((Btn::Down, 2)));
        assert_eq!(steps_to(4, 0), Some((Btn::Up, 4)));
        assert_eq!(steps_to(2, 2), None);
        assert_eq!(to_list_button(0), Btn::Right);
        assert_eq!(to_list_button(1), Btn::Left);
    }

    #[test]
    fn hits_carry_their_owner() {
        let areas = [
            (0, 6, (100.0, 500.0, 140.0, 540.0)),
            (1, 6, (1140.0, 500.0, 1180.0, 540.0)),
        ];
        assert_eq!(
            area_hit(&areas, (120.0, 520.0)).map(|h| (h.0, h.1)),
            Some((0, 6))
        );
        assert_eq!(area_hit(&areas, (1150.0, 539.0)), Some(areas[1]));
        assert_eq!(area_hit(&areas, (1180.0, 520.0)), None);
        assert_eq!(area_hit(&[], (0.0, 0.0)), None);
    }

    #[test]
    fn folder_cards_are_cut_to_their_art() {
        let r = folder_card_hit_rect((479.0, 225.0, 801.0, 467.0));
        assert_eq!((r.0, r.1, r.2), (479.0, 225.0, 801.0));
        assert!((r.3 - 425.0).abs() < 1e-9);
        let z = folder_card_hit_rect((0.0, 10.0, 5.0, 5.0));
        assert_eq!(z.3, 10.0);
    }

    #[test]
    fn frame_gestures() {
        assert_eq!(frame_action(FrameGesture::Tap), Some(Btn::Start));
        assert_eq!(frame_action(FrameGesture::SwipeLeft), Some(Btn::Left));
        assert_eq!(frame_action(FrameGesture::SwipeRight), Some(Btn::Right));
        assert_eq!(frame_action(FrameGesture::SwipeUp), None);
        assert_eq!(frame_action(FrameGesture::SwipeDown), None);
    }

    fn press(button: Btn, count: u32) -> Option<(DifStep, bool)> {
        Some((DifStep::Press { button, count }, false))
    }

    #[test]
    fn tapping_the_current_slot_readies() {
        let mut d = DifficultyTargets::new();
        assert_eq!(d.tap(0, 2, Some(2), 0, 60), DifTapPlan::Ready);
        // Again within the lockout: ignored; after it: ready.
        assert_eq!(
            d.tap(0, 2, Some(2), 500, 560),
            DifTapPlan::Ignore(DifIgnore::ReadyTooSoon)
        );
        assert_eq!(d.tap(0, 2, Some(2), 1100, 1160), DifTapPlan::Ready);
        // P2 is independent.
        assert_eq!(d.tap(1, 0, Some(0), 1200, 1260), DifTapPlan::Ready);
    }

    #[test]
    fn tapping_another_slot_steps_there_and_stops() {
        let mut d = DifficultyTargets::new();
        assert_eq!(d.tap(0, 3, Some(1), 0, 60), DifTapPlan::Move);
        assert!(d.moving(0));
        assert_eq!(d.next(0, Some(1), true, 60), press(Btn::Down, 2));
        // Pressing: nothing new.
        assert_eq!(d.next(0, Some(2), false, 200), None);
        // Presses done; the marker moved: reached.
        assert_eq!(
            d.next(0, Some(3), true, 400),
            Some((DifStep::Reached, false))
        );
        assert!(!d.moving(0));
        assert_eq!(d.next(0, Some(3), true, 500), None);
        // Tapping it now (within 400 ms of reaching, or later as the
        // current slot) readies.
        assert_eq!(d.tap(0, 3, Some(3), 600, 660), DifTapPlan::Ready);
    }

    #[test]
    fn upward_targets_press_up() {
        let mut d = DifficultyTargets::new();
        d.tap(1, 0, Some(4), 0, 60);
        assert_eq!(d.next(1, Some(4), true, 60), press(Btn::Up, 4));
    }

    #[test]
    fn a_swallowed_press_is_planned_again_after_settling() {
        // The panel's 0.3 s start-up swallowed the steps: still at 1.
        let mut d = DifficultyTargets::new();
        d.tap(0, 3, Some(1), 0, 60);
        assert_eq!(d.next(0, Some(1), true, 60), press(Btn::Down, 2));
        assert_eq!(d.next(0, Some(1), false, 150), None);
        // Idle again at 300: settling.
        assert_eq!(d.next(0, Some(1), true, 300), None);
        assert_eq!(d.next(0, Some(1), true, 380), None);
        assert_eq!(d.next(0, Some(1), true, 420), press(Btn::Down, 2));
    }

    #[test]
    fn a_player_on_the_option_row_returns_to_the_list_first() {
        let mut d = DifficultyTargets::new();
        d.tap(0, 0, None, 0, 60);
        assert_eq!(d.next(0, None, true, 60), press(Btn::Right, 1));
        assert_eq!(d.next(0, None, true, 100), None);
        // Back on the list at slot 2 (the marker shows): steps.
        assert_eq!(d.next(0, Some(2), true, 300), press(Btn::Up, 2));
        let mut d = DifficultyTargets::new();
        d.tap(1, 4, None, 0, 60);
        assert_eq!(d.next(1, None, true, 60), press(Btn::Left, 1));
    }

    #[test]
    fn targets_give_up() {
        let mut d = DifficultyTargets::new();
        d.tap(0, 4, None, 0, 0);
        let mut t = 0;
        let mut presses = 0;
        loop {
            match d.next(0, None, true, t) {
                Some((DifStep::Press { .. }, _)) => presses += 1,
                Some((DifStep::GaveUp, _)) => break,
                Some(other) => panic!("{other:?}"),
                None => {}
            }
            t += 50;
            assert!(t < 10_000);
        }
        assert_eq!(presses, MAX_ACTIONS);
        assert!(!d.moving(0));
        // A deadline also ends a target that never settles.
        let mut d = DifficultyTargets::new();
        d.tap(0, 4, Some(0), 0, 0);
        assert_eq!(d.next(0, Some(0), true, 0), press(Btn::Down, 4));
        assert_eq!(d.next(0, Some(1), false, 1000), None);
        assert_eq!(
            d.next(0, Some(1), true, TARGET_DEADLINE_MS),
            Some((DifStep::GaveUp, false))
        );
    }

    #[test]
    fn a_second_tap_while_moving_readies_on_arrival() {
        let mut d = DifficultyTargets::new();
        assert_eq!(d.tap(0, 3, Some(0), 0, 60), DifTapPlan::Move);
        assert_eq!(d.next(0, Some(0), true, 60), press(Btn::Down, 3));
        assert_eq!(d.tap(0, 3, Some(1), 100, 160), DifTapPlan::ReadyWhenThere);
        assert_eq!(d.next(0, Some(2), false, 300), None);
        assert_eq!(
            d.next(0, Some(3), true, 500),
            Some((DifStep::Reached, true))
        );
        // The lockout counts from that START.
        assert_eq!(
            d.tap(0, 3, Some(3), 900, 960),
            DifTapPlan::Ignore(DifIgnore::ReadyTooSoon)
        );
    }

    #[test]
    fn a_tap_elsewhere_retargets_and_a_refusal_forgets() {
        let mut d = DifficultyTargets::new();
        d.tap(0, 3, Some(0), 0, 60);
        assert_eq!(d.tap(0, 1, Some(0), 100, 160), DifTapPlan::Move);
        assert_eq!(d.next(0, Some(0), true, 160), press(Btn::Down, 1));
        d.drop_target(0);
        assert!(!d.moving(0));
        // The forgotten focus does not commit a quick tap on slot 1.
        assert_eq!(d.tap(0, 1, Some(0), 200, 260), DifTapPlan::Move);
        d.reset();
        assert!(!d.moving(0));
    }

    #[test]
    fn a_second_contact_inside_the_grace_never_readies() {
        let mut d = DifficultyTargets::new();
        d.tap(0, 2, Some(0), 0, 150);
        assert_eq!(d.tap(0, 2, Some(0), 120, 290), DifTapPlan::Move);
    }

    #[test]
    fn a_double_tap_readies_the_slot_the_list_moved_away() {
        // Tap Expert (slot 3) at the top; stepping scrolls the list, so
        // Difficult (slot 2) is drawn there when the second tap lands.
        let top = (300.0, 100.0, 460.0, 200.0);
        let at = (380.0, 150.0);
        let mut d = DifficultyTargets::new();
        assert_eq!(
            d.tap_at(0, 3, top, at, Some(4), 0, 60),
            (3, DifTapPlan::Move)
        );
        assert_eq!(d.next(0, Some(4), true, 60), press(Btn::Up, 1));
        assert_eq!(
            d.next(0, Some(3), true, 150),
            Some((DifStep::Reached, false))
        );
        assert_eq!(
            d.tap_at(0, 2, top, at, Some(3), 160, 220),
            (3, DifTapPlan::Ready)
        );
        // While still moving: ready on arrival.
        let mut d = DifficultyTargets::new();
        d.tap_at(0, 3, top, at, Some(4), 0, 60);
        assert_eq!(d.next(0, Some(4), true, 60), press(Btn::Up, 1));
        assert_eq!(
            d.tap_at(0, 2, top, at, Some(4), 100, 140),
            (3, DifTapPlan::ReadyWhenThere)
        );
        // Past the pending window the spot no longer counts.
        let mut d = DifficultyTargets::new();
        d.tap_at(0, 3, top, at, Some(4), 0, 60);
        d.next(0, Some(4), true, 60);
        d.next(0, Some(3), true, 150);
        assert_eq!(
            d.tap_at(0, 2, top, at, Some(3), 600, 660),
            (2, DifTapPlan::Move)
        );
        // Elsewhere: the slot under the finger.
        let mut d = DifficultyTargets::new();
        d.tap_at(0, 3, top, at, Some(4), 0, 60);
        assert_eq!(
            d.tap_at(0, 1, top, (380.0, 400.0), Some(4), 100, 160),
            (1, DifTapPlan::Move)
        );
    }

    #[test]
    fn out_of_range_sides_are_ignored() {
        let mut d = DifficultyTargets::new();
        assert_eq!(
            d.tap(2, 0, Some(0), 0, 0),
            DifTapPlan::Ignore(DifIgnore::NoSide)
        );
        assert_eq!(d.next(2, Some(0), true, 0), None);
    }

    /// Five P1 slots 60 px apart from y 200 and three P2 slots.
    fn list() -> Vec<(usize, usize, Area)> {
        let mut v: Vec<(usize, usize, Area)> = (0..5)
            .map(|k| {
                (
                    0,
                    k,
                    (
                        100.0,
                        200.0 + 60.0 * k as f64,
                        400.0,
                        250.0 + 60.0 * k as f64,
                    ),
                )
            })
            .collect();
        v.extend((0..3).map(|k| {
            (
                1,
                k,
                (
                    880.0,
                    200.0 + 60.0 * k as f64,
                    1180.0,
                    250.0 + 60.0 * k as f64,
                ),
            )
        }));
        v
    }

    #[test]
    fn slot_steps_follow_the_drawn_list_and_clamp() {
        let l = list();
        assert_eq!(slot_step(&l, 0, 2, 1), Some((3, 60.0)));
        assert_eq!(slot_step(&l, 0, 2, -1), Some((1, 60.0)));
        assert_eq!(slot_step(&l, 0, 4, 1), None);
        assert_eq!(slot_step(&l, 0, 0, -1), None);
        // The other side's slots never count.
        assert_eq!(slot_step(&l, 1, 2, 1), None);
        assert_eq!(slot_step(&l, 1, 0, 1), Some((1, 60.0)));
        assert_eq!(slot_step(&l, 0, 7, 1), None);
        assert_eq!(side_list_area(&l, 0), Some((100.0, 200.0, 400.0, 490.0)));
        assert_eq!(side_list_area(&l, 1), Some((880.0, 200.0, 1180.0, 370.0)));
        assert_eq!(side_list_area(&[], 0), None);
    }

    #[test]
    fn drag_steps_walk_the_list_through_the_motion_planner() {
        use super::super::wheel_math::{WheelMotion, LATER};
        // Two slot pitches of finger travel up from slot 1 → slots 2, 3.
        let l = list();
        let mut m = WheelMotion::new();
        let mut at = 1;
        let mut d = DifficultyTargets::new();
        m.drag_start();
        m.drag(-125.0);
        for t in 0..5 {
            if let Some((dir, slot)) = m.next(t, |dir| slot_step(&l, 0, at, dir)) {
                assert_eq!(dir, LATER);
                at = slot;
                d.move_to(0, slot, t);
            }
        }
        assert_eq!(at, 3);
        assert_eq!(d.target_slot(0), Some(3));
        // The planner presses DOWN twice from slot 1 and never readies.
        assert_eq!(
            d.next(0, Some(1), true, 10),
            Some((
                DifStep::Press {
                    button: Btn::Down,
                    count: 2
                },
                false
            ))
        );
        assert_eq!(
            d.next(0, Some(3), true, 400),
            Some((DifStep::Reached, false))
        );
        // A flick runs to the end of the list and stops there.
        m.drag_start();
        m.drag_end(-6000.0, 800.0, 100);
        let mut steps = 0;
        for t in 100..2000 {
            if let Some((_, slot)) = m.next(t, |dir| slot_step(&l, 0, at, dir)) {
                at = slot;
                steps += 1;
            }
        }
        assert_eq!((at, steps), (4, 1));
        assert!(m.is_idle());
    }

    #[test]
    fn move_to_drops_the_tap_focus_and_re_aims() {
        let mut d = DifficultyTargets::new();
        // A tap on slot 2 from 4, then a drag re-aims to 1.
        assert_eq!(d.tap(0, 2, Some(4), 0, 200), DifTapPlan::Move);
        assert!(matches!(
            d.next(0, Some(4), true, 210),
            Some((DifStep::Press { .. }, _))
        ));
        d.move_to(0, 1, 220);
        assert_eq!(d.target_slot(0), Some(1));
        // Still in flight: nothing until the press finished.
        assert_eq!(d.next(0, Some(4), false, 230), None);
        // The pending slot-2 focus is gone: a tap on slot 2 moves there
        // (not "ready when there"); the current slot still readies (R25).
        assert_eq!(d.tap(0, 2, Some(1), 600, 700), DifTapPlan::Move);
        assert_eq!(d.tap(0, 1, Some(1), 1600, 1700), DifTapPlan::Ready);
        assert_eq!(d.target_slot(2), None);
        d.move_to(5, 1, 0);
    }
}
