//! Touch, pen and mouse input as gestures on the 1280×720 canvas.
//!
//! The one owner of the game-window subclass (design §4.1, R5–R10). Capture
//! ([`capture`], window thread) classifies window messages into raw events
//! in a bounded queue ([`queue`]); once per frame the drain (game thread,
//! `input_manager::on_frame`) maps them onto the canvas ([`coords`], with
//! `custom_resolution`'s present mode), tracks contacts with the IR lift
//! grace ([`contacts`]), recognizes gestures ([`gesture`]) and dispatches
//! the resulting [`TouchEvent`]s to the registered consumers.
//!
//! **Consumers** are called in priority order (lowest first; touch-controls'
//! router at 100; `smx_hardware` keeps a never-claiming consumer at
//! `i32::MAX` so the subclass — and with it the close path — stays while it
//! runs). A consumer answering
//! [`Claim::Claimed`] to a Down owns that contact: its later events go only
//! to it. Any other event goes down the list until a consumer claims it.
//! Every contact that produced a Down is closed by a Tap, DragEnd (a Swipe
//! may follow), Swipe or Cancel. Consumer calls are panic-contained and run
//! with no lock held, so a consumer may call any function here.
//!
//! The subclass installs (paced 2 s window search) while at least one
//! consumer is registered and is removed with the last one. The close /
//! force-exit path rides on the subclass (`capture`). Since the touch-controls
//! work this service — not `smx_hardware` — owns the subclass (the SMX touch
//! overlay that used to be a consumer is retired, R100).
//!
//! **Threads.** Capture runs on the game window's thread inside the WndProc
//! and only classifies and queues; the drain, contact tracking, recognition
//! and every consumer call run on the game thread from `input_manager`'s
//! frame callback, at most [`DRAIN_BUDGET`] raw events per frame. Setters
//! (`set_params`, `set_shapes`, `set_log_input`, …) may be called from any
//! thread; they take effect at the next drain.
//!
//! **Degradation.** No subclassable window yet → the search keeps retrying
//! (a window that refuses the subclass is logged once and blocklisted) and
//! no event is produced; the game is unaffected. Win8+ pointer APIs and
//! `SetWindowFeedbackSetting` are resolved dynamically (the Windows 7 build
//! loads and uses `WM_TOUCH`); under Wine touch frames arrive as the mouse.
//! A full raw queue drops the newest moves first (one WARN); a panicking
//! consumer loses that event only (one WARN). An unknown present mode maps
//! as 16:9.
//!
//! **`log_input`** (operator diagnostic, default off: the `touch_controls`
//! section's operator-only `log_input` key, or the environment variable
//! `DDR_TOUCH_PROBE=1`, which wins over the key) traces deliveries and
//! gestures ([`probe`]). Coordinates are `redacted` while [`redacted`] (R41).
//!
//! **Debug synthetic source** ([`debug_input`], operator-only, default off:
//! `touch_controls.debug_input_file` or `DDR_TOUCH_DEBUG_INPUT=1`): canvas
//! commands from `touch_debug_input.txt` in the game directory become raw
//! events in the same drain, so test scripts (`scripts/game_nav/click.sh`
//! …) never take over the real mouse or the window focus.
//!
//! `coords`, `contacts`, `gesture`, `queue` and `debug_script` are pure and
//! `crate::`-free (`scripts/validate_touch_controls.sh`).

mod capture;
pub mod contacts;
pub mod coords;
mod debug_input;
pub mod debug_script;
pub mod gesture;
mod probe;
pub mod queue;

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::services::{input_manager, scene_manager};
use crate::{log_info, log_warn};

use contacts::RawEvent;
use coords::CanvasMap;
use gesture::Recognizer;

pub use coords::CanvasPt;
pub use gesture::{Claim, GestureParams, ShapeSet, TouchEvent};

/// A consumer: sees events in priority order; `Claimed` on a Down owns the
/// contact.
pub type ConsumerFn = fn(&TouchEvent) -> Claim;

/// Why every contact was cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelReason {
    SceneChange,
    MenuToggle,
    GameplayEntry,
    CaptureLoss,
}

/// The latest device-mouse position, for a software cursor (R38).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorState {
    /// Clamped onto the visible canvas.
    pub at: CanvasPt,
    /// When the mouse last moved or clicked ([`now_ms`] clock).
    pub moved_ms: u64,
    /// The most recent input of any kind was this mouse (false after touch
    /// or pen input).
    pub latest_is_mouse: bool,
}

/// Raw events taken per frame (design §6 game-thread budget).
const DRAIN_BUDGET: usize = 64;
/// The canvas map is rebuilt from window geometry at most this often.
const MAP_REFRESH_MS: u64 = 200;
/// Canonical e-amusement entry (the PIN is typed here).
const SCENE_EAM_ENTRY: i32 = 19;

#[derive(Clone, Copy)]
struct Consumer {
    id: usize,
    priority: i32,
    f: ConsumerFn,
}

static CONSUMERS: Mutex<Vec<Consumer>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
static HAVE_CONSUMERS: AtomicBool = AtomicBool::new(false);
static FRAME_CB_REGISTERED: AtomicBool = AtomicBool::new(false);

struct Engine {
    recognizer: Recognizer,
    map: Option<CanvasMap>,
    map_ms: u64,
}

/// Recognizer state (game thread; never held across a consumer call).
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
/// Params / shapes set before the engine exists.
static PARAMS: Mutex<Option<GestureParams>> = Mutex::new(None);
static SHAPES: Mutex<ShapeSet> = Mutex::new(ShapeSet::TAP_ONLY);
/// The last canvas map, for the capture-thread trace and `cursor_state`.
static MAP_CACHE: Mutex<Option<CanvasMap>> = Mutex::new(None);
/// contact → owning consumer id.
static OWNERS: Mutex<Vec<(u32, usize)>> = Mutex::new(Vec::new());
/// A `cancel_all` waiting to run (0 = none, else `reason as u8 + 1`).
static PENDING_CANCEL: AtomicU8 = AtomicU8::new(0);

static LOG_INPUT: AtomicBool = AtomicBool::new(false);
static LOG_INPUT_INIT: AtomicBool = AtomicBool::new(false);
/// Canonical scene mirror for redaction (-1 = unknown).
static SCENE: AtomicI32 = AtomicI32::new(-1);
static SCENE_HOOKED: AtomicBool = AtomicBool::new(false);
static PANIC_WARNED: AtomicBool = AtomicBool::new(false);
static GEOMETRY_LOGGED: AtomicBool = AtomicBool::new(false);

/// Milliseconds on the monotonic (QPC) clock every raw event and gesture
/// timestamp uses.
pub fn now_ms() -> u64 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_millis() as u64
}

// ── Consumers ────────────────────────────────────────────────────────

/// Register a consumer (any thread). The first registration arms the
/// window search. Returns the id for [`remove_consumer`].
pub fn register_consumer(priority: i32, consumer: ConsumerFn) -> usize {
    init_log_input();
    if debug_input::env_enabled() && !debug_input::enabled() {
        debug_input::set_enabled(true);
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut c) = CONSUMERS.lock() {
        c.push(Consumer {
            id,
            priority,
            f: consumer,
        });
        c.sort_by_key(|c| c.priority);
    }
    HAVE_CONSUMERS.store(true, Ordering::Release);
    if !FRAME_CB_REGISTERED.swap(true, Ordering::AcqRel) {
        input_manager::on_frame(Arc::new(on_frame));
    }
    log_info!(
        "TouchInput: consumer #{} registered (priority {})",
        id,
        priority
    );
    id
}

/// Remove a consumer; the last one removes the window subclass.
pub fn remove_consumer(id: usize) {
    let empty = match CONSUMERS.lock() {
        Ok(mut c) => {
            c.retain(|c| c.id != id);
            c.is_empty()
        }
        Err(_) => false,
    };
    if let Ok(mut o) = OWNERS.lock() {
        o.retain(|&(_, owner)| owner != id);
    }
    if empty {
        HAVE_CONSUMERS.store(false, Ordering::Release);
        capture::uninstall();
        if let Ok(mut e) = ENGINE.lock() {
            if let Some(engine) = e.as_mut() {
                let mut discard = Vec::new();
                engine.recognizer.cancel_all(&mut discard);
            }
        }
        if let Ok(mut o) = OWNERS.lock() {
            o.clear();
        }
    }
}

/// True while the game-window subclass is installed.
pub fn installed() -> bool {
    capture::installed()
}

// ── Recognizer settings ──────────────────────────────────────────────

/// The recognizer thresholds in effect.
pub fn params() -> GestureParams {
    if let Ok(e) = ENGINE.lock() {
        if let Some(engine) = e.as_ref() {
            return engine.recognizer.params();
        }
    }
    PARAMS.lock().ok().and_then(|p| *p).unwrap_or_default()
}

/// Replace the recognizer thresholds (applies to contacts already down).
pub fn set_params(params: GestureParams) {
    if let Ok(mut p) = PARAMS.lock() {
        *p = Some(params);
    }
    if let Ok(mut e) = ENGINE.lock() {
        if let Some(engine) = e.as_mut() {
            engine.recognizer.set_params(params);
        }
    }
}

/// The touch / pen lift grace (`lift_grace_ms`).
pub fn set_lift_grace_ms(ms: u32) {
    let mut p = params();
    p.grace_touch_ms = ms;
    set_params(p);
}

/// The shapes the active controller wants recognized (R11).
pub fn set_shapes(shapes: ShapeSet) {
    if let Ok(mut s) = SHAPES.lock() {
        *s = shapes;
    }
    if let Ok(mut e) = ENGINE.lock() {
        if let Some(engine) = e.as_mut() {
            engine.recognizer.set_shapes(shapes);
        }
    }
}

/// Cancel every contact and pending gesture (scene change, menu toggle,
/// gameplay entry). Runs at the next drain, or right after the current
/// dispatch when called from a consumer — the rest of that batch is then
/// dropped; owners of contacts still claimed receive a Cancel.
pub fn cancel_all(reason: CancelReason) {
    PENDING_CANCEL.store(reason as u8 + 1, Ordering::Release);
}

/// The latest device-mouse position on the canvas (`None` before the first
/// mouse message or without a window).
pub fn cursor_state() -> Option<CursorState> {
    let (client, moved_ms, latest_is_mouse) = capture::cursor()?;
    let map = current_map()?;
    Some(CursorState {
        at: map.map_clamped(client),
        moved_ms,
        latest_is_mouse,
    })
}

// ── log_input and privacy ────────────────────────────────────────────

/// `DDR_TOUCH_PROBE` is set (non-empty, not `0`): `log_input` stays on
/// whatever the config says.
pub fn env_log_input() -> bool {
    matches!(std::env::var("DDR_TOUCH_PROBE").as_deref(), Ok(v) if v != "0" && !v.is_empty())
}

fn init_log_input() {
    if LOG_INPUT_INIT.swap(true, Ordering::AcqRel) {
        return;
    }
    if env_log_input() {
        LOG_INPUT.store(true, Ordering::Release);
        log_info!("TouchInput: log_input on (DDR_TOUCH_PROBE)");
    }
}

/// Switch the delivery / gesture trace on or off (operator-only
/// `log_input`).
pub fn set_log_input(on: bool) {
    LOG_INPUT_INIT.store(true, Ordering::Release);
    LOG_INPUT.store(on, Ordering::Release);
    if on {
        if let Some(hwnd) = capture::hwnd() {
            probe::on_installed(hwnd);
        }
    }
}

pub fn log_input() -> bool {
    LOG_INPUT.load(Ordering::Acquire)
}

/// Switch the debug synthetic contact source (operator-only
/// `debug_input_file`; `DDR_TOUCH_DEBUG_INPUT=1` keeps it on regardless).
pub fn set_debug_input(on: bool) {
    debug_input::set_enabled(on);
}

/// True while no log line may carry touch coordinates (R41): e-amusement
/// entry, where the PIN is typed, or while a private touch widget (a PIN
/// pad) is shown. Lock-free (the window thread reads it).
pub fn redacted() -> bool {
    SCENE.load(Ordering::Acquire) == SCENE_EAM_ENTRY || WIDGET_PRIVACY.load(Ordering::Acquire)
}

/// A private touch widget is shown (`touch_controls::widgets`, R41).
static WIDGET_PRIVACY: AtomicBool = AtomicBool::new(false);

/// Set while a private touch widget (the PIN pad) is visible.
pub fn set_widget_privacy(on: bool) {
    WIDGET_PRIVACY.store(on, Ordering::Release);
}

/// Mirror the scene into [`SCENE`] (game thread, first frame).
fn ensure_scene_mirror() {
    if SCENE_HOOKED.swap(true, Ordering::AcqRel) {
        return;
    }
    SCENE.store(scene_manager::current_scene(), Ordering::Release);
    scene_manager::on_scene_change(Box::new(|_prev, next| {
        SCENE.store(next, Ordering::Release);
    }));
}

// ── Canvas mapping ───────────────────────────────────────────────────

fn build_map() -> Option<CanvasMap> {
    let (client, window, monitor) = capture::geometry()?;
    let present = crate::mods::custom_resolution::present_mode();
    let map = CanvasMap::new(client, window, monitor, present)?;
    if !GEOMETRY_LOGGED.swap(true, Ordering::Relaxed) {
        let fullscreen = window.left <= monitor.left
            && window.top <= monitor.top
            && window.right >= monitor.right
            && window.bottom >= monitor.bottom
            && monitor.width() > 0;
        log_info!(
            "TouchInput: geometry -- client {}x{} at ({},{}), window ({},{})-({},{}), monitor ({},{})-({},{}); {} mapping, present mode {:?}",
            client.width(),
            client.height(),
            client.left,
            client.top,
            window.left,
            window.top,
            window.right,
            window.bottom,
            monitor.left,
            monitor.top,
            monitor.right,
            monitor.bottom,
            if fullscreen { "fullscreen (monitor-rect)" } else { "windowed (client-rect)" },
            present
        );
    }
    if let Ok(mut c) = MAP_CACHE.lock() {
        *c = Some(map);
    }
    Some(map)
}

/// The cached map, rebuilt when stale (game thread).
fn current_map() -> Option<CanvasMap> {
    let cached = MAP_CACHE.lock().ok().and_then(|c| *c);
    match cached {
        Some(map) => Some(map),
        None => build_map(),
    }
}

/// The current client → canvas map (game thread; refreshed every
/// [`MAP_REFRESH_MS`] by the drain) — for placing widgets the game draws in
/// screen terms (the TEST menu's touch buttons). `None` before the window
/// is known or while it is minimized.
pub fn canvas_map() -> Option<CanvasMap> {
    current_map()
}

/// Client px → canvas with the last map (any thread; never blocks).
fn canvas_of_client(client: (i32, i32)) -> Option<CanvasPt> {
    let map = MAP_CACHE.try_lock().ok().and_then(|c| *c)?;
    Some(map.map_clamped(client))
}

// ── The per-frame drain ──────────────────────────────────────────────

fn new_engine() -> Engine {
    let params = PARAMS.lock().ok().and_then(|p| *p).unwrap_or_default();
    let shapes = SHAPES.lock().map(|s| *s).unwrap_or(ShapeSet::TAP_ONLY);
    let mut recognizer = Recognizer::new(params);
    recognizer.set_shapes(shapes);
    Engine {
        recognizer,
        map: None,
        map_ms: 0,
    }
}

fn take_pending_cancel() -> Option<CancelReason> {
    match PENDING_CANCEL.swap(0, Ordering::AcqRel) {
        1 => Some(CancelReason::SceneChange),
        2 => Some(CancelReason::MenuToggle),
        3 => Some(CancelReason::GameplayEntry),
        4 => Some(CancelReason::CaptureLoss),
        _ => None,
    }
}

/// Per-frame (game thread, `input_manager::on_frame`).
fn on_frame() {
    if !HAVE_CONSUMERS.load(Ordering::Acquire) {
        return;
    }
    ensure_scene_mirror();
    if !capture::installed() {
        capture::tick_install();
        if !capture::installed() {
            return;
        }
    }
    if let Some(reason) = take_pending_cancel() {
        run_cancel(reason);
    }
    let mut raws: Vec<RawEvent> = Vec::new();
    capture::drain(&mut raws, DRAIN_BUDGET);
    let now = now_ms();
    let debug = debug_input::enabled();
    let mut events = Vec::new();
    {
        let Ok(mut guard) = ENGINE.lock() else {
            return;
        };
        let engine = guard.get_or_insert_with(new_engine);
        if !raws.is_empty() || debug {
            if engine.map.is_none() || now.saturating_sub(engine.map_ms) >= MAP_REFRESH_MS {
                if let Some(map) = build_map() {
                    engine.map = Some(map);
                    engine.map_ms = now;
                }
            }
            // Synthetic steps are unmapped with the very map that maps
            // them back (a stale cache would skew them after a resize).
            if debug {
                debug_input::poll(now, engine.map, &mut raws);
            }
            if let Some(map) = engine.map.filter(|_| !raws.is_empty()) {
                engine.recognizer.feed(&raws, &map, &mut events);
            }
        }
        engine.recognizer.tick(now, &mut events);
    }
    if events.is_empty() {
        return;
    }
    dispatch(&events);
    if let Some(reason) = take_pending_cancel() {
        run_cancel(reason);
    }
}

/// Cancel everything and tell the owners (game thread).
fn run_cancel(reason: CancelReason) {
    let mut events = Vec::new();
    if let Ok(mut guard) = ENGINE.lock() {
        if let Some(engine) = guard.as_mut() {
            engine.recognizer.cancel_all(&mut events);
        }
    }
    if log_input() {
        log_info!("TouchInput: cancel all ({:?})", reason);
    }
    // Pending cancels raised while dispatching these are folded in.
    PENDING_CANCEL.store(0, Ordering::Release);
    dispatch(&events);
    PENDING_CANCEL.store(0, Ordering::Release);
    // Owners whose closing event was in a dropped batch.
    let leftover: Vec<(u32, usize)> = OWNERS
        .lock()
        .map(|mut o| std::mem::take(&mut *o))
        .unwrap_or_default();
    if leftover.is_empty() {
        return;
    }
    let consumers = snapshot_consumers();
    for (contact, owner) in leftover {
        if let Some(c) = consumers.iter().find(|c| c.id == owner) {
            call(c, &TouchEvent::Cancel { contact });
        }
    }
}

fn snapshot_consumers() -> Vec<Consumer> {
    CONSUMERS.lock().map(|c| c.clone()).unwrap_or_default()
}

fn call(c: &Consumer, ev: &TouchEvent) -> Claim {
    let f = c.f;
    match std::panic::catch_unwind(|| f(ev)) {
        Ok(claim) => claim,
        Err(_) => {
            if !PANIC_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!("TouchInput: consumer #{} panicked -- event dropped", c.id);
            }
            Claim::Pass
        }
    }
}

fn owner_of(contact: u32) -> Option<usize> {
    OWNERS
        .lock()
        .ok()?
        .iter()
        .find(|(c, _)| *c == contact)
        .map(|&(_, owner)| owner)
}

fn closes(ev: &TouchEvent) -> bool {
    matches!(
        ev,
        TouchEvent::Tap { .. }
            | TouchEvent::DragEnd { .. }
            | TouchEvent::Swipe { .. }
            | TouchEvent::Cancel { .. }
    )
}

/// Deliver one frame's events (no lock held across a consumer call).
fn dispatch(events: &[TouchEvent]) {
    let consumers = snapshot_consumers();
    let mut closed: Vec<u32> = Vec::new();
    for ev in events {
        if PENDING_CANCEL.load(Ordering::Acquire) != 0 {
            break;
        }
        let contact = ev.contact();
        let owner = contact.and_then(owner_of);
        let mut taken_by = None;
        if let Some(owner) = owner {
            if let Some(c) = consumers.iter().find(|c| c.id == owner) {
                call(c, ev);
                taken_by = Some(owner);
            }
        } else {
            for c in &consumers {
                if call(c, ev) == Claim::Claimed {
                    taken_by = Some(c.id);
                    if let (TouchEvent::Down { contact, .. }, Ok(mut o)) = (ev, OWNERS.lock()) {
                        if o.len() < 64 {
                            o.push((*contact, c.id));
                        }
                    }
                    break;
                }
            }
        }
        probe::trace_event(ev, taken_by);
        if let Some(c) = contact.filter(|_| closes(ev)) {
            closed.push(c);
        }
    }
    if !closed.is_empty() {
        if let Ok(mut o) = OWNERS.lock() {
            o.retain(|(c, _)| !closed.contains(c));
        }
    }
}
