//! The mod menu's touch hit map (design §4.4, R34): a canvas point → the
//! menu element under it, from the shared `layout` geometry, plus the
//! drag / scrollbar → scroll mappings.
//!
//! Zones, in priority order:
//! - outside the modal (60,60 1160×600) — closes the menu;
//! - the tab strip: 260-px cells from x 76 (each label's centre ± 130),
//!   y 108..152;
//! - the scrollbar (only when the list overflows a page): x ≥ 1192 over its
//!   track;
//! - PLAYER tab: the pinned side selector's band (y 152..186);
//! - a row band (the selection bar's 34-px band, from 4 px above the row
//!   text) holding a row: its label half (x < 640), or in the value half
//!   (R83) the `<` arrow's zone (640..796), the value text (796..1136) or
//!   the `>` arrow's zone (from 1136) — see [`row_tap`] for what each does
//!   per row kind;
//! - anything else inside the modal (title, footer, empty slots).
//!
//! The glue re-reads the live view for every event, so a hit always
//! matches what is drawn after a rebuild.
//!
//! Pure and `crate::`-free (`scripts/validate_mod_menu.sh`).

use super::layout::{
    list_start_y, scroll_track, thumb_height, visible_rows, ARROW_HIT_HALF, ARROW_L_X, ARROW_R_X,
    MODAL_H, MODAL_W, MODAL_X, MODAL_Y, ROW_H, SCROLL_W, SCROLL_X, SELBAR_H, SELBAR_W, SELBAR_X,
    SELBAR_Y_OFF, TAB_IND_W, TAB_IND_X_OFF, TAB_SPACING, TAB_X0, TAB_Y,
};

/// Left edge of the first tab cell (the underline's left edge minus half
/// the gap between underlines).
pub const TAB_CELL_X0: f32 = TAB_X0 + TAB_IND_X_OFF - (TAB_SPACING - TAB_IND_W) / 2.0;
pub const TAB_BAND_TOP: f32 = TAB_Y - 8.0;
/// The first row band's top (the selection bar sits 4 px above the text).
const BAND_OFF: f32 = SELBAR_Y_OFF;
/// Left edge of the scrollbar's touch zone (the drawn bar is 6 px wide).
pub const SCROLL_ZONE_X0: f32 = SCROLL_X - 8.0;
/// The value area = the right half of the row bar.
pub const VALUE_X0: f32 = SELBAR_X + SELBAR_W / 2.0;
/// The `<` zone ends / the `>` zone starts here (the arrow glyph columns
/// ± [`ARROW_HIT_HALF`]).
pub const ARROW_L_X1: f32 = ARROW_L_X + ARROW_HIT_HALF;
pub const ARROW_R_X0: f32 = ARROW_R_X - ARROW_HIT_HALF;

/// What the hit test needs of the menu's live state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// Number of tabs in the strip.
    pub tabs: usize,
    /// The PLAYER SETTINGS tab is active (pinned selector, rows one band lower).
    pub player_tab: bool,
    /// First visible row index.
    pub scroll: usize,
    /// Rows in the active tab's list.
    pub rows: usize,
}

impl View {
    pub fn page(&self) -> usize {
        visible_rows(self.player_tab)
    }

    pub fn overflows(&self) -> bool {
        self.rows > self.page()
    }
}

/// Where in a row band a point lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Label,
    /// The `<` arrow's zone (the value area's left part): decrease.
    ArrowLeft,
    /// The value text between the arrows.
    Value,
    /// The `>` arrow's zone (the value area's right part): increase.
    ArrowRight,
}

/// A row's kind as the tap table needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowClass {
    Boolean,
    Scalar,
    Enum,
    Action,
    Header,
}

/// What a tap on a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTap {
    /// Select the row only.
    Select,
    /// Select it and edit it through the touch edit path (`up` = increase
    /// / next; booleans toggle, actions fire).
    Edit { up: bool },
}

/// R83's row tap table: a boolean toggles on a tap anywhere on its row;
/// scalars and enums step down / up on their `<` / `>` zones (enums wrap,
/// scalars clamp — `RowKind::touch_edit`), an enum's value text = next, a
/// scalar's value text and every label only select; an action fires from
/// its value side.
pub fn row_tap(class: RowClass, zone: Zone) -> RowTap {
    match (class, zone) {
        (RowClass::Boolean, _) => RowTap::Edit { up: true },
        (RowClass::Header, _) | (_, Zone::Label) => RowTap::Select,
        (RowClass::Scalar | RowClass::Enum, Zone::ArrowLeft) => RowTap::Edit { up: false },
        (RowClass::Scalar | RowClass::Enum, Zone::ArrowRight) => RowTap::Edit { up: true },
        (RowClass::Enum, Zone::Value) => RowTap::Edit { up: true },
        (RowClass::Scalar, Zone::Value) => RowTap::Select,
        (RowClass::Action, _) => RowTap::Edit { up: true },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Outside,
    /// Inside the modal, on nothing interactive.
    Modal,
    Tab(usize),
    /// The PLAYER tab's pinned side selector.
    Selector(Zone),
    Row {
        index: usize,
        zone: Zone,
    },
    Scrollbar,
}

pub fn zone(x: f32) -> Zone {
    if x < VALUE_X0 {
        Zone::Label
    } else if x < ARROW_L_X1 {
        Zone::ArrowLeft
    } else if x < ARROW_R_X0 {
        Zone::Value
    } else {
        Zone::ArrowRight
    }
}

pub fn hit(view: &View, x: f32, y: f32) -> Hit {
    if !(MODAL_X..MODAL_X + MODAL_W).contains(&x) || !(MODAL_Y..MODAL_Y + MODAL_H).contains(&y) {
        return Hit::Outside;
    }
    let list_top = super::layout::LIST_START_Y + BAND_OFF;
    if (TAB_BAND_TOP..list_top).contains(&y) {
        let cell = (x - TAB_CELL_X0) / TAB_SPACING;
        if cell >= 0.0 && (cell as usize) < view.tabs {
            return Hit::Tab(cell as usize);
        }
        return Hit::Modal;
    }
    let page = view.page();
    if view.overflows() && x >= SCROLL_ZONE_X0 {
        let (ty, th) = scroll_track(view.player_tab);
        if (ty..ty + th).contains(&y) {
            return Hit::Scrollbar;
        }
    }
    if view.player_tab && (list_top..list_top + ROW_H).contains(&y) {
        return Hit::Selector(zone(x));
    }
    let top = list_start_y(view.player_tab) + BAND_OFF;
    if y >= top {
        let slot = ((y - top) / ROW_H) as usize;
        let index = view.scroll + slot;
        if slot < page && index < view.rows {
            return Hit::Row {
                index,
                zone: zone(x),
            };
        }
    }
    Hit::Modal
}

/// The drawn rectangle `(x0, y0, x1, y1)` of a hit's element, for the touch
/// press highlight: a tab's cell, the selector's or a row's selection bar,
/// the scrollbar track. `None` for the modal background and outside.
pub fn element_rect(view: &View, hit: Hit) -> Option<(f32, f32, f32, f32)> {
    let bar = |top: f32| (SELBAR_X, top, SELBAR_X + SELBAR_W, top + SELBAR_H);
    match hit {
        Hit::Outside | Hit::Modal => None,
        Hit::Tab(i) => {
            let x0 = TAB_CELL_X0 + i as f32 * TAB_SPACING;
            let list_top = super::layout::LIST_START_Y + BAND_OFF;
            Some((x0, TAB_BAND_TOP, x0 + TAB_SPACING, list_top))
        }
        Hit::Selector(_) => Some(bar(super::layout::LIST_START_Y + BAND_OFF)),
        Hit::Row { index, .. } => {
            let slot = index.checked_sub(view.scroll)?;
            if slot >= view.page() || index >= view.rows {
                return None;
            }
            let top = list_start_y(view.player_tab) + BAND_OFF + slot as f32 * ROW_H;
            Some(bar(top))
        }
        Hit::Scrollbar => {
            let (ty, th) = scroll_track(view.player_tab);
            Some((SCROLL_X - 4.0, ty, SCROLL_X + SCROLL_W + 4.0, ty + th))
        }
    }
}

/// The scroll that puts the scrollbar thumb's centre under canvas `y`.
pub fn scroll_for_track_y(view: &View, y: f32) -> usize {
    let page = view.page();
    if view.rows <= page {
        return 0;
    }
    let (ty, th) = scroll_track(view.player_tab);
    let thumb = thumb_height(th, view.rows, page);
    let usable = th - thumb;
    if usable <= 0.0 {
        return 0;
    }
    let pos = ((y - ty - thumb / 2.0) / usable).clamp(0.0, 1.0);
    (pos * (view.rows - page) as f32).round() as usize
}

/// A list drag: finger travel → whole rows. Finger up (negative dy) scrolls
/// to later rows, like a scroll view.
#[derive(Clone, Copy, Debug, Default)]
pub struct DragRows {
    acc: f32,
}

impl DragRows {
    /// Feed one Drag delta; returns the rows to scroll by (+ = later).
    pub fn feed(&mut self, dy: f32) -> i32 {
        if !dy.is_finite() {
            return 0;
        }
        self.acc -= dy;
        let rows = (self.acc / ROW_H).trunc();
        self.acc -= rows * ROW_H;
        rows as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods_view(scroll: usize, rows: usize) -> View {
        View {
            tabs: 4,
            player_tab: false,
            scroll,
            rows,
        }
    }

    #[test]
    fn constants() {
        assert_eq!(TAB_CELL_X0, 76.0);
        assert_eq!(VALUE_X0, 640.0);
        assert_eq!(ARROW_L_X1, 796.0);
        assert_eq!(ARROW_R_X0, 1136.0);
        assert_eq!(super::super::layout::VALUE_CX, 966.0);
        assert_eq!(SCROLL_ZONE_X0, 1192.0);
    }

    #[test]
    fn zones_on_the_mods_tab() {
        let v = mods_view(3, 20);
        assert_eq!(hit(&v, 206.0, 130.0), Hit::Tab(0));
        assert_eq!(
            hit(&v, 640.0, 160.0),
            Hit::Row {
                index: 3,
                zone: Zone::ArrowLeft
            }
        );
        assert_eq!(
            hit(&v, 300.0, 160.0),
            Hit::Row {
                index: 3,
                zone: Zone::Label
            }
        );
        assert_eq!(
            hit(&v, 700.0, 160.0),
            Hit::Row {
                index: 3,
                zone: Zone::ArrowLeft
            }
        );
        assert_eq!(
            hit(&v, 1100.0, 160.0),
            Hit::Row {
                index: 3,
                zone: Zone::Value
            }
        );
        assert_eq!(
            hit(&v, 1150.0, 160.0),
            Hit::Row {
                index: 3,
                zone: Zone::ArrowRight
            }
        );
        assert_eq!(hit(&v, 1205.0, 300.0), Hit::Scrollbar);
        assert_eq!(hit(&v, 30.0, 30.0), Hit::Outside);
        assert_eq!(hit(&v, 640.0, 665.0), Hit::Outside);
        assert_eq!(hit(&v, 1225.0, 300.0), Hit::Outside);
        // Title and footer: inside, nothing.
        assert_eq!(hit(&v, 300.0, 80.0), Hit::Modal);
        assert_eq!(hit(&v, 300.0, 600.0), Hit::Modal);
    }

    #[test]
    fn tab_cells() {
        let v = mods_view(0, 5);
        assert_eq!(hit(&v, 76.0, 108.0), Hit::Tab(0));
        assert_eq!(hit(&v, 335.9, 151.9), Hit::Tab(0));
        assert_eq!(hit(&v, 336.0, 120.0), Hit::Tab(1));
        assert_eq!(hit(&v, 726.0, 120.0), Hit::Tab(2));
        assert_eq!(hit(&v, 986.0, 120.0), Hit::Tab(3));
        assert_eq!(hit(&v, 1115.9, 120.0), Hit::Tab(3));
        // Past the last cell (the N/M indicator) and left of the first.
        assert_eq!(hit(&v, 1150.0, 120.0), Hit::Modal);
        assert_eq!(hit(&v, 70.0, 120.0), Hit::Modal);
        assert_eq!(hit(&v, 300.0, 107.9), Hit::Modal);
    }

    #[test]
    fn row_bands_and_list_end() {
        let v = mods_view(0, 5);
        // Band k spans 152 + 34k .. 186 + 34k.
        assert_eq!(
            hit(&v, 300.0, 152.0),
            Hit::Row {
                index: 0,
                zone: Zone::Label
            }
        );
        assert_eq!(
            hit(&v, 300.0, 185.9),
            Hit::Row {
                index: 0,
                zone: Zone::Label
            }
        );
        assert_eq!(
            hit(&v, 300.0, 186.0),
            Hit::Row {
                index: 1,
                zone: Zone::Label
            }
        );
        assert_eq!(
            hit(&v, 300.0, 152.0 + 4.0 * 34.0 + 1.0),
            Hit::Row {
                index: 4,
                zone: Zone::Label
            }
        );
        // Past the 5th row: empty slot.
        assert_eq!(hit(&v, 300.0, 152.0 + 5.0 * 34.0 + 1.0), Hit::Modal);
        // No overflow: no scrollbar, the band reaches the modal edge.
        assert_eq!(
            hit(&v, 1205.0, 160.0),
            Hit::Row {
                index: 0,
                zone: Zone::ArrowRight
            }
        );
        // Full page: 12 bands, then nothing.
        let v = mods_view(10, 40);
        assert_eq!(
            hit(&v, 300.0, 152.0 + 11.0 * 34.0 + 1.0),
            Hit::Row {
                index: 21,
                zone: Zone::Label
            }
        );
        assert_eq!(hit(&v, 300.0, 152.0 + 12.0 * 34.0 + 1.0), Hit::Modal);
        assert_eq!(
            hit(&v, 1191.9, 200.0),
            Hit::Row {
                index: 11,
                zone: Zone::ArrowRight
            }
        );
    }

    #[test]
    fn player_tab_origin() {
        let v = View {
            tabs: 4,
            player_tab: true,
            scroll: 2,
            rows: 30,
        };
        assert_eq!(v.page(), 11);
        assert_eq!(hit(&v, 300.0, 160.0), Hit::Selector(Zone::Label));
        assert_eq!(hit(&v, 1000.0, 185.9), Hit::Selector(Zone::Value));
        assert_eq!(
            hit(&v, 300.0, 194.0),
            Hit::Row {
                index: 2,
                zone: Zone::Label
            }
        );
        assert_eq!(
            hit(&v, 700.0, 186.0 + 10.0 * 34.0 + 1.0),
            Hit::Row {
                index: 12,
                zone: Zone::ArrowLeft
            }
        );
        assert_eq!(hit(&v, 300.0, 186.0 + 11.0 * 34.0 + 1.0), Hit::Modal);
        // The PLAYER track starts one band lower.
        assert_eq!(hit(&v, 1205.0, 170.0), Hit::Selector(Zone::ArrowRight));
        assert_eq!(hit(&v, 1205.0, 190.0), Hit::Scrollbar);
        // Not the player tab: the same y is row `scroll`.
        let v = View {
            player_tab: false,
            ..v
        };
        assert_eq!(
            hit(&v, 300.0, 160.0),
            Hit::Row {
                index: 2,
                zone: Zone::Label
            }
        );
    }

    #[test]
    fn scrollbar_maps_thumb_centre() {
        let v = mods_view(0, 48);
        // Track 152..568 (416), thumb 416*12/48 = 104, usable 312.
        assert_eq!(scroll_for_track_y(&v, 152.0), 0);
        assert_eq!(scroll_for_track_y(&v, 152.0 + 52.0), 0);
        assert_eq!(scroll_for_track_y(&v, 152.0 + 52.0 + 156.0), 18);
        assert_eq!(scroll_for_track_y(&v, 568.0 - 52.0), 36);
        assert_eq!(scroll_for_track_y(&v, 900.0), 36);
        assert_eq!(scroll_for_track_y(&v, -50.0), 0);
        // No overflow: always the top.
        assert_eq!(scroll_for_track_y(&mods_view(0, 12), 500.0), 0);
    }

    #[test]
    fn element_rects_follow_the_drawing() {
        let v = mods_view(3, 20);
        // Every point of an element lies inside its rect.
        for (x, y) in [
            (206.0, 130.0),
            (300.0, 160.0),
            (1100.0, 300.0),
            (1205.0, 300.0),
        ] {
            let h = hit(&v, x, y);
            let (x0, y0, x1, y1) = element_rect(&v, h).expect("rect");
            assert!(x0 <= x && x < x1 && y0 <= y && y < y1, "{h:?} at ({x},{y})");
        }
        assert_eq!(
            element_rect(&v, Hit::Tab(1)),
            Some((336.0, 108.0, 596.0, 152.0))
        );
        // Row 3 is the first visible slot: its selection bar, 30 px high.
        let row = |index| Hit::Row {
            index,
            zone: Zone::Label,
        };
        assert_eq!(element_rect(&v, row(3)), Some((76.0, 152.0, 1204.0, 182.0)));
        assert_eq!(element_rect(&v, row(5)), Some((76.0, 220.0, 1204.0, 250.0)));
        // Scrolled out of the window, or past the list: none.
        assert_eq!(element_rect(&v, row(2)), None);
        assert_eq!(element_rect(&v, row(15)), None);
        assert_eq!(element_rect(&v, row(20)), None);
        assert_eq!(element_rect(&v, Hit::Modal), None);
        assert_eq!(element_rect(&v, Hit::Outside), None);
        assert_eq!(
            element_rect(&v, Hit::Scrollbar),
            Some((1196.0, 152.0, 1210.0, 568.0))
        );
        // PLAYER: the selector bar on the first band, rows one band lower.
        let p = View {
            player_tab: true,
            scroll: 0,
            ..v
        };
        assert_eq!(
            element_rect(&p, Hit::Selector(Zone::Label)),
            Some((76.0, 152.0, 1204.0, 182.0))
        );
        assert_eq!(element_rect(&p, row(0)), Some((76.0, 186.0, 1204.0, 216.0)));
    }

    #[test]
    fn zones_split_the_value_half_at_the_arrows() {
        assert_eq!(zone(639.9), Zone::Label);
        assert_eq!(zone(640.0), Zone::ArrowLeft);
        assert_eq!(zone(795.9), Zone::ArrowLeft);
        assert_eq!(zone(796.0), Zone::Value);
        assert_eq!(zone(1135.9), Zone::Value);
        assert_eq!(zone(1136.0), Zone::ArrowRight);
        // The glyph columns lie inside their zones.
        use super::super::layout::{ARROW_L_X, ARROW_R_X, VALUE_CX};
        assert_eq!(zone(ARROW_L_X), Zone::ArrowLeft);
        assert_eq!(zone(ARROW_R_X), Zone::ArrowRight);
        assert_eq!(zone(VALUE_CX), Zone::Value);
    }

    #[test]
    fn row_tap_table() {
        use RowClass::*;
        use RowTap::*;
        // A boolean toggles on a tap anywhere on its row.
        for z in [Zone::Label, Zone::ArrowLeft, Zone::Value, Zone::ArrowRight] {
            assert_eq!(row_tap(Boolean, z), Edit { up: true }, "{z:?}");
            assert_eq!(row_tap(Header, z), Select);
        }
        // Arrows step scalars and enums.
        for c in [Scalar, Enum] {
            assert_eq!(row_tap(c, Zone::ArrowLeft), Edit { up: false });
            assert_eq!(row_tap(c, Zone::ArrowRight), Edit { up: true });
            assert_eq!(row_tap(c, Zone::Label), Select);
        }
        // Value text: an enum steps to the next value, a scalar only selects.
        assert_eq!(row_tap(Enum, Zone::Value), Edit { up: true });
        assert_eq!(row_tap(Scalar, Zone::Value), Select);
        // Actions fire from their value side only.
        assert_eq!(row_tap(Action, Zone::Label), Select);
        assert_eq!(row_tap(Action, Zone::Value), Edit { up: true });
    }

    #[test]
    fn drag_rows_accumulate() {
        let mut d = DragRows::default();
        assert_eq!(d.feed(-40.0), 1);
        assert_eq!(d.feed(-30.0), 1);
        assert_eq!(d.feed(-1.0), 0);
        assert_eq!(d.feed(10.0), 0);
        assert_eq!(d.feed(30.0), -1);
        assert_eq!(d.feed(-100.0), 2);
        assert_eq!(d.feed(f32::NAN), 0);
        let mut d = DragRows::default();
        assert_eq!(d.feed(-340.0), 10);
    }
}
