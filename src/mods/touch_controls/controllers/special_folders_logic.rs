//! Special song-select folders and side items (Step 23; sweep G-P1-6, G-P1-7,
//! G-P1-8, G-P1-12, G-P2-2, G-P2-3) — the decisions `song_select.rs` makes
//! for them, without game memory.
//!
//! - **Stepped lists** ([`step_plan`]): the Galaxy Brave trial icons (the
//!   card's LEFT / RIGHT) and the dan course list (GradePanel's UP / DOWN)
//!   must move through their owner's key handler — it re-sets the song /
//!   brave values and refreshes the dan list, which a grid select would skip.
//!   A tap on item `target` with the list on `current` is therefore START
//!   (the current item) or `|Δ|` presses one way.
//! - **Dan list rows** ([`DAN_ROWS`]): the GradePanel's Flash list draws nine
//!   rows around the current course (`dan_hover_usr` is the current one);
//!   row `r` is the course at offset `r − 4` ([`dan_row_plan`]).
//! - **Dan entrance** ([`ENTRANCE_BUTTONS`]): GradePreparePanel's three
//!   VirtualButtons, in grid order (challenge, back, option).
//! - **Folder confirmation** ([`confirm_moves_left`]): the dialog's `yes`
//!   (LEFT) and `no` (RIGHT) buttons, then START.
//! - **Difficulty option row** ([`option_item_path`], [`option_item_key`]):
//!   "options" → pinpad 9, "back" → pinpad 7.
//! - **Side items** ([`SideItem`]): the side panel's header (its record
//!   block) and the closed item → pinpad 1 (the game's side-item cycle, the
//!   way to the ten-key legend); the rival item → pinpad 0 (its rival cycle).
//! - **BACK widget** ([`back_widget_shown`], [`back_widget_rect`]): shown in
//!   the music window while the wheel has no FolderHeaderCard (the Galaxy
//!   Brave and Grade folders), pinpad 7.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

/// Most presses one tap may plan on a stepped list.
pub const MAX_STEPS: u32 = 16;

/// What a tap on an item of a stepped list does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepPlan {
    /// The tapped item is the current one: START.
    Start,
    /// `count` presses towards later items (`forward`: RIGHT / DOWN) or
    /// earlier ones (LEFT / UP).
    Steps { forward: bool, count: u32 },
}

/// The plan for a tap on list item `target` while the list is on
/// `current` (`None` past [`MAX_STEPS`]).
pub fn step_plan(target: usize, current: usize) -> Option<StepPlan> {
    let delta = target as i64 - current as i64;
    if delta == 0 {
        return Some(StepPlan::Start);
    }
    let count = u32::try_from(delta.unsigned_abs()).ok()?;
    (count <= MAX_STEPS).then_some(StepPlan::Steps {
        forward: delta > 0,
        count,
    })
}

/// The dan list's nine rows (`refresh_dan_list`), top to bottom.
pub const DAN_ROWS: [&str; 9] = [
    "danlist_usr/01_dan_idle_usr",
    "danlist_usr/02_dan_idle_usr",
    "danlist_usr/03_dan_idle_usr",
    "danlist_usr/04_dan_idle_usr",
    "danlist_usr/dan_hover_usr",
    "danlist_usr/05_dan_idle_usr",
    "danlist_usr/06_dan_idle_usr",
    "danlist_usr/07_dan_idle_usr",
    "danlist_usr/08_dan_idle_usr",
];
/// The current course's row.
pub const DAN_HOVER_ROW: usize = 4;

/// Row `row`'s course offset from the current one.
pub fn dan_row_offset(row: usize) -> Option<i64> {
    (row < DAN_ROWS.len()).then(|| row as i64 - DAN_HOVER_ROW as i64)
}

/// A tap on dan-list row `row`: START on the current course, else UP
/// (earlier) / DOWN (later) presses.
pub fn dan_row_plan(row: usize) -> Option<StepPlan> {
    let off = dan_row_offset(row)?;
    let target = usize::try_from(off + DAN_HOVER_ROW as i64).ok()?;
    step_plan(target, DAN_HOVER_ROW)
}

/// The dan-list row under `at` among the visible `rows` (`(row, rect)`);
/// the current course's (larger) row wins an overlap.
pub fn dan_row_hit(rows: &[(usize, Area)], at: (f64, f64)) -> Option<(usize, Area)> {
    rows.iter()
        .filter(|(_, r)| contains(*r, at))
        .min_by_key(|(row, _)| (*row != DAN_HOVER_ROW, *row))
        .copied()
}

/// GradePreparePanel's VirtualButton visuals, in grid-child order.
pub const ENTRANCE_BUTTONS: [&str; 3] = [
    "dan_entrance_precomp_usr/button_challenge",
    "dan_entrance_precomp_usr/button_back",
    "dan_entrance_precomp_usr/button_option",
];

/// The folder confirmation's buttons (`btn_yes_no` under `button_usr`).
pub const CONFIRM_YES: &str = "button_usr/yes";
pub const CONFIRM_NO: &str = "button_usr/no";

/// The press choosing a confirmation button: LEFT for `yes` (the frame's
/// code 1 = state "yes"), RIGHT for `no`; START follows.
pub fn confirm_moves_left(yes: bool) -> bool {
    yes
}

/// The difficulty option row's items per side: 0 = "options", 1 = "back".
pub const OPTION_ITEMS: usize = 2;

/// `option<p>p_usr/item<NN>_usr` (the DifficultyPanel's option row).
pub fn option_item_path(side: usize, item: usize) -> Option<String> {
    (side < 2 && item < OPTION_ITEMS)
        .then(|| format!("option{}p_usr/item{:02}_usr", side + 1, item + 1))
}

/// The pinpad key an option-row item stands for ("options" 9, "back" 7).
pub fn option_item_key(item: usize) -> Option<usize> {
    match item {
        0 => Some(9),
        1 => Some(7),
        _ => None,
    }
}

/// A side-panel target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideItem {
    /// The side panel's header: its record block (`info_<p>p_usr`).
    Header,
    /// The closed item (`text<p>p_usr`).
    Closed,
    /// The rival / target-score item (`targetscore<p>p_usr`).
    Rival,
}

pub const SIDE_ITEMS: [SideItem; 3] = [SideItem::Rival, SideItem::Closed, SideItem::Header];

/// The item's clip on the side panel's `select_music_root` layer.
pub fn side_item_path(side: usize, item: SideItem) -> Option<String> {
    if side >= 2 {
        return None;
    }
    let n = side + 1;
    Some(match item {
        SideItem::Header => format!("side_{n}p_usr/info_{n}p_usr"),
        SideItem::Closed => format!("side_{n}p_usr/text{n}p_usr"),
        SideItem::Rival => format!("side_{n}p_usr/targetscore{n}p_usr"),
    })
}

/// The pinpad key a side target presses: 1 cycles the side item, 0 cycles
/// the rival.
pub fn side_item_key(item: SideItem) -> usize {
    match item {
        SideItem::Header | SideItem::Closed => 1,
        SideItem::Rival => 0,
    }
}

/// The BACK widget (pinpad 7) is shown: the music window owns input and
/// the wheel's leading slots were read and hold no FolderHeaderCard.
pub fn back_widget_shown(music_window: bool, has_header: Option<bool>) -> bool {
    music_window && has_header == Some(false)
}

pub const BACK_W: f64 = 132.0;
pub const BACK_H: f64 = 48.0;
pub const BACK_MARGIN: f64 = 10.0;

/// The BACK widget's rectangle: centred on the wheel column (`band`), at
/// its top, inside the canvas.
pub fn back_widget_rect(band: Area) -> Area {
    let cx = (band.0 + band.2) / 2.0;
    let x0 = (cx - BACK_W / 2.0).clamp(0.0, 1280.0 - BACK_W);
    let y0 = band.1.clamp(0.0, 720.0 - BACK_H - BACK_MARGIN) + BACK_MARGIN;
    (x0, y0, x0 + BACK_W, y0 + BACK_H)
}

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepped_lists_step_by_the_index_difference() {
        assert_eq!(step_plan(3, 3), Some(StepPlan::Start));
        assert_eq!(
            step_plan(5, 2),
            Some(StepPlan::Steps {
                forward: true,
                count: 3
            })
        );
        assert_eq!(
            step_plan(0, 4),
            Some(StepPlan::Steps {
                forward: false,
                count: 4
            })
        );
        assert_eq!(step_plan(MAX_STEPS as usize + 1, 0), None);
        assert!(step_plan(MAX_STEPS as usize, 0).is_some());
    }

    #[test]
    fn dan_rows_map_to_offsets_around_the_current_course() {
        assert_eq!(dan_row_offset(0), Some(-4));
        assert_eq!(dan_row_offset(DAN_HOVER_ROW), Some(0));
        assert_eq!(dan_row_offset(8), Some(4));
        assert_eq!(dan_row_offset(9), None);
        assert_eq!(dan_row_plan(4), Some(StepPlan::Start));
        assert_eq!(
            dan_row_plan(3),
            Some(StepPlan::Steps {
                forward: false,
                count: 1
            })
        );
        assert_eq!(
            dan_row_plan(7),
            Some(StepPlan::Steps {
                forward: true,
                count: 3
            })
        );
        assert_eq!(DAN_ROWS[DAN_HOVER_ROW], "danlist_usr/dan_hover_usr");
    }

    #[test]
    fn the_current_dan_row_wins_an_overlap() {
        let rows = [
            (3, (0.0, 100.0, 300.0, 160.0)),
            (4, (0.0, 140.0, 320.0, 240.0)),
            (5, (0.0, 230.0, 300.0, 290.0)),
        ];
        assert_eq!(dan_row_hit(&rows, (10.0, 150.0)).map(|r| r.0), Some(4));
        assert_eq!(dan_row_hit(&rows, (10.0, 120.0)).map(|r| r.0), Some(3));
        assert_eq!(dan_row_hit(&rows, (10.0, 235.0)).map(|r| r.0), Some(4));
        assert_eq!(dan_row_hit(&rows, (10.0, 280.0)).map(|r| r.0), Some(5));
        assert_eq!(dan_row_hit(&rows, (400.0, 150.0)), None);
    }

    #[test]
    fn entrance_and_confirmation_targets() {
        assert!(ENTRANCE_BUTTONS[0].ends_with("button_challenge"));
        assert!(ENTRANCE_BUTTONS[1].ends_with("button_back"));
        assert!(ENTRANCE_BUTTONS[2].ends_with("button_option"));
        assert!(confirm_moves_left(true));
        assert!(!confirm_moves_left(false));
    }

    #[test]
    fn option_row_items() {
        assert_eq!(
            option_item_path(0, 0).as_deref(),
            Some("option1p_usr/item01_usr")
        );
        assert_eq!(
            option_item_path(1, 1).as_deref(),
            Some("option2p_usr/item02_usr")
        );
        assert_eq!(option_item_path(2, 0), None);
        assert_eq!(option_item_path(0, 2), None);
        assert_eq!(option_item_key(0), Some(9));
        assert_eq!(option_item_key(1), Some(7));
        assert_eq!(option_item_key(2), None);
    }

    #[test]
    fn side_items() {
        assert_eq!(
            side_item_path(0, SideItem::Header).as_deref(),
            Some("side_1p_usr/info_1p_usr")
        );
        assert_eq!(
            side_item_path(1, SideItem::Rival).as_deref(),
            Some("side_2p_usr/targetscore2p_usr")
        );
        assert_eq!(
            side_item_path(1, SideItem::Closed).as_deref(),
            Some("side_2p_usr/text2p_usr")
        );
        assert_eq!(side_item_path(2, SideItem::Header), None);
        assert_eq!(side_item_key(SideItem::Header), 1);
        assert_eq!(side_item_key(SideItem::Closed), 1);
        assert_eq!(side_item_key(SideItem::Rival), 0);
    }

    #[test]
    fn back_widget_needs_the_music_window_and_no_header() {
        assert!(back_widget_shown(true, Some(false)));
        assert!(!back_widget_shown(true, Some(true)));
        assert!(!back_widget_shown(true, None));
        assert!(!back_widget_shown(false, Some(false)));
        let r = back_widget_rect((439.0, 0.0, 841.0, 720.0));
        assert_eq!(r, (574.0, 10.0, 706.0, 58.0));
        // Kept inside the canvas.
        let r = back_widget_rect((-200.0, -50.0, 0.0, 720.0));
        assert!(r.0 >= 0.0 && r.1 >= 0.0);
    }
}
