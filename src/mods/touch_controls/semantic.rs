//! Game routines behind actuation commands (design §4.3 `semantic.rs`).
//!
//! v1: [`play_move_sound`] — the song wheel's "move" sound, played exactly
//! the way `MusicPanel::handleInput` plays it after a real step (the
//! game's `find_nearest_valid` does not): lock the select-music manager's
//! current folder item, look up its `"move"` sound name
//! (`FolderProperty::lookup_string`; the dan-ranks and Galaxy Brave trial
//! folders override it), fall back to `se_select_music_move`, and play it
//! with `play_voice_by_name(2, name, 2, 2)` — mode 2 skips a repeat within
//! 20 ms, as the panel does. Every piece is derived per build from the
//! panel's own body (`SignatureStore::derive_music_panel_input`); when any
//! is missing the selection stays silent. [`play_folder_switch_sound`] —
//! the folder window's "switch" sound, FolderPanel's own call
//! (`derive_select_panels`).
//!
//!
//! v2 (R46): [`send_component_key`] — one logical key to one Component
//! through the game's own `send_key_event(KeyEventArgs{target, key,
//! player})`, which builds the `InputEvent` and frees its key set with the
//! game CRT itself (no allocation of ours). It bypasses the dispatcher, so
//! `ui_tree::component_key_gate` re-checks the gates a real press passes
//! first. [`filter_to_categories`] — the FilterPanel's own LEFT, repeated
//! (≤ [`FILTER_LEFT_MAX`]) until the panel's focus flag reads "category
//! grid": at the item grid's row start the panel itself moves the focus and
//! releases the pressed category (`FilterPanel::handleInput`, research B
//! §4.3), so its focus flag and the button states stay consistent with
//! physical navigation.
//!
//! v3 (R72): [`type_name_key`] — the dancer-name keyboard's cursor moved to
//! a key the way the game would have moved it: the cursor written
//! (`ui_tree::name_write_cursor`), then the relabel the game's
//! diff-driven step performs for a cursor that moved during its call
//! (`keyboard_walk::relabel`: the old key `loop_off` + its `word_off`
//! bitmap, the new key `loop_on` + `word_on`), through the same libafp
//! calls (`afp_layer_mc_refer` + `afp_mc_op` 0xF09, the same-name
//! traversal + `afp_mc_load_bitmap`). Nothing about the key is logged (R41).
//!
//! Allocation: the key / fallback strings are SSO `std::string`s on our
//! stack (no heap); the returned string, when the game heap-allocated it,
//! is freed with the game-CRT `operator delete` the panel itself uses, and
//! the locked `shared_ptr` is released with the panel's own sequence.
//! Game thread only; panic-contained.

use std::ffi::c_char;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use once_cell::sync::OnceCell;

use crate::core::memory;
use crate::core::signatures::{MusicMoveSoundSites, SignatureStore};
use crate::services::bm2d_api;
use crate::services::ui_tree::{self, EamReject, KeyReject, NodeRef, ObjRef};

use super::controllers::keyboard_walk::{self, Relabel};
use crate::{log_info, log_warn};

/// The panel's fallback name (also used when the item cannot be read).
const DEFAULT_MOVE_SOUND: &[u8] = b"se_select_music_move\0";
/// `play_voice_by_name` arguments of the panel's call: sound kind 2
/// (se_normal), side 2 (centre pan), mode 2 (≥ 20 ms since the last).
const KIND_SE: i32 = 2;
const SIDE_CENTRE: i32 = 2;
const MODE_DEBOUNCED: i32 = 2;
/// Longest sound name accepted from the folder item.
const MAX_NAME: usize = 64;

static SITES: OnceCell<MusicMoveSoundSites> = OnceCell::new();
/// `(play_voice_by_name, "se_select_music_folder_switch")`.
static FOLDER_SWITCH: OnceCell<(usize, usize)> = OnceCell::new();
/// FolderPanel's mode argument for its switch sound.
const MODE_FOLDER_SWITCH: i32 = 1;
static PANIC_WARNED: AtomicBool = AtomicBool::new(false);
/// `send_key_event` (R46).
static SEND_KEY: OnceCell<usize> = OnceCell::new();
static KEY_PANIC_WARNED: AtomicBool = AtomicBool::new(false);
/// LEFT presses [`filter_to_categories`] sends at most (a filter item row
/// holds ≤ 5 cells).
pub const FILTER_LEFT_MAX: usize = 8;
/// The menu LEFT key code.
const KEY_LEFT: i32 = 1;

/// `send_key_event`'s argument.
#[repr(C)]
struct KeyEventArgs {
    target: usize,
    key: i32,
    player: i32,
}

type SendKeyFn = unsafe extern "system" fn(*const KeyEventArgs);
static ITEM_WARNED: AtomicBool = AtomicBool::new(false);

/// MSVC (VC10) `std::string`: 16-byte buffer / pointer, size, capacity;
/// the buffer holds the text inline while capacity < 16.
#[repr(C)]
struct MsvcString {
    buf: [u8; 16],
    size: usize,
    cap: usize,
}

impl MsvcString {
    /// An inline (SSO) string; `text` must be < 16 bytes.
    fn inline(text: &[u8]) -> Self {
        let mut buf = [0u8; 16];
        let n = text.len().min(15);
        buf[..n].copy_from_slice(&text[..n]);
        Self {
            buf,
            size: n,
            cap: 15,
        }
    }

    fn heap_ptr(&self) -> Option<usize> {
        (self.cap >= 16).then(|| usize::from_le_bytes(self.buf[..8].try_into().unwrap_or([0; 8])))
    }
}

type LockFn = unsafe extern "system" fn(usize, *mut [usize; 2]) -> *mut [usize; 2];
type LookupFn = unsafe extern "system" fn(
    usize,
    *mut MsvcString,
    *const MsvcString,
    *const MsvcString,
) -> *mut MsvcString;
type FreeFn = unsafe extern "system" fn(usize);
type PlayFn = unsafe extern "system" fn(i32, *const c_char, i32, i32);

/// Resolve the routine (mod init). Returns whether the move sound is
/// available.
pub fn init(signatures: &SignatureStore) -> bool {
    match signatures.send_key_event() {
        Some(f) => {
            let _ = SEND_KEY.set(f);
        }
        None => log_warn!(
            "TouchControls: send_key_event unresolved -- component keys (filter overlay) unavailable"
        ),
    }
    match signatures.folder_switch_sound_sites() {
        Some(s) => {
            let _ = FOLDER_SWITCH.set(s);
        }
        None => log_warn!(
            "TouchControls: folder switch-sound routine unresolved -- folder taps are silent"
        ),
    }
    match signatures.music_move_sound_sites() {
        Some(s) => {
            let _ = SITES.set(s);
            log_info!("TouchControls: wheel move sound via MusicPanel's routine");
            true
        }
        None => {
            log_warn!(
                "TouchControls: wheel move-sound routine unresolved -- tap selections are silent"
            );
            false
        }
    }
}

pub fn move_sound_available() -> bool {
    SITES.get().is_some()
}

/// Whether component keys can run on this build.
pub fn component_keys_available() -> bool {
    SEND_KEY.get().is_some()
}

/// Deliver logical `key` for `side` to `target` (inside the window
/// `within`) through the game's `send_key_event`, after the gates of
/// `ui_tree::component_key_gate`. Game thread; panic-contained.
pub fn send_component_key(
    target: NodeRef,
    within: NodeRef,
    key: i32,
    side: usize,
) -> Result<(), KeyReject> {
    let Some(f) = SEND_KEY.get().copied() else {
        return Err(KeyReject::Unavailable);
    };
    let Ok(player) = i32::try_from(side) else {
        return Err(KeyReject::SideOff);
    };
    ui_tree::component_key_gate(target, within, side)?;
    let args = KeyEventArgs {
        target: target.ptr(),
        key,
        player,
    };
    let r = std::panic::catch_unwind(|| {
        // SAFETY: `send_key_event` resolved from its body signature with its
        // entry shape checked; the target re-validated (vtable identity,
        // effectively enabled, inside its window) just above; game thread.
        unsafe {
            let send: SendKeyFn = std::mem::transmute(f);
            send(&args);
        }
    });
    if r.is_err() {
        if !KEY_PANIC_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("TouchControls: panic contained in a component key");
        }
        return Err(KeyReject::Unavailable);
    }
    Ok(())
}

/// Bring a FilterPanel's focus back to its category grid with the panel's
/// own LEFT (see the module doc). `true` when the focus reads "category"
/// afterwards (also when it already did). Game thread.
pub fn filter_to_categories(panel: NodeRef, side: usize) -> bool {
    for _ in 0..FILTER_LEFT_MAX {
        match (
            ui_tree::filter_panel_ready(panel),
            ui_tree::filter_panel_category_focus(panel),
        ) {
            (Some(true), Some(true)) => return true,
            (Some(true), Some(false)) => {}
            _ => return false,
        }
        if send_component_key(panel, panel, KEY_LEFT, side).is_err() {
            return false;
        }
    }
    ui_tree::filter_panel_category_focus(panel) == Some(true)
}

/// Play the folder window's switch sound the way `FolderPanel::handleInput`
/// does after its grid moved: `play_voice_by_name(2,
/// "se_select_music_folder_switch", 2, 1)` with the panel's own string
/// operand. `false` when unresolved. Game thread.
pub fn play_folder_switch_sound() -> bool {
    let Some((play, name)) = FOLDER_SWITCH.get().copied() else {
        return false;
    };
    let r = std::panic::catch_unwind(|| {
        // SAFETY: both derived from FolderPanel's own call (the string
        // operand verified byte-exact, NUL-terminated); game thread.
        unsafe {
            let play: PlayFn = std::mem::transmute(play);
            play(
                KIND_SE,
                name as *const c_char,
                SIDE_CENTRE,
                MODE_FOLDER_SWITCH,
            );
        }
    });
    if r.is_err() && !PANIC_WARNED.swap(true, Ordering::Relaxed) {
        log_warn!("TouchControls: panic contained in the folder switch sound");
    }
    r.is_ok()
}

/// Play the wheel's move sound (see the module doc). `false` when the
/// routine is unresolved or the manager is not live. Game thread.
pub fn play_move_sound() -> bool {
    let Some(s) = SITES.get().copied() else {
        return false;
    };
    match std::panic::catch_unwind(|| play(&s)) {
        Ok(v) => v,
        Err(_) => {
            if !PANIC_WARNED.swap(true, Ordering::Relaxed) {
                log_warn!("TouchControls: panic contained in the move sound");
            }
            false
        }
    }
}

fn play(s: &MusicMoveSoundSites) -> bool {
    if !memory::is_readable(s.manager_global as *const u8, 8) {
        return false;
    }
    // SAFETY: the global's address is in gamemdx's image (derivation).
    let manager = unsafe { (s.manager_global as *const usize).read() };
    if manager == 0 || manager % 8 != 0 {
        return false;
    }
    // SAFETY: the derived functions, called with the panel's own argument
    // shapes; game thread. `lock_current_item` zero-fills `item` first.
    unsafe {
        let lock: LockFn = std::mem::transmute(s.lock_current_item);
        let lookup: LookupFn = std::mem::transmute(s.lookup_string);
        let free: FreeFn = std::mem::transmute(s.free);
        let play: PlayFn = std::mem::transmute(s.play_voice_by_name);

        let mut item = [0usize; 2];
        lock(manager, &mut item);
        let mut name = [0u8; MAX_NAME + 1];
        let mut have_name = false;
        if item[0] != 0 {
            let key = MsvcString::inline(b"move");
            let fallback = MsvcString::inline(b"");
            let mut out = MsvcString::inline(b"");
            lookup(item[0], &mut out, &key, &fallback);
            have_name = copy_name(&out, &mut name);
            if let Some(p) = out.heap_ptr() {
                if p != 0 {
                    free(p);
                }
            }
        } else if !ITEM_WARNED.swap(true, Ordering::Relaxed) {
            log_warn!("TouchControls: no current folder item -- default move sound (warned once)");
        }
        release_shared(item[1]);
        let ptr = if have_name {
            name.as_ptr()
        } else {
            DEFAULT_MOVE_SOUND.as_ptr()
        };
        play(KIND_SE, ptr as *const c_char, SIDE_CENTRE, MODE_DEBOUNCED);
    }
    true
}

/// Copy a printable, NUL-free sound name out of the game's string into
/// `dst` (NUL-terminated). `false` for an empty or implausible string
/// (the caller then plays the default, as the panel's fallback would).
fn copy_name(s: &MsvcString, dst: &mut [u8; MAX_NAME + 1]) -> bool {
    if s.size == 0 || s.size > MAX_NAME || s.size > s.cap {
        return false;
    }
    let src = match s.heap_ptr() {
        Some(p) => {
            if p == 0 || !memory::is_readable(p as *const u8, s.size) {
                return false;
            }
            // SAFETY: probed readable for `size` bytes.
            unsafe { std::slice::from_raw_parts(p as *const u8, s.size) }
        }
        None => match s.buf.get(..s.size) {
            Some(b) => b,
            None => return false,
        },
    };
    if !src.iter().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    let Some(d) = dst.get_mut(..src.len()) else {
        return false;
    };
    d.copy_from_slice(src);
    if let Some(z) = dst.get_mut(src.len()) {
        *z = 0;
    }
    true
}

/// Release one strong reference of an MSVC TR1 `shared_ptr` control block
/// exactly as the panel does: uses at +8, weaks at +0xC; on the last use
/// call slot 0 (`_Destroy`), then on the last weak slot 1 (`_Delete_this`).
///
/// # Safety
/// `ctrl` is null or the control block `lock_current_item` just returned
/// (it holds the reference being released). Game thread.
unsafe fn release_shared(ctrl: usize) {
    if ctrl == 0 || !memory::is_readable(ctrl as *const u8, 0x10) {
        return;
    }
    let uses = &*((ctrl + 8) as *const AtomicI32);
    if uses.fetch_sub(1, Ordering::AcqRel) != 1 {
        return;
    }
    let vt = (ctrl as *const usize).read();
    let destroy: unsafe extern "system" fn(usize) =
        std::mem::transmute((vt as *const usize).read());
    destroy(ctrl);
    let weaks = &*((ctrl + 0xC) as *const AtomicI32);
    if weaks.fetch_sub(1, Ordering::AcqRel) == 1 {
        let delete_this: unsafe extern "system" fn(usize) =
            std::mem::transmute(((vt + 8) as *const usize).read());
        delete_this(ctrl);
    }
}

/// libafp's "go to frame label and play" op (`SetChildFrameLabel`).
const OP_GOTO_PLAY_LABEL: i32 = 0xF09;
/// `afp_mc_traversal`'s "next clip of the same name".
const TRAVERSE_SAME_NAME: i32 = 6;
/// Same-name clips relabelled at most.
const MAX_SAME_NAME: usize = 16;

/// Move `side`'s dancer-name cursor to `key` and relabel as the game does
/// (R72; see the module doc). `Ok(false)` when the cursor was on it
/// already (nothing to relabel). Game thread.
pub fn type_name_key(actor: ObjRef, side: usize, key: usize) -> Result<bool, EamReject> {
    let (old, layer) = ui_tree::name_write_cursor(actor, side, key)?;
    if old == key {
        return Ok(false);
    }
    for op in keyboard_walk::relabel(old, key) {
        match op {
            Relabel::Label { clip, label } => {
                let (Ok(label), Some(mc)) = (
                    std::ffi::CString::new(label),
                    bm2d_api::layer_find_child(layer, &clip),
                ) else {
                    continue;
                };
                bm2d_api::mc_op_str(mc, OP_GOTO_PLAY_LABEL, &label);
            }
            Relabel::Bitmap { clip, bitmap } => {
                let Ok(bitmap) = std::ffi::CString::new(bitmap) else {
                    continue;
                };
                let mut mc = bm2d_api::layer_find_child(layer, &clip);
                for _ in 0..MAX_SAME_NAME {
                    let Some(id) = mc else { break };
                    bm2d_api::mc_load_bitmap_quiet(id, &bitmap);
                    mc = bm2d_api::mc_traversal(id, TRAVERSE_SAME_NAME);
                }
            }
        }
    }
    Ok(true)
}
