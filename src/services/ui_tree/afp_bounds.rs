//! Named Flash clip bounds (design §4.2 `clip_rect`, R18 source 2): a clip
//! under a BM2D layer, found by path with `afp_layer_mc_refer`, must be
//! visible together with every clip above it on the path
//! (`afp_mc_get_param` 0x1007 is the node's own flag only); its own-space
//! bounds (0x1025) go through its global matrix (0x100F) to a canvas
//! rectangle ([`clip_math::bounds_to_canvas`](super::clip_math::bounds_to_canvas)).
//! [`clip_draw_rect`] uses the drawn bounds (0x102E) instead, for clips
//! carrying an off-panel mask; [`clip_visible`] is the visibility test
//! alone (state markers).
//! The two libafp exports are resolved by name once; a miss leaves
//! `clip_rect` returning `None` (one WARN). Game thread only.

use std::ffi::CString;

use once_cell::sync::OnceCell;

use super::clip_math;
use super::walk::Rect;
use crate::log_warn;

type LayerMcReferFn = unsafe extern "C" fn(u32, *const i8) -> i32;
type McGetParamFn = unsafe extern "C" fn(u32, i32, *mut u8) -> i32;

const PARAM_VISIBLE: i32 = 0x1007;
const PARAM_GLOBAL_MATRIX: i32 = 0x100F;
const PARAM_OWN_BOUNDS: i32 = 0x1025;
const PARAM_DRAW_BOUNDS: i32 = 0x102E;

struct Fns {
    layer_mc_refer: LayerMcReferFn,
    mc_get_param: McGetParamFn,
}

static FNS: OnceCell<Option<Fns>> = OnceCell::new();

fn fns() -> Option<&'static Fns> {
    FNS.get_or_init(resolve).as_ref()
}

#[cfg(windows)]
fn resolve() -> Option<Fns> {
    use windows::core::PCSTR;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
    let module = CString::new("libafp-win64.dll").ok()?;
    // SAFETY: plain Win32 lookups of a loaded module's exports.
    unsafe {
        let h = match GetModuleHandleA(PCSTR(module.as_ptr() as *const u8)) {
            Ok(h) if !h.is_invalid() => h,
            _ => {
                log_warn!("UiTree: libafp-win64.dll not loaded -- clip bounds unavailable");
                return None;
            }
        };
        let get = |name: &str| {
            let c = CString::new(name).ok()?;
            GetProcAddress(h, PCSTR(c.as_ptr() as *const u8))
        };
        match (get("afp_layer_mc_refer"), get("afp_mc_get_param")) {
            (Some(refer), Some(param)) => Some(Fns {
                layer_mc_refer: std::mem::transmute::<_, LayerMcReferFn>(refer),
                mc_get_param: std::mem::transmute::<_, McGetParamFn>(param),
            }),
            _ => {
                log_warn!("UiTree: libafp clip-bounds exports missing -- clip bounds unavailable");
                None
            }
        }
    }
}

#[cfg(not(windows))]
fn resolve() -> Option<Fns> {
    None
}

/// Whether the libafp exports resolved.
pub fn available() -> bool {
    fns().is_some()
}

/// Whether the clip at `path` under `layer` and every clip above it on
/// the path are visible (`None` = the clip does not resolve). The root
/// clip's own flag is the layer's (not read here).
pub fn clip_visible(layer: u32, path: &str) -> Option<bool> {
    let f = fns()?;
    let mut prefix_ends: Vec<usize> = path.match_indices('/').map(|(i, _)| i).collect();
    prefix_ends.push(path.len());
    let mut last = None;
    for end in prefix_ends {
        let part = path.get(..end)?;
        let mc = refer(f, layer, part)?;
        if !visible_flag(f, mc)? {
            return Some(false);
        }
        last = Some(mc);
    }
    last.map(|_| true)
}

fn refer(f: &Fns, layer: u32, path: &str) -> Option<u32> {
    let cpath = CString::new(path).ok()?;
    // SAFETY: libafp validates the layer id and the path.
    let mc = unsafe { (f.layer_mc_refer)(layer, cpath.as_ptr()) };
    u32::try_from(mc).ok()
}

fn visible_flag(f: &Fns, mc: u32) -> Option<bool> {
    let mut vis = [0u8; 16];
    // SAFETY: the out buffer is larger than the u8 the param writes.
    let rc = unsafe { (f.mc_get_param)(mc, PARAM_VISIBLE, vis.as_mut_ptr()) };
    (rc == 0).then_some(vis[0] != 0)
}

/// The canvas box of clip `mc` from its own-space bounds `param`.
fn rect_of(f: &Fns, mc: u32, param: i32) -> Option<Rect> {
    // SAFETY: libafp validates the clip id; the out buffers are larger
    // than the params write (f32[4], f32[6]).
    unsafe {
        let mut bounds = [0f32; 8];
        if (f.mc_get_param)(mc, param, bounds.as_mut_ptr() as *mut u8) != 0 {
            return None;
        }
        let mut m = [0f32; 16];
        if (f.mc_get_param)(mc, PARAM_GLOBAL_MATRIX, m.as_mut_ptr() as *mut u8) != 0 {
            return None;
        }
        clip_math::bounds_to_canvas(
            [bounds[0], bounds[1], bounds[2], bounds[3]],
            [m[0], m[1], m[2], m[3], m[4], m[5]],
        )
    }
}

fn visible_rect(layer: u32, path: &str, param: i32) -> Option<Rect> {
    let f = fns()?;
    if clip_visible(layer, path) != Some(true) {
        return None;
    }
    rect_of(f, refer(f, layer, path)?, param)
}

/// The canvas rectangle of the visible clip at `path` (e.g.
/// `"difficulty1p_usr/dif02_usr"`) under BM2D layer `layer`, from its full
/// own-space bounds (0x1025: every child, masks included), or `None`
/// (unknown clip, it or a clip above it on the path hidden, empty bounds,
/// exports missing).
pub fn clip_rect(layer: u32, path: &str) -> Option<Rect> {
    visible_rect(layer, path, PARAM_OWN_BOUNDS)
}

/// As [`clip_rect`], from the drawn bounds (0x102E: masks and clip-depth
/// children skipped). Live (Step 7): a legend key's 0x1025 box runs
/// ~700 px off the panel through a mask child, its 0x102E box is the key.
pub fn clip_draw_rect(layer: u32, path: &str) -> Option<Rect> {
    visible_rect(layer, path, PARAM_DRAW_BOUNDS)
}

/// The canvas box of the clip at `path` from its own-space bounds
/// (0x1025) **whatever its visibility** — for placeholder clips the game
/// hides and draws over itself (a `TextWidget`'s `text_usr`). The caller
/// checks the layer is shown.
pub fn clip_box(layer: u32, path: &str) -> Option<Rect> {
    let f = fns()?;
    rect_of(f, refer(f, layer, path)?, PARAM_OWN_BOUNDS)
}
