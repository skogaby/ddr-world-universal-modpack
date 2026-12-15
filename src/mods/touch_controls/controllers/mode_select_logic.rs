//! Mode select's decisions (design R55; research C §5): which side a
//! touch's START is for, the tap targets and the page switch.
//!
//! **Side rule.** `player_side_entry_decide` polls both pads' START: with
//! both sides begun only DUO commits (from either side); otherwise the
//! first START side decides — in DUO every side not yet begun is begun,
//! else a side that has not begun while the other has is attributed to
//! that other side (nothing new begins), and a side with neither begun
//! begins itself. [`decide_side`] picks the side so that a touch never
//! begins a side the toucher did not ask for: the one begun side when
//! exactly one is (any START would decide for it anyway), the touching
//! half when both or neither are (both could act; with neither begun the
//! touching half is the player at that half). A bot phantom side never
//! presses.
//!
//! **Targets.** Each row grid's visible StylePanels (the rows are pages of
//! one paged list: the game walks past a row's end into the next). A tap on
//! a panel of the root grid's current row selects it in its row; a panel of
//! the other row (both rows on screen during the slide) selects the row in
//! the root grid first, then the panel — the order of the game's own
//! `advance_node_if_last` / `refresh_current_slot`. The "change" hint clips
//! (`change_battle_usr` on the normal page, `change_normal_usr` on the
//! battle page, shown only while pairing) switch the page ([`page_target`]).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

use super::select_taps::{inside, Rect};

/// The screen halves' boundary.
pub const HALF_X: f32 = 640.0;
/// The page-switch hint clips of the mode root layer.
pub const CHANGE_TO_BATTLE_CLIP: &str = "change_battle_usr";
pub const CHANGE_TO_NORMAL_CLIP: &str = "change_normal_usr";
/// Children identifying the mode root layer (`select_mode_root`).
pub const ROOT_CHILDREN: [&str; 3] = ["change_normal_usr", "change_battle_usr", "main_usr"];
/// The normal and battle rows (root grid children).
pub const NORMAL_ROW: usize = 0;
pub const BATTLE_ROW: usize = 1;

/// A StylePanel: row (root-grid child) and slot in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModeItem {
    pub row: usize,
    pub index: usize,
}

/// A tappable panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelTarget {
    pub item: ModeItem,
    pub rect: Rect,
}

/// How a focus is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusSteps {
    /// Select the panel in its row (the row is the current page).
    InRow,
    /// Select the row in the root grid, then the panel in the row.
    RowThenPanel,
}

pub fn touch_half(x: f32) -> usize {
    usize::from(x >= HALF_X)
}

/// The side a touch at `touch` half commits for (see the module doc).
/// `started` = the game's begun sides, `bot` = multiplayer-bot phantom
/// sides.
pub fn decide_side(started: [bool; 2], bot: [bool; 2], touch: usize) -> Option<usize> {
    let touch = touch.min(1);
    let other = 1 - touch;
    let human = |s: usize| !bot.get(s).copied().unwrap_or(true);
    match (started[0], started[1]) {
        (true, true) | (false, false) => {
            if human(touch) {
                Some(touch)
            } else if started[other] && human(other) {
                Some(other)
            } else {
                None
            }
        }
        (true, false) => human(0).then_some(0),
        (false, true) => human(1).then_some(1),
    }
}

/// The panel under `(x, y)` (later targets drawn on top win).
pub fn hit(targets: &[PanelTarget], x: f32, y: f32) -> Option<PanelTarget> {
    targets.iter().rev().find(|t| inside(t.rect, x, y)).copied()
}

/// Whether `item` is the game's current selection.
pub fn is_current(item: ModeItem, root_cur: usize, row_cur: Option<usize>) -> bool {
    item.row == root_cur && row_cur == Some(item.index)
}

pub fn focus_steps(item: ModeItem, root_cur: usize) -> FocusSteps {
    if item.row == root_cur {
        FocusSteps::InRow
    } else {
        FocusSteps::RowThenPanel
    }
}

/// The hint clip tapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeClip {
    ToBattle,
    ToNormal,
}

/// The row a hint-clip tap switches to (`None` = nothing to do).
pub fn page_target(
    clip: ChangeClip,
    root_cur: usize,
    rows: usize,
    battle_enabled: bool,
) -> Option<usize> {
    match clip {
        ChangeClip::ToBattle => {
            (root_cur == NORMAL_ROW && rows > BATTLE_ROW && battle_enabled).then_some(BATTLE_ROW)
        }
        ChangeClip::ToNormal => (root_cur == BATTLE_ROW).then_some(NORMAL_ROW),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_BOT: [bool; 2] = [false, false];

    #[test]
    fn one_begun_side_always_decides_for_itself() {
        for touch in 0..2 {
            assert_eq!(decide_side([true, false], NO_BOT, touch), Some(0));
            assert_eq!(decide_side([false, true], NO_BOT, touch), Some(1));
        }
    }

    #[test]
    fn both_or_neither_begun_take_the_touching_half() {
        for started in [[true, true], [false, false]] {
            assert_eq!(decide_side(started, NO_BOT, 0), Some(0));
            assert_eq!(decide_side(started, NO_BOT, 1), Some(1));
            assert_eq!(decide_side(started, NO_BOT, 7), Some(1));
        }
    }

    #[test]
    fn a_bot_side_never_presses() {
        assert_eq!(decide_side([true, true], [false, true], 1), Some(0));
        assert_eq!(decide_side([true, true], [true, false], 0), Some(1));
        assert_eq!(decide_side([true, false], [true, false], 0), None);
        assert_eq!(decide_side([false, true], [false, true], 1), None);
        // Neither begun: the bot's half does not begin the other side.
        assert_eq!(decide_side([false, false], [false, true], 1), None);
        assert_eq!(decide_side([true, true], [true, true], 0), None);
    }

    #[test]
    fn halves() {
        assert_eq!(touch_half(0.0), 0);
        assert_eq!(touch_half(639.9), 0);
        assert_eq!(touch_half(640.0), 1);
        assert_eq!(touch_half(1279.0), 1);
    }

    fn panel(row: usize, index: usize, x0: f32) -> PanelTarget {
        PanelTarget {
            item: ModeItem { row, index },
            rect: (x0, 163.0, x0 + 220.0, 517.0),
        }
    }

    #[test]
    fn hit_finds_the_panel_under_the_point() {
        let t = [panel(0, 0, 415.0), panel(0, 1, 645.0)];
        assert_eq!(hit(&t, 500.0, 300.0).map(|p| p.item.index), Some(0));
        assert_eq!(hit(&t, 700.0, 300.0).map(|p| p.item.index), Some(1));
        assert_eq!(hit(&t, 640.0, 300.0), None);
        assert_eq!(hit(&t, 500.0, 600.0), None);
        // Overlap: the later one wins.
        let o = [panel(0, 0, 415.0), panel(1, 2, 500.0)];
        assert_eq!(
            hit(&o, 550.0, 300.0).map(|p| p.item),
            Some(ModeItem { row: 1, index: 2 })
        );
    }

    #[test]
    fn current_and_focus_steps() {
        let duo = ModeItem { row: 0, index: 1 };
        assert!(is_current(duo, 0, Some(1)));
        assert!(!is_current(duo, 0, Some(0)));
        assert!(!is_current(duo, 1, Some(1)));
        assert!(!is_current(duo, 0, None));
        assert_eq!(focus_steps(duo, 0), FocusSteps::InRow);
        assert_eq!(focus_steps(duo, 1), FocusSteps::RowThenPanel);
    }

    #[test]
    fn page_switch_follows_the_shown_hint() {
        assert_eq!(page_target(ChangeClip::ToBattle, 0, 2, true), Some(1));
        assert_eq!(page_target(ChangeClip::ToBattle, 0, 2, false), None);
        assert_eq!(page_target(ChangeClip::ToBattle, 1, 2, true), None);
        assert_eq!(page_target(ChangeClip::ToBattle, 0, 1, true), None);
        assert_eq!(page_target(ChangeClip::ToNormal, 1, 2, false), Some(0));
        assert_eq!(page_target(ChangeClip::ToNormal, 0, 2, true), None);
    }
}
