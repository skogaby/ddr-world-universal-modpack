//! The touch-widget layer (design R42, §4.3 widgets.rs; Step 15).
//!
//! Controllers declare mod-drawn tap targets per frame
//! (`Controller::widgets`, pure specs in [`super::widgets_logic`]); the
//! router hit-tests them before the controller's game targets, and a Tap
//! of a contact that began on a widget calls `Controller::on_widget`.
//! This file draws them: one `overlay_draw` topmost emitter at
//! [`TOPMOST_ORDER`] (40 — above the game UI and the mod menu, below the
//! touch feedback (50) and the operator outlines (90)). Each widget is a 9-sliced body cell plus its label cell from
//! `data_mods/touch_controls/touch_widget_atlas.png` (generated with
//! [`super::widget_atlas`] by `scripts/gen_touch_widget_atlas.py`); a
//! pressed widget flashes (a white cell, ≥ 150 ms) — a private one (the
//! touch pad) lights its whole side's pad, never the key (E4). The atlas missing (a
//! DLL-only deploy) → flat untextured bodies without labels (one WARN).
//! `Body::Smx` widgets (the touch pad's keys and the operator-menu clusters,
//! R80 / R84) draw whole cells of the touch pad atlas — the retired SMX
//! overlay's art (`data_mods/touch_controls/touch_pad_atlas.png`, generated
//! with [`super::pad_atlas`] by `scripts/gen_touch_pad_atlas.py`; loaded
//! once the first one is published) at the "Pad Opacity" setting, its
//! pressed cell on top while flashed; that atlas missing → the touch-atlas
//! body and label instead (one WARN).
//!
//! The router publishes the active controller's list every frame
//! ([`publish`]): an empty list while the mod menu is open or no
//! controller acts, so widgets are hidden then. Any `private` widget
//! visible sets `touch_input`'s widget-privacy flag (R41: no coordinates,
//! hit identities or key indices in any log line meanwhile).
//!
//! Threads: the router (game thread, frame pump) writes the shared state
//! under one leaf lock; the emitter only `try_lock`s it and never calls
//! other services while holding it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::core::deferred_work::{Deadline, Wait};
use crate::services::asset_loader;
use crate::services::overlay_draw::{
    self,
    encode::{Quad, TexQuad},
};
use crate::services::touch_input;
use crate::{log_info, log_warn};

use super::pad_atlas as smx_atlas;

use super::widget_atlas as atlas;
use super::widgets_logic::{self as logic, Body, Label, PressFlash, SmxCell, WidgetId, WidgetList};

/// Above the game UI and the mod menu, below the touch feedback (50).
pub const TOPMOST_ORDER: i32 = 40;
/// Body corner size (canvas px).
const CORNER: f32 = 14.0;
/// Label height as a fraction of the body (text / arrows).
const LABEL_H_FRAC: f32 = 0.56;
const LABEL_PAD: f32 = 10.0;
/// Pressed-flash alpha.
const FLASH_ALPHA: f32 = 0.38;
const FALLBACK_LINE: f32 = 2.0;

static EMITTER_ID: AtomicU32 = AtomicU32::new(0);
static FIRST_EMIT_LOGGED: AtomicBool = AtomicBool::new(false);

struct State {
    list: WidgetList,
    flash: PressFlash,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut g = STATE.lock().ok()?;
    let st = g.get_or_insert_with(|| State {
        list: WidgetList::new(),
        flash: PressFlash::default(),
    });
    Some(f(st))
}

// ── Atlases (frame pump) ─────────────────────────────────────────────

/// One lazily loaded atlas texture (kept for the process lifetime: the
/// handle is never released).
struct AtlasSlot {
    path: &'static str,
    stem: &'static str,
    /// What a WARN calls it and what the widgets degrade to.
    what: &'static str,
    fallback: &'static str,
    tex: AtomicU32,
    pending_hash: AtomicU32,
    handle: Mutex<Option<asset_loader::AssetHandle>>,
    started: AtomicBool,
    warned: AtomicBool,
    deadline: Mutex<Option<Deadline>>,
}

impl AtlasSlot {
    const fn new(
        path: &'static str,
        stem: &'static str,
        what: &'static str,
        fallback: &'static str,
    ) -> Self {
        Self {
            path,
            stem,
            what,
            fallback,
            tex: AtomicU32::new(0),
            pending_hash: AtomicU32::new(0),
            handle: Mutex::new(None),
            started: AtomicBool::new(false),
            warned: AtomicBool::new(false),
            deadline: Mutex::new(None),
        }
    }

    fn texture(&self) -> u32 {
        self.tex.load(Ordering::Acquire)
    }

    fn warn_once(&self, why: std::fmt::Arguments) {
        if !self.warned.swap(true, Ordering::Relaxed) {
            log_warn!("TouchControls: {} {} -- {}", self.what, why, self.fallback);
        }
    }

    fn tick(&self) {
        if self.texture() != 0 {
            return;
        }
        if !self.started.load(Ordering::Acquire) {
            if !asset_loader::is_available() {
                return;
            }
            self.started.store(true, Ordering::Release);
            if !std::path::Path::new(self.path).exists() {
                self.warn_once(format_args!("missing ({})", self.path));
                return;
            }
            match asset_loader::load(self.path, self.stem) {
                Some(handle) => {
                    if let Ok(mut d) = self.deadline.lock() {
                        *d = Some(Deadline::new(Instant::now(), ATLAS_WARN_AFTER));
                    }
                    self.pending_hash.store(handle.name_hash, Ordering::Release);
                    if let Ok(mut slot) = self.handle.lock() {
                        *slot = Some(handle);
                    }
                }
                None => self.warn_once(format_args!("load refused ({})", self.path)),
            }
            return;
        }
        let hash = self.pending_hash.load(Ordering::Acquire);
        if hash == 0 {
            return;
        }
        let Some(deadline) = self.deadline.lock().ok().and_then(|d| *d) else {
            return;
        };
        match deadline.poll(asset_loader::resolve_hash(hash), Instant::now()) {
            Wait::Ready(tex) => {
                self.tex.store(tex.handle, Ordering::Release);
                self.pending_hash.store(0, Ordering::Release);
                log_info!("TouchControls: {} resolved (id={})", self.what, tex.handle);
            }
            Wait::TimedOut => self.warn_once(format_args!(
                "never resolved after {} s ({})",
                ATLAS_WARN_AFTER.as_secs(),
                self.path
            )),
            Wait::Pending => {}
        }
    }
}

const ATLAS_WARN_AFTER: Duration = Duration::from_secs(10);

static ATLAS: AtlasSlot = AtlasSlot::new(
    atlas::ATLAS_PATH,
    atlas::ATLAS_STEM,
    "widget atlas",
    "flat widgets without labels",
);
/// The touch pad atlas (the pad's keys, R80); loaded once a pad key is
/// first published.
static SMX_ATLAS: AtlasSlot = AtlasSlot::new(
    smx_atlas::ATLAS_PATH,
    smx_atlas::ATLAS_STEM,
    "touch pad atlas",
    "touch pad keys drawn with the touch widget atlas",
);
static SMX_WANTED: AtomicBool = AtomicBool::new(false);
/// The pad opacity as a 0..=255 alpha (the pad's keys draw at it).
static SMX_ALPHA: AtomicU32 = AtomicU32::new(153);

/// The opacity the pad atlas cells draw at (percent; "Pad Opacity").
pub fn set_pad_opacity_percent(pct: i32) {
    let pct = pct.clamp(10, 100) as u32;
    SMX_ALPHA.store(pct * 255 / 100, Ordering::Relaxed);
}

fn tick_atlas() {
    ATLAS.tick();
    if SMX_WANTED.load(Ordering::Acquire) {
        SMX_ATLAS.tick();
    }
}

// ── Lifecycle and inputs (game thread) ───────────────────────────────

/// Start (mod enable): register the emitter.
pub fn activate() {
    if EMITTER_ID.load(Ordering::Acquire) == 0 {
        let id = overlay_draw::add_topmost_emitter(TOPMOST_ORDER, emit);
        EMITTER_ID.store(id.unwrap_or(0), Ordering::Release);
        if id.is_none() || !overlay_draw::topmost_ready() {
            log_warn!("TouchControls: topmost emission unavailable -- touch widgets not drawn");
        }
    }
}

/// Stop (mod disable).
pub fn shutdown() {
    let id = EMITTER_ID.swap(0, Ordering::AcqRel);
    if id != 0 {
        overlay_draw::remove_topmost_emitter(id);
    }
    if let Ok(mut g) = STATE.lock() {
        *g = None;
    }
    touch_input::set_widget_privacy(false);
}

/// This frame's widgets (the router, after the controller and the touch
/// pad declared them; empty = none shown). `private_tail` keeps the
/// redaction on after the last private widget hid (the pad's tail). Also
/// ticks the atlas load.
pub fn publish(list: &WidgetList, private_tail: bool) {
    touch_input::set_widget_privacy(list.any_private() || private_tail);
    if list.any_smx() {
        SMX_WANTED.store(true, Ordering::Release);
    }
    let _ = with_state(|st| {
        if st.list != *list {
            st.list.clone_from(list);
        }
    });
    tick_atlas();
}

/// A contact pressed widget `id`.
pub fn press(id: WidgetId) {
    let now = touch_input::now_ms();
    let _ = with_state(|st| st.flash.press(id, now));
}

/// The contact on widget `id` ended.
pub fn release(id: WidgetId) {
    let now = touch_input::now_ms();
    let _ = with_state(|st| st.flash.release(id, now));
}

/// Drop the pressed state (scene change, menu toggle, reset).
pub fn clear_press() {
    let _ = with_state(|st| st.flash.clear());
}

// ── The topmost emitter (render orchestrator) ────────────────────────

/// `0xAABBGGRR` (the topmost path's vertex colour order).
fn abgr(a: f32, r: u8, g: u8, b: u8) -> u32 {
    let a = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | (u32::from(b) << 16) | (u32::from(g) << 8) | u32::from(r)
}

fn corners(r: logic::Rect) -> [[f32; 2]; 4] {
    let (x0, y0, x1, y1) = r;
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn tex(r: logic::Rect, uv: [f32; 4], alpha: f32) -> TexQuad {
    TexQuad {
        corners: corners(r),
        uv,
        color: abgr(alpha, 0xFF, 0xFF, 0xFF),
    }
}

fn flat(r: logic::Rect, color: u32) -> Quad {
    Quad {
        corners: corners(r),
        color,
    }
}

fn body_uv(b: Body) -> [f32; 4] {
    match b.touch_body() {
        Body::Primary => atlas::BODY_PRIMARY,
        Body::Secondary => atlas::BODY_SECONDARY,
        Body::Key | Body::Smx(_) => atlas::BODY_KEY,
    }
}

fn body_flat(b: Body) -> (u8, u8, u8) {
    match b.touch_body() {
        Body::Primary => (0xE8, 0x8A, 0x22),
        Body::Secondary => (0x40, 0x48, 0x5C),
        Body::Key | Body::Smx(_) => (0x2C, 0x2D, 0x32),
    }
}

/// An SMX cell's face and pressed cells.
fn smx_uv(c: SmxCell) -> ([f32; 4], [f32; 4]) {
    match c {
        SmxCell::Key(k) => (
            smx_atlas::KEY_CELLS[usize::from(k).min(smx_atlas::KEY_CELLS.len() - 1)],
            smx_atlas::KEY_PRESSED,
        ),
        SmxCell::Card => (smx_atlas::UTIL_CARD, smx_atlas::UTIL_PRESSED),
        SmxCell::Hide => (smx_atlas::UTIL_HIDE, smx_atlas::UTIL_PRESSED),
        SmxCell::Clear => (smx_atlas::UTIL_CLEAR, smx_atlas::UTIL_PRESSED),
        SmxCell::Cancel => (smx_atlas::UTIL_CANCEL, smx_atlas::UTIL_PRESSED),
        SmxCell::Menu { .. } => (smx_atlas::MENU_OFF, smx_atlas::MENU_PRESSED),
    }
}

/// The label cell and its aspect.
fn label_cell(l: Label) -> Option<([f32; 4], f32)> {
    Some(match l {
        Label::None => return None,
        Label::Continue => atlas::LABEL_CONTINUE,
        Label::Confirm => atlas::LABEL_CONFIRM,
        Label::Back => atlas::LABEL_BACK,
        Label::Cancel => atlas::LABEL_CANCEL,
        Label::Clear => atlas::LABEL_CLEAR,
        Label::Enter => atlas::LABEL_ENTER,
        Label::InsertCard => atlas::LABEL_INSERT_CARD,
        Label::Hide => atlas::LABEL_HIDE,
        Label::Digit(d) => *atlas::DIGITS.get(usize::from(d))?,
        Label::DoubleZero => atlas::LABEL_DOUBLE_ZERO,
        Label::Up => atlas::LABEL_UP,
        Label::Down => atlas::LABEL_DOWN,
        Label::Left => atlas::LABEL_LEFT,
        Label::Right => atlas::LABEL_RIGHT,
        Label::Start => atlas::LABEL_START,
        Label::A => atlas::LABEL_A,
        Label::B => atlas::LABEL_B,
        Label::Reset => atlas::LABEL_RESET,
    })
}

fn emit() {
    let now = touch_input::now_ms();
    let (list, pressed) = {
        let Ok(g) = STATE.try_lock() else {
            return;
        };
        let Some(st) = g.as_ref() else {
            return;
        };
        if st.list.is_empty() {
            return;
        }
        (st.list.clone(), st.flash.shown(now))
    };
    let shader = overlay_draw::default_shader_ptr();
    let tex_id = ATLAS.texture();
    let textured = tex_id != 0 && !shader.is_null();
    let smx_tex = SMX_ATLAS.texture();
    let smx_textured = smx_tex != 0 && !shader.is_null();
    let smx_alpha = SMX_ALPHA.load(Ordering::Relaxed).min(255) as f32 / 255.0;

    let mut flats: Vec<Quad> = Vec::new();
    let mut texq: Vec<TexQuad> = Vec::new();
    let mut smxq: Vec<TexQuad> = Vec::new();
    for s in list.specs() {
        let hot = list.flashed(pressed, s.id);
        if let (Body::Smx(cell), true) = (s.art.body, smx_textured) {
            let (face, lit) = smx_uv(cell);
            let quad = |uv: [f32; 4]| TexQuad {
                corners: match cell {
                    SmxCell::Menu { diamond: true } => logic::diamond_corners(s.rect),
                    _ => corners(s.rect),
                },
                uv,
                color: abgr(smx_alpha, 0xFF, 0xFF, 0xFF),
            };
            smxq.push(quad(face));
            if hot {
                smxq.push(quad(lit));
            }
        } else if textured {
            for (r, uv) in logic::nine_slice(s.rect, CORNER, body_uv(s.art.body), atlas::BODY_INSET)
            {
                texq.push(tex(r, uv, 0.96));
            }
            if let Some((uv, aspect)) = label_cell(s.art.label) {
                if let Some(r) = logic::fit_label(s.rect, aspect, LABEL_H_FRAC, LABEL_PAD) {
                    texq.push(tex(r, uv, 1.0));
                }
            }
            if hot {
                texq.push(tex(s.rect, atlas::WHITE, FLASH_ALPHA));
            }
        } else {
            let (r, g, b) = body_flat(s.art.body);
            let a = if hot { 1.0 } else { 0.85 };
            let (x0, y0, x1, y1) = s.rect;
            flats.push(flat(s.rect, abgr(a, r, g, b)));
            let w = FALLBACK_LINE;
            let edge = abgr(0.9, 0xFF, 0xFF, 0xFF);
            flats.push(flat((x0, y0, x1, y0 + w), edge));
            flats.push(flat((x0, y1 - w, x1, y1), edge));
            flats.push(flat((x0, y0 + w, x0 + w, y1 - w), edge));
            flats.push(flat((x1 - w, y0 + w, x1, y1 - w), edge));
        }
    }
    let drawn = overlay_draw::with_topmost_writer(|w| {
        w.set_context_2d(1280.0, 720.0, 0.0, 0.0);
        if !shader.is_null() {
            w.set_shader(shader as u64, 0);
        }
        w.blend(overlay_draw::encode::BLEND_STANDARD_ALPHA);
        // Untextured first: nothing untextured follows a texture bind here.
        if !flats.is_empty() {
            w.quads_untextured(&flats);
        }
        if !texq.is_empty() {
            w.set_texture(0, tex_id, [1.0, 1.0, 0.0, 0.0]);
            w.quads_textured(&texq);
        }
        if !smxq.is_empty() {
            w.set_texture(0, smx_tex, [1.0, 1.0, 0.0, 0.0]);
            w.quads_textured(&smxq);
        }
    });
    if drawn && !FIRST_EMIT_LOGGED.swap(true, Ordering::Relaxed) {
        log_info!(
            "TouchControls: touch widgets drawing (textured={})",
            textured
        );
    }
}
