//! Game-window capture: the one WndProc subclass (`services::touch_input`).
//!
//! Window discovery, the subclass, the close / force-exit path and the
//! fullscreen geometry rule moved here verbatim from the SMX overlay (the
//! first consumer); the source policy is new (design R6–R8):
//!
//! - **Windows 8+** (`GetPointerType` resolves): `WM_POINTERDOWN / UPDATE /
//!   UP` of a `PT_TOUCH` / `PT_PEN` pointer is queued and **consumed**, so
//!   Windows promotes nothing; the window is not registered for WM_TOUCH.
//!   `PT_MOUSE` pointer messages are forwarded (the mouse path owns them).
//! - **Windows 7** (no `GetPointerType`): `RegisterTouchWindow(TWF_WANTPALM)`
//!   and `WM_TOUCH` (down / move / up), consumed.
//! - **Mouse**: `WM_LBUTTON*` / `WM_MOUSEMOVE` without the MI_WP signature
//!   (`contacts::classify`), `SetCapture` while the button is down;
//!   `WM_CAPTURECHANGED` / `WM_CANCELMODE` cancel the contact. Wheel deltas
//!   and right-button down + up (Secondary) too. A left/right press that
//!   activates the window (another process is foreground, or focus arrived
//!   < 250 ms ago) is flagged and its contact ignored.
//! - System touch feedback is off: `WM_TABLET_QUERYSYSTEMGESTURESTATUS` is
//!   answered and `SetWindowFeedbackSetting` (resolved dynamically, so the
//!   Windows 7 build loads) disables the visualisations.
//!
//! Every accepted message becomes a [`RawEvent`] in the bounded queue the
//! game-thread drain reads; mouse messages are always forwarded, so the game
//! and spice2x see them unchanged. The WndProc body is panic-contained and
//! does nothing else.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::PCSTR;
use windows::Win32::Foundation::{GetLastError, BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Console::GetConsoleWindow;
use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Input::Touch::{
    CloseTouchInputHandle, GetTouchInputInfo, RegisterTouchWindow, UnregisterTouchWindow,
    HTOUCHINPUT, TOUCHEVENTF_DOWN, TOUCHEVENTF_MOVE, TOUCHEVENTF_PEN, TOUCHEVENTF_UP, TOUCHINPUT,
    TWF_WANTPALM,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, EnumWindows, GetClassNameW, GetClientRect, GetForegroundWindow,
    GetMessageExtraInfo, GetWindow, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    SetWindowLongPtrW, GWLP_WNDPROC, GW_OWNER,
};

use crate::core::deferred_work::Deadline;
use crate::{log_info, log_warn};

use super::contacts::{classify, Delivery, PointerType, RawEvent, RawKind, Source};
use super::coords::Rect;
use super::queue::RawQueue;
use super::{now_ms, probe};

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_SETFOCUS: u32 = 0x0007;
const WM_CLOSE: u32 = 0x0010;
const WM_CANCELMODE: u32 = 0x001F;
const WM_SYSCOMMAND: u32 = 0x0112;
const SC_CLOSE: usize = 0xF060;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_TOUCH: u32 = 0x0240;
const WM_POINTERUPDATE: u32 = 0x0245;
const WM_POINTERDOWN: u32 = 0x0246;
const WM_POINTERUP: u32 = 0x0247;
const WM_POINTERCAPTURECHANGED: u32 = 0x024C;
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;

/// `POINTER_MESSAGE_FLAG_*` (the high word of a pointer message's wParam).
const POINTER_FLAG_INCONTACT: usize = 0x0004;
const POINTER_FLAG_CANCELED: usize = 0x8000;

/// `WM_TABLET_QUERYSYSTEMGESTURESTATUS` answer: press-and-hold, pen tap
/// feedback, pen barrel feedback and flicks off.
const TABLET_GESTURES_OFF: isize = 0x0000_0001 | 0x0000_0008 | 0x0000_0010 | 0x0001_0000;

/// `FEEDBACK_TYPE`s disabled with `SetWindowFeedbackSetting`: contact
/// visualisation, pen tap / double-tap / press-and-hold / right-tap, touch
/// tap / double-tap / press-and-hold / right-tap, press-and-tap.
const FEEDBACK_TYPES_OFF: [u32; 10] = [1, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// A press this soon after the window gained focus activated it.
const ACTIVATION_WINDOW_MS: u64 = 250;

type WndProcFn = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// The subclassed window (0 = none).
static GAME_HWND: AtomicIsize = AtomicIsize::new(0);
/// The original WndProc (restored on uninstall; kept for late messages).
static ORIGINAL_PROC: AtomicIsize = AtomicIsize::new(0);
/// Whether the subclass is installed.
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Capture gate for the message handlers (cleared on uninstall even if the
/// subclass stays because the restore failed).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Immediate first search, then elapsed-time pacing until installed.
const SEARCH_INTERVAL: Duration = Duration::from_secs(2);
static NEXT_SEARCH: Mutex<Option<Deadline>> = Mutex::new(None);
static SEARCH_WARNED: AtomicBool = AtomicBool::new(false);
static TOUCH_REG_WARNED: AtomicBool = AtomicBool::new(false);
/// `RegisterTouchWindow` succeeded (the Windows 7 path).
static TOUCH_REGISTERED: AtomicBool = AtomicBool::new(false);
/// `GetPointerType` resolved (Windows 8+): pointer messages are the source.
static POINTER_API: AtomicBool = AtomicBool::new(false);

/// Windows the subclass attempt FAILED on — never retried. The
/// "biggest visible window" heuristic can land on a window we cannot
/// subclass at all: the classic case is the spice2x console window,
/// which Windows reports as belonging to this PID for compatibility
/// even though conhost.exe actually owns it, so `SetWindowLongPtrW`
/// fails with access denied forever (deploy: Windows windowed mode,
/// where no D3DProxyWindow exists and a large console out-areas the
/// 1280x720 game window). Blocklisting lets the next attempt fall
/// through to the next-biggest candidate instead of spinning.
static FAILED_HWNDS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// The raw events waiting for the game-thread drain.
static QUEUE: Mutex<RawQueue> = Mutex::new(RawQueue::new());
static OVERFLOW_WARNED: AtomicBool = AtomicBool::new(false);

/// The left button's contact is live (a Down was queued, no Up yet).
static MOUSE_DOWN: AtomicBool = AtomicBool::new(false);
/// A right press was accepted (its release becomes a Secondary).
static RIGHT_DOWN: AtomicBool = AtomicBool::new(false);
/// When the window last gained focus (QPC ms; 0 = never).
static LAST_ACTIVATE_MS: AtomicU64 = AtomicU64::new(0);
static ACTIVATION_LOGS_LEFT: AtomicU8 = AtomicU8::new(3);

/// Latest device-mouse position (client px, packed x:hi y:lo) and its time.
static CURSOR_XY: AtomicI64 = AtomicI64::new(0);
static CURSOR_MS: AtomicU64 = AtomicU64::new(0);
/// The most recent input came from the mouse (false = touch / pen).
static LATEST_IS_MOUSE: AtomicBool = AtomicBool::new(false);

// One-shot delivery diagnostics.
static SEEN_TOUCH: AtomicBool = AtomicBool::new(false);
static SEEN_POINTER: AtomicBool = AtomicBool::new(false);
static SEEN_MOUSE: AtomicBool = AtomicBool::new(false);
/// One-shot: the window is closing — SMX teardown already ran.
static CLOSE_HANDLED: AtomicBool = AtomicBool::new(false);

// ── State for the drain (game thread) ────────────────────────────────

pub(super) fn installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

pub(super) fn hwnd() -> Option<HWND> {
    if !installed() {
        return None;
    }
    let h = GAME_HWND.load(Ordering::Acquire);
    (h != 0).then_some(HWND(h as *mut std::ffi::c_void))
}

/// Move up to `max` queued raw events onto `out`, oldest first.
pub(super) fn drain(out: &mut Vec<RawEvent>, max: usize) {
    if let Ok(mut q) = QUEUE.lock() {
        q.drain_into(out, max);
    }
}

/// Latest device-mouse position (client px), its time, and whether the
/// most recent input of any kind was the mouse.
pub(super) fn cursor() -> Option<((i32, i32), u64, bool)> {
    let t = CURSOR_MS.load(Ordering::Acquire);
    if t == 0 {
        return None;
    }
    let packed = CURSOR_XY.load(Ordering::Acquire);
    let xy = ((packed >> 32) as i32, packed as i32);
    Some((xy, t, LATEST_IS_MOUSE.load(Ordering::Relaxed)))
}

/// The window's client rect (in screen coordinates), outer rect and monitor
/// rect — the inputs of `coords::CanvasMap::new`.
pub(super) fn geometry() -> Option<(Rect, Rect, Rect)> {
    let hwnd = hwnd()?;
    unsafe {
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc).ok()?;
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        let client = Rect {
            left: origin.x,
            top: origin.y,
            right: origin.x + (rc.right - rc.left),
            bottom: origin.y + (rc.bottom - rc.top),
        };
        let mut wr = RECT::default();
        GetWindowRect(hwnd, &mut wr).ok()?;
        let window = to_rect(wr);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi)
            .as_bool()
        {
            to_rect(mi.rcMonitor)
        } else {
            Rect::default()
        };
        Some((client, window, monitor))
    }
}

fn to_rect(r: RECT) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// Paced attempts to find + subclass the game window until installed
/// (game thread, per frame).
pub(super) fn tick_install() {
    if installed() {
        return;
    }
    // EnumWindows is not free; cadence must not depend on FPS/widget count.
    {
        let Ok(mut next) = NEXT_SEARCH.lock() else {
            return;
        };
        let now = Instant::now();
        if next.is_some_and(|deadline| !deadline.is_due(now)) {
            return;
        }
        *next = Some(Deadline::new(now, SEARCH_INTERVAL));
    }
    try_install();
}

/// Restore the original WndProc + unregister touch (last consumer gone).
pub(super) fn uninstall() {
    ACTIVE.store(false, Ordering::Release);
    if let Ok(mut next) = NEXT_SEARCH.lock() {
        *next = None;
    }
    if let Ok(mut q) = QUEUE.lock() {
        q.clear();
    }
    MOUSE_DOWN.store(false, Ordering::Release);
    RIGHT_DOWN.store(false, Ordering::Release);
    if !INSTALLED.swap(false, Ordering::AcqRel) {
        return;
    }
    let hwnd = HWND(GAME_HWND.load(Ordering::Acquire) as *mut std::ffi::c_void);
    let original = ORIGINAL_PROC.load(Ordering::Acquire);
    if hwnd.0.is_null() || original == 0 {
        return;
    }
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, original);
        if TOUCH_REGISTERED.swap(false, Ordering::AcqRel) {
            let _ = UnregisterTouchWindow(hwnd);
        }
    }
    log_info!("TouchInput: window subclass removed");
}

// ── Window discovery + subclass ──────────────────────────────────────

struct FindState {
    pid: u32,
    console: HWND,
    best: HWND,
    best_area: i64,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut FindState);
    // Never the console window: GetWindowThreadProcessId reports it as
    // ours (a Windows compat lie) but conhost.exe owns it — it can't be
    // subclassed and must not shadow the real game window.
    if hwnd == state.console {
        return true.into();
    }
    if FAILED_HWNDS
        .lock()
        .map(|f| f.contains(&(hwnd.0 as isize)))
        .unwrap_or(false)
    {
        return true.into();
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == state.pid && IsWindowVisible(hwnd).as_bool() {
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_ok() {
            let area = (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64;
            // The game window: the process's biggest visible client area.
            if area > state.best_area {
                state.best_area = area;
                state.best = hwnd;
            }
        }
    }
    true.into()
}

/// Best-effort window class name (diagnostics only).
fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n > 0 {
        String::from_utf16_lossy(buf.get(..n as usize).unwrap_or(&[]))
    } else {
        String::from("<unknown>")
    }
}

fn try_install() {
    unsafe {
        let mut state = FindState {
            pid: GetCurrentProcessId(),
            console: GetConsoleWindow(),
            best: HWND::default(),
            best_area: 0,
        };
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut state as *mut FindState as isize));
        // Require a plausibly game-sized window (rules out consoles /
        // tiny helper windows while the real one isn't up yet).
        if state.best.0.is_null() || state.best_area < 320 * 240 {
            if !SEARCH_WARNED.swap(true, Ordering::Relaxed) {
                log_info!("TouchInput: game window not found yet -- will keep looking");
            }
            return;
        }
        // Owned popups lose the tiebreak to their owner: in fullscreen
        // spice2x creates a D3DProxyWindow as a WS_POPUP owned by the
        // real game window, with the IDENTICAL 1280x720 client area —
        // whichever enumerates first wins the strict `>` contest, but
        // mouse input is delivered to the OWNER (the D3D focus window;
        // fullscreen deploy #2: subclassing the proxy captured nothing).
        // Walk to the top owner, bounded, staying inside our process.
        let mut hwnd = state.best;
        for _ in 0..4 {
            let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
            if owner.0.is_null() || owner == state.console {
                break;
            }
            let mut owner_pid = 0u32;
            GetWindowThreadProcessId(owner, Some(&mut owner_pid));
            if owner_pid != state.pid {
                break;
            }
            log_info!(
                "TouchInput: candidate hwnd={:p} class=\"{}\" is owned -- walking to owner hwnd={:p} class=\"{}\"",
                hwnd.0,
                class_name(hwnd),
                owner.0,
                class_name(owner)
            );
            hwnd = owner;
        }
        // The owner walk can land on an already-blocklisted window;
        // blocklist the candidate that led there too (else every pass
        // re-picks it) and bail — the WARN already fired when the
        // owner was listed.
        if FAILED_HWNDS
            .lock()
            .map(|f| f.contains(&(hwnd.0 as isize)))
            .unwrap_or(false)
        {
            if let Ok(mut f) = FAILED_HWNDS.lock() {
                if f.len() < 32 && !f.contains(&(state.best.0 as isize)) {
                    f.push(state.best.0 as isize);
                }
            }
            return;
        }

        if let Ok(mut q) = QUEUE.lock() {
            q.clear();
            q.reserve();
        }
        // Gate the handlers on before the swap: messages can arrive the
        // moment the new proc is in place.
        POINTER_API.store(pointer_api_available(), Ordering::Release);
        ACTIVE.store(true, Ordering::Release);
        let original =
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, wnd_proc as *const () as usize as isize);
        if original == 0 {
            ACTIVE.store(false, Ordering::Release);
            // Not subclassable (e.g. another process really owns it).
            // Log the identity ONCE, blocklist it, and let the next
            // attempt pick the next-best candidate.
            log_warn!(
                "TouchInput: SetWindowLongPtrW failed on hwnd={:p} class=\"{}\" area={} (err={:?}) -- blocklisting, will try other windows",
                hwnd.0,
                class_name(hwnd),
                state.best_area,
                GetLastError()
            );
            if let Ok(mut f) = FAILED_HWNDS.lock() {
                if f.len() < 32 {
                    f.push(hwnd.0 as isize);
                }
            }
            return;
        }
        ORIGINAL_PROC.store(original, Ordering::Release);
        GAME_HWND.store(hwnd.0 as isize, Ordering::Release);
        INSTALLED.store(true, Ordering::Release);

        let pointer_api = POINTER_API.load(Ordering::Acquire);
        if pointer_api {
            disable_feedback(hwnd);
        } else {
            log_info!("TouchInput: pointer APIs unavailable -- WM_TOUCH and mouse paths only");
            // Windows 7 path. Failure is fine — the mouse path still works.
            if RegisterTouchWindow(hwnd, TWF_WANTPALM).is_ok() {
                TOUCH_REGISTERED.store(true, Ordering::Release);
            } else if !TOUCH_REG_WARNED.swap(true, Ordering::Relaxed) {
                log_info!("TouchInput: RegisterTouchWindow failed (mouse path only)");
            }
        }

        log_info!(
            "TouchInput: game window subclassed (hwnd={:p}, class=\"{}\", client area {} px; touch via {})",
            hwnd.0,
            class_name(hwnd),
            state.best_area,
            if pointer_api {
                "WM_POINTER"
            } else if TOUCH_REGISTERED.load(Ordering::Acquire) {
                "WM_TOUCH"
            } else {
                "mouse only"
            }
        );
        probe::on_installed(hwnd);
    }
}

// ── Dynamically resolved user32 entry points (Windows 8+) ────────────

type GetPointerTypeFn = unsafe extern "system" fn(u32, *mut u32) -> i32;
type SetWindowFeedbackSettingFn =
    unsafe extern "system" fn(HWND, u32, u32, u32, *const core::ffi::c_void) -> i32;

pub(super) fn user32_proc(name: &[u8]) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe {
        let module = GetModuleHandleA(PCSTR(b"user32.dll\0".as_ptr())).ok()?;
        GetProcAddress(module, PCSTR(name.as_ptr()))
    }
}

fn get_pointer_type_fn() -> Option<GetPointerTypeFn> {
    static F: OnceLock<Option<GetPointerTypeFn>> = OnceLock::new();
    *F.get_or_init(|| {
        user32_proc(b"GetPointerType\0")
            .map(|p| unsafe { std::mem::transmute::<_, GetPointerTypeFn>(p) })
    })
}

fn pointer_api_available() -> bool {
    get_pointer_type_fn().is_some()
}

/// `GetPointerType` (raw `POINTER_INPUT_TYPE`), `None` when unavailable or
/// the call fails.
pub(super) fn get_pointer_type(id: u32) -> Option<u32> {
    let f = get_pointer_type_fn()?;
    let mut kind = 0u32;
    (unsafe { f(id, &mut kind) } != 0).then_some(kind)
}

fn pointer_type(id: u32) -> PointerType {
    match get_pointer_type(id) {
        Some(2) => PointerType::Touch,
        Some(3) => PointerType::Pen,
        Some(4) => PointerType::Mouse,
        _ => PointerType::Other,
    }
}

fn disable_feedback(hwnd: HWND) {
    let Some(f) = user32_proc(b"SetWindowFeedbackSetting\0")
        .map(|p| unsafe { std::mem::transmute::<_, SetWindowFeedbackSettingFn>(p) })
    else {
        return;
    };
    let off = BOOL(0);
    let mut failed = 0;
    for kind in FEEDBACK_TYPES_OFF {
        let ok = unsafe {
            f(
                hwnd,
                kind,
                0,
                std::mem::size_of::<BOOL>() as u32,
                &off as *const BOOL as *const core::ffi::c_void,
            )
        } != 0;
        if !ok {
            failed += 1;
        }
    }
    if failed > 0 {
        log_info!(
            "TouchInput: SetWindowFeedbackSetting refused {} of {} feedback kinds",
            failed,
            FEEDBACK_TYPES_OFF.len()
        );
    }
}

// ── Queueing ─────────────────────────────────────────────────────────

fn push(source: Source, id: u32, kind: RawKind, client: (i32, i32), activation: bool) {
    let ev = RawEvent {
        source,
        id,
        kind,
        client,
        qpc_ms: now_ms(),
        activation,
    };
    let pushed = QUEUE.lock().map(|mut q| q.push(ev));
    if let Ok(p) = pushed {
        if p.overflowed() && !OVERFLOW_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!(
                "TouchInput: raw event queue full ({:?}) -- the per-frame drain is behind",
                p
            );
        }
    }
    LATEST_IS_MOUSE.store(source == Source::Mouse, Ordering::Relaxed);
}

fn lo_word_i(v: isize) -> i32 {
    (v & 0xFFFF) as u16 as i16 as i32
}

fn hi_word_i(v: isize) -> i32 {
    ((v >> 16) & 0xFFFF) as u16 as i16 as i32
}

fn screen_to_client(hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut pt = POINT { x, y };
    unsafe { ScreenToClient(hwnd, &mut pt).as_bool() }.then_some((pt.x, pt.y))
}

/// The source of a mouse message (`None` = promoted from pen/touch).
fn mouse_source() -> Option<Source> {
    let extra = unsafe { GetMessageExtraInfo() }.0 as u64;
    classify(
        Delivery::Mouse { extra_info: extra },
        POINTER_API.load(Ordering::Relaxed),
    )
}

/// A press now would be the click that activates the window.
fn is_activation_press() -> bool {
    let last = LAST_ACTIVATE_MS.load(Ordering::Acquire);
    if last != 0 && now_ms().saturating_sub(last) < ACTIVATION_WINDOW_MS {
        return true;
    }
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return true;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    pid != unsafe { GetCurrentProcessId() }
}

fn note_activation_swallowed(what: &str) {
    let left = ACTIVATION_LOGS_LEFT.load(Ordering::Relaxed);
    if left > 0 {
        ACTIVATION_LOGS_LEFT.store(left - 1, Ordering::Relaxed);
        log_info!("TouchInput: {} ignored (it activated the window)", what);
    }
}

fn note_cursor(x: i32, y: i32) {
    CURSOR_XY.store(((x as i64) << 32) | (y as u32 as i64), Ordering::Release);
    CURSOR_MS.store(now_ms().max(1), Ordering::Release);
    LATEST_IS_MOUSE.store(true, Ordering::Relaxed);
}

/// A debug synthetic step (`debug_input`) as the latest input: a Mouse step
/// moves the software cursor like a real mouse message; a touch / pen step
/// hides it like real touch input.
pub(super) fn note_synthetic(source: Source, client: (i32, i32)) {
    if source == Source::Mouse {
        note_cursor(client.0, client.1);
    } else {
        LATEST_IS_MOUSE.store(false, Ordering::Relaxed);
    }
}

// ── The subclass WndProc ─────────────────────────────────────────────

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let handled =
        std::panic::catch_unwind(|| handle_message(hwnd, msg, wparam, lparam)).unwrap_or(None);
    if let Some(result) = handled {
        return result;
    }
    let original = ORIGINAL_PROC.load(Ordering::Acquire);
    if original != 0 {
        CallWindowProcW(
            Some(std::mem::transmute::<isize, WndProcFn>(original)),
            hwnd,
            msg,
            wparam,
            lparam,
        )
    } else {
        LRESULT(0)
    }
}

/// `Some(result)` when the message was consumed (touch / pen input, the
/// gesture-status query); `None` forwards it.
unsafe fn handle_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    // Window close (the X button / Alt-F4): deploy #17 showed the click
    // produced NO reaction anywhere — no WM_CLOSE reached this proc and
    // spice2x never began shutdown (the long-standing "X doesn't close
    // the game" hang, present since the SMX mod landed; that run had NO
    // SMX devices, so the HID reader threads are exonerated). Take
    // ownership of the close instead: on SC_CLOSE or WM_CLOSE, log
    // (which path fired = the diagnostic), stop the SMX transport, give
    // the normal close path 1.5 s, then force-exit like spice2x's own
    // ctrl-C "force shutdown" endgame. (`transport::shutdown` is a no-op
    // when the SMX transport isn't running.)
    if (msg == WM_CLOSE || (msg == WM_SYSCOMMAND && (wparam.0 & 0xFFF0) == SC_CLOSE))
        && !CLOSE_HANDLED.swap(true, Ordering::AcqRel)
    {
        log_info!(
            "TouchInput: close requested (msg={:#x}) -- stopping SMX transport, exiting in 1.5 s unless the game shuts down first",
            msg
        );
        crate::services::smx::transport::shutdown();
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            crate::log_info!("TouchInput: game still alive after close request -- force exit");
            // TerminateProcess, not process::exit: the whole problem is
            // teardown wedging under Wine — skip teardown entirely
            // (spice2x's own "force shutdown" endgame).
            unsafe {
                let _ = windows::Win32::System::Threading::TerminateProcess(
                    windows::Win32::System::Threading::GetCurrentProcess(),
                    0,
                );
            }
        });
        return None; // forward: let any legit close path run first
    }
    if msg == WM_DESTROY && !CLOSE_HANDLED.swap(true, Ordering::AcqRel) {
        // Teardown began without a close message we saw — still stop the
        // transport so no SMX thread can wedge process exit.
        log_info!("TouchInput: WM_DESTROY -- stopping SMX transport");
        crate::services::smx::transport::shutdown();
        return None;
    }
    if !ACTIVE.load(Ordering::Acquire) {
        return None;
    }
    // Observe-only delivery trace (before WM_TOUCH below closes its handle).
    probe::observe(hwnd, msg, wparam, lparam);
    match msg {
        WM_ACTIVATE => {
            if wparam.0 & 0xFFFF != 0 {
                LAST_ACTIVATE_MS.store(now_ms().max(1), Ordering::Release);
            }
            None
        }
        WM_SETFOCUS => {
            LAST_ACTIVATE_MS.store(now_ms().max(1), Ordering::Release);
            None
        }
        WM_TABLET_QUERYSYSTEMGESTURESTATUS => Some(LRESULT(TABLET_GESTURES_OFF)),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let source = mouse_source()?;
            if !SEEN_MOUSE.swap(true, Ordering::Relaxed) {
                log_info!("TouchInput: delivery -- mouse events arriving");
            }
            let (x, y) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
            note_cursor(x, y);
            if MOUSE_DOWN.swap(true, Ordering::AcqRel) {
                return None; // a second Down without an Up: keep the first
            }
            let activation = is_activation_press();
            if activation {
                note_activation_swallowed("click");
            }
            push(source, 0, RawKind::Down, (x, y), activation);
            SetCapture(hwnd);
            None
        }
        WM_MOUSEMOVE => {
            mouse_source()?;
            let (x, y) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
            note_cursor(x, y);
            if MOUSE_DOWN.load(Ordering::Acquire) {
                push(Source::Mouse, 0, RawKind::Move, (x, y), false);
            }
            None
        }
        WM_LBUTTONUP => {
            if MOUSE_DOWN.swap(false, Ordering::AcqRel) {
                let (x, y) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
                note_cursor(x, y);
                push(Source::Mouse, 0, RawKind::Up, (x, y), false);
                // After the Up: the WM_CAPTURECHANGED this sends must not
                // read as a cancel.
                let _ = ReleaseCapture();
            }
            None
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            if MOUSE_DOWN.swap(false, Ordering::AcqRel) {
                push(Source::Mouse, 0, RawKind::Cancel, (0, 0), false);
            }
            None
        }
        WM_RBUTTONDOWN => {
            mouse_source()?;
            if is_activation_press() {
                note_activation_swallowed("right click");
                RIGHT_DOWN.store(false, Ordering::Release);
            } else {
                RIGHT_DOWN.store(true, Ordering::Release);
            }
            None
        }
        WM_RBUTTONUP => {
            if RIGHT_DOWN.swap(false, Ordering::AcqRel) {
                let source = mouse_source()?;
                let (x, y) = (lo_word_i(lparam.0), hi_word_i(lparam.0));
                push(source, 0, RawKind::Secondary, (x, y), false);
            }
            None
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let source = mouse_source()?;
            let delta = hi_word_i(wparam.0 as isize);
            let horizontal = msg == WM_MOUSEHWHEEL;
            // Wheel coordinates are screen pixels.
            let client = screen_to_client(hwnd, lo_word_i(lparam.0), hi_word_i(lparam.0))?;
            push(
                source,
                0,
                RawKind::Wheel { delta, horizontal },
                client,
                false,
            );
            None
        }
        WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
            if !POINTER_API.load(Ordering::Relaxed) {
                return None;
            }
            let id = (wparam.0 & 0xFFFF) as u32;
            let flags = (wparam.0 >> 16) & 0xFFFF;
            // PT_MOUSE / unknown: forwarded, the mouse path owns them.
            let source = classify(Delivery::Pointer(pointer_type(id)), true)?;
            if !SEEN_POINTER.swap(true, Ordering::Relaxed) {
                log_info!("TouchInput: delivery -- WM_POINTER touch/pen events arriving");
            }
            let kind = match msg {
                WM_POINTERDOWN => Some(RawKind::Down),
                WM_POINTERUP if flags & POINTER_FLAG_CANCELED != 0 => Some(RawKind::Cancel),
                WM_POINTERUP => Some(RawKind::Up),
                // Hover updates (pen in range, no contact) carry nothing.
                _ => (flags & POINTER_FLAG_INCONTACT != 0).then_some(RawKind::Move),
            };
            if let Some(kind) = kind {
                if let Some(client) =
                    screen_to_client(hwnd, lo_word_i(lparam.0), hi_word_i(lparam.0))
                {
                    push(source, id, kind, client, false);
                }
            }
            Some(LRESULT(0))
        }
        WM_POINTERCAPTURECHANGED => {
            if POINTER_API.load(Ordering::Relaxed) {
                let id = (wparam.0 & 0xFFFF) as u32;
                if let Some(source) = classify(Delivery::Pointer(pointer_type(id)), true) {
                    push(source, id, RawKind::Cancel, (0, 0), false);
                }
            }
            None
        }
        WM_TOUCH => {
            if !TOUCH_REGISTERED.load(Ordering::Acquire) {
                return None;
            }
            let count = (wparam.0 & 0xFFFF) as u32;
            if !SEEN_TOUCH.swap(true, Ordering::Relaxed) {
                log_info!(
                    "TouchInput: delivery -- WM_TOUCH events arriving (n={})",
                    count
                );
            }
            let n = count.min(10) as usize;
            let mut touches = [TOUCHINPUT::default(); 10];
            let slice = touches.get_mut(..n)?;
            let handle = HTOUCHINPUT(lparam.0 as *mut std::ffi::c_void);
            if GetTouchInputInfo(handle, slice, std::mem::size_of::<TOUCHINPUT>() as i32).is_err() {
                return None; // let the original's DefWindowProc close the handle
            }
            for t in slice.iter() {
                let Some(touch) = classify(Delivery::WmTouch, false) else {
                    continue;
                };
                let source = if (t.dwFlags & TOUCHEVENTF_PEN).0 != 0 {
                    Source::Pen
                } else {
                    touch
                };
                let kind = if (t.dwFlags & TOUCHEVENTF_DOWN).0 != 0 {
                    RawKind::Down
                } else if (t.dwFlags & TOUCHEVENTF_UP).0 != 0 {
                    RawKind::Up
                } else if (t.dwFlags & TOUCHEVENTF_MOVE).0 != 0 {
                    RawKind::Move
                } else {
                    continue;
                };
                // TOUCHINPUT coords are 1/100 of a screen pixel.
                if let Some(client) = screen_to_client(hwnd, t.x / 100, t.y / 100) {
                    push(source, t.dwID, kind, client, false);
                }
            }
            let _ = CloseTouchInputHandle(handle);
            Some(LRESULT(0)) // consumed: the game has no WM_TOUCH handler
        }
        _ => None,
    }
}
