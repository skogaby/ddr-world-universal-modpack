//! The ark TEST menu as touch controls see it (design R85, research
//! `G_operator_menu_rows.md`): what it draws and where its item cursor is.
//!
//! - **Draw capture.** The sole detour on gamemdx's ark draw callback
//!   `drawFont` (`signatures::derive_ark_draw_callbacks`; `drawFontCenter`
//!   calls it, so every TEST-menu text passes). While the menu runs (armed
//!   by the ark-frame hook) each text is recorded with its top-left and size
//!   in screen percent — measured first through the original
//!   `getDrawFontSize`, exactly as `drawFontCenter` does — and its colour.
//!   The hint lines (`y ≥ 85 %`, the `TOUCH …` ones as the ark passes them,
//!   before gamemdx rewrites them) go to their own list (design R91); a
//!   `TOUCH …` text above them is skipped. The lists are swapped per ark
//!   frame.
//! - **The tree.** On the ark's update thread, before the IO dispatcher's
//!   update (`input_manager::set_ark_frame_hook`), while
//!   `arkGetCurrentMode() == 4`: the `ArkTestModeInstance` (its global,
//!   never cleared, so also its RTTI vtable and readability are checked),
//!   its current node's `type` / name, `list/itemCount` / `itemCursor` every
//!   frame and `list/item<i>` (label, position, align, `selected/action`)
//!   per node and every [`REFRESH_FRAMES`]. Reads go through the libavs
//!   property exports the ark itself calls (the five shared-suffix names,
//!   accepted only when the ark's import table holds each address).
//! - **Cursor writes** land on the same thread, only on the node they were
//!   asked for and within the item count: [`request_cursor`] on a `check`
//!   page; [`request_menu_cursor`] on an Instance menu (`menu` node, design
//!   R90) only after `ark_test_menu_logic::instance_write_safe` passed on
//!   the item read from the tree right then and the latest capture — the
//!   menu's skip loop hangs on a written disabled row, so anything unproven
//!   is dropped (the controller then steps).
//!
//! The ark anchors (`ark_test_menu_logic`, mirrored in
//! `scripts/sig_harness/ark_check.py`) derive on a background thread once
//! requested. Every missing piece logs one WARN and leaves the snapshot
//! empty / without draws; nothing is fatal.

use std::ffi::{c_char, c_void, CString};
use std::panic::AssertUnwindSafe;
use std::ptr::addr_of;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use once_cell::sync::Lazy;
use retour::GenericDetour;
use windows::core::PCSTR;
use windows::Win32::System::LibraryLoader::GetProcAddress;

use crate::core::module_resolver::{self, GameModule};
use crate::core::signatures::SignatureStore;
use crate::core::{hooks, memory, scanner};
use crate::services::ark_test_menu_logic as logic;
use crate::services::{cabinet, input_manager};
use crate::{log_info, log_warn};

/// `set_guide_text(holder, text, x %, y %, argb*)`.
type DrawFontFn = unsafe extern "C" fn(*mut c_void, *const c_char, f32, f32, *const u8);
/// `(holder, text, float* w %, float* h %)`.
type FontSizeFn = unsafe extern "C" fn(*mut c_void, *const c_char, *mut f32, *mut f32);
type PropSearchFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void;
type PropNameFn = unsafe extern "C" fn(*mut c_void, *mut c_char, i32) -> i32;
type PropTypeFn = unsafe extern "C" fn(*mut c_void) -> i32;
type PropReadFn = unsafe extern "C" fn(*mut c_void, i32, *mut c_void, i32) -> i32;
/// `property_node_write(node, type, ...)`; an s32 travels by value (R8D).
type PropWriteS32Fn = unsafe extern "C" fn(*mut c_void, i32, i32) -> i32;

const TYPE_S32: i32 = 6;
const TYPE_STR: i32 = 11;
/// Items re-read this often on the same node (labels are rewritten).
pub const REFRESH_FRAMES: u64 = 30;
/// A frame without draws keeps the last list this many frames.
const DRAWN_KEEP_FRAMES: u64 = 6;
/// Texts recorded per frame at most.
const MAX_DRAWS: usize = 160;
const MAX_ITEMS: i32 = 128;
const MAX_TEXT: usize = 96;
/// Hint lines start here (screen percent).
const HINT_Y: f32 = 85.0;
/// An Instance-menu write needs a capture at most this many frames old.
const GUARD_CAPTURE_FRAMES: u64 = 2;

/// One `list/item<i>` as read from the tree (positions in screen percent;
/// strings empty when absent).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemInfo {
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub centred: bool,
    pub action: String,
}

/// One drawn text: top-left and size in screen percent, colour `a r g b`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnText {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub argb: [u8; 4],
}

/// The TEST menu as of the last ark frame.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Ark frames seen (advances once per IO frame).
    pub frame: u64,
    /// The current node (identity only).
    pub node: usize,
    pub node_type: String,
    pub name: String,
    pub count: usize,
    pub cursor: Option<usize>,
    pub items: Arc<Vec<ItemInfo>>,
    /// The texts drawn in the latest frame that drew any; `None` when the
    /// capture is unavailable (no detour, or nothing drawn lately).
    pub drawn: Option<Arc<Vec<DrawnText>>>,
    /// That frame's hint lines (`y ≥ 85 %`; `TOUCH …` texts as the ark
    /// passed them); `None` as for `drawn`.
    pub hints: Option<Arc<Vec<DrawnText>>>,
}

/// One frame's captured texts.
#[derive(Default)]
struct Capture {
    rows: Vec<DrawnText>,
    hints: Vec<DrawnText>,
}

/// A requested cursor write.
#[derive(Clone, Debug, PartialEq)]
struct CursorWrite {
    node: usize,
    index: usize,
    /// An Instance-menu write: the label the tap saw (`None` = a page).
    label: Option<String>,
}

struct Props {
    search: PropSearchFn,
    name: PropNameFn,
    ty: PropTypeFn,
    read: PropReadFn,
    write: PropWriteS32Fn,
}

struct Runtime {
    /// Absolute address of the instance global.
    global: usize,
    callbacks_off: usize,
    node_off: usize,
    vtable: usize,
    props: Props,
}

#[derive(Default)]
struct ArkState {
    frame: u64,
    node: usize,
    node_type: String,
    name: String,
    items: Arc<Vec<ItemInfo>>,
    items_frame: u64,
    /// `(rows, hints, frame)` of the latest frame that drew any.
    last_drawn: Option<(Arc<Vec<DrawnText>>, Arc<Vec<DrawnText>>, u64)>,
}

static DRAW_FONT: AtomicUsize = AtomicUsize::new(0);
static FONT_SIZE: AtomicUsize = AtomicUsize::new(0);
static mut DRAW_FONT_DETOUR: Option<GenericDetour<DrawFontFn>> = None;
static DETOUR_LIVE: AtomicBool = AtomicBool::new(false);
static DETOUR_TRIED: AtomicBool = AtomicBool::new(false);
static REQUESTED: AtomicBool = AtomicBool::new(false);
static CAPTURE_ARMED: AtomicBool = AtomicBool::new(false);
static DERIVE_STARTED: AtomicBool = AtomicBool::new(false);
static RUNTIME: OnceLock<Runtime> = OnceLock::new();

static CAPTURE: Lazy<Mutex<Capture>> = Lazy::new(|| Mutex::new(Capture::default()));
static STATE: Lazy<Mutex<ArkState>> = Lazy::new(|| Mutex::new(ArkState::default()));
static SNAPSHOT: Lazy<Mutex<Option<Arc<Snapshot>>>> = Lazy::new(|| Mutex::new(None));
static PENDING: Lazy<Mutex<Option<CursorWrite>>> = Lazy::new(|| Mutex::new(None));

static INSTANCE_WARNED: AtomicBool = AtomicBool::new(false);
static THREADS_LOGGED: AtomicBool = AtomicBool::new(false);
static DRAW_THREAD_LOGGED: AtomicBool = AtomicBool::new(false);

/// Record the gamemdx draw callbacks (touch controls' `init`).
pub fn init(sigs: &SignatureStore) {
    match (
        sigs.get_address("ark_draw_font"),
        sigs.get_address("ark_get_draw_font_size"),
    ) {
        (Some(d), Some(s)) => {
            DRAW_FONT.store(d as usize, Ordering::Release);
            FONT_SIZE.store(s as usize, Ordering::Release);
        }
        _ => log_warn!(
            "ArkTestMenu: ark_draw_font / ark_get_draw_font_size unresolved -- TEST-menu draw capture unavailable (rows from the tree on the Instance menus only)"
        ),
    }
}

/// A consumer wants the snapshot (idempotent): installs the draw detour,
/// the ark-frame hook and starts the anchor derivation.
pub fn request() {
    REQUESTED.store(true, Ordering::Release);
    input_manager::set_ark_frame_hook(Some(on_ark_frame));
    install_detour();
    if !DERIVE_STARTED.swap(true, Ordering::AcqRel) {
        let spawned = std::thread::Builder::new()
            .name("ark-test-menu-derive".into())
            .spawn(|| {
                let _ = std::panic::catch_unwind(derive_runtime);
            });
        if spawned.is_err() {
            log_warn!("ArkTestMenu: derivation thread not started -- TEST-menu rows unavailable");
        }
    }
}

/// The consumer is gone: nothing recorded or published any more.
pub fn release() {
    REQUESTED.store(false, Ordering::Release);
    CAPTURE_ARMED.store(false, Ordering::Release);
    if let Ok(mut s) = SNAPSHOT.lock() {
        *s = None;
    }
    if let Ok(mut p) = PENDING.lock() {
        *p = None;
    }
}

/// The TEST menu as of the last ark frame (`None` outside it or before the
/// anchors derived).
pub fn snapshot() -> Option<Arc<Snapshot>> {
    SNAPSHOT.lock().ok()?.clone()
}

/// Ask for `list/itemCursor = index` on `node` at the next ark frame
/// (applied only if `node` is still current, a `check` page, and `index`
/// within its count). Replaces an unapplied request.
pub fn request_cursor(node: usize, index: usize) -> bool {
    queue_write(CursorWrite {
        node,
        index,
        label: None,
    })
}

/// Ask for `list/itemCursor = index` on Instance menu `node` at the next
/// ark frame — applied only if `node` is still current, a `menu`, `index`
/// within its count and the item still `label`, static and drawn white in
/// the latest capture (`ark_test_menu_logic::instance_write_safe`); else
/// dropped (one log line). Replaces an unapplied request.
pub fn request_menu_cursor(node: usize, index: usize, label: &str) -> bool {
    queue_write(CursorWrite {
        node,
        index,
        label: Some(label.to_owned()),
    })
}

fn queue_write(w: CursorWrite) -> bool {
    if RUNTIME.get().is_none() {
        return false;
    }
    match PENDING.lock() {
        Ok(mut p) => {
            *p = Some(w);
            true
        }
        Err(_) => false,
    }
}

fn install_detour() {
    if DETOUR_TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    let target = DRAW_FONT.load(Ordering::Acquire);
    if target == 0 || FONT_SIZE.load(Ordering::Acquire) == 0 {
        return;
    }
    let result = unsafe {
        let target: DrawFontFn = std::mem::transmute::<usize, DrawFontFn>(target);
        hooks::install_enabled(
            std::ptr::addr_of_mut!(DRAW_FONT_DETOUR),
            target,
            draw_font_detour as DrawFontFn,
        )
    };
    match result {
        Ok(()) => {
            DETOUR_LIVE.store(true, Ordering::Release);
            log_info!("ArkTestMenu: drawFont capture detour installed");
        }
        Err(e) => log_warn!(
            "ArkTestMenu: drawFont detour install failed ({e}) -- TEST-menu draw capture unavailable"
        ),
    }
}

unsafe extern "C" fn draw_font_detour(
    holder: *mut c_void,
    text: *const c_char,
    x: f32,
    y: f32,
    color: *const u8,
) {
    if CAPTURE_ARMED.load(Ordering::Acquire) {
        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| record(holder, text, x, y, color)));
    }
    if let Some(hook) = (*addr_of!(DRAW_FONT_DETOUR)).as_ref() {
        hook.call(holder, text, x, y, color);
    }
}

/// A NUL-terminated string of at most [`MAX_TEXT`] bytes, read within its
/// readable region.
unsafe fn read_cstr(p: *const u8) -> Option<String> {
    let (_, end) = memory::readable_region(p)?;
    let n = (end - p as usize).min(MAX_TEXT);
    let bytes = std::slice::from_raw_parts(p, n);
    let len = bytes.iter().position(|b| *b == 0)?;
    Some(String::from_utf8_lossy(&bytes[..len]).into_owned())
}

unsafe fn record(holder: *mut c_void, text: *const c_char, x: f32, y: f32, color: *const u8) {
    if holder.is_null() || text.is_null() || !x.is_finite() || !y.is_finite() {
        return;
    }
    let Some(s) = read_cstr(text as *const u8) else {
        return;
    };
    let hint = y >= HINT_Y;
    if !hint && s.starts_with("TOUCH") {
        return;
    }
    let size = FONT_SIZE.load(Ordering::Acquire);
    if size == 0 {
        return;
    }
    let (mut w, mut h) = (0.0f32, 0.0f32);
    let measure: FontSizeFn = std::mem::transmute::<usize, FontSizeFn>(size);
    measure(holder, text, &mut w, &mut h);
    if !w.is_finite() || !h.is_finite() {
        return;
    }
    let argb = if memory::is_readable(color, 4) {
        [*color, *color.add(1), *color.add(2), *color.add(3)]
    } else {
        [0; 4]
    };
    if !DRAW_THREAD_LOGGED.swap(true, Ordering::AcqRel) {
        log_info!(
            "ArkTestMenu: first TEST-menu draw captured on thread {} (\"{}\" at {:.1},{:.1} size {:.2}x{:.2})",
            windows::Win32::System::Threading::GetCurrentThreadId(),
            s,
            x,
            y,
            w,
            h
        );
    }
    if let Ok(mut c) = CAPTURE.lock() {
        let list = if hint { &mut c.hints } else { &mut c.rows };
        if list.len() < MAX_DRAWS {
            list.push(DrawnText {
                text: s,
                x,
                y,
                w,
                h,
                argb,
            });
        }
    }
}

impl Runtime {
    /// The live instance (mode 4 checked by the caller), or `None`.
    unsafe fn instance(&self) -> Option<usize> {
        if !memory::is_readable(self.global as *const u8, 8) {
            return None;
        }
        let cb = std::ptr::read_volatile(self.global as *const usize);
        let inst = cb.checked_sub(self.callbacks_off)?;
        if cb == 0 || !memory::is_readable(inst as *const u8, self.node_off + 8) {
            return None;
        }
        (std::ptr::read_volatile(inst as *const usize) == self.vtable).then_some(inst)
    }

    unsafe fn search(&self, node: usize, path: &str) -> Option<*mut c_void> {
        let p = CString::new(path).ok()?;
        let found = (self.props.search)(std::ptr::null_mut(), node as *mut c_void, p.as_ptr());
        (!found.is_null()).then_some(found)
    }

    unsafe fn read_s32(&self, node: usize, path: &str) -> Option<i32> {
        let n = self.search(node, path)?;
        if (self.props.ty)(n) != TYPE_S32 {
            return None;
        }
        let mut v: i32 = 0;
        ((self.props.read)(n, TYPE_S32, &mut v as *mut i32 as *mut c_void, 4) >= 0).then_some(v)
    }

    unsafe fn read_str(&self, node: usize, path: &str) -> Option<String> {
        let n = self.search(node, path)?;
        if (self.props.ty)(n) != TYPE_STR {
            return None;
        }
        let mut buf = [0u8; 96];
        if (self.props.read)(
            n,
            TYPE_STR,
            buf.as_mut_ptr() as *mut c_void,
            buf.len() as i32,
        ) < 0
        {
            return None;
        }
        let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
        Some(String::from_utf8_lossy(buf.get(..len)?).into_owned())
    }

    unsafe fn node_name(&self, node: usize) -> Option<String> {
        let mut buf = [0u8; 64];
        if (self.props.name)(
            node as *mut c_void,
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as i32,
        ) < 0
        {
            return None;
        }
        let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
        Some(String::from_utf8_lossy(buf.get(..len)?).into_owned())
    }

    unsafe fn write_s32(&self, node: usize, path: &str, v: i32) -> bool {
        let Some(n) = self.search(node, path) else {
            return false;
        };
        (self.props.ty)(n) == TYPE_S32 && (self.props.write)(n, TYPE_S32, v) >= 0
    }

    unsafe fn items(&self, node: usize) -> Vec<ItemInfo> {
        let count = self
            .read_s32(node, "list/itemCount")
            .unwrap_or(0)
            .clamp(0, MAX_ITEMS);
        (0..count).map(|i| self.item(node, i as usize)).collect()
    }

    /// `list/item<i>` of `node` (off-screen and empty when absent).
    unsafe fn item(&self, node: usize, i: usize) -> ItemInfo {
        let Some(item) = self.search(node, &format!("list/item{i}")) else {
            return ItemInfo {
                x: -1000,
                y: -1000,
                ..ItemInfo::default()
            };
        };
        let item = item as usize;
        ItemInfo {
            label: self.read_str(item, "label").unwrap_or_default(),
            x: self.read_s32(item, "positionX").unwrap_or(-1000),
            y: self.read_s32(item, "positionY").unwrap_or(-1000),
            centred: self.read_str(item, "align").as_deref() == Some("center"),
            action: self.read_str(item, "selected/action").unwrap_or_default(),
        }
    }
}

fn publish(s: Option<Snapshot>) {
    if let Ok(mut g) = SNAPSHOT.lock() {
        *g = s.map(Arc::new);
    }
}

/// The ark-frame hook (ark update thread, before the IO dispatcher).
fn on_ark_frame() {
    if !REQUESTED.load(Ordering::Acquire) {
        CAPTURE_ARMED.store(false, Ordering::Release);
        return;
    }
    let active = cabinet::test_menu_active();
    CAPTURE_ARMED.store(
        active && DETOUR_LIVE.load(Ordering::Acquire),
        Ordering::Release,
    );
    let drawn_now = CAPTURE
        .lock()
        .map(|mut c| std::mem::take(&mut *c))
        .unwrap_or_default();
    let Some(rt) = RUNTIME.get() else {
        return;
    };
    let Ok(mut st) = STATE.lock() else {
        return;
    };
    if !active {
        if st.node != 0 || st.frame != 0 {
            *st = ArkState::default();
            publish(None);
        }
        return;
    }
    if !THREADS_LOGGED.swap(true, Ordering::AcqRel) {
        log_info!("ArkTestMenu: TEST menu seen on the ark thread {}", unsafe {
            windows::Win32::System::Threading::GetCurrentThreadId()
        });
    }
    st.frame += 1;
    let frame = st.frame;
    let node = unsafe {
        let Some(inst) = rt.instance() else {
            if !INSTANCE_WARNED.swap(true, Ordering::AcqRel) {
                log_warn!(
                    "ArkTestMenu: TEST menu running but its ArkTestModeInstance failed the identity check -- rows unavailable this session"
                );
            }
            publish(None);
            return;
        };
        std::ptr::read_volatile((inst + rt.node_off) as *const usize)
    };
    if node == 0 {
        publish(None);
        return;
    }
    if node != st.node {
        st.node = node;
        st.node_type = unsafe { rt.read_str(node, "type") }.unwrap_or_default();
        st.name = unsafe { rt.node_name(node) }.unwrap_or_default();
        st.items = Arc::new(unsafe { rt.items(node) });
        st.items_frame = frame;
        st.last_drawn = None;
        log_info!(
            "ArkTestMenu: screen {} ({}, {} items)",
            st.name,
            st.node_type,
            st.items.len()
        );
    } else if frame.saturating_sub(st.items_frame) >= REFRESH_FRAMES {
        st.items = Arc::new(unsafe { rt.items(node) });
        st.items_frame = frame;
    }
    let count = unsafe { rt.read_s32(node, "list/itemCount") }
        .unwrap_or(0)
        .clamp(0, MAX_ITEMS) as usize;
    if !drawn_now.rows.is_empty() || !drawn_now.hints.is_empty() {
        st.last_drawn = Some((Arc::new(drawn_now.rows), Arc::new(drawn_now.hints), frame));
    }
    let pending = PENDING.lock().ok().and_then(|mut p| p.take());
    if let Some(w) = pending {
        apply_write(rt, &st, node, count, frame, &w);
    }
    let cursor =
        unsafe { rt.read_s32(node, "list/itemCursor") }.and_then(|c| usize::try_from(c).ok());
    let (drawn, hints) = match st
        .last_drawn
        .as_ref()
        .filter(|(_, _, f)| frame.saturating_sub(*f) <= DRAWN_KEEP_FRAMES)
    {
        Some((d, h, _)) if DETOUR_LIVE.load(Ordering::Acquire) => {
            (Some(d.clone()), Some(h.clone()))
        }
        _ => (None, None),
    };
    publish(Some(Snapshot {
        frame,
        node,
        node_type: st.node_type.clone(),
        name: st.name.clone(),
        count,
        cursor,
        items: st.items.clone(),
        drawn,
        hints,
    }));
}

/// Apply one requested cursor write (ark thread; see the module doc).
fn apply_write(
    rt: &Runtime,
    st: &ArkState,
    node: usize,
    count: usize,
    frame: u64,
    w: &CursorWrite,
) {
    let allowed = w.node == node
        && w.index < count
        && match &w.label {
            None => st.node_type == "check",
            Some(label) => {
                st.node_type == "menu" && instance_write_ok(rt, st, node, frame, w.index, label)
            }
        };
    if !allowed {
        log_info!(
            "ArkTestMenu: cursor write {} dropped (screen {} / {}, {} items{})",
            w.index,
            st.name,
            st.node_type,
            count,
            if w.label.is_some() {
                ", row not proven enabled"
            } else {
                ""
            }
        );
        return;
    }
    let ok = unsafe { rt.write_s32(node, "list/itemCursor", w.index as i32) };
    log_info!(
        "ArkTestMenu: {} cursor -> {} ({})",
        st.name,
        w.index,
        if ok { "written" } else { "write failed" }
    );
}

/// The Instance-menu guard on the item as the tree holds it right now and
/// the latest capture (at most [`GUARD_CAPTURE_FRAMES`] old).
fn instance_write_ok(
    rt: &Runtime,
    st: &ArkState,
    node: usize,
    frame: u64,
    index: usize,
    label: &str,
) -> bool {
    let Some((drawn, _, f)) = st.last_drawn.as_ref() else {
        return false;
    };
    if frame.saturating_sub(*f) > GUARD_CAPTURE_FRAMES || !DETOUR_LIVE.load(Ordering::Acquire) {
        return false;
    }
    let item = unsafe { rt.item(node, index) };
    let draws: Vec<logic::GuardDraw> = drawn
        .iter()
        .map(|d| logic::GuardDraw {
            text: &d.text,
            x: d.x,
            y: d.y,
            w: d.w,
            h: d.h,
            argb: d.argb,
        })
        .collect();
    logic::instance_write_safe(
        label,
        &logic::GuardItem {
            label: &item.label,
            action: &item.action,
            x: item.x as f32,
            y: item.y as f32,
            centred: item.centred,
        },
        &draws,
    )
}

/// Derive the ark anchors and the property exports (background thread).
fn derive_runtime() {
    let started = std::time::Instant::now();
    let ark = loop {
        if let Some(a) = module_resolver::resolve_ark_module() {
            break a;
        }
        if started.elapsed() > std::time::Duration::from_secs(180) {
            log_warn!("ArkTestMenu: ark module never loaded -- TEST-menu rows unavailable");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    match unsafe { derive_from(&ark) } {
        Ok(rt) => {
            log_info!(
                "ArkTestMenu: ark anchors derived ({}: instance global +0x{:X} - 0x{:X}, node +0x{:X}, vtable +0x{:X})",
                ark.name,
                rt.global - ark.base as usize,
                rt.callbacks_off,
                rt.node_off,
                rt.vtable - ark.base as usize
            );
            let _ = RUNTIME.set(rt);
        }
        Err(why) => log_warn!("ArkTestMenu: {why} -- TEST-menu rows unavailable"),
    }
}

unsafe fn derive_from(ark: &GameModule) -> Result<Runtime, String> {
    if !memory::is_readable(ark.base, ark.size) {
        return Err(format!("{} image not readable", ark.name));
    }
    let image = std::slice::from_raw_parts(ark.base, ark.size);
    let a = logic::derive(image).map_err(|e| format!("ark anchor {e}"))?;
    let store = SignatureStore::new(ark);
    let vtable = store
        .find_vtable_by_rtti(".?AVArkTestModeInstance@@", "ark_test_mode_instance_vtable")
        .ok_or("ArkTestModeInstance vtable not found")? as usize;
    let props = resolve_props(ark)?;
    Ok(Runtime {
        global: ark.base as usize + a.instance_global,
        callbacks_off: a.callbacks_off,
        node_off: a.node_off,
        vtable,
        props,
    })
}

/// The property exports of the loaded libavs, each one the ark imports.
unsafe fn resolve_props(ark: &GameModule) -> Result<Props, String> {
    let avs = module_resolver::resolve_libavs_module().ok_or("libavs not loaded")?;
    let proc = |name: &str| -> Option<usize> {
        let c = CString::new(name).ok()?;
        GetProcAddress(avs.handle, PCSTR(c.as_ptr() as *const u8)).map(|f| f as usize)
    };
    let imported = |addr: usize| -> bool {
        let q: String = (addr as u64)
            .to_le_bytes()
            .iter()
            .map(|b| format!("{b:02X} "))
            .collect();
        scanner::scan_pattern(ark.base, ark.size, q.trim_end()).is_some()
    };
    for (prefix, unique) in logic::PROPERTY_FAMILIES {
        if unique.is_some_and(|u| proc(u).is_none()) {
            continue;
        }
        let names = logic::property_export_names(prefix);
        let addrs: Vec<usize> = names.iter().filter_map(|n| proc(n)).collect();
        let [search, name, ty, read, write] = addrs.as_slice() else {
            continue;
        };
        if let Some(n) = names
            .iter()
            .zip(addrs.iter())
            .find(|(_, a)| !imported(**a))
            .map(|(n, _)| n)
        {
            return Err(format!("the ark does not import {n}"));
        }
        return Ok(Props {
            search: std::mem::transmute::<usize, PropSearchFn>(*search),
            name: std::mem::transmute::<usize, PropNameFn>(*name),
            ty: std::mem::transmute::<usize, PropTypeFn>(*ty),
            read: std::mem::transmute::<usize, PropReadFn>(*read),
            write: std::mem::transmute::<usize, PropWriteS32Fn>(*write),
        });
    }
    Err(format!("no known property exports in {}", avs.name))
}
