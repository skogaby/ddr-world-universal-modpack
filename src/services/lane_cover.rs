//! The lane cover (`sequence::dance::CoverActor`) for touch controls —
//! the ONE owner of the detour on `CoverActor::onUpdate` (touch R94, D52;
//! research `.agents/scratchpad/2026-12-14-touchscreen-research/
//! H_tabs_and_lane_cover.md` §B).
//!
//! A cover actor exists per player during a song whose lane-cover option is
//! HIDDEN+ / SUDDEN+ / HIDDEN+SUDDEN+ (doubles: one actor). Its `onUpdate`
//! is the stock pad handler (START mirror = show / hide, UP / DOWN mirror =
//! `node_send_message(this, 0x1041, ∓1)`); `onReceiveMessage(0x1041, Δ)`
//! adds Δ to the player's cover value (negated for the bottom-only kind),
//! clamps, writes it through the option setter and re-places the layers at
//! once — only while the cover is shown.
//!
//! The detour calls the original, then (panic-contained, only while a
//! consumer [`request`]ed it):
//! - publishes the actor's state for its player (kind, active, shown and a
//!   timestamp — [`shown`]); no actor pointer is kept;
//! - applies that player's pending finger target ([`set_target`], canvas
//!   y): [`lane_cover_logic::target_percent`] with the live cover-layer
//!   height (`afp_layer_get_info`; 720 when unreadable), and when the value
//!   changes, the two messages of [`lane_cover_logic::messages`] through
//!   the game's own `node_send_message` — the same call, thread and point
//!   in the frame as a stock UP / DOWN. The current value is never read
//!   (the first message clamps to 0).
//!
//! Score integrity: the cover is a stock, visual-only player option moved
//! mid-song by stock buttons too; nothing here touches judgement, score or
//! gauge (no `score_guard` taint).
//!
//! Every function and offset comes from `SignatureStore::derive_lane_cover`
//! (all-or-nothing); a miss leaves [`available`] false and the touch drag
//! inert.

use std::ffi::c_void;
use std::panic::AssertUnwindSafe;
use std::ptr::addr_of;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

use retour::GenericDetour;

use crate::core::hooks;
use crate::core::memory;
use crate::core::signatures::{LaneCoverLayout, SignatureStore};
use crate::services::{bm2d_api, touch_input};
use crate::{log_info, log_warn};

use super::lane_cover_logic::{self as logic, Kind};

/// The cover move message.
const MSG_MOVE: i32 = 0x1041;
/// A side's state counts as live this long after its actor's last update.
const SEEN_FRESH_MS: u64 = 250;
const NO_TARGET: u32 = u32::MAX;
const NONE_SENT: i32 = i32::MIN;
/// State bits ([`STATE`]).
const ST_ACTIVE: u32 = 1 << 2;
const ST_VISIBLE: u32 = 1 << 3;
const ST_KIND_MASK: u32 = 0b11;

type UpdateFn = unsafe extern "C" fn(*mut u8);
type SendFn = unsafe extern "C" fn(*mut u8, i32, *mut c_void, i32);

static LAYOUT: OnceLock<LaneCoverLayout> = OnceLock::new();
static mut UPDATE_DETOUR: Option<GenericDetour<UpdateFn>> = None;
static DETOUR_TRIED: AtomicBool = AtomicBool::new(false);
static DETOUR_LIVE: AtomicBool = AtomicBool::new(false);
static REQUESTED: AtomicBool = AtomicBool::new(false);
static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Per player: last update (ms since [`EPOCH`] + 1; 0 = never), state
/// bits, finger target (f32 bits / [`NO_TARGET`]) and the value last sent.
static SEEN_MS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static STATE: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static TARGET: [AtomicU32; 2] = [AtomicU32::new(NO_TARGET), AtomicU32::new(NO_TARGET)];
static LAST_SENT: [AtomicI32; 2] = [AtomicI32::new(NONE_SENT), AtomicI32::new(NONE_SENT)];

static FIRST_SEEN_LOGGED: AtomicBool = AtomicBool::new(false);
static PANIC_WARNED: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Record the derived layout (touch controls' `init`).
pub fn init(sigs: &SignatureStore) {
    match sigs.lane_cover_layout() {
        Some(l) => {
            let _ = LAYOUT.set(l);
        }
        None => log_warn!(
            "LaneCover: CoverActor derivation incomplete -- lane cover by touch unavailable"
        ),
    }
}

/// Whether the cover can be driven (derived and the detour installed).
pub fn available() -> bool {
    DETOUR_LIVE.load(Ordering::Acquire)
}

/// A consumer wants the cover state and targets (idempotent): installs
/// the detour on first use.
pub fn request() {
    REQUESTED.store(true, Ordering::Release);
    install_detour();
}

/// The consumer is gone: targets dropped, nothing published or applied.
pub fn release() {
    REQUESTED.store(false, Ordering::Release);
    for side in 0..2 {
        clear_target(side);
        if let Some(s) = SEEN_MS.get(side) {
            s.store(0, Ordering::Release);
        }
    }
}

/// Player `side` has a cover actor this moment whose cover is shown (a
/// drag would move it).
pub fn shown(side: usize) -> bool {
    let (Some(seen), Some(state)) = (SEEN_MS.get(side), STATE.get(side)) else {
        return false;
    };
    let seen = seen.load(Ordering::Acquire);
    let st = state.load(Ordering::Acquire);
    seen != 0
        && now_ms().saturating_sub(seen) <= SEEN_FRESH_MS
        && st & ST_ACTIVE != 0
        && st & ST_VISIBLE != 0
        && Kind::from_raw((st & ST_KIND_MASK) as i32).is_some()
}

/// Put player `side`'s moving cover edge at canvas `y` from its actor's
/// next update on (the latest target wins).
pub fn set_target(side: usize, y: f32) {
    if !y.is_finite() {
        return;
    }
    if let Some(t) = TARGET.get(side) {
        t.store(y.to_bits(), Ordering::Release);
    }
}

/// Stop following a finger for `side` (the cover stays where it is).
pub fn clear_target(side: usize) {
    if let Some(t) = TARGET.get(side) {
        t.store(NO_TARGET, Ordering::Release);
    }
    if let Some(s) = LAST_SENT.get(side) {
        s.store(NONE_SENT, Ordering::Release);
    }
}

fn install_detour() {
    if DETOUR_TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(l) = LAYOUT.get() else {
        return;
    };
    let result = unsafe {
        let target: UpdateFn = std::mem::transmute::<usize, UpdateFn>(l.update);
        hooks::install_enabled(
            std::ptr::addr_of_mut!(UPDATE_DETOUR),
            target,
            update_detour as UpdateFn,
        )
    };
    match result {
        Ok(()) => {
            DETOUR_LIVE.store(true, Ordering::Release);
            log_info!("LaneCover: CoverActor::onUpdate detour installed");
        }
        Err(e) => log_warn!(
            "LaneCover: CoverActor::onUpdate detour install failed ({e}) -- lane cover by touch unavailable"
        ),
    }
}

unsafe extern "C" fn update_detour(this: *mut u8) {
    if let Some(hook) = (*addr_of!(UPDATE_DETOUR)).as_ref() {
        hook.call(this);
    }
    if REQUESTED.load(Ordering::Acquire) {
        if std::panic::catch_unwind(AssertUnwindSafe(|| after_update(this))).is_err()
            && !PANIC_WARNED.swap(true, Ordering::Relaxed)
        {
            log_warn!("LaneCover: panic contained in the CoverActor update");
        }
    }
}

/// One actor's live fields.
struct Actor {
    side: usize,
    kind: Option<Kind>,
    raw_kind: i32,
    active: bool,
    visible: bool,
}

/// Read `this` (a CoverActor in its own update): identity, player, kind,
/// flags.
unsafe fn read_actor(this: *mut u8, l: &LaneCoverLayout) -> Option<Actor> {
    let end = [
        l.owner + 8,
        l.kind + 4,
        l.visible + 1,
        l.active + 1,
        l.hide_layers + 16,
        l.enter_layers + 16,
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    if this.is_null() || !memory::is_readable(this, end) {
        return None;
    }
    if memory::read_ptr(this) as usize != l.vtable {
        return None;
    }
    let owner = memory::read_ptr(this.add(l.owner));
    if !memory::is_readable(owner, 4) {
        return None;
    }
    let side = usize::try_from(memory::read_i32(owner))
        .ok()
        .filter(|s| *s < 2)?;
    let raw_kind = memory::read_i32(this.add(l.kind));
    Some(Actor {
        side,
        kind: Kind::from_raw(raw_kind),
        raw_kind,
        active: memory::read_u8(this.add(l.active)) != 0,
        visible: memory::read_u8(this.add(l.visible)) != 0,
    })
}

/// The cover layer's height: the first layer of the vector `kind` moves.
unsafe fn layer_height(this: *mut u8, l: &LaneCoverLayout, kind: Kind) -> Option<i32> {
    let vec = match kind {
        Kind::Top | Kind::Both => l.hide_layers,
        Kind::Bottom => l.enter_layers,
    };
    let begin = memory::read_ptr(this.add(vec));
    let end = memory::read_ptr(this.add(vec + 8));
    if begin.is_null() || end <= begin || !memory::is_readable(begin, 8) {
        return None;
    }
    let entry = memory::read_ptr(begin) as usize;
    let id = bm2d_api::pool_entry_layer_id(entry)?;
    bm2d_api::layer_get_info_raw(id).map(|i| i.height)
}

unsafe fn after_update(this: *mut u8) {
    let Some(l) = LAYOUT.get() else {
        return;
    };
    let Some(a) = read_actor(this, l) else {
        return;
    };
    let bits = (a.raw_kind.clamp(0, 3) as u32 & ST_KIND_MASK)
        | if a.active { ST_ACTIVE } else { 0 }
        | if a.visible { ST_VISIBLE } else { 0 };
    let (Some(state), Some(seen), Some(target), Some(last)) = (
        STATE.get(a.side),
        SEEN_MS.get(a.side),
        TARGET.get(a.side),
        LAST_SENT.get(a.side),
    ) else {
        return;
    };
    state.store(bits, Ordering::Release);
    seen.store(now_ms(), Ordering::Release);
    let Some(kind) = a.kind else {
        return;
    };
    if !FIRST_SEEN_LOGGED.swap(true, Ordering::Relaxed) {
        log_info!(
            "LaneCover: cover actor P{} kind {:?}, layer height {:?}",
            a.side + 1,
            kind,
            layer_height(this, l, kind)
        );
    }
    let t = target.load(Ordering::Acquire);
    if t == NO_TARGET || !a.active || !a.visible {
        return;
    }
    let h = logic::height(layer_height(this, l, kind));
    let Some(p) = logic::target_percent(kind, f64::from(f32::from_bits(t)), h) else {
        return;
    };
    if last.load(Ordering::Acquire) == p {
        return;
    }
    let send: SendFn = std::mem::transmute::<usize, SendFn>(l.send_message);
    for data in logic::messages(kind, p) {
        // SAFETY: `node_send_message(MessageNode*, int, void*, int)` derived
        // from this actor's own 0x1041 send (`derive_lane_cover`); `this`
        // is the live CoverActor inside its own update (vtable checked),
        // the call the stock UP / DOWN path makes at this point; the
        // handler reads the data as a 32-bit delta and clamps.
        send(this, MSG_MOVE, data as isize as *mut c_void, 0);
    }
    last.store(p, Ordering::Release);
    if touch_input::log_input() {
        log_info!(
            "LaneCover: P{} {:?} -> {} (y {:.0}, h {:.0})",
            a.side + 1,
            kind,
            p,
            f32::from_bits(t),
            h
        );
    }
}
