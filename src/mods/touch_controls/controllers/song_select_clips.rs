//! Song select's AFP clip targets (design §4.2 `clip_rect`, §4.3 song_select
//! difficulty / ten-key bullets, §4.7 filter / stage skip): the difficulty
//! window's slots, the side panels' ten-key legend and the overlays'
//! VirtualButton visuals have no Component geometry — they are clips of
//! BM2D layers, read through libafp.
//!
//! **Layers.** Found without any offset: the first BM2D pool slot whose
//! layer resolves the kind's child clips ([`Kind::children`]) —
//! the DifficultyPanel's `music_difficulty_root` (it holds both players'
//! slot lists and the ready markers), and the layer holding both sides'
//! legends. A found layer id is cached and re-validated (its children
//! still resolve) on every use; a miss is retried at most every
//! [`RETRY_MS`] and warned once per kind. A hidden layer (`afp_layer_get_info`
//! visible bit) yields no targets. [`ClipCache::forget`] drops the cache
//! (window change, scene change) — the difficulty layer is rebuilt every
//! time the window opens.
//!
//! **Reads** (each bounded: ≤ 10 slots, ≤ 22 keys): [`ClipCache::slots`]
//! (each slot's `base_usr` card — the slot clip's own bounds also cover
//! its hidden score / effect children and overlap the neighbours),
//! [`ClipCache::current_slot`] (the slot whose `current_ef1_usr` marker is
//! shown — the panel's own "selected and on the list row" drawing),
//! [`ClipCache::tenkeys`]. A clip counts only when it and every clip above
//! it on its path are visible; rectangles are the drawn bounds
//! (`ui_tree::clip_draw_rect` — a legend key's full bounds run off the
//! panel through a mask child).
//!
//! Game thread only (frame pump, topmost emitter).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::log_warn;
use crate::services::bm2d_api;
use crate::services::ui_tree::{self, Rect};

use super::song_select_panels::{self as panels, Area, DIFFICULTY_SLOTS, TENKEY_KEYS};
use super::special_folders_logic::{self as special, SideItem, DAN_ROWS, OPTION_ITEMS, SIDE_ITEMS};

/// Minimum time between two pool scans for a missing layer.
pub const RETRY_MS: u64 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Difficulty,
    Tenkey,
    /// The filter overlay's `filter_root` (R51).
    Filter,
    /// The stage-skip overlay's `stage_skip_root` (R53).
    StageSkip,
    /// The Grade folder's dan list (GradePanel's `select_music_danrank`
    /// `root`).
    DanList,
    /// The dan entrance (GradePreparePanel's `dan_entrance`).
    DanEntrance,
    /// The folder confirmation dialog (`confimation_danrank` /
    /// `brave_warning`: its yes / no buttons).
    FolderConfirm,
}

/// Kinds cached.
const KINDS: usize = 7;

impl Kind {
    fn index(self) -> usize {
        match self {
            Kind::Difficulty => 0,
            Kind::Tenkey => 1,
            Kind::Filter => 2,
            Kind::StageSkip => 3,
            Kind::DanList => 4,
            Kind::DanEntrance => 5,
            Kind::FolderConfirm => 6,
        }
    }

    fn children(self) -> &'static [&'static str] {
        match self {
            Kind::Difficulty => &[
                "difficulty1p_usr/dif01_usr",
                "difficulty2p_usr/dif01_usr",
                "ready_1p_usr",
            ],
            Kind::Tenkey => &[
                "side_1p_usr/tenkey1p_usr/tenkey0_usr",
                "side_2p_usr/tenkey2p_usr/tenkey00_usr",
            ],
            Kind::Filter => &[
                FILTER_RETURN,
                FILTER_DESELECT_ALL,
                FILTER_GROUP_RESET,
                "dummy_conditions_usr",
            ],
            Kind::StageSkip => &[SKIP_STEPPER, SKIP_GO, SKIP_BACK, "timer_l_usr"],
            Kind::DanList => &["danlist_usr/dan_hover_usr", "dan_music_display_usr"],
            Kind::DanEntrance => &special::ENTRANCE_BUTTONS,
            Kind::FolderConfirm => &[special::CONFIRM_YES, special::CONFIRM_NO, "base_usr"],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Difficulty => "difficulty window (music_difficulty_root)",
            Kind::Tenkey => "ten-key legend",
            Kind::Filter => "filter overlay (filter_root)",
            Kind::StageSkip => "stage-skip overlay (stage_skip_root)",
            Kind::DanList => "dan list (select_music_danrank root)",
            Kind::DanEntrance => "dan entrance (dan_entrance)",
            Kind::FolderConfirm => "folder confirmation (button_usr yes / no)",
        }
    }
}

/// The filter's VirtualButton visuals (FilterPanel's `filter_root`, the
/// clips their select callbacks relabel; research B §4.4).
pub const FILTER_RETURN: &str = "button_return_usr";
pub const FILTER_DESELECT_ALL: &str = "button_deselect_all_usr";
pub const FILTER_GROUP_RESET: &str = "switch_usr/button_usr";
/// The stage-skip visuals (StageSkipPanel's `stage_skip_root`).
pub const SKIP_STEPPER: &str = "skip_stage_usr";
pub const SKIP_GO: &str = "button_r_usr";
pub const SKIP_BACK: &str = "button_l_usr";

static WARNED: [AtomicBool; KINDS] = [
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
];

#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    layer: Option<u32>,
    last_scan_ms: Option<u64>,
    /// Consecutive scans that found nothing (the window's layer can be
    /// built a frame after its panel turns on: warn from the second).
    misses: u32,
}

/// Cached layer ids per [`Kind`].
#[derive(Debug, Default)]
pub struct ClipCache {
    entries: [Entry; KINDS],
}

/// The shared cache (the controller and the outline diagnostic).
pub static CACHE: Mutex<ClipCache> = Mutex::new(ClipCache::new());

fn area(r: Rect) -> Option<Area> {
    r.is_finite().then_some((r.x0, r.y0, r.x1, r.y1))
}

impl ClipCache {
    pub const fn new() -> Self {
        Self {
            entries: [Entry {
                layer: None,
                last_scan_ms: None,
                misses: 0,
            }; KINDS],
        }
    }

    /// Drop every cached layer (window or scene change).
    pub fn forget(&mut self) {
        *self = Self::new();
    }

    /// The kind's layer, when present and visible.
    pub fn layer(&mut self, kind: Kind, now_ms: u64) -> Option<u32> {
        let children = kind.children();
        let e = self.entries.get_mut(kind.index())?;
        if let Some(l) = e.layer {
            if bm2d_api::layer_has_children(l, children) {
                return layer_visible(l).then_some(l);
            }
            e.layer = None;
        }
        if e.last_scan_ms
            .is_some_and(|t| now_ms.saturating_sub(t) < RETRY_MS)
        {
            return None;
        }
        e.last_scan_ms = Some(now_ms);
        e.layer = bm2d_api::find_layer_by_children(children);
        match e.layer {
            Some(l) => {
                e.misses = 0;
                layer_visible(l).then_some(l)
            }
            None => {
                e.misses = e.misses.saturating_add(1);
                if e.misses < 2 {
                    return None;
                }
                if let Some(w) = WARNED.get(kind.index()) {
                    if !w.swap(true, Ordering::Relaxed) {
                        log_warn!(
                            "TouchControls: no BM2D layer holds the {} clips -- those taps are ignored (warned once)",
                            kind.label()
                        );
                    }
                }
                None
            }
        }
    }

    /// Every visible difficulty slot `(side, slot, rect)`.
    pub fn slots(&mut self, now_ms: u64) -> Vec<(usize, usize, Area)> {
        let Some(layer) = self.layer(Kind::Difficulty, now_ms) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2 * DIFFICULTY_SLOTS);
        for side in 0..2 {
            for slot in 0..DIFFICULTY_SLOTS {
                let r = panels::difficulty_card_path(side, slot)
                    .and_then(|p| ui_tree::clip_draw_rect(layer, &p))
                    .and_then(area);
                if let Some(r) = r {
                    out.push((side, slot, r));
                }
            }
        }
        out
    }

    /// `side`'s slot whose "current" marker is shown (`None`: the side is
    /// on the option row, the panel is closed, or no marker resolves).
    pub fn current_slot(&mut self, side: usize, now_ms: u64) -> Option<usize> {
        let layer = self.layer(Kind::Difficulty, now_ms)?;
        (0..DIFFICULTY_SLOTS).find(|&slot| {
            panels::difficulty_current_path(side, slot)
                .is_some_and(|p| ui_tree::clip_visible(layer, &p) == Some(true))
        })
    }

    /// Every visible legend key `(side, key, rect)`.
    pub fn tenkeys(&mut self, now_ms: u64) -> Vec<(usize, usize, Area)> {
        let Some(layer) = self.layer(Kind::Tenkey, now_ms) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2 * TENKEY_KEYS);
        for side in 0..2 {
            for key in 0..TENKEY_KEYS {
                let r = panels::tenkey_path(side, key)
                    .and_then(|p| ui_tree::clip_draw_rect(layer, &p))
                    .and_then(area);
                if let Some(r) = r {
                    out.push((side, key, r));
                }
            }
        }
        out
    }

    /// Every visible difficulty option-row item `(side, item, rect)`
    /// ("options" / "back", the difficulty layer).
    pub fn option_items(&mut self, now_ms: u64) -> Vec<(usize, usize, Area)> {
        let Some(layer) = self.layer(Kind::Difficulty, now_ms) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2 * OPTION_ITEMS);
        for side in 0..2 {
            for item in 0..OPTION_ITEMS {
                let r = special::option_item_path(side, item)
                    .and_then(|p| ui_tree::clip_draw_rect(layer, &p))
                    .and_then(area);
                if let Some(r) = r {
                    out.push((side, item, r));
                }
            }
        }
        out
    }

    /// Every visible side-panel target `(side, item, rect)` (the legend's
    /// layer, `select_music_root`).
    pub fn side_items(&mut self, now_ms: u64) -> Vec<(usize, SideItem, Area)> {
        let Some(layer) = self.layer(Kind::Tenkey, now_ms) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2 * SIDE_ITEMS.len());
        for side in 0..2 {
            for item in SIDE_ITEMS {
                let r = special::side_item_path(side, item)
                    .and_then(|p| ui_tree::clip_draw_rect(layer, &p))
                    .and_then(area);
                if let Some(r) = r {
                    out.push((side, item, r));
                }
            }
        }
        out
    }

    /// Every visible dan-list row `(row, rect)`.
    pub fn dan_rows(&mut self, now_ms: u64) -> Vec<(usize, Area)> {
        let Some(layer) = self.layer(Kind::DanList, now_ms) else {
            return Vec::new();
        };
        DAN_ROWS
            .iter()
            .enumerate()
            .filter_map(|(row, p)| {
                ui_tree::clip_draw_rect(layer, p)
                    .and_then(area)
                    .map(|r| (row, r))
            })
            .collect()
    }

    /// The drawn rects of `paths` under `kind`'s layer (each `None` when
    /// hidden / unresolved; all `None` without the layer).
    pub fn targets<const N: usize>(
        &mut self,
        kind: Kind,
        paths: [&str; N],
        now_ms: u64,
    ) -> [Option<Area>; N] {
        let Some(layer) = self.layer(kind, now_ms) else {
            return [None; N];
        };
        paths.map(|p| ui_tree::clip_draw_rect(layer, p).and_then(area))
    }
}

/// The layer's visible bit (true when it cannot be read).
fn layer_visible(layer: u32) -> bool {
    bm2d_api::layer_get_info_raw(layer).map_or(true, |i| i.visible)
}

/// Run `f` on the shared cache (`None` if it is busy — never blocks).
pub fn with_cache<R>(f: impl FnOnce(&mut ClipCache) -> R) -> Option<R> {
    let mut g = CACHE.try_lock().ok()?;
    Some(f(&mut g))
}
