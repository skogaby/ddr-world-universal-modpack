//! Options overlay decisions (design R50, R58) — the part of `options.rs`
//! and `break_time.rs` that needs no game memory.
//!
//! - [`form_side`]: a form belongs to the side of the screen its row grid
//!   sits on (the game builds one `OptionForm` per playing side, P1 left).
//! - [`plan_tap`]: what a tap means. Only rows that were effectively
//!   enabled and on screen last frame are hit — `options_scroll` masks
//!   rows outside its window (and the filter hides other tabs' rows) with
//!   the row's own enable byte, so masked rows are never targets.
//!   - a tab header (R82; [`Form::tabs`], the form layer's
//!     `<prefix>/tab_usr/tab<N>_usr/base_usr` clips, known while
//!     `custom_options`' tab filter has seen the form) → straight to that
//!     tab: select the tab row when it is not current, then the tab cursor
//!     moves there — directly (R93: one `move_cursor` call of
//!     [`cursor_jump_steps`] enabled slots, planned from the live cursor
//!     when it runs) or, as the fallback, [`tab_steps`] LEFT / RIGHT
//!     presses from the live tab (the tab cursor's own ±1 step —
//!     `OptionTab::handleInput` → `move_cursor`; straight across, never
//!     relying on its wrap);
//!   - the tab row elsewhere → select it (headers known), else the old
//!     START = next tab, selecting the row first when it is not current;
//!   - a value row: the value area is the row's right part (from
//!     [`VALUE_AREA_START`] of its width); its left / right third steps the
//!     value (LEFT / RIGHT for the form's side), selecting the row first
//!     when needed; the label / the middle third only select;
//!   - on a form but on no row (its background, a masked row) → nothing;
//!   - anywhere else → back (pinpad 7).
//! - [`RowDrag`] / [`wheel_steps`]: vertical motion over a form → whole
//!   row steps (finger up = later rows, like the song wheel; wheel away =
//!   earlier rows).
//! - [`break_time_plan`]: the dan break-time screen (R58).
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

/// Where a row's value area starts, as a fraction of the row's width (the
/// label sits left of it). A playtest constant.
pub const VALUE_AREA_START: f64 = 0.4;
/// A form's area grows by this much for "on the form" (its tab strip and
/// frame lie around the row grid).
pub const FORM_MARGIN_PX: f64 = 32.0;
/// Smallest row pitch used for drags.
pub const MIN_ROW_PITCH: f64 = 16.0;

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

fn grow(r: Area, by: f64) -> Area {
    (r.0 - by, r.1 - by, r.2 + by, r.3 + by)
}

/// The side a form whose row grid has rectangle `r` belongs to.
pub fn form_side(r: Area) -> usize {
    if (r.0 + r.2) * 0.5 < 640.0 {
        0
    } else {
        1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// The tab header row (`OptionTab`).
    Tab,
    /// An option row (native or modpack).
    Value,
}

/// One row of a form's grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub index: usize,
    pub rect: Area,
    pub kind: RowKind,
    /// Effectively enabled and on screen last frame.
    pub visible: bool,
    /// The grid's current row.
    pub current: bool,
}

/// A tab header: its tab number (1-based, as the game's tab value) and
/// rectangle.
pub type TabHeader = (u32, Area);

/// One form: its side, its row grid's rectangle and its rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub side: usize,
    pub area: Area,
    pub rows: Vec<Row>,
    /// The tab headers and the live tab (empty / `None` when unknown).
    pub tabs: Vec<TabHeader>,
    pub active_tab: Option<u32>,
}

/// The tab cursor presses from tab `current` to `target` (+ = RIGHT).
pub fn tab_steps(current: u32, target: u32) -> i32 {
    i32::try_from(target).unwrap_or(0) - i32::try_from(current).unwrap_or(0)
}

/// The one `move_cursor(cursor, steps)` call that moves a tab cursor from
/// slot `index` onto the slot holding tab `target` (R93): `slots` are the
/// cursor's `(enabled, value)` pairs in order. `move_cursor` walks |steps|
/// **enabled** slots, so the count skips disabled ones; the move goes
/// straight across (no wrap). `Some(0)` when already there; `None` when
/// no enabled slot holds `target` or `index` is out of range.
pub fn cursor_jump_steps(index: usize, slots: &[(bool, i32)], target: i32) -> Option<i32> {
    if index >= slots.len() {
        return None;
    }
    let j = slots.iter().position(|&(on, v)| on && v == target)?;
    let enabled = |r: std::ops::Range<usize>| {
        slots
            .get(r)
            .map_or(0, |s| s.iter().filter(|(on, _)| *on).count())
    };
    let n = if j >= index {
        i32::try_from(enabled(index + 1..j + 1)).ok()?
    } else {
        -i32::try_from(enabled(j..index)).ok()?
    };
    Some(n)
}

/// Whether `header` can be one of `form`'s tab headers: finite, non-empty,
/// on the canvas, on the form's screen half and near its row grid.
pub fn plausible_header(form_area: Area, header: Area) -> bool {
    let (x0, y0, x1, y1) = header;
    let finite = [x0, y0, x1, y1].iter().all(|v| v.is_finite());
    let sized = x1 - x0 > 4.0 && y1 - y0 > 4.0 && x1 - x0 < 400.0 && y1 - y0 < 200.0;
    let on_canvas = x0 >= 0.0 && y0 >= 0.0 && x1 <= 1280.0 && y1 <= 720.0;
    let g = grow(form_area, 3.0 * FORM_MARGIN_PX);
    let near = x0 < g.2 && g.0 < x1 && y0 < g.3 && g.1 < y1;
    finite && sized && on_canvas && near && form_side(header) == form_side(form_area)
}

/// Where in a value row a point falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Label,
    Left,
    Middle,
    Right,
}

/// The zone of `x` in row rectangle `r`.
pub fn value_zone(r: Area, x: f64) -> Zone {
    let w = r.2 - r.0;
    let start = r.0 + w * VALUE_AREA_START;
    if x < start {
        return Zone::Label;
    }
    let third = (r.2 - start) / 3.0;
    if x < start + third {
        Zone::Left
    } else if x < start + 2.0 * third {
        Zone::Middle
    } else {
        Zone::Right
    }
}

/// What a tap on the overlay does (`form` = index into the forms slice).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionTap {
    /// Make row `index` current.
    Select { form: usize, index: usize },
    /// Step row `index`'s value (after selecting it when `select`).
    Step {
        form: usize,
        index: usize,
        select: bool,
        right: bool,
    },
    /// START on the tab row (after selecting it when `select`): the
    /// fallback while the tab headers are unknown.
    Tab {
        form: usize,
        index: usize,
        select: bool,
    },
    /// Straight to tab `tab`: select tab row `index` when `select`, then
    /// move the cursor there (R93), or `steps` LEFT (−) / RIGHT (+)
    /// presses from the live tab as the fallback.
    TabJump {
        form: usize,
        index: usize,
        select: bool,
        tab: u32,
        steps: i32,
    },
    /// On a form, on nothing that acts.
    Nothing,
    /// Off every form: back.
    Outside,
}

/// The visible row under `at`, with its form.
fn row_at(forms: &[Form], at: (f64, f64)) -> Option<(usize, Row)> {
    forms.iter().enumerate().find_map(|(fi, f)| {
        f.rows
            .iter()
            .rev()
            .find(|r| r.visible && contains(r.rect, at))
            .map(|r| (fi, *r))
    })
}

/// The form whose (grown) area holds `at`.
pub fn form_at(forms: &[Form], at: (f64, f64)) -> Option<usize> {
    forms
        .iter()
        .position(|f| contains(grow(f.area, FORM_MARGIN_PX), at))
}

/// The tab header under `at`, with its form.
fn header_at(forms: &[Form], at: (f64, f64)) -> Option<(usize, u32)> {
    forms.iter().enumerate().find_map(|(fi, f)| {
        f.tabs
            .iter()
            .find(|(_, r)| contains(*r, at))
            .map(|(t, _)| (fi, *t))
    })
}

pub fn plan_tap(forms: &[Form], at: (f64, f64)) -> OptionTap {
    if let Some((form, tab)) = header_at(forms, at) {
        let Some(f) = forms.get(form) else {
            return OptionTap::Nothing;
        };
        let Some(row) = f.rows.iter().find(|r| r.kind == RowKind::Tab && r.visible) else {
            return OptionTap::Nothing;
        };
        let select = !row.current;
        let steps = f.active_tab.map_or(0, |cur| tab_steps(cur, tab));
        return match (steps, select) {
            (0, true) => OptionTap::Select {
                form,
                index: row.index,
            },
            (0, false) => OptionTap::Nothing,
            _ => OptionTap::TabJump {
                form,
                index: row.index,
                select,
                tab,
                steps,
            },
        };
    }
    let Some((form, row)) = row_at(forms, at) else {
        return if form_at(forms, at).is_some() {
            OptionTap::Nothing
        } else {
            OptionTap::Outside
        };
    };
    let index = row.index;
    let select = !row.current;
    match row.kind {
        RowKind::Tab if forms.get(form).is_some_and(|f| !f.tabs.is_empty()) => {
            if select {
                OptionTap::Select { form, index }
            } else {
                OptionTap::Nothing
            }
        }
        RowKind::Tab => OptionTap::Tab {
            form,
            index,
            select,
        },
        RowKind::Value => match value_zone(row.rect, at.0) {
            Zone::Left | Zone::Right => OptionTap::Step {
                form,
                index,
                select,
                right: value_zone(row.rect, at.0) == Zone::Right,
            },
            Zone::Label | Zone::Middle if select => OptionTap::Select { form, index },
            Zone::Label | Zone::Middle => OptionTap::Nothing,
        },
    }
}

/// The row pitch for drags: the median visible row height (≥
/// [`MIN_ROW_PITCH`]).
pub fn row_pitch(rows: &[Row]) -> f64 {
    let mut h: Vec<f64> = rows
        .iter()
        .filter(|r| r.visible)
        .map(|r| r.rect.3 - r.rect.1)
        .filter(|h| h.is_finite() && *h > 0.0)
        .collect();
    h.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    h.get(h.len() / 2)
        .copied()
        .unwrap_or(0.0)
        .max(MIN_ROW_PITCH)
}

/// Vertical drag → whole row steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowDrag {
    acc: f64,
}

impl RowDrag {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a drag delta `dy` (canvas px, + = down); the row steps now due
    /// (+ = later rows / DOWN — the finger moved up). The remainder is kept.
    pub fn drag(&mut self, dy: f64, pitch: f64) -> i32 {
        if !dy.is_finite() {
            return 0;
        }
        let pitch = pitch.max(MIN_ROW_PITCH);
        self.acc -= dy;
        let steps = (self.acc / pitch).trunc();
        self.acc -= steps * pitch;
        steps.clamp(-20.0, 20.0) as i32
    }

    pub fn reset(&mut self) {
        self.acc = 0.0;
    }
}

/// Mouse-wheel rows (+ = away) → row steps (+ = later rows / DOWN).
pub fn wheel_steps(rows: i32) -> i32 {
    rows.saturating_neg().clamp(-20, 20)
}

/// An input on the dan break-time screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakInput {
    Tap,
    LongPress,
    Secondary,
}

/// What the break-time screen does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakAction {
    /// START press + release: continue to the next stage.
    Continue,
    /// START held 700 ms: the game's options toggle.
    HoldStart,
    /// The option panel is open: the options handling owns the input.
    Options,
    Ignore,
}

pub fn break_time_plan(panel_open: bool, input: BreakInput) -> BreakAction {
    if panel_open {
        return BreakAction::Options;
    }
    match input {
        BreakInput::Tap => BreakAction::Continue,
        BreakInput::LongPress => BreakAction::HoldStart,
        BreakInput::Secondary => BreakAction::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(index: usize, y: f64, kind: RowKind, current: bool) -> Row {
        Row {
            index,
            rect: (100.0, y, 500.0, y + 40.0),
            kind,
            visible: true,
            current,
        }
    }

    fn form() -> Form {
        Form {
            side: 0,
            area: (100.0, 100.0, 500.0, 400.0),
            rows: vec![
                row(0, 100.0, RowKind::Tab, false),
                row(1, 140.0, RowKind::Value, true),
                row(2, 180.0, RowKind::Value, false),
                Row {
                    visible: false,
                    ..row(3, 220.0, RowKind::Value, false)
                },
            ],
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    /// The form with six 60 px tab headers above its grid (y 60..96).
    fn tabbed(active: u32, tab_row_current: bool) -> Form {
        let mut f = form();
        f.rows[0].current = tab_row_current;
        f.rows[1].current = !tab_row_current;
        f.tabs = (1..=6u32)
            .map(|t| {
                let x = 100.0 + 64.0 * f64::from(t - 1);
                (t, (x, 60.0, x + 60.0, 96.0))
            })
            .collect();
        f.active_tab = Some(active);
        f
    }

    fn header_centre(t: u32) -> (f64, f64) {
        (130.0 + 64.0 * f64::from(t - 1), 78.0)
    }

    #[test]
    fn a_tab_header_jumps_straight_to_its_tab() {
        // Tab 1 live, the tab row not current: select it, then RIGHT × 3.
        let f = [tabbed(1, false)];
        assert_eq!(
            plan_tap(&f, header_centre(4)),
            OptionTap::TabJump {
                form: 0,
                index: 0,
                select: true,
                tab: 4,
                steps: 3
            }
        );
        // Backwards from the Mods tab, the row already current: LEFT × 4.
        let f = [tabbed(6, true)];
        assert_eq!(
            plan_tap(&f, header_centre(2)),
            OptionTap::TabJump {
                form: 0,
                index: 0,
                select: false,
                tab: 2,
                steps: -4
            }
        );
        // The live tab itself: select the row only (or nothing).
        assert_eq!(
            plan_tap(&[tabbed(3, false)], header_centre(3)),
            OptionTap::Select { form: 0, index: 0 }
        );
        assert_eq!(
            plan_tap(&[tabbed(3, true)], header_centre(3)),
            OptionTap::Nothing
        );
        // Headers known: the tab row elsewhere only selects, never START.
        assert_eq!(
            plan_tap(&[tabbed(1, false)], (300.0, 110.0)),
            OptionTap::Select { form: 0, index: 0 }
        );
        assert_eq!(
            plan_tap(&[tabbed(1, true)], (300.0, 110.0)),
            OptionTap::Nothing
        );
        // Value rows are unaffected.
        assert!(matches!(
            plan_tap(&[tabbed(1, false)], (490.0, 150.0)),
            OptionTap::Step { index: 1, .. }
        ));
    }

    #[test]
    fn tab_steps_go_straight_across() {
        assert_eq!(tab_steps(1, 6), 5);
        assert_eq!(tab_steps(6, 1), -5);
        assert_eq!(tab_steps(4, 4), 0);
    }

    #[test]
    fn cursor_jump_counts_enabled_slots_straight_across() {
        let all: Vec<(bool, i32)> = (1..=6).map(|v| (true, v)).collect();
        assert_eq!(cursor_jump_steps(0, &all, 5), Some(4));
        assert_eq!(cursor_jump_steps(5, &all, 1), Some(-5));
        assert_eq!(cursor_jump_steps(2, &all, 3), Some(0));
        assert_eq!(cursor_jump_steps(0, &all, 6), Some(5), "the Mods tab");
        // A disabled slot between is not counted (move_cursor skips it).
        let mut gap = all.clone();
        gap[2].0 = false;
        assert_eq!(cursor_jump_steps(0, &gap, 5), Some(3));
        assert_eq!(cursor_jump_steps(5, &gap, 2), Some(-3));
        // A disabled target, a missing value, a bad index: no jump.
        assert_eq!(cursor_jump_steps(0, &gap, 3), None);
        assert_eq!(cursor_jump_steps(0, &all, 7), None);
        assert_eq!(cursor_jump_steps(6, &all, 1), None);
        assert_eq!(cursor_jump_steps(0, &[], 1), None);
        // Duplicated values: the first enabled slot holding it.
        let dup = [(true, 1), (false, 2), (true, 2), (true, 2)];
        assert_eq!(cursor_jump_steps(0, &dup, 2), Some(1));
    }

    #[test]
    fn header_plausibility() {
        let area = (100.0, 100.0, 500.0, 400.0);
        assert!(plausible_header(area, (100.0, 60.0, 160.0, 96.0)));
        // The other half, off canvas, degenerate, far away, huge.
        assert!(!plausible_header(area, (800.0, 60.0, 860.0, 96.0)));
        assert!(!plausible_header(area, (100.0, -40.0, 160.0, -4.0)));
        assert!(!plausible_header(area, (100.0, 60.0, 102.0, 96.0)));
        assert!(!plausible_header(area, (100.0, 600.0, 160.0, 640.0)));
        assert!(!plausible_header(area, (0.0, 0.0, 600.0, 96.0)));
        assert!(!plausible_header(area, (f64::NAN, 60.0, 160.0, 96.0)));
    }

    #[test]
    fn side_from_rect() {
        assert_eq!(form_side((100.0, 0.0, 500.0, 10.0)), 0);
        assert_eq!(form_side((780.0, 0.0, 1180.0, 10.0)), 1);
        assert_eq!(form_side((600.0, 0.0, 700.0, 10.0)), 1);
    }

    #[test]
    fn zones() {
        let r = (100.0, 0.0, 500.0, 40.0);
        // value area 260..500, thirds of 80.
        assert_eq!(value_zone(r, 200.0), Zone::Label);
        assert_eq!(value_zone(r, 270.0), Zone::Left);
        assert_eq!(value_zone(r, 380.0), Zone::Middle);
        assert_eq!(value_zone(r, 490.0), Zone::Right);
    }

    #[test]
    fn current_row_steps_and_label_does_nothing() {
        let f = [form()];
        assert_eq!(
            plan_tap(&f, (490.0, 150.0)),
            OptionTap::Step {
                form: 0,
                index: 1,
                select: false,
                right: true
            }
        );
        assert_eq!(
            plan_tap(&f, (270.0, 150.0)),
            OptionTap::Step {
                form: 0,
                index: 1,
                select: false,
                right: false
            }
        );
        assert_eq!(plan_tap(&f, (150.0, 150.0)), OptionTap::Nothing);
        assert_eq!(plan_tap(&f, (380.0, 150.0)), OptionTap::Nothing);
    }

    #[test]
    fn other_row_selects_and_value_third_also_steps() {
        let f = [form()];
        assert_eq!(
            plan_tap(&f, (150.0, 190.0)),
            OptionTap::Select { form: 0, index: 2 }
        );
        assert_eq!(
            plan_tap(&f, (490.0, 190.0)),
            OptionTap::Step {
                form: 0,
                index: 2,
                select: true,
                right: true
            }
        );
    }

    #[test]
    fn tab_row_starts() {
        let f = [form()];
        assert_eq!(
            plan_tap(&f, (300.0, 110.0)),
            OptionTap::Tab {
                form: 0,
                index: 0,
                select: true
            }
        );
    }

    #[test]
    fn masked_rows_are_never_hit() {
        let f = [form()];
        assert_eq!(plan_tap(&f, (490.0, 230.0)), OptionTap::Nothing);
        assert_eq!(plan_tap(&f, (900.0, 230.0)), OptionTap::Outside);
        assert_eq!(plan_tap(&f, (300.0, 420.0)), OptionTap::Nothing);
        assert_eq!(plan_tap(&f, (300.0, 450.0)), OptionTap::Outside);
    }

    #[test]
    fn second_form_is_found() {
        let mut p2 = form();
        p2.side = 1;
        p2.area = (780.0, 100.0, 1180.0, 400.0);
        for r in p2.rows.iter_mut() {
            r.rect.0 += 680.0;
            r.rect.2 += 680.0;
        }
        let f = [form(), p2];
        assert_eq!(
            plan_tap(&f, (1170.0, 150.0)),
            OptionTap::Step {
                form: 1,
                index: 1,
                select: false,
                right: true
            }
        );
        assert_eq!(form_at(&f, (900.0, 300.0)), Some(1));
        assert_eq!(form_at(&f, (640.0, 300.0)), None);
    }

    #[test]
    fn drag_steps_whole_rows() {
        let mut d = RowDrag::new();
        assert_eq!(d.drag(-100.0, 40.0), 2);
        assert_eq!(d.drag(-15.0, 40.0), 0);
        assert_eq!(d.drag(-5.0, 40.0), 1);
        assert_eq!(d.drag(45.0, 40.0), -1);
        d.reset();
        assert_eq!(d.drag(f64::NAN, 40.0), 0);
        assert_eq!(d.drag(-20.0, 1.0), 1, "pitch floor");
        assert_eq!(wheel_steps(2), -2);
        assert_eq!(wheel_steps(-1), 1);
    }

    #[test]
    fn pitch_is_median_visible_height() {
        assert_eq!(row_pitch(&form().rows), 40.0);
        assert_eq!(row_pitch(&[]), MIN_ROW_PITCH);
    }

    #[test]
    fn break_time() {
        assert_eq!(
            break_time_plan(false, BreakInput::Tap),
            BreakAction::Continue
        );
        assert_eq!(
            break_time_plan(false, BreakInput::LongPress),
            BreakAction::HoldStart
        );
        assert_eq!(
            break_time_plan(false, BreakInput::Secondary),
            BreakAction::Ignore
        );
        for i in [
            BreakInput::Tap,
            BreakInput::LongPress,
            BreakInput::Secondary,
        ] {
            assert_eq!(break_time_plan(true, i), BreakAction::Options);
        }
    }
}
