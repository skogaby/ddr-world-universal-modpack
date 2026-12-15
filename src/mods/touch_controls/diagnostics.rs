//! Operator-only UI-tree diagnostics (plan Step 4): the evidence that the
//! game's Component rectangles match the drawn art (design A3) before any
//! controller relies on them.
//!
//! * **`debug_outlines`** — every frame, outline every visible on-canvas
//!   node of the screen's Component trees on an `overlay_draw` topmost
//!   emitter ([`TOPMOST_ORDER`], below the SMX overlay): cards cyan,
//!   buttons / mode panels / tabs yellow, panels magenta, unlisted
//!   Components grey (full-canvas containers, invisible navigation nodes
//!   and `GridPanel`s are skipped — a grid's own rect is its layout box,
//!   not what it draws: the folder carousel's is 1280×270 at the canvas
//!   origin while its cards sit at y 225–467, which outlined as a magenta
//!   band over the top of the folder window; panels are never tap targets). On song select the AFP clip targets (ten-key
//!   legend keys, difficulty slots) are outlined green. Nothing is drawn in
//!   e-amusement entry (R41) or gameplay.
//! * **`debug_tap_log`** — the router hands every admitted Down and its
//!   Tap here before controller selection, in every known scene; one log
//!   line names the hit (class, Component name, rectangle, parent class,
//!   child index, the parent grid's current index). In e-amusement entry
//!   the line carries `redacted` instead (R41).
//! * **`afp_inspector`** (R59) — on every admitted Tap in a known scene,
//!   libafp's own internal point hit-test over the drawn layers, top-down
//!   (`ui_tree::afp_inspector`): up to four lines, each the layer (id, name,
//!   priority, group) and the clip path with its deepest `_usr` name — the
//!   tool for authoring and checking clip-name tables. Only on the original
//!   libafp (every AOB resolved; otherwise one INFO line and nothing else).
//!   In e-amusement entry (and while a private widget is shown) one
//!   `redacted` line and no hit-test (R41).
//!
//! Roots: the song-select View when it resolves, otherwise the Components
//! (and `result::WindowActor`s' Components) discovered in the live
//! sequence. Both switches are operator-only `touch_controls` keys
//! (never written by the DLL). Game thread (frame pump / topmost emitter).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use crate::log_info;
use crate::services::overlay_draw::{self, encode::Quad};
use crate::services::touch_input::{self, TouchEvent};
use crate::services::ui_tree::{
    self, afp_inspector_logic, classes::Family, Budget, NodeRef, Rect, UiClass,
};
use crate::types::scenes::scene;

/// Above touch feedback (50), below the SMX overlay (100).
pub const TOPMOST_ORDER: i32 = 90;
/// Rectangles outlined per frame.
const MAX_OUTLINES: usize = 512;
/// Component roots discovered per sequence / actor.
const MAX_ROOTS: usize = 8;
/// Outline thickness (canvas px).
const LINE: f32 = 2.0;
/// AFP clip targets (`0xAABBGGRR`: opaque green).
const CLIP_COLOR: u32 = 0xFF00_FF00;

static OUTLINES: AtomicBool = AtomicBool::new(false);
static TAP_LOG: AtomicBool = AtomicBool::new(false);
static INSPECTOR: AtomicBool = AtomicBool::new(false);
static EMITTER_ID: AtomicU32 = AtomicU32::new(0);
static FIRST_DRAW_LOGGED: AtomicBool = AtomicBool::new(false);
/// The scene whose tree census was last logged.
static CENSUS_SCENE: AtomicI32 = AtomicI32::new(-1);
/// Frames to wait after a scene change before the census (the new
/// screen's tree is built over its first frames).
const CENSUS_DELAY_FRAMES: u32 = 120;
static CENSUS_WAIT: AtomicU32 = AtomicU32::new(0);

/// Apply the three switches (mod enable).
pub fn configure(outlines: bool, tap_log: bool, afp_inspector: bool) {
    let ready = ui_tree::available();
    OUTLINES.store(outlines && ready, Ordering::Release);
    TAP_LOG.store(tap_log && ready, Ordering::Release);
    INSPECTOR.store(
        afp_inspector && ui_tree::afp_inspector::resolve(),
        Ordering::Release,
    );
    if outlines && ready && EMITTER_ID.load(Ordering::Acquire) == 0 {
        let id = overlay_draw::add_topmost_emitter(TOPMOST_ORDER, emit_outlines);
        EMITTER_ID.store(id.unwrap_or(0), Ordering::Release);
    }
    if outlines || tap_log {
        log_info!(
            "TouchControls: UI diagnostics (outlines={}, tap_log={}, ui_tree={}, topmost_ready={})",
            outlines,
            tap_log,
            ready,
            overlay_draw::topmost_ready()
        );
    }
}

/// Stop drawing and logging (mod disable).
pub fn shutdown() {
    OUTLINES.store(false, Ordering::Release);
    TAP_LOG.store(false, Ordering::Release);
    INSPECTOR.store(false, Ordering::Release);
    let id = EMITTER_ID.swap(0, Ordering::AcqRel);
    if id != 0 {
        overlay_draw::remove_topmost_emitter(id);
    }
}

pub fn tap_log_enabled() -> bool {
    TAP_LOG.load(Ordering::Acquire)
}

/// The Component roots of the current screen.
fn roots() -> Vec<NodeRef> {
    if let Some(view) = ui_tree::song_select_view() {
        return vec![view];
    }
    let Some(seq) = ui_tree::current_sequence() else {
        return Vec::new();
    };
    let mut out = ui_tree::discover_components(seq, MAX_ROOTS);
    for actor in ui_tree::discover(seq, UiClass::ResultWindowActor) {
        for c in ui_tree::discover_components(actor, MAX_ROOTS) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

fn covers_canvas(r: &Rect) -> bool {
    r.width() >= 1200.0 && r.height() >= 680.0
}

/// Quad vertex colours are `0xAABBGGRR` on this path (live-checked).
fn outline_color(class: UiClass) -> Option<u32> {
    if class == UiClass::GridPanel {
        return None;
    }
    match class.family() {
        Family::Card => Some(0xE0_FF_E0_00),
        Family::Button => Some(0xE0_00_E0_FF),
        Family::Panel => Some(0xA0_FF_40_FF),
        Family::Other => Some(0x90_C0_C0_C0),
        Family::Virtual | Family::NotComponent => None,
    }
}

fn push_outline(r: &Rect, color: u32, out: &mut Vec<Quad>) {
    let (x0, y0, x1, y1) = (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32);
    let mut bar = |a: f32, b: f32, c: f32, d: f32| {
        out.push(Quad {
            corners: [[a, b], [c, b], [c, d], [a, d]],
            color,
        })
    };
    bar(x0, y0, x1, y0 + LINE);
    bar(x0, y1 - LINE, x1, y1);
    bar(x0, y0, x0 + LINE, y1);
    bar(x1 - LINE, y0, x1, y1);
}

/// The topmost emitter (render thread = the game thread's frame).
fn emit_outlines() {
    if !OUTLINES.load(Ordering::Acquire) || touch_input::redacted() {
        return;
    }
    let current = crate::services::scene_manager::current_scene();
    if current < 0 || current == scene::GAMEPLAY {
        return;
    }
    let roots = roots();
    log_census_once(current, &roots);
    let mut budget = Budget::frame();
    let mut seen: Vec<usize> = Vec::new();
    let mut quads: Vec<Quad> = Vec::new();
    for root in roots {
        let nodes = ui_tree::visible_nodes(root, &mut budget, MAX_OUTLINES, |c| {
            outline_color(c).is_some()
        });
        for n in nodes {
            if seen.len() >= MAX_OUTLINES || seen.contains(&n.node.ptr()) {
                continue;
            }
            seen.push(n.node.ptr());
            if covers_canvas(&n.rect) || n.rect.width() < 1.0 || n.rect.height() < 1.0 {
                continue;
            }
            if let Some(color) = outline_color(n.class) {
                push_outline(&n.rect, color, &mut quads);
            }
        }
    }
    // AFP clip targets (difficulty slots, ten-key legend) in green.
    if ui_tree::song_select_view().is_some() {
        let now = touch_input::now_ms();
        for (x0, y0, x1, y1) in super::controllers::song_select::clip_outlines(now) {
            push_outline(&Rect { x0, y0, x1, y1 }, CLIP_COLOR, &mut quads);
        }
    }
    if quads.is_empty() {
        return;
    }
    let shader = overlay_draw::default_shader_ptr();
    let drawn = overlay_draw::with_topmost_writer(|w| {
        w.set_context_2d(1280.0, 720.0, 0.0, 0.0);
        if !shader.is_null() {
            w.set_shader(shader as u64, 0);
        }
        w.blend(overlay_draw::encode::BLEND_STANDARD_ALPHA);
        w.quads_untextured(&quads);
    });
    if drawn && !FIRST_DRAW_LOGGED.swap(true, Ordering::Relaxed) {
        log_info!(
            "TouchControls: UI outlines drawing ({} rects in scene {}, budget left {})",
            quads.len() / 4,
            current,
            budget.remaining
        );
    }
}

/// Once per scene (a couple of seconds in): what the roots contain.
fn log_census_once(current: i32, roots: &[NodeRef]) {
    if CENSUS_SCENE.load(Ordering::Relaxed) == current {
        return;
    }
    if CENSUS_WAIT.fetch_add(1, Ordering::Relaxed) < CENSUS_DELAY_FRAMES {
        return;
    }
    CENSUS_WAIT.store(0, Ordering::Relaxed);
    CENSUS_SCENE.store(current, Ordering::Relaxed);
    let mut budget = Budget::frame();
    for (i, root) in roots.iter().enumerate() {
        let t0 = std::time::Instant::now();
        let (classes, truncated) = ui_tree::census(*root, &mut budget);
        let us = t0.elapsed().as_micros();
        let list: Vec<String> = classes
            .iter()
            .map(|(c, n, v)| format!("{}={}/{}", c.name(), v, n))
            .collect();
        log_info!(
            "TouchControls: UI census scene {} root {}/{} ({}{}, {} us, slots left {}): {}",
            current,
            i + 1,
            roots.len(),
            ui_tree::class_of(*root).name(),
            if truncated { ", truncated" } else { "" },
            us,
            budget.slots,
            list.join(" ")
        );
    }
}

fn fmt_rect(r: &Rect) -> String {
    format!(
        "({:.0},{:.0})-({:.0},{:.0}) {:.0}x{:.0}",
        r.x0,
        r.y0,
        r.x1,
        r.y1,
        r.width(),
        r.height()
    )
}

/// The router's per-touch hook: an admitted Down, or the Tap of an
/// admitted contact (game thread).
pub fn on_touch(ev: &TouchEvent, scene_id: i32) {
    inspect_tap(ev, scene_id);
    if !tap_log_enabled() {
        return;
    }
    let (what, contact, at) = match *ev {
        TouchEvent::Down { contact, at, .. } => ("Down", contact, at),
        TouchEvent::Tap { contact, at } => ("Tap", contact, at),
        _ => return,
    };
    if touch_input::redacted() {
        log_info!("TouchControls: tap-log {} c={} redacted", what, contact);
        return;
    }
    let roots = roots();
    let mut budget = Budget::frame();
    let (x, y) = (at.x as f64, at.y as f64);
    let mut target = None;
    let mut container = None;
    for root in roots.iter().rev() {
        if target.is_none() {
            target = ui_tree::hit(*root, x, y, &mut budget, |c| c.is_hit_target());
        }
        if target.is_some() {
            break;
        }
        if container.is_none() {
            container = ui_tree::hit(*root, x, y, &mut budget, |c| {
                !matches!(c.family(), Family::Virtual | Family::NotComponent)
            });
        }
    }
    let Some(h) = target.or(container) else {
        log_info!(
            "TouchControls: tap-log {} c={} at ({:.0},{:.0}) scene {} -> nothing ({} root(s){})",
            what,
            contact,
            x,
            y,
            scene_id,
            roots.len(),
            if budget.truncated {
                ", budget exhausted"
            } else {
                ""
            }
        );
        return;
    };
    let kind = if target.is_some() { "" } else { " (container)" };
    let name = ui_tree::name_of(h.node)
        .map(|n| format!(" \"{}\"", n))
        .unwrap_or_default();
    let parent = match (h.parent, h.parent_class) {
        (Some(p), Some(pc)) => {
            let cur = if pc == UiClass::GridPanel {
                ui_tree::grid_cur_index(p).map_or(String::new(), |c| format!(" cur={}", c))
            } else {
                String::new()
            };
            format!(" parent={}[{}]{}", pc.name(), h.index, cur)
        }
        _ => " (root)".to_string(),
    };
    let unknown = if h.class == UiClass::Unknown {
        format!(" vt=0x{:X}", h.node.vtable())
    } else {
        String::new()
    };
    log_info!(
        "TouchControls: tap-log {} c={} at ({:.0},{:.0}) scene {} -> {}{}{}{} rect={}{}",
        what,
        contact,
        x,
        y,
        scene_id,
        h.class.name(),
        kind,
        name,
        unknown,
        fmt_rect(&h.rect),
        parent
    );
}

/// The libafp inspector on an admitted Tap (R59, R41).
fn inspect_tap(ev: &TouchEvent, scene_id: i32) {
    if !INSPECTOR.load(Ordering::Acquire) {
        return;
    }
    let TouchEvent::Tap { contact, at } = *ev else {
        return;
    };
    let lines = if touch_input::redacted() {
        afp_inspector_logic::tap_report(contact, None, scene_id, &[], 0, false)
    } else {
        let Some(found) = ui_tree::afp_inspector::inspect(at.x, at.y) else {
            return;
        };
        afp_inspector_logic::tap_report(
            contact,
            Some((at.x, at.y)),
            scene_id,
            &found.hits,
            found.tested,
            found.truncated,
        )
    };
    for line in lines {
        log_info!("TouchControls: {}", line);
    }
}
