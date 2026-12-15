//! Song-select overlay decisions for the filter (R51), stage skip (R53) and
//! the Sort bar (R52) — the part of `filter.rs`, `stage_skip.rs` and
//! `song_select.rs` that needs no game memory.
//!
//! **Filter focus (RE, `FilterPanel::handleInput` 0x136050 @20260915,
//! byte-identical on 20250805 / 20261124).** The panel's focus byte picks
//! the grid that gets an event, and it is changed only inside that
//! handler, *after* the event went to the category grid: a category left
//! pressed by the event (START, LEFT or RIGHT toggle it) moves the focus to
//! the item grid; LEFT / RIGHT at the item grid's row edge (without START)
//! moves it back and releases the pressed category. A START sent to a
//! category button directly would press it while the byte stays on the
//! categories — the next physical key would then move the category cursor
//! away from a pressed category. Every key is therefore sent to the
//! **panel** ([`FilterStep::Start`]), and the way back to the categories
//! is the panel's own LEFT at the row start ([`FilterStep::ToCategories`],
//! after selecting [`row_start`]) — the physical path, so the byte, the
//! pressed state and the button art stay as buttons leave them.
//!
//! Hit priority on the filter: the "return", "deselect all" and group
//! Reset clips (their VirtualButtons have no geometry), then the item
//! buttons, then the category buttons; elsewhere on the panel nothing; off
//! it, back.
//!
//! Pure and `crate::`-free; mounted by `scripts/validate_touch_controls.sh`.

/// A canvas rectangle `(x0, y0, x1, y1)`.
pub type Area = (f64, f64, f64, f64);

/// Margin around an overlay's targets that still counts as "on it".
pub const PANEL_MARGIN_PX: f64 = 24.0;
/// The Sort bar's tap area is at least this tall.
pub const SORT_MIN_HEIGHT: f64 = 40.0;
/// SortCard's laid-out width (its constructor's size).
pub const SORT_CARD_WIDTH: f64 = 402.0;

fn contains(r: Area, (x, y): (f64, f64)) -> bool {
    x >= r.0 && x < r.2 && y >= r.1 && y < r.3
}

fn union(a: Option<Area>, b: Area) -> Area {
    match a {
        Some(a) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
        None => b,
    }
}

fn bounds(areas: impl IntoIterator<Item = Area>) -> Option<Area> {
    areas.into_iter().fold(None, |acc, r| Some(union(acc, r)))
}

fn grow(r: Area, by: f64) -> Area {
    (r.0 - by, r.1 - by, r.2 + by, r.3 + by)
}

/// The two grids of the FilterPanel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterGrid {
    Categories,
    Items,
}

/// What the filter overlay shows (visible targets only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilterView {
    /// `(child index, rect)` of the category buttons.
    pub categories: Vec<(usize, Area)>,
    /// `(child index, rect)` of the filter buttons.
    pub items: Vec<(usize, Area)>,
    /// Clip rects of "return", "deselect all", the group Reset button.
    pub return_clip: Option<Area>,
    pub deselect_clip: Option<Area>,
    pub reset_clip: Option<Area>,
    /// The grids' own rectangles (part of "on the panel").
    pub grids: Vec<Area>,
}

/// What a tap on the filter hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterHit {
    Category(usize),
    Item(usize),
    Return,
    DeselectAll,
    GroupReset,
    Nothing,
    Outside,
}

pub fn filter_hit(v: &FilterView, at: (f64, f64)) -> FilterHit {
    let clip = |c: Option<Area>| c.is_some_and(|r| contains(r, at));
    if clip(v.return_clip) {
        return FilterHit::Return;
    }
    if clip(v.deselect_clip) {
        return FilterHit::DeselectAll;
    }
    if clip(v.reset_clip) {
        return FilterHit::GroupReset;
    }
    if let Some((i, _)) = v.items.iter().rev().find(|(_, r)| contains(*r, at)) {
        return FilterHit::Item(*i);
    }
    if let Some((i, _)) = v.categories.iter().rev().find(|(_, r)| contains(*r, at)) {
        return FilterHit::Category(*i);
    }
    let all = bounds(
        v.categories
            .iter()
            .chain(v.items.iter())
            .map(|(_, r)| *r)
            .chain(v.grids.iter().copied())
            .chain(
                [v.return_clip, v.deselect_clip, v.reset_clip]
                    .into_iter()
                    .flatten(),
            ),
    );
    match all {
        Some(b) if contains(grow(b, PANEL_MARGIN_PX), at) => FilterHit::Nothing,
        _ => FilterHit::Outside,
    }
}

/// One game action of a filter plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterStep {
    /// The panel's own LEFT until its focus is on the category grid.
    ToCategories,
    /// Select child `index` of `grid` (`find_nearest_valid`).
    Select { grid: FilterGrid, index: usize },
    /// START to the panel, only while its focus is on `focus`.
    Start { focus: FilterGrid },
}

/// The plan for activating child `index` of `grid` given the panel's
/// `focus`. `category_is_button`: the category grid's current child is a
/// category button (not "return" / "deselect all") — entering the items
/// needs one. `row_start`: the item grid's row-start item for the way back.
/// `None` = refused (the tap would act on something else).
pub fn plan_filter(
    grid: FilterGrid,
    index: usize,
    focus: FilterGrid,
    category_is_button: bool,
    row_start: Option<usize>,
) -> Option<Vec<FilterStep>> {
    let mut steps = Vec::with_capacity(4);
    match grid {
        FilterGrid::Categories => {
            if focus == FilterGrid::Items {
                if let Some(r) = row_start {
                    steps.push(FilterStep::Select {
                        grid: FilterGrid::Items,
                        index: r,
                    });
                }
                steps.push(FilterStep::ToCategories);
            }
            steps.push(FilterStep::Select {
                grid: FilterGrid::Categories,
                index,
            });
            steps.push(FilterStep::Start {
                focus: FilterGrid::Categories,
            });
        }
        FilterGrid::Items => {
            if focus == FilterGrid::Categories {
                if !category_is_button {
                    return None;
                }
                // START presses the current category: focus → its items.
                steps.push(FilterStep::Start {
                    focus: FilterGrid::Categories,
                });
            }
            steps.push(FilterStep::Select {
                grid: FilterGrid::Items,
                index,
            });
            steps.push(FilterStep::Start {
                focus: FilterGrid::Items,
            });
        }
    }
    Some(steps)
}

/// The first item of the current item's row (same top edge, leftmost) —
/// where the panel's LEFT hands the focus back. `None` when the current
/// child is not among `items`.
pub fn row_start(items: &[(usize, Area)], cur: usize) -> Option<usize> {
    let (_, c) = items.iter().find(|(i, _)| *i == cur)?;
    items
        .iter()
        .filter(|(_, r)| (r.1 - c.1).abs() < 1.0)
        .min_by(|a, b| {
            a.1 .0
                .partial_cmp(&b.1 .0)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| *i)
}

/// What a tap on the stage-skip overlay hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipHit {
    /// The stage stepper's left / right half.
    Stepper {
        right: bool,
    },
    /// The "skip" (go) button.
    Go,
    /// The "cancel" (back) button.
    Back,
    Nothing,
    Outside,
}

pub fn skip_hit(
    stepper: Option<Area>,
    go: Option<Area>,
    back: Option<Area>,
    at: (f64, f64),
) -> SkipHit {
    if go.is_some_and(|r| contains(r, at)) {
        return SkipHit::Go;
    }
    if back.is_some_and(|r| contains(r, at)) {
        return SkipHit::Back;
    }
    if let Some(r) = stepper.filter(|r| contains(*r, at)) {
        return SkipHit::Stepper {
            right: at.0 >= (r.0 + r.2) * 0.5,
        };
    }
    match bounds([stepper, go, back].into_iter().flatten()) {
        Some(b) if contains(grow(b, PANEL_MARGIN_PX), at) => SkipHit::Nothing,
        Some(_) => SkipHit::Outside,
        // No target resolved: do not guess "outside".
        None => SkipHit::Nothing,
    }
}

/// The Sort bar's tap area: the SortCard's column (`card_x0` +
/// [`SORT_CARD_WIDTH`]) joined with the bar's text box, at least
/// [`SORT_MIN_HEIGHT`] tall around the text.
pub fn sort_bar_area(card_x0: f64, text: Area) -> Option<Area> {
    let ok = [card_x0, text.0, text.1, text.2, text.3]
        .iter()
        .all(|v| v.is_finite());
    if !ok || text.2 < text.0 || text.3 < text.1 {
        return None;
    }
    let cy = (text.1 + text.3) * 0.5;
    let half = ((text.3 - text.1) * 0.5).max(SORT_MIN_HEIGHT * 0.5);
    Some((
        card_x0.min(text.0),
        cy - half,
        (card_x0 + SORT_CARD_WIDTH).max(text.2),
        cy + half,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use FilterGrid::{Categories as C, Items as I};

    fn view() -> FilterView {
        FilterView {
            categories: vec![
                (0, (100.0, 100.0, 332.0, 132.0)),
                (1, (100.0, 132.0, 332.0, 164.0)),
            ],
            items: vec![
                (0, (400.0, 100.0, 508.0, 126.0)),
                (1, (508.0, 100.0, 616.0, 126.0)),
                (2, (400.0, 126.0, 508.0, 152.0)),
            ],
            return_clip: Some((100.0, 400.0, 200.0, 430.0)),
            deselect_clip: Some((220.0, 400.0, 332.0, 430.0)),
            reset_clip: Some((400.0, 380.0, 616.0, 410.0)),
            grids: vec![(100.0, 100.0, 332.0, 452.0), (400.0, 100.0, 616.0, 366.0)],
        }
    }

    #[test]
    fn hits() {
        let v = view();
        assert_eq!(filter_hit(&v, (150.0, 140.0)), FilterHit::Category(1));
        assert_eq!(filter_hit(&v, (520.0, 110.0)), FilterHit::Item(1));
        assert_eq!(filter_hit(&v, (150.0, 410.0)), FilterHit::Return);
        assert_eq!(filter_hit(&v, (300.0, 410.0)), FilterHit::DeselectAll);
        assert_eq!(filter_hit(&v, (500.0, 390.0)), FilterHit::GroupReset);
        assert_eq!(filter_hit(&v, (500.0, 300.0)), FilterHit::Nothing);
        assert_eq!(filter_hit(&v, (1000.0, 300.0)), FilterHit::Outside);
        assert_eq!(
            filter_hit(&FilterView::default(), (1.0, 1.0)),
            FilterHit::Outside
        );
    }

    #[test]
    fn category_from_categories() {
        assert_eq!(
            plan_filter(C, 3, C, true, None),
            Some(vec![
                FilterStep::Select { grid: C, index: 3 },
                FilterStep::Start { focus: C }
            ])
        );
    }

    #[test]
    fn category_from_items_goes_back_first() {
        assert_eq!(
            plan_filter(C, 1, I, true, Some(4)),
            Some(vec![
                FilterStep::Select { grid: I, index: 4 },
                FilterStep::ToCategories,
                FilterStep::Select { grid: C, index: 1 },
                FilterStep::Start { focus: C }
            ])
        );
        assert_eq!(
            plan_filter(C, 1, I, false, None),
            Some(vec![
                FilterStep::ToCategories,
                FilterStep::Select { grid: C, index: 1 },
                FilterStep::Start { focus: C }
            ])
        );
    }

    #[test]
    fn item_from_categories_enters_first() {
        assert_eq!(
            plan_filter(I, 2, C, true, None),
            Some(vec![
                FilterStep::Start { focus: C },
                FilterStep::Select { grid: I, index: 2 },
                FilterStep::Start { focus: I }
            ])
        );
        assert_eq!(
            plan_filter(I, 2, C, false, None),
            None,
            "return/deselect current"
        );
        assert_eq!(
            plan_filter(I, 2, I, false, None),
            Some(vec![
                FilterStep::Select { grid: I, index: 2 },
                FilterStep::Start { focus: I }
            ])
        );
    }

    #[test]
    fn row_starts() {
        let items = view().items;
        assert_eq!(row_start(&items, 1), Some(0));
        assert_eq!(row_start(&items, 0), Some(0));
        assert_eq!(row_start(&items, 2), Some(2));
        assert_eq!(row_start(&items, 9), None);
    }

    #[test]
    fn stage_skip() {
        let st = Some((500.0, 300.0, 780.0, 360.0));
        let go = Some((700.0, 400.0, 860.0, 450.0));
        let back = Some((420.0, 400.0, 580.0, 450.0));
        assert_eq!(
            skip_hit(st, go, back, (520.0, 330.0)),
            SkipHit::Stepper { right: false }
        );
        assert_eq!(
            skip_hit(st, go, back, (760.0, 330.0)),
            SkipHit::Stepper { right: true }
        );
        assert_eq!(skip_hit(st, go, back, (800.0, 420.0)), SkipHit::Go);
        assert_eq!(skip_hit(st, go, back, (450.0, 420.0)), SkipHit::Back);
        assert_eq!(skip_hit(st, go, back, (640.0, 420.0)), SkipHit::Nothing);
        assert_eq!(skip_hit(st, go, back, (100.0, 100.0)), SkipHit::Outside);
        assert_eq!(skip_hit(None, None, None, (100.0, 100.0)), SkipHit::Nothing);
    }

    #[test]
    fn sort_area() {
        let a = sort_bar_area(439.0, (449.0, 640.0, 700.0, 660.0)).unwrap();
        assert_eq!(a, (439.0, 630.0, 841.0, 670.0));
        let tall = sort_bar_area(439.0, (449.0, 600.0, 900.0, 700.0)).unwrap();
        assert_eq!(tall, (439.0, 600.0, 900.0, 700.0));
        assert_eq!(sort_bar_area(f64::NAN, (0.0, 0.0, 1.0, 1.0)), None);
        assert_eq!(sort_bar_area(0.0, (5.0, 0.0, 1.0, 1.0)), None);
    }
}
