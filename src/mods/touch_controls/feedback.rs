//! Touch feedback visuals and the software cursor (design R37, R38, §4.3
//! feedback.rs).
//!
//! One `overlay_draw` topmost emitter at [`TOPMOST_ORDER`] (50): after the
//! layer dispatcher drew every layer — game UI and the mod menu included —
//! and below the operator outlines (90) and the SMX overlay (100), which
//! stands in for cabinet hardware and always wins. Per frame it draws, from
//! the state the frame pump writes ([`feedback_logic`]):
//!
//! - the **press highlight** — a translucent tint and a 2-px outline over the
//!   rectangle of the element a contact is pressing (the active controller's
//!   `highlight()`, or `mod_menu::touch::highlight()` while the menu is
//!   open), at least 150 ms in all;
//! - **ripples** — a ring growing to 48 px and fading over 250 ms at each tap
//!   (and two-finger tap) the router admits;
//! - the **cursor** — an arrow at the mouse position while the latest input
//!   was a mouse that is not a touchscreen (`mouse_is_touchscreen` off),
//!   faded out after 3 s without movement, hidden at once by touch / pen.
//!
//! Ripples and the highlight follow the "Touch Feedback" row, the cursor the
//! "Mouse Cursor" row (both live). Nothing is drawn in gameplay or in
//! e-amusement entry (R41), and nothing for contacts the SMX overlay owns.
//!
//! Art: `data_mods/touch_controls/touch_feedback_atlas.png` (ring + arrow),
//! generated with its UV module [`super::feedback_atlas`] by
//! `scripts/gen_touch_feedback_atlas.py`, loaded lazily through
//! `asset_loader`. Missing file (a DLL-only deploy) or never resolved →
//! untextured fallback: square outline ripples and a crosshair cursor (one
//! WARN).
//!
//! Threads: the router (game thread, frame pump) writes the shared state
//! under one leaf lock; the emitter (render orchestrator, same frame) only
//! `try_lock`s it and never calls into other services while holding it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::core::deferred_work::{Deadline, Wait};
use crate::services::asset_loader;
use crate::services::overlay_draw::{
    self,
    encode::{Quad, TexQuad},
};
use crate::services::scene_manager;
use crate::services::touch_input::gesture::SecondaryBy;
use crate::services::touch_input::{self, TouchEvent};
use crate::types::scenes::scene;
use crate::{log_info, log_warn};

use super::feedback_atlas as atlas;
use super::feedback_logic::{self as logic, Highlight, Rect, Ripples};
use super::gates;

const _: () = assert!(logic::GAMEPLAY == scene::GAMEPLAY);
const _: () = assert!(logic::EAM_ENTRY == gates::EAM_ENTRY);

/// Above game UI and the mod menu, below diagnostics (90) and SMX (100).
pub const TOPMOST_ORDER: i32 = 50;
/// Highlight outline thickness (canvas px).
const LINE: f32 = 2.0;
/// Fallback ripple outline thickness.
const RIPPLE_LINE: f32 = 2.0;
/// Fallback crosshair arm length and bar widths.
const CROSS_ARM: f32 = 10.0;
const CROSS_W: f32 = 2.0;
const CROSS_EDGE: f32 = 1.0;

static FEEDBACK_ON: AtomicBool = AtomicBool::new(false);
static CURSOR_ON: AtomicBool = AtomicBool::new(false);
static EMITTER_ID: AtomicU32 = AtomicU32::new(0);
static FIRST_EMIT_LOGGED: AtomicBool = AtomicBool::new(false);

struct State {
    ripples: Ripples,
    highlight: Highlight,
    /// Cursor position and alpha this frame.
    cursor: Option<(f32, f32, f32)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state(f: impl FnOnce(&mut State)) {
    if let Ok(mut g) = STATE.lock() {
        let st = g.get_or_insert_with(|| State {
            ripples: Ripples::new(),
            highlight: Highlight::new(),
            cursor: None,
        });
        f(st);
    }
}

// ── Atlas (frame pump) ───────────────────────────────────────────────

static ATLAS_TEX: AtomicU32 = AtomicU32::new(0);
static ATLAS_PENDING_HASH: AtomicU32 = AtomicU32::new(0);
/// Kept for the process lifetime (never released).
static ATLAS_HANDLE: Mutex<Option<asset_loader::AssetHandle>> = Mutex::new(None);
static ATLAS_STARTED: AtomicBool = AtomicBool::new(false);
static ATLAS_WARNED: AtomicBool = AtomicBool::new(false);
static ATLAS_DEADLINE: Mutex<Option<Deadline>> = Mutex::new(None);
const ATLAS_WARN_AFTER: Duration = Duration::from_secs(10);

fn tick_atlas() {
    if ATLAS_TEX.load(Ordering::Acquire) != 0 {
        return;
    }
    if !ATLAS_STARTED.load(Ordering::Acquire) {
        if !asset_loader::is_available() {
            return;
        }
        ATLAS_STARTED.store(true, Ordering::Release);
        if !std::path::Path::new(atlas::ATLAS_PATH).exists() {
            log_warn!(
                "TouchControls: feedback atlas missing ({}) -- untextured feedback",
                atlas::ATLAS_PATH
            );
            ATLAS_WARNED.store(true, Ordering::Relaxed);
            return;
        }
        match asset_loader::load(atlas::ATLAS_PATH, atlas::ATLAS_STEM) {
            Some(handle) => {
                if let Ok(mut d) = ATLAS_DEADLINE.lock() {
                    *d = Some(Deadline::new(Instant::now(), ATLAS_WARN_AFTER));
                }
                ATLAS_PENDING_HASH.store(handle.name_hash, Ordering::Release);
                if let Ok(mut slot) = ATLAS_HANDLE.lock() {
                    *slot = Some(handle);
                }
            }
            None => {
                log_warn!(
                    "TouchControls: feedback atlas load refused ({}) -- untextured feedback",
                    atlas::ATLAS_PATH
                );
                ATLAS_WARNED.store(true, Ordering::Relaxed);
            }
        }
        return;
    }
    let hash = ATLAS_PENDING_HASH.load(Ordering::Acquire);
    if hash == 0 {
        return;
    }
    let Some(deadline) = ATLAS_DEADLINE.lock().ok().and_then(|d| *d) else {
        return;
    };
    match deadline.poll(asset_loader::resolve_hash(hash), Instant::now()) {
        Wait::Ready(tex) => {
            ATLAS_TEX.store(tex.handle, Ordering::Release);
            ATLAS_PENDING_HASH.store(0, Ordering::Release);
            log_info!("TouchControls: feedback atlas resolved (id={})", tex.handle);
        }
        Wait::TimedOut => {
            if !ATLAS_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!(
                    "TouchControls: feedback atlas never resolved after {} s ({}, stem '{}') -- untextured feedback",
                    ATLAS_WARN_AFTER.as_secs(),
                    atlas::ATLAS_PATH,
                    atlas::ATLAS_STEM
                );
            }
        }
        Wait::Pending => {}
    }
}

// ── Lifecycle and inputs (game thread) ───────────────────────────────

/// Start (mod enable): register the emitter and apply the two rows.
pub fn activate(feedback: bool, cursor: bool) {
    configure(feedback, cursor);
    if EMITTER_ID.load(Ordering::Acquire) == 0 {
        let id = overlay_draw::add_topmost_emitter(TOPMOST_ORDER, emit);
        EMITTER_ID.store(id.unwrap_or(0), Ordering::Release);
        if id.is_none() || !overlay_draw::topmost_ready() {
            log_warn!("TouchControls: topmost emission unavailable -- no touch feedback visuals");
        }
    }
}

/// The "Touch Feedback" / "Mouse Cursor" rows (live).
pub fn configure(feedback: bool, cursor: bool) {
    FEEDBACK_ON.store(feedback, Ordering::Release);
    CURSOR_ON.store(cursor, Ordering::Release);
    with_state(|st| {
        if !feedback {
            st.ripples.clear();
            st.highlight.clear();
        }
        if !cursor {
            st.cursor = None;
        }
    });
}

/// Stop (mod disable).
pub fn shutdown() {
    FEEDBACK_ON.store(false, Ordering::Release);
    CURSOR_ON.store(false, Ordering::Release);
    let id = EMITTER_ID.swap(0, Ordering::AcqRel);
    if id != 0 {
        overlay_draw::remove_topmost_emitter(id);
    }
    if let Ok(mut g) = STATE.lock() {
        *g = None;
    }
}

/// An event the router admitted in `scene`: a ripple at a tap or a
/// two-finger tap.
pub fn on_event(ev: &TouchEvent, scene: i32) {
    if !FEEDBACK_ON.load(Ordering::Acquire)
        || !logic::visuals_allowed(scene)
        || touch_input::redacted()
    {
        return;
    }
    let at = match *ev {
        TouchEvent::Tap { at, .. } => at,
        TouchEvent::Secondary {
            at,
            by: SecondaryBy::TwoFingerTap,
        } => at,
        _ => return,
    };
    let now = touch_input::now_ms();
    with_state(|st| st.ripples.spawn(at.x, at.y, now));
}

/// The pressed element's rectangle now (the active controller's or the mod
/// menu's `highlight()`; `None` = nothing pressed).
pub fn set_highlight(rect: Option<Rect>) {
    if !FEEDBACK_ON.load(Ordering::Acquire) {
        return;
    }
    let now = touch_input::now_ms();
    with_state(|st| st.highlight.update(rect, now));
}

/// Per frame (frame pump, outside the router lock): the atlas load and the
/// cursor's position and fade.
pub fn frame() {
    if EMITTER_ID.load(Ordering::Acquire) == 0 {
        return;
    }
    tick_atlas();
    let cursor = if CURSOR_ON.load(Ordering::Acquire) {
        let touchscreen = touch_input::params().mouse_is_touchscreen;
        let now = touch_input::now_ms();
        touch_input::cursor_state().and_then(|c| {
            let a = logic::cursor_alpha(
                true,
                c.latest_is_mouse,
                touchscreen,
                now.saturating_sub(c.moved_ms),
            );
            (a > 0.0).then_some((c.at.x, c.at.y, a))
        })
    } else {
        None
    };
    with_state(|st| st.cursor = cursor);
}

// ── The topmost emitter (render orchestrator) ────────────────────────

/// `0xAABBGGRR` (the topmost path's vertex colour order).
fn abgr(a: f32, r: u8, g: u8, b: u8) -> u32 {
    let a = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | (u32::from(b) << 16) | (u32::from(g) << 8) | u32::from(r)
}

fn quad(x0: f32, y0: f32, x1: f32, y1: f32, color: u32) -> Quad {
    Quad {
        corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        color,
    }
}

fn outline(r: Rect, w: f32, color: u32, out: &mut Vec<Quad>) {
    let (x0, y0, x1, y1) = r;
    out.push(quad(x0, y0, x1, y0 + w, color));
    out.push(quad(x0, y1 - w, x1, y1, color));
    out.push(quad(x0, y0 + w, x0 + w, y1 - w, color));
    out.push(quad(x1 - w, y0 + w, x1, y1 - w, color));
}

fn tex_quad(x0: f32, y0: f32, x1: f32, y1: f32, uv: [f32; 4], alpha: f32) -> TexQuad {
    TexQuad {
        corners: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        uv,
        color: abgr(alpha, 0xFF, 0xFF, 0xFF),
    }
}

fn emit() {
    let feedback = FEEDBACK_ON.load(Ordering::Acquire);
    let cursor_on = CURSOR_ON.load(Ordering::Acquire);
    if !feedback && !cursor_on {
        return;
    }
    if !logic::visuals_allowed(scene_manager::current_scene()) || touch_input::redacted() {
        return;
    }
    let now = touch_input::now_ms();
    let (ripples, highlight, cursor) = {
        let Ok(g) = STATE.try_lock() else {
            return;
        };
        let Some(st) = g.as_ref() else {
            return;
        };
        (
            if feedback {
                st.ripples.live(now)
            } else {
                Vec::new()
            },
            if feedback {
                st.highlight.shown(now)
            } else {
                None
            },
            if cursor_on { st.cursor } else { None },
        )
    };
    if ripples.is_empty() && highlight.is_none() && cursor.is_none() {
        return;
    }
    let shader = overlay_draw::default_shader_ptr();
    let tex = ATLAS_TEX.load(Ordering::Acquire);
    let textured = tex != 0 && !shader.is_null();

    let mut flat: Vec<Quad> = Vec::new();
    let mut texq: Vec<TexQuad> = Vec::new();
    if let Some(r) = highlight {
        flat.push(quad(r.0, r.1, r.2, r.3, abgr(0.22, 0x9C, 0xD8, 0xFF)));
        outline(r, LINE, abgr(0.85, 0xB4, 0xE6, 0xFF), &mut flat);
    }
    for rp in &ripples {
        if textured {
            let h = rp.radius / atlas::RING_RADIUS_FRAC;
            texq.push(tex_quad(
                rp.x - h,
                rp.y - h,
                rp.x + h,
                rp.y + h,
                atlas::RING,
                rp.alpha * 0.92,
            ));
        } else if rp.radius >= RIPPLE_LINE {
            let r = rp.radius;
            outline(
                (rp.x - r, rp.y - r, rp.x + r, rp.y + r),
                RIPPLE_LINE,
                abgr(rp.alpha * 0.9, 0xFF, 0xFF, 0xFF),
                &mut flat,
            );
        }
    }
    if let Some((x, y, a)) = cursor {
        if textured {
            let (hx, hy) = (atlas::ARROW_HOTSPOT[0], atlas::ARROW_HOTSPOT[1]);
            let s = atlas::ARROW_SIZE;
            texq.push(tex_quad(
                x - hx,
                y - hy,
                x - hx + s,
                y - hy + s,
                atlas::ARROW,
                a,
            ));
        } else {
            let (k, w, e) = (CROSS_ARM, CROSS_W / 2.0, CROSS_EDGE);
            let dark = abgr(a * 0.8, 0, 0, 0);
            let light = abgr(a, 0xFF, 0xFF, 0xFF);
            flat.push(quad(x - k - e, y - w - e, x + k + e, y + w + e, dark));
            flat.push(quad(x - w - e, y - k - e, x + w + e, y + k + e, dark));
            flat.push(quad(x - k, y - w, x + k, y + w, light));
            flat.push(quad(x - w, y - k, x + w, y + k, light));
        }
    }
    let drawn = overlay_draw::with_topmost_writer(|w| {
        w.set_context_2d(1280.0, 720.0, 0.0, 0.0);
        if !shader.is_null() {
            w.set_shader(shader as u64, 0);
        }
        w.blend(overlay_draw::encode::BLEND_STANDARD_ALPHA);
        // Untextured first: nothing untextured follows a texture bind here.
        if !flat.is_empty() {
            w.quads_untextured(&flat);
        }
        if !texq.is_empty() {
            w.set_texture(0, tex, [1.0, 1.0, 0.0, 0.0]);
            w.quads_textured(&texq);
        }
    });
    if drawn && !FIRST_EMIT_LOGGED.swap(true, Ordering::Relaxed) {
        log_info!("TouchControls: feedback drawing (textured={})", textured);
    }
}
