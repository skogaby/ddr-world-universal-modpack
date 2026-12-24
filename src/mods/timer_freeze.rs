//! Timer Freeze Mod — Freezes the countdown timer and hides its display.
//!
//! Two independent byte patches on `sequence::common::TimerActor::onUpdate`:
//!
//! 1. **Freeze** (`timer_update_jz`, required): JZ → JMP at the "displayed
//!    value changed" compare, so the remaining-seconds field (actor+0xB8)
//!    never updates — the countdown (and every scene timeout driven by it)
//!    is frozen at its starting value.
//! 2. **Hide** (`timer_show_call`, optional): the freeze alone leaves the
//!    timer art on screen, and the per-frame digit refresh picks its texture
//!    from the actor's LIVE clock accumulator — the frozen digits turn red
//!    ("hazard" art) when the timer *would* have been running out. The hide
//!    patch zeroes the visible flag fed to the state-1 show call (the only
//!    site in the binary that makes the `timer_root` layer visible), so the
//!    whole timer clip — frame art and digit children — never renders. The
//!    state machine, countdown, and timeout semantics stay stock.
//!
//! Fail-soft: if `timer_show_call` doesn't resolve (or its patch bytes don't
//! verify), the mod degrades to freeze-only with one WARN. Live-toggle note:
//! the hide takes effect at the next timer show (scene entry / timer reset) —
//! a timer already on screen when the mod is toggled keeps its current
//! visibility until then.
//!
//! Both patches are taken out for the length of a two-cabinet battle.

use std::sync::Mutex;

use crate::core::memory;
use crate::mods::mod_trait::{Mod, ModContext};
use crate::services::battle_session;
use crate::{log_info, log_warn};

const JZ_OFFSET: usize = 28;
const JZ_SIZE: usize = 6;

/// Offset of `MOVZX EDX, byte [RBP+0xBC]` inside the `timer_show_call` match.
const SHOW_OFFSET: usize = 62;
/// Same, inside the pre-20260324 `timer_show_call_v1` match (the visible=1
/// argument is one 3-byte MOV shorter there).
const SHOW_OFFSET_V1: usize = 58;
const SHOW_SIZE: usize = 7;
/// The MOVZX instruction the hide patch replaces (verified at init).
const SHOW_EXPECTED: [u8; SHOW_SIZE] = [0x0F, 0xB6, 0x95, 0xBC, 0x00, 0x00, 0x00];
/// XOR EDX,EDX + 5 NOPs — the show helper is always called with visible=0.
const SHOW_PATCH: [u8; SHOW_SIZE] = [0x33, 0xD2, 0x90, 0x90, 0x90, 0x90, 0x90];

pub struct TimerFreezeMod {
    patch_addr: *mut u8,
    original_bytes: [u8; JZ_SIZE],
    /// Hide-patch site (null = unresolved, freeze-only).
    hide_addr: *mut u8,
}

unsafe impl Send for TimerFreezeMod {}

impl TimerFreezeMod {
    pub fn new() -> Self {
        Self {
            patch_addr: std::ptr::null_mut(),
            original_bytes: [0; JZ_SIZE],
            hide_addr: std::ptr::null_mut(),
        }
    }
}

impl Mod for TimerFreezeMod {
    fn id(&self) -> &str {
        "timer-freeze"
    }
    fn name(&self) -> &str {
        "Timer Freeze"
    }
    fn description(&self) -> &str {
        "Freeze all in-game timers and hide the timer display"
    }
    fn required_signatures(&self) -> &[&str] {
        &["timer_update_jz"]
    }

    fn init(&mut self, ctx: &ModContext) -> bool {
        let match_addr = ctx.signatures.require_address("timer_update_jz");
        self.patch_addr = unsafe { match_addr.add(JZ_OFFSET) as *mut u8 };

        unsafe {
            if *self.patch_addr != 0x0F || *self.patch_addr.add(1) != 0x84 {
                log_warn!("TimerFreeze: expected JZ (0F 84) at patch address");
                return false;
            }
            for i in 0..JZ_SIZE {
                self.original_bytes[i] = *self.patch_addr.add(i);
            }
        }

        // Optional hide patch — degrade to freeze-only if unresolved.
        let show_site = ctx
            .signatures
            .get_address("timer_show_call")
            .map(|m| (m, SHOW_OFFSET))
            .or_else(|| {
                ctx.signatures
                    .get_address("timer_show_call_v1")
                    .map(|m| (m, SHOW_OFFSET_V1))
            });
        match show_site {
            Some((show_match, show_offset)) => {
                let addr = unsafe { show_match.add(show_offset) as *mut u8 };
                let bytes_ok = (0..SHOW_SIZE).all(|i| unsafe { *addr.add(i) } == SHOW_EXPECTED[i]);
                if bytes_ok {
                    self.hide_addr = addr;
                } else {
                    log_warn!(
                        "TimerFreeze: timer_show_call bytes mismatch at patch site -- timer will freeze but stay visible"
                    );
                }
            }
            None => {
                log_warn!(
                    "TimerFreeze: timer_show_call signature not resolved -- timer will freeze but stay visible"
                );
            }
        }
        true
    }

    fn enable(&mut self) {
        let sites = Sites {
            patch_addr: self.patch_addr,
            original_bytes: self.original_bytes,
            hide_addr: self.hide_addr,
        };
        if let Ok(mut active) = ACTIVE.lock() {
            *active = Some(sites);
        }
        battle_session::on_change(on_battle);
        if !battle_session::in_battle() {
            sites.freeze();
        }
        if self.hide_addr.is_null() {
            log_info!("TimerFreeze: enabled -- timer display frozen (hide patch unavailable)");
        } else {
            log_info!(
                "TimerFreeze: enabled -- timer frozen and hidden (hide applies at next timer show)"
            );
        }
    }

    fn disable(&mut self) {
        if let Some(sites) = ACTIVE.lock().ok().and_then(|mut active| active.take()) {
            sites.thaw();
        }
        log_info!("TimerFreeze: disabled -- timer display restored");
    }
}

/// The patched places while the mod is enabled.
static ACTIVE: Mutex<Option<Sites>> = Mutex::new(None);

/// Timers run in battle: both cabinets wait for each other's players.
fn on_battle(begins: bool) {
    let Some(sites) = ACTIVE.lock().ok().and_then(|active| *active) else {
        return;
    };
    if begins {
        sites.thaw();
        log_info!("TimerFreeze: timers run during the battle");
    } else {
        sites.freeze();
        log_info!("TimerFreeze: timers are frozen again");
    }
}

#[derive(Clone, Copy)]
struct Sites {
    patch_addr: *mut u8,
    original_bytes: [u8; JZ_SIZE],
    /// Null = unresolved, freeze only.
    hide_addr: *mut u8,
}

unsafe impl Send for Sites {}

impl Sites {
    fn freeze(&self) {
        let jz_disp = i32::from_le_bytes([
            self.original_bytes[2],
            self.original_bytes[3],
            self.original_bytes[4],
            self.original_bytes[5],
        ]);
        let mut jump = [0x90; JZ_SIZE]; // JMP rel32, NOP
        jump[0] = 0xE9;
        jump[1..5].copy_from_slice(&(jz_disp + 1).to_le_bytes());
        self.write(&jump, &SHOW_PATCH);
    }

    fn thaw(&self) {
        self.write(&self.original_bytes, &SHOW_EXPECTED);
    }

    fn write(&self, timer: &[u8; JZ_SIZE], show: &[u8; SHOW_SIZE]) {
        unsafe {
            let old = memory::make_writable(self.patch_addr as *const u8, JZ_SIZE);
            for (i, b) in timer.iter().enumerate() {
                memory::write_u8(self.patch_addr.add(i), *b);
            }
            memory::restore_protection(self.patch_addr as *const u8, JZ_SIZE, old);
            if !self.hide_addr.is_null() {
                let old = memory::make_writable(self.hide_addr as *const u8, SHOW_SIZE);
                for (i, b) in show.iter().enumerate() {
                    memory::write_u8(self.hide_addr.add(i), *b);
                }
                memory::restore_protection(self.hide_addr as *const u8, SHOW_SIZE, old);
            }
        }
    }
}
