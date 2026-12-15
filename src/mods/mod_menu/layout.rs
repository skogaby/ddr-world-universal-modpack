//! The mod menu's canvas geometry (1280×720 logical px) — one source of truth
//! for the renderer (`render.rs`) and the touch hit map (`touch_map.rs`).
//!
//! Pure and `crate::`-free (`scripts/validate_mod_menu.sh`).

/// Visible row slots per page.
pub const VISIBLE_ROWS: usize = 12;

// Modal footprint (the panel texture fills it; text is laid out inside it).
pub const MODAL_X: f32 = 60.0;
pub const MODAL_Y: f32 = 60.0;
pub const MODAL_W: f32 = 1160.0;
pub const MODAL_H: f32 = 600.0;

pub const CONTENT_X: f32 = MODAL_X + 40.0; // 100
pub const RIGHT_X: f32 = MODAL_X + MODAL_W - 40.0; // 1180 (right-aligned column)

pub const TAB_Y: f32 = MODAL_Y + 56.0; // 116
pub const TAB_X0: f32 = CONTENT_X;
pub const TAB_SPACING: f32 = 260.0;

pub const LIST_START_Y: f32 = MODAL_Y + 96.0; // 156
pub const ROW_H: f32 = 34.0;

// PLAYER SETTINGS pinned selector (renders in the original first row band;
// content shifts one band down on that tab).
pub const SELECTOR_Y: f32 = LIST_START_Y;

/// Selection bar: spans the content area behind the selected row.
pub const SELBAR_X: f32 = MODAL_X + 16.0; // 76
pub const SELBAR_W: f32 = MODAL_W - 32.0; // 1128
pub const SELBAR_H: f32 = 30.0;
pub const SELBAR_Y_OFF: f32 = -4.0;

/// Value column (R83): every row value is centred at [`VALUE_CX`]; the
/// selected scalar / enum row draws `<` / `>` centred at [`ARROW_L_X`] /
/// [`ARROW_R_X`] (fixed columns: text width is not measurable, and the
/// ASCII glyphs exist in every game font, unlike `‹` `›`).
pub const ARROW_L_X: f32 = 760.0;
pub const ARROW_R_X: f32 = RIGHT_X - 8.0; // 1172
pub const VALUE_CX: f32 = (ARROW_L_X + ARROW_R_X) / 2.0; // 966
/// Half the width of an arrow's touch target around its glyph centre.
pub const ARROW_HIT_HALF: f32 = 36.0;

/// Active-tab indicator: an underline strip beneath the tab label.
pub const TAB_IND_W: f32 = 220.0;
pub const TAB_IND_H: f32 = 4.0;
pub const TAB_IND_X_OFF: f32 = -4.0;
pub const TAB_IND_Y: f32 = TAB_Y + 30.0;

/// Scrollbar: right edge of the content band, proportional thumb.
pub const SCROLL_X: f32 = MODAL_X + MODAL_W - 20.0; // 1200
pub const SCROLL_W: f32 = 6.0;
pub const SCROLL_TRACK_Y: f32 = LIST_START_Y - 4.0; // 152
pub const SCROLL_TRACK_H: f32 = VISIBLE_ROWS as f32 * ROW_H + 8.0; // 416
pub const SCROLL_THUMB_MIN_H: f32 = 24.0;

/// Visible content rows: the PLAYER tab surrenders its first row band to
/// the pinned side selector.
pub fn visible_rows(player_tab: bool) -> usize {
    if player_tab {
        VISIBLE_ROWS - 1
    } else {
        VISIBLE_ROWS
    }
}

/// Top of a tab's content rows (one band lower on the PLAYER tab).
pub fn list_start_y(player_tab: bool) -> f32 {
    if player_tab {
        LIST_START_Y + ROW_H
    } else {
        LIST_START_Y
    }
}

/// The scrollbar track (y, height) for a tab.
pub fn scroll_track(player_tab: bool) -> (f32, f32) {
    let page = visible_rows(player_tab) as f32;
    (list_start_y(player_tab) - 4.0, page * ROW_H + 8.0)
}

/// The scrollbar thumb height for `rows` rows on a page of `page`.
pub fn thumb_height(track_h: f32, rows: usize, page: usize) -> f32 {
    (track_h * page as f32 / (rows as f32).max(1.0)).max(SCROLL_THUMB_MIN_H)
}
