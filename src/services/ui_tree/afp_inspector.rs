//! The libafp inspector (design R59, §4.7): an operator-only authoring aid
//! that names the Flash clip under a tap by running libafp's own internal
//! point hit-test over the drawn layers, top-down.
//!
//! **Resolution** ([`resolve`], once): the pure
//! [`afp_inspector_logic::derive`](super::afp_inspector_logic) over the
//! loaded `libafp-win64.dll` image and its `afp_layer_set_mouse_status`
//! export — the walker, its current-layer global and hit-test call, the
//! layer id tables, and the two AOBs that pin the layer / node fields read
//! here. All or nothing: any miss (the replacement AFP runtime has no
//! walker) leaves the inspector inert with one INFO line.
//!
//! **Inspection** ([`inspect`]): game thread only, from the touch router's
//! frame-pump drain — never from inside a libafp callback (the hit-test
//! uses libafp's global matrix stack and current-layer global). The drawn
//! layers (`afp_do_display`'s own filter) are read from the id tables,
//! ordered top-down, and for each one the current-layer global is pointed
//! at the layer while the walker's loop is replayed (top-level siblings
//! from the top, `hit_test(node, x, y, NULL, 1, NULL)`); the global is
//! restored afterwards, as every libafp export does. Bounded: layers,
//! siblings, hits and path depth (constants in the pure file); every
//! pointer read is probed. A reentrancy guard refuses nested calls.
//!
//! Read-only apart from that save/restore (and libafp's balanced matrix
//! stack). Not a runtime dependency of any controller.

use std::ffi::{c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};

use once_cell::sync::OnceCell;

use super::afp_inspector_logic::{self as logic, HitRow, LayerRow, Segment, Sites};
use crate::core::{memory, module_resolver};
use crate::log_info;

type HitTestFn =
    unsafe extern "C" fn(*mut c_void, i32, i32, *mut c_void, u32, *mut c_void) -> *mut c_void;
type LayerGetNameFn = unsafe extern "C" fn(u32) -> *const i8;

struct Live {
    current_layer: *mut usize,
    hit_test: HitTestFn,
    tables: usize,
    counts: usize,
    get_name: Option<LayerGetNameFn>,
}

unsafe impl Send for Live {}
unsafe impl Sync for Live {}

static LIVE: OnceCell<Option<Live>> = OnceCell::new();
static BUSY: AtomicBool = AtomicBool::new(false);

/// One tap's inspection.
#[derive(Clone, Debug, Default)]
pub struct Inspection {
    pub hits: Vec<HitRow>,
    pub tested: usize,
    pub truncated: bool,
}

fn export(module: &module_resolver::GameModule, name: &str) -> Option<usize> {
    use windows::core::PCSTR;
    use windows::Win32::System::LibraryLoader::GetProcAddress;
    let c = CString::new(name).ok()?;
    // SAFETY: a name lookup in a loaded module.
    let f = unsafe { GetProcAddress(module.handle, PCSTR(c.as_ptr() as *const u8)) }?;
    Some(f as usize)
}

fn derive_live() -> Result<Live, String> {
    let module = module_resolver::resolve_libafp_module().ok_or("libafp-win64.dll not loaded")?;
    let base = module.base as usize;
    if !memory::is_readable(module.base, module.size) {
        return Err("libafp image not readable".into());
    }
    // SAFETY: the whole mapped image was just probed readable.
    let image = unsafe { std::slice::from_raw_parts(module.base, module.size) };
    let mouse_status = export(&module, "afp_layer_set_mouse_status")
        .and_then(|a| a.checked_sub(base))
        .filter(|&rva| rva < module.size);
    let s: Sites = logic::derive(image, mouse_status).map_err(|m| m.describe())?;
    let get_name = export(&module, "afp_layer_get_name").map(|a| {
        // SAFETY: the export's documented signature (libafp 2.13.7t1).
        unsafe { std::mem::transmute::<usize, LayerGetNameFn>(a) }
    });
    log_info!(
        "UiTree: libafp inspector ready (walker +0x{:X}, hit-test +0x{:X}, current layer +0x{:X}, layer tables +0x{:X}/+0x{:X}{})",
        s.walker,
        s.hit_test,
        s.current_layer,
        s.layer_tables,
        s.layer_counts,
        if get_name.is_some() { "" } else { ", no layer names" }
    );
    Ok(Live {
        current_layer: (base + s.current_layer) as *mut usize,
        // SAFETY: the walker's own call target, called with its protocol.
        hit_test: unsafe { std::mem::transmute::<usize, HitTestFn>(base + s.hit_test) },
        tables: base + s.layer_tables,
        counts: base + s.layer_counts,
        get_name,
    })
}

/// Resolve once (logs one INFO line either way); whether the inspector can
/// run.
pub fn resolve() -> bool {
    LIVE.get_or_init(|| match derive_live() {
        Ok(l) => Some(l),
        Err(why) => {
            log_info!("UiTree: libafp inspector unavailable ({}) — inert", why);
            None
        }
    })
    .is_some()
}

/// Whether [`resolve`] succeeded (false before it ran).
pub fn available() -> bool {
    matches!(LIVE.get(), Some(Some(_)))
}

fn rd<T: Copy>(addr: usize) -> Option<T> {
    if !memory::is_readable(addr as *const u8, std::mem::size_of::<T>()) {
        return None;
    }
    // SAFETY: probed readable just above.
    Some(unsafe { (addr as *const T).read_unaligned() })
}

fn read_cstr(addr: usize, max: usize) -> Option<String> {
    if addr == 0 {
        return None;
    }
    let mut bytes = Vec::new();
    for i in 0..max {
        let b: u8 = rd(addr + i)?;
        if b == 0 {
            break;
        }
        bytes.push(b);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The drawn layers, top-down, as (row, layer object).
fn drawn_layers(live: &Live) -> Vec<(LayerRow, usize)> {
    let mut out = Vec::new();
    for table in 0..2usize {
        let Some(array) = rd::<usize>(live.tables + table * 8) else {
            continue;
        };
        let Some(count) = rd::<i16>(live.counts + table * 2) else {
            continue;
        };
        let count = (count.max(0) as usize).min(logic::MAX_LAYERS_PER_TABLE);
        if array == 0 || !memory::is_readable(array as *const u8, count * 8) {
            continue;
        }
        for index in 0..count {
            let Some(obj) = rd::<usize>(array + index * 8) else {
                continue;
            };
            if obj == 0 || !memory::is_readable(obj as *const u8, logic::LAYER_SPAN) {
                continue;
            }
            let state: i32 = rd(obj + logic::LAYER_STATE).unwrap_or(0);
            let flags: u8 = rd(obj + logic::LAYER_FLAGS).unwrap_or(0xFF);
            let attr: u8 = rd(obj + logic::LAYER_ATTRIBUTE).unwrap_or(0);
            if !logic::layer_drawn(state, flags, attr) {
                continue;
            }
            out.push((
                LayerRow {
                    table,
                    index,
                    priority: rd(obj + logic::LAYER_PRIORITY).unwrap_or(0),
                    group: rd(obj + logic::LAYER_GROUP).unwrap_or(0),
                    id: rd(obj + logic::LAYER_ID).unwrap_or(0),
                },
                obj,
            ));
        }
    }
    let mut rows: Vec<LayerRow> = out.iter().map(|(r, _)| *r).collect();
    logic::order_top_down(&mut rows);
    rows.into_iter()
        .filter_map(|r| out.iter().find(|(o, _)| *o == r).copied())
        .collect()
}

/// Root-first path of a hit node.
fn path_of(node: usize) -> Vec<Segment> {
    let mut rev = Vec::new();
    let mut n = node;
    for _ in 0..logic::MAX_PATH_DEPTH {
        if n == 0 || !memory::is_readable(n as *const u8, logic::NODE_SPAN) {
            break;
        }
        let flags: u32 = rd(n + logic::NODE_FLAGS).unwrap_or(0);
        let flags2: u32 = rd(n + logic::NODE_FLAGS2).unwrap_or(0);
        let depth: i16 = rd(n + logic::NODE_DEPTH).unwrap_or(-1);
        if flags & logic::NODE_FLAGS_REMOVED != 0 || flags2 & logic::NODE_FLAGS2_NO_PATH != 0 {
            break;
        }
        if depth <= 0 {
            rev.push(Segment::Named(if depth == 0 {
                "_level0".into()
            } else {
                "[object]".into()
            }));
            break;
        }
        let name_word: usize = rd(n + logic::NODE_NAME).unwrap_or(0);
        let seg = if flags & logic::NODE_FLAGS_NAMED != 0 {
            read_cstr(name_word, logic::MAX_NAME)
                .map(Segment::Named)
                .unwrap_or(Segment::Instance(0))
        } else {
            Segment::Instance(name_word as u32)
        };
        rev.push(seg);
        n = rd(n + logic::NODE_PARENT).unwrap_or(0);
    }
    rev.reverse();
    rev
}

/// The walker's loop over one layer: the topmost hit, or `None`.
///
/// # Safety
/// Game thread, outside libafp; the current-layer global must point at
/// `obj` for the duration.
unsafe fn hit_layer(
    live: &Live,
    obj: usize,
    x: i32,
    y: i32,
    truncated: &mut bool,
) -> Option<usize> {
    let mut n: usize = rd(obj + logic::LAYER_ROOT)?;
    if n == 0 {
        return None;
    }
    let mut steps = 0;
    loop {
        let next: usize = rd(n + logic::NODE_NEXT)?;
        if next == 0 {
            break;
        }
        n = next;
        steps += 1;
        if steps >= logic::MAX_SIBLINGS {
            *truncated = true;
            break;
        }
    }
    for _ in 0..logic::MAX_SIBLINGS {
        if n == 0 || !memory::is_readable(n as *const u8, logic::NODE_SPAN) {
            return None;
        }
        let h = (live.hit_test)(
            n as *mut c_void,
            x,
            y,
            std::ptr::null_mut(),
            1,
            std::ptr::null_mut(),
        );
        if !h.is_null() {
            return Some(h as usize);
        }
        n = rd(n + logic::NODE_PREV)?;
    }
    *truncated = true;
    None
}

/// Every drawn layer's topmost clip under canvas point (`x`, `y`), top-down
/// (≤ `MAX_HITS`). `None` when unavailable or re-entered. Game thread only,
/// never from a libafp callback.
pub fn inspect(x: f32, y: f32) -> Option<Inspection> {
    let live = LIVE.get()?.as_ref()?;
    if !x.is_finite() || !y.is_finite() || BUSY.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (xi, yi) = (x.round() as i32, y.round() as i32);
    let mut out = Inspection::default();
    let layers = drawn_layers(live);
    out.truncated = layers.len() > logic::MAX_LAYERS_TESTED;
    if memory::is_readable(live.current_layer as *const u8, 8) {
        // SAFETY: the derived libafp global (probed); restored below.
        let saved = unsafe { live.current_layer.read_volatile() };
        for (row, obj) in layers.iter().take(logic::MAX_LAYERS_TESTED) {
            out.tested += 1;
            // SAFETY: pointing libafp's current layer at a validated live
            // layer object, as its exports do, on the game thread.
            let hit = unsafe {
                live.current_layer.write_volatile(*obj);
                hit_layer(live, *obj, xi, yi, &mut out.truncated)
            };
            if let Some(node) = hit {
                out.hits.push(HitRow {
                    layer: *row,
                    layer_name: None,
                    path: path_of(node),
                });
                if out.hits.len() >= logic::MAX_HITS {
                    break;
                }
            }
        }
        // SAFETY: restoring the value saved above.
        unsafe { live.current_layer.write_volatile(saved) };
    }
    if let Some(get_name) = live.get_name {
        for h in &mut out.hits {
            // SAFETY: the export validates the id itself (ids read from
            // live layer objects this frame).
            let p = unsafe { get_name(h.layer.id) };
            h.layer_name = read_cstr(p as usize, logic::MAX_NAME);
        }
    }
    BUSY.store(false, Ordering::Release);
    Some(out)
}
