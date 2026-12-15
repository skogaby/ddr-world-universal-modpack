//! Input trace behind `log_input` (`services::touch_input`) — the touch
//! delivery probe of the touchscreen-native research
//! (`docs/touchscreen_native_research.md` §7.2 / §16 #1), now part of the
//! capture service.
//!
//! Answers, from one session's log, how a device reaches the game window:
//! - Does Windows see the touchscreen as a real touch digitizer or as a
//!   (HID absolute) mouse? `GetSystemMetrics(SM_DIGITIZER /
//!   SM_MAXIMUMTOUCHES)` plus the raw-input device list (HID usage page
//!   0x0D = digitizer, 0x01/0x02 = mouse).
//! - Which message paths fire for ONE physical press, in what order and
//!   how far apart: `WM_POINTER*` (+ `GetPointerType`), `WM_TOUCH`
//!   (+ per-point flags and `hSource`), promoted mouse messages (+ the
//!   `GetMessageExtraInfo` MI_WP signature that marks touch-promoted
//!   mouse input), `WM_GESTURE`, press-and-hold right-clicks.
//! - The IR-frame flutter pattern (down/up/down spacing) and drag/move
//!   cadence per path; DPI awareness (virtualized vs physical coordinates).
//! - What the recognizer made of it: every dispatched `TouchEvent` and the
//!   consumer that took it.
//!
//! Everything is observe-only: [`observe`] runs first in capture's
//! `handle_message` and never consumes a message. `GetTouchInputInfo` may
//! be called repeatedly before the handle is closed, so reading `WM_TOUCH`
//! here does not disturb capture's own handling. Win8+/Win10+ APIs are
//! resolved with `GetProcAddress` so the Windows 7 build still loads.
//!
//! Off unless `log_input` (`super::log_input`) is on. Output is capped: one
//! capability dump at subclass install, [`TRACE_BUDGET`] trace lines (moves
//! throttled per path), then per-[`SUMMARY_INTERVAL_MS`] message-count
//! summaries up to [`SUMMARY_BUDGET`].
//!
//! **PIN safety (R41):** while `super::redacted()` (e-amusement entry, where
//! the PIN is typed — possibly on the SMX overlay's on-screen pinpad) every
//! coordinate is replaced by `redacted`, so the log can never reveal which
//! keys were pressed. The WndProc never takes the scene lock: the scene is
//! mirrored into an atomic by a `scene_manager` callback.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::Touch::{GetTouchInputInfo, HTOUCHINPUT, TOUCHINPUT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageExtraInfo, GetSystemMetrics, SM_DIGITIZER, SM_MAXIMUMTOUCHES,
};

use crate::log_info;

use super::capture::{get_pointer_type, user32_proc};
use super::coords::CanvasPt;
use super::gesture::TouchEvent;
use super::{log_input, now_ms, redacted};

/// Trace lines (non-summary) emitted per boot.
const TRACE_BUDGET: u32 = 300;
/// Summary lines emitted per boot.
const SUMMARY_BUDGET: u32 = 30;
/// Minimum spacing between summaries.
const SUMMARY_INTERVAL_MS: u64 = 10_000;
/// Minimum spacing between logged move events of one path.
const MOVE_THROTTLE_MS: u64 = 50;

const WM_INPUT: u32 = 0x00FF;
const WM_GESTURE: u32 = 0x0119;
const WM_GESTURENOTIFY: u32 = 0x011A;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_TOUCH: u32 = 0x0240;
const WM_POINTERUPDATE: u32 = 0x0245;
const WM_POINTERDOWN: u32 = 0x0246;
const WM_POINTERUP: u32 = 0x0247;
const WM_POINTERENTER: u32 = 0x0249;
const WM_POINTERLEAVE: u32 = 0x024A;
const WM_POINTERCAPTURECHANGED: u32 = 0x024C;
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;

/// `GetMessageExtraInfo` signature of mouse messages Windows synthesized
/// from pen/touch input (`MI_WP_SIGNATURE` / `SIGNATURE_MASK`); bit 0x80
/// set = touch, clear = pen.
const MI_WP_SIGNATURE: isize = 0xFF51_5700;
const MI_WP_SIGNATURE_MASK: isize = 0xFFFF_FF00;

static TRACE_LEFT: AtomicU32 = AtomicU32::new(TRACE_BUDGET);
static SUMMARIES_LEFT: AtomicU32 = AtomicU32::new(SUMMARY_BUDGET);
static CAPS_LOGGED: AtomicBool = AtomicBool::new(false);
static LAST_SUMMARY_MS: AtomicU64 = AtomicU64::new(0);
static LAST_MOVE_MS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

/// Message counters since the last summary, by [`Kind`] index.
static COUNTS: [AtomicU32; KIND_COUNT] = [const { AtomicU32::new(0) }; KIND_COUNT];

#[derive(Clone, Copy)]
enum Kind {
    MouseMove,
    MouseButton,
    MouseFromTouch,
    RightButton,
    PointerDownUp,
    PointerUpdate,
    PointerOther,
    Touch,
    Gesture,
    Other,
}
const KIND_COUNT: usize = 10;
const KIND_NAMES: [&str; KIND_COUNT] = [
    "mouse_move",
    "mouse_lbutton",
    "mouse_from_touch",
    "mouse_rbutton",
    "pointer_down_up",
    "pointer_update",
    "pointer_other",
    "wm_touch",
    "gesture",
    "other",
];

/// Decrement a budget counter; false when it is already spent.
fn take_budget(counter: &AtomicU32) -> bool {
    let mut n = counter.load(Ordering::Relaxed);
    while n > 0 {
        match counter.compare_exchange_weak(n, n - 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(actual) => n = actual,
        }
    }
    false
}

fn take_trace() -> bool {
    take_budget(&TRACE_LEFT)
}

fn bump(kind: Kind) {
    if let Some(c) = COUNTS.get(kind as usize) {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

/// True when this path's move should be traced (per-path throttle).
fn move_due(path: usize, now: u64) -> bool {
    let Some(last) = LAST_MOVE_MS.get(path) else {
        return false;
    };
    let prev = last.load(Ordering::Relaxed);
    if prev != 0 && now.saturating_sub(prev) < MOVE_THROTTLE_MS {
        return false;
    }
    last.store(now.max(1), Ordering::Relaxed);
    true
}

fn lo_word_i(v: isize) -> i32 {
    (v & 0xFFFF) as u16 as i16 as i32
}

fn hi_word_i(v: isize) -> i32 {
    ((v >> 16) & 0xFFFF) as u16 as i16 as i32
}

// ── Dynamically resolved user32 entry points ─────────────────────────

type GetRawInputDeviceListFn =
    unsafe extern "system" fn(*mut RawInputDeviceList, *mut u32, u32) -> u32;
type GetRawInputDeviceInfoWFn =
    unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, *mut u32) -> u32;
type GetThreadDpiAwarenessContextFn = unsafe extern "system" fn() -> isize;
type GetAwarenessFromDpiAwarenessContextFn = unsafe extern "system" fn(isize) -> i32;
type GetDpiForWindowFn = unsafe extern "system" fn(HWND) -> u32;
type IsProcessDpiAwareFn = unsafe extern "system" fn() -> i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawInputDeviceList {
    device: HANDLE,
    kind: u32,
}

/// `RID_DEVICE_INFO` (32 bytes): the HID arm is vendor/product/version
/// + usage page/usage; the mouse arm starts with id/buttons.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RidDeviceInfo {
    cb_size: u32,
    kind: u32,
    u: [u32; 6],
}

const RIM_TYPEMOUSE: u32 = 0;
const RIM_TYPEKEYBOARD: u32 = 1;
const RIM_TYPEHID: u32 = 2;
const RIDI_DEVICENAME: u32 = 0x2000_0007;
const RIDI_DEVICEINFO: u32 = 0x2000_000B;

fn pointer_type_name(kind: Option<u32>) -> &'static str {
    match kind {
        Some(1) => "PT_POINTER",
        Some(2) => "PT_TOUCH",
        Some(3) => "PT_PEN",
        Some(4) => "PT_MOUSE",
        Some(5) => "PT_TOUCHPAD",
        Some(_) => "PT_?",
        None => "unavailable",
    }
}

// ── Capability dump ──────────────────────────────────────────────────

/// One-shot capability dump, called when the subclass installs (and again
/// from [`super::set_log_input`] if the trace is switched on later).
pub(super) fn on_installed(hwnd: HWND) {
    if !log_input() || CAPS_LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    let _ = std::panic::catch_unwind(|| dump_capabilities(hwnd));
}

/// `"(x,y)"`, or `"redacted"` during e-amusement entry.
fn fmt_px(x: i32, y: i32) -> String {
    if redacted() {
        "redacted".to_string()
    } else {
        format!("({},{})", x, y)
    }
}

fn dump_capabilities(hwnd: HWND) {
    let digitizer = unsafe { GetSystemMetrics(SM_DIGITIZER) };
    let max_touches = unsafe { GetSystemMetrics(SM_MAXIMUMTOUCHES) };
    let mut flags = Vec::new();
    for (bit, name) in [
        (0x01, "INTEGRATED_TOUCH"),
        (0x02, "EXTERNAL_TOUCH"),
        (0x04, "INTEGRATED_PEN"),
        (0x08, "EXTERNAL_PEN"),
        (0x40, "MULTI_INPUT"),
        (0x80, "READY"),
    ] {
        if digitizer & bit != 0 {
            flags.push(name);
        }
    }
    log_info!(
        "TouchProbe: caps -- wine={}, SM_DIGITIZER={:#x} [{}], SM_MAXIMUMTOUCHES={} (0 = Windows sees NO touch digitizer: a mouse-mode device)",
        crate::core::platform::running_under_wine(),
        digitizer,
        if flags.is_empty() { "none".to_string() } else { flags.join("|") },
        max_touches
    );
    log_dpi(hwnd);
    log_raw_devices();
    log_info!(
        "TouchProbe: tracing the first {} input messages and gestures (moves throttled to 1 per {} ms per path), then {}-s summaries. Touch the screen: tap, hold ~1 s, drag, two-finger tap.",
        TRACE_BUDGET,
        MOVE_THROTTLE_MS,
        SUMMARY_INTERVAL_MS / 1000
    );
}

fn log_dpi(hwnd: HWND) {
    let thread_ctx = user32_proc(b"GetThreadDpiAwarenessContext\0")
        .map(|p| unsafe { std::mem::transmute::<_, GetThreadDpiAwarenessContextFn>(p) });
    let awareness_of = user32_proc(b"GetAwarenessFromDpiAwarenessContext\0")
        .map(|p| unsafe { std::mem::transmute::<_, GetAwarenessFromDpiAwarenessContextFn>(p) });
    let dpi_for_window = user32_proc(b"GetDpiForWindow\0")
        .map(|p| unsafe { std::mem::transmute::<_, GetDpiForWindowFn>(p) });
    let is_dpi_aware = user32_proc(b"IsProcessDPIAware\0")
        .map(|p| unsafe { std::mem::transmute::<_, IsProcessDpiAwareFn>(p) });

    let awareness = match (thread_ctx, awareness_of) {
        (Some(ctx), Some(of)) => match unsafe { of(ctx()) } {
            0 => "unaware",
            1 => "system",
            2 => "per-monitor",
            _ => "invalid",
        },
        _ => "n/a",
    };
    let dpi = dpi_for_window.map(|f| unsafe { f(hwnd) });
    let legacy = is_dpi_aware.map(|f| unsafe { f() } != 0);
    log_info!(
        "TouchProbe: dpi -- thread awareness={}, window dpi={:?}, IsProcessDPIAware={:?} (unaware + dpi>96 = virtualized mouse/pointer coords)",
        awareness,
        dpi,
        legacy
    );
}

fn log_raw_devices() {
    let Some(list_fn) = user32_proc(b"GetRawInputDeviceList\0")
        .map(|p| unsafe { std::mem::transmute::<_, GetRawInputDeviceListFn>(p) })
    else {
        log_info!("TouchProbe: raw-input device list unavailable");
        return;
    };
    let Some(info_fn) = user32_proc(b"GetRawInputDeviceInfoW\0")
        .map(|p| unsafe { std::mem::transmute::<_, GetRawInputDeviceInfoWFn>(p) })
    else {
        log_info!("TouchProbe: GetRawInputDeviceInfoW unavailable");
        return;
    };
    let entry = std::mem::size_of::<RawInputDeviceList>() as u32;
    let mut count = 0u32;
    unsafe { list_fn(std::ptr::null_mut(), &mut count, entry) };
    let mut devices = vec![RawInputDeviceList::default(); count.min(64) as usize];
    let mut n = devices.len() as u32;
    let got = unsafe { list_fn(devices.as_mut_ptr(), &mut n, entry) };
    if got == u32::MAX {
        log_info!("TouchProbe: GetRawInputDeviceList failed (count={})", count);
        return;
    }
    devices.truncate(got as usize);
    log_info!(
        "TouchProbe: {} raw-input devices (digitizer = HID page 0x0D; 0x0D/0x04 = touch screen; 0x01/0x02 = mouse)",
        devices.len()
    );
    for d in &devices {
        let mut info = RidDeviceInfo {
            cb_size: std::mem::size_of::<RidDeviceInfo>() as u32,
            ..Default::default()
        };
        let mut size = info.cb_size;
        let ok = unsafe {
            info_fn(
                d.device,
                RIDI_DEVICEINFO,
                &mut info as *mut RidDeviceInfo as *mut core::ffi::c_void,
                &mut size,
            )
        } != u32::MAX;
        let name = device_name(info_fn, d.device);
        let [a, b, c, d4, ..] = info.u;
        match (ok, d.kind) {
            (true, RIM_TYPEHID) => {
                let page = d4 & 0xFFFF;
                let usage = d4 >> 16;
                let tag = match (page, usage) {
                    (0x0D, 0x04) => " <-- TOUCH SCREEN",
                    (0x0D, _) => " <-- digitizer",
                    _ => "",
                };
                log_info!(
                    "TouchProbe:   HID vid={:04x} pid={:04x} ver={:x} usage={:#04x}/{:#04x}{} {}",
                    a & 0xFFFF,
                    b & 0xFFFF,
                    c,
                    page,
                    usage,
                    tag,
                    name
                );
            }
            (true, RIM_TYPEMOUSE) => log_info!(
                "TouchProbe:   MOUSE id={} buttons={} rate={} {}",
                a,
                b,
                c,
                name
            ),
            (true, RIM_TYPEKEYBOARD) => {} // irrelevant, keep the log short
            _ => log_info!("TouchProbe:   type={} (info unavailable) {}", d.kind, name),
        }
    }
}

/// The device interface path (`\\?\HID#VID_xxxx&PID_yyyy…`), shortened.
fn device_name(info_fn: GetRawInputDeviceInfoWFn, device: HANDLE) -> String {
    let mut buf = [0u16; 160];
    let mut chars = buf.len() as u32;
    let n = unsafe {
        info_fn(
            device,
            RIDI_DEVICENAME,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut chars,
        )
    };
    if n == u32::MAX || n == 0 {
        return String::new();
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(buf.get(..len).unwrap_or(&[]));
    s.split('{')
        .next()
        .unwrap_or("")
        .trim_end_matches('#')
        .to_string()
}

// ── Message observation ──────────────────────────────────────────────

/// Observe one window message (never consumes). Called first in capture's
/// `handle_message`, inside its `catch_unwind`.
pub(super) fn observe(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) {
    if !log_input() {
        return;
    }
    let now = now_ms();
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN
        | WM_RBUTTONUP => observe_mouse(hwnd, msg, lparam, now),
        WM_POINTERDOWN
        | WM_POINTERUP
        | WM_POINTERUPDATE
        | WM_POINTERENTER
        | WM_POINTERLEAVE
        | WM_POINTERCAPTURECHANGED => observe_pointer(hwnd, msg, wparam, lparam, now),
        WM_TOUCH => observe_touch(hwnd, wparam, lparam, now),
        WM_GESTURE | WM_GESTURENOTIFY | WM_TABLET_QUERYSYSTEMGESTURESTATUS => {
            bump(Kind::Gesture);
            if take_trace() {
                log_info!(
                    "TouchProbe: t={} {} wparam={:#x} lparam={:#x}",
                    now,
                    match msg {
                        WM_GESTURE => "WM_GESTURE",
                        WM_GESTURENOTIFY => "WM_GESTURENOTIFY",
                        _ => "WM_TABLET_QUERYSYSTEMGESTURESTATUS",
                    },
                    wparam.0,
                    lparam.0
                );
            }
        }
        WM_INPUT | WM_CAPTURECHANGED => {
            bump(Kind::Other);
            if take_trace() {
                log_info!(
                    "TouchProbe: t={} {}",
                    now,
                    if msg == WM_INPUT {
                        "WM_INPUT"
                    } else {
                        "WM_CAPTURECHANGED"
                    }
                );
            }
        }
        _ => return,
    }
    maybe_summarize(now);
}

fn observe_mouse(_hwnd: HWND, msg: u32, lparam: LPARAM, now: u64) {
    let extra = unsafe { GetMessageExtraInfo() }.0;
    let from_pen_or_touch = (extra & MI_WP_SIGNATURE_MASK) == MI_WP_SIGNATURE;
    let source = if !from_pen_or_touch {
        "device"
    } else if extra & 0x80 != 0 {
        "TOUCH-promoted"
    } else {
        "PEN-promoted"
    };
    let (name, kind) = match msg {
        WM_MOUSEMOVE => ("WM_MOUSEMOVE", Kind::MouseMove),
        WM_LBUTTONDOWN => ("WM_LBUTTONDOWN", Kind::MouseButton),
        WM_LBUTTONUP => ("WM_LBUTTONUP", Kind::MouseButton),
        WM_LBUTTONDBLCLK => ("WM_LBUTTONDBLCLK", Kind::MouseButton),
        WM_RBUTTONDOWN => ("WM_RBUTTONDOWN", Kind::RightButton),
        _ => ("WM_RBUTTONUP", Kind::RightButton),
    };
    bump(kind);
    if from_pen_or_touch {
        bump(Kind::MouseFromTouch);
    }
    if msg == WM_MOUSEMOVE && !move_due(0, now) {
        return;
    }
    if !take_trace() {
        return;
    }
    let (cx, cy) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
    let model = super::canvas_of_client((cx, cy));
    log_info!(
        "TouchProbe: t={} {} client={} canvas={} extra={:#x} ({})",
        now,
        name,
        fmt_px(cx, cy),
        fmt_model(model),
        extra,
        source
    );
}

fn observe_pointer(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, now: u64) {
    let id = (wparam.0 & 0xFFFF) as u32;
    let flags = (wparam.0 >> 16) & 0xFFFF;
    let (name, kind) = match msg {
        WM_POINTERDOWN => ("WM_POINTERDOWN", Kind::PointerDownUp),
        WM_POINTERUP => ("WM_POINTERUP", Kind::PointerDownUp),
        WM_POINTERUPDATE => ("WM_POINTERUPDATE", Kind::PointerUpdate),
        WM_POINTERENTER => ("WM_POINTERENTER", Kind::PointerOther),
        WM_POINTERLEAVE => ("WM_POINTERLEAVE", Kind::PointerOther),
        _ => ("WM_POINTERCAPTURECHANGED", Kind::PointerOther),
    };
    bump(kind);
    if msg == WM_POINTERUPDATE && !move_due(1, now) {
        return;
    }
    if !take_trace() {
        return;
    }
    // WM_POINTERCAPTURECHANGED's lParam is a window handle, not a point.
    if msg == WM_POINTERCAPTURECHANGED {
        log_info!("TouchProbe: t={} {} id={}", now, name, id);
        return;
    }
    let (sx, sy) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
    let model = canvas_of_screen(hwnd, sx, sy);
    log_info!(
        "TouchProbe: t={} {} id={} type={} flags={:#06x}{}{}{} screen={} canvas={}",
        now,
        name,
        id,
        pointer_type_name(get_pointer_type(id)),
        flags,
        if flags & 0x2000 != 0 { " PRIMARY" } else { "" },
        if flags & 0x0004 != 0 {
            " INCONTACT"
        } else {
            ""
        },
        if flags & 0x8000 != 0 { " CANCELED" } else { "" },
        fmt_px(sx, sy),
        fmt_model(model)
    );
}

fn observe_touch(hwnd: HWND, wparam: WPARAM, lparam: LPARAM, now: u64) {
    bump(Kind::Touch);
    let count = (wparam.0 & 0xFFFF) as usize;
    let n = count.min(10);
    let mut touches = [TOUCHINPUT::default(); 10];
    let Some(slice) = touches.get_mut(..n) else {
        return;
    };
    let handle = HTOUCHINPUT(lparam.0 as *mut core::ffi::c_void);
    // Read-only: the handle stays valid until CloseTouchInputHandle,
    // which the overlay's own WM_TOUCH path calls after us.
    let ok = unsafe {
        GetTouchInputInfo(handle, slice, std::mem::size_of::<TOUCHINPUT>() as i32).is_ok()
    };
    if !ok {
        if take_trace() {
            log_info!(
                "TouchProbe: t={} WM_TOUCH n={} (GetTouchInputInfo failed)",
                now,
                count
            );
        }
        return;
    }
    let all_moves = slice.iter().all(|t| t.dwFlags.0 & 0x7 == 0x1);
    if all_moves && !move_due(2, now) {
        return;
    }
    for t in slice.iter() {
        if !take_trace() {
            return;
        }
        let f = t.dwFlags.0;
        let mut names = Vec::new();
        for (bit, label) in [
            (0x01, "MOVE"),
            (0x02, "DOWN"),
            (0x04, "UP"),
            (0x08, "INRANGE"),
            (0x10, "PRIMARY"),
            (0x40, "PEN"),
            (0x80, "PALM"),
        ] {
            if f & bit != 0 {
                names.push(label);
            }
        }
        let (sx, sy) = (t.x / 100, t.y / 100);
        let model = canvas_of_screen(hwnd, sx, sy);
        log_info!(
            "TouchProbe: t={} WM_TOUCH n={} id={} [{}] screen={} canvas={} contact={}x{} src={:p} dev_t={}",
            now,
            count,
            t.dwID,
            names.join("|"),
            fmt_px(sx, sy),
            fmt_model(model),
            t.cxContact / 100,
            t.cyContact / 100,
            t.hSource.0,
            t.dwTime
        );
    }
}

fn canvas_of_screen(hwnd: HWND, sx: i32, sy: i32) -> Option<CanvasPt> {
    let mut pt = POINT { x: sx, y: sy };
    if !unsafe { ScreenToClient(hwnd, &mut pt) }.as_bool() {
        return None;
    }
    super::canvas_of_client((pt.x, pt.y))
}

fn fmt_model(model: Option<CanvasPt>) -> String {
    if redacted() {
        return "redacted".to_string();
    }
    match model {
        Some(p) => format!("({:.0},{:.0})", p.x, p.y),
        None => "n/a".to_string(),
    }
}

/// Trace one dispatched gesture event and who took it (`claimed_by` = the
/// consumer id that returned `Claimed` or owns the contact).
pub(super) fn trace_event(ev: &TouchEvent, claimed_by: Option<usize>) {
    if !log_input() || !take_trace() {
        return;
    }
    let at = |p: CanvasPt| fmt_model(Some(p));
    let what = match *ev {
        TouchEvent::Down {
            contact,
            at: p,
            source,
        } => format!("Down c={} at {} src={:?}", contact, at(p), source),
        TouchEvent::Tap { contact, at: p } => format!("Tap c={} at {}", contact, at(p)),
        TouchEvent::LongPress { contact, at: p } => {
            format!("LongPress c={} at {}", contact, at(p))
        }
        TouchEvent::DragStart { contact, at: p } => {
            format!("DragStart c={} at {}", contact, at(p))
        }
        TouchEvent::Drag { contact, at: p, .. } => format!("Drag c={} at {}", contact, at(p)),
        TouchEvent::DragEnd {
            contact,
            at: p,
            velocity,
        } => format!(
            "DragEnd c={} at {} v={}",
            contact,
            at(p),
            if redacted() {
                "redacted".to_string()
            } else {
                format!("({:.0},{:.0})", velocity.0, velocity.1)
            }
        ),
        TouchEvent::Swipe {
            contact,
            start,
            dir,
        } => format!("Swipe c={} from {} {:?}", contact, at(start), dir),
        TouchEvent::DoubleTap { at: p } => format!("DoubleTap at {}", at(p)),
        TouchEvent::Wheel { at: p, rows } => format!("Wheel at {} rows={}", at(p), rows),
        TouchEvent::HWheel { at: p, cols } => format!("HWheel at {} cols={}", at(p), cols),
        TouchEvent::Secondary { at: p, by } => format!("Secondary ({:?}) at {}", by, at(p)),
        TouchEvent::Cancel { contact } => format!("Cancel c={}", contact),
    };
    match claimed_by {
        Some(id) => log_info!("TouchInput: t={} {} -> consumer #{}", now_ms(), what, id),
        None => log_info!("TouchInput: t={} {} -> unclaimed", now_ms(), what),
    }
}

fn maybe_summarize(now: u64) {
    let last = LAST_SUMMARY_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < SUMMARY_INTERVAL_MS {
        return;
    }
    if LAST_SUMMARY_MS
        .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut parts = Vec::new();
    for (i, c) in COUNTS.iter().enumerate() {
        let v = c.swap(0, Ordering::Relaxed);
        if v > 0 {
            parts.push(format!(
                "{}={}",
                KIND_NAMES.get(i).copied().unwrap_or("?"),
                v
            ));
        }
    }
    if parts.is_empty() {
        return;
    }
    if !take_budget(&SUMMARIES_LEFT) {
        return;
    }
    log_info!(
        "TouchProbe: summary t={} (last {} s): {}{}",
        now,
        SUMMARY_INTERVAL_MS / 1000,
        parts.join(" "),
        if TRACE_LEFT.load(Ordering::Relaxed) == 0 {
            " [trace budget spent]"
        } else {
            ""
        }
    );
}
