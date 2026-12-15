//! SMX Hardware — native StepManiaX Dedicated Cabinet support.
//!
//! Talks directly to the SMX cabinet from inside the game process over raw
//! HID (the `services::smx` transport), replacing the external SpiceManiaX
//! app + SpiceAPI loopback. Step 1 scope (see
//! `.agents/planning/2026-08-27-native-smx-hardware-support/`):
//!
//! - **Input**: SMX stage panel sensors → the ark IO singleton's vtable
//!   panel getters (additive injection through `input_manager`'s seam,
//!   installed lazily once the game's IO layer is live — covers gameplay,
//!   the ark's panel counters, and the test menu; cabinet inputs keep
//!   working alongside).
//! - **Stage lights**: DDR's Gold-Cab light output (`arkMDXChangeTapeled`
//!   per-LED tape + `arkMDXChangeDimlamp` stage corners) → the SMX pads'
//!   9-panel LED grids at ~30 Hz, with SpiceManiaX's exact mapping.
//! - **Cabinet lights** (Step 2): the same captured frame's top-panel /
//!   monitor tape strips + woofer-corner dimlamps → the SMX Dedicated
//!   Cabinet's marquee, vertical strips, and spotlights (the separate
//!   "SMXArcade" HID controller, `L`/`Q` wire commands).
//!
//! - **Gold-cabinet force** (`cabinet_force`): the game drives the per-LED
//!   GOLD light path the SMX mapping expects.
//!
//! **Touch** is `touch-controls`' job: this mod forces it on
//! (`mod_toggles::FORCED_DEPENDENCIES`, R101), and its touch pad — the
//! lower hot corners, in the SMX overlay's art — replaces the SMX touch
//! overlay this mod used to draw (retired, Amendment 7 / R100). While this
//! mod is enabled `touch-controls` treats the mouse as a touchscreen by
//! default (the SMX IR frame usually arrives as a mouse). The section's old
//! overlay keys (`overlay_scale`, `overlay_opacity`, `touch_debounce_ms`)
//! are read once by `touch-controls` as its starting pad scale / opacity /
//! lift grace; this mod neither reads nor writes them, and ignores
//! `overlay_enabled`. Card ids (`p1card` / `p2card`) stay here and remain
//! the touch pad's INSERT CARD fallback ([`card_ids`]).
//!
//! ## Lifecycle
//!
//! Default **OFF** (hardware-specific — see `DEFAULT_OFF_MODS`). `enable()`
//! installs the light-capture detours, starts the transport thread, and
//! activates panel injection; `disable()` deactivates injection, gates off
//! capture, and stops the transport (detours stay installed per the repo's
//! one-detour rule — their bodies become passthrough). `is_active()`
//! reports false if the load-bearing pieces failed so the mod menu never
//! shows a false ON (NFR-4: no connected cabinet is NOT a failure — the
//! transport hot-plugs when one appears).

pub mod cabinet_force;
pub mod config;
pub mod input_inject;
pub mod lights_read;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::mods::mod_trait::{Mod, ModContext};
use crate::services::smx::transport;
use crate::services::touch_input::{self, Claim, TouchEvent};
use crate::{log_info, log_warn};

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The passive `touch_input` consumer id (usize::MAX = none).
static CLOSE_PATH_CONSUMER: AtomicUsize = AtomicUsize::new(usize::MAX);

/// A consumer that never claims anything: it only keeps `touch_input`'s
/// game-window subclass installed while this mod runs, because the
/// subclass carries the close / force-exit path that stops the SMX
/// transport (deploy #17: the X button never closed the game). The SMX
/// overlay was that consumer until it was retired (R100); touch-controls'
/// router usually is one too, but may be off or inactive.
fn pass_through(_ev: &TouchEvent) -> Claim {
    Claim::Pass
}

/// Row keys of the mod-menu SMX HARDWARE section (removed on disable).
const MENU_ROW_KEYS: [&str; 3] = ["smx_pad_lights", "smx_cabinet_lights", "smx_pad_style"];

/// Register the SMX HARDWARE section rows on the mod menu's GLOBAL
/// SETTINGS tab (grouped under this mod's header while it's enabled): the
/// two independent light-output toggles and the pad accent style. Every
/// change persists the whole `smx_hardware` config section (quick_restart
/// pattern). The touch pad's rows are `touch-controls`'.
fn register_menu_rows(settings: &config::SmxSettings) {
    use crate::mods::mod_menu;

    let on_off = || (vec![0, 1], vec!["OFF".to_string(), "ON".to_string()]);

    let (values, labels) = on_off();
    mod_menu::register_enum_row(mod_menu::EnumRowSpec {
        key: MENU_ROW_KEYS[0].to_string(),
        label: "Pad Lights".to_string(),
        hint: "Mirror DDR's stage lighting onto the SMX pads.".to_string(),
        parent_row_key: Some("smx-hardware".to_string()),
        values: values.clone(),
        labels: labels.clone(),
        initial_value: settings.output_lights as i32,
        on_change: Arc::new(|v| {
            transport::set_output_lights(v != 0);
            config::set_lights_stage(v != 0);
            config::persist();
        }),
    });
    mod_menu::register_enum_row(mod_menu::EnumRowSpec {
        key: MENU_ROW_KEYS[1].to_string(),
        label: "Cabinet Lights".to_string(),
        hint: "Mirror DDR's cabinet lighting onto the SMX marquee, strips, and spotlights."
            .to_string(),
        parent_row_key: Some("smx-hardware".to_string()),
        values,
        labels,
        initial_value: settings.output_cabinet_lights as i32,
        on_change: Arc::new(|v| {
            transport::set_output_cabinet_lights(v != 0);
            config::set_lights_cabinet(v != 0);
            config::persist();
        }),
    });
    mod_menu::register_enum_row(mod_menu::EnumRowSpec {
        key: MENU_ROW_KEYS[2].to_string(),
        label: "Pad Style".to_string(),
        hint: "Static pad accent color: Gold or Platinum cabinet lighting.".to_string(),
        parent_row_key: Some("smx-hardware".to_string()),
        values: vec![0, 1],
        labels: vec!["GOLD".to_string(), "PLATINUM".to_string()],
        initial_value: settings.pad_platinum as i32,
        on_change: Arc::new(|v| {
            transport::set_pad_platinum(v != 0);
            config::set_pad_platinum(v != 0);
            config::persist();
        }),
    });
}

/// The operator's `smx_hardware.p1card` / `p2card` strings (unparsed;
/// touch-controls' INSERT CARD falls back to them).
pub fn card_ids() -> [Option<String>; 2] {
    let s = config::load();
    [s.p1card, s.p2card]
}

pub struct SmxHardwareMod;

impl SmxHardwareMod {
    pub fn new() -> Self {
        Self
    }
}

impl Mod for SmxHardwareMod {
    fn id(&self) -> &str {
        "smx-hardware"
    }

    fn name(&self) -> &str {
        "SMX Hardware"
    }

    fn description(&self) -> &str {
        "Native StepManiaX cabinet support: pads as stage input, DDR lights on the pads (turns Touch Controls on)"
    }

    fn required_signatures(&self) -> &[&str] {
        // Everything resolves via GetProcAddress on the ark module at
        // enable-time (loader-agnostic; no gamemdx signatures needed).
        &[]
    }

    fn init(&mut self, _ctx: &ModContext) -> bool {
        true
    }

    fn enable(&mut self) {
        let settings = config::load();

        // 0. Force GOLD cabinet mode so gamemdx drives the per-LED arrow
        //    tape (`arkMDXChangeTapeled`) + stage corners
        //    (`arkMDXChangeDimlamp`) instead of the SD satellite path. On
        //    this cabinet the game auto-detects a non-GOLD machine type and
        //    would otherwise emit only `arkMDXChangeSatellite` cabinet-light
        //    data (arrows never lit correctly). Best-effort: a miss degrades
        //    to the game's own cabinet mode with a WARN, it doesn't disable
        //    the mod. Installed first so it's live before gamemdx queries the
        //    machine type on its first light frame.
        if settings.force_gold_cabinet {
            if cabinet_force::install() {
                cabinet_force::set_force_enabled(true);
                // Source lights by polling the ark's GOLD output buffers so
                // the operator test-menu LAMP CHECK (ark-driven, bypasses the
                // arkMDX* exports) reaches the pads alongside gameplay.
                transport::set_poll_ark(true);
            } else {
                log_warn!(
                    "SmxHardware: could not force GOLD cabinet mode -- pad lights may be wrong"
                );
            }
        }

        // 1. Light-output capture (Tapeled + Dimlamp detours; once).
        if !lights_read::install() {
            log_warn!("SmxHardware: lights capture unavailable -- mod inactive");
            return;
        }
        lights_read::set_capture_enabled(true);

        // 2. The SMX transport thread (discovery, input reads, lights drain).
        transport::set_pad_platinum(settings.pad_platinum);
        if !transport::init(settings.output_lights, settings.output_cabinet_lights) {
            lights_read::set_capture_enabled(false);
            log_warn!("SmxHardware: transport failed to start -- mod inactive");
            return;
        }

        // 3. Stage input injection (SMX panels → the ark vtable panel
        //    getters; the detours install lazily at the first poll after
        //    the game's IO singleton goes live).
        input_inject::activate();
        if CLOSE_PATH_CONSUMER.load(Ordering::Acquire) == usize::MAX {
            let id = touch_input::register_consumer(i32::MAX, pass_through);
            CLOSE_PATH_CONSUMER.store(id, Ordering::Release);
        }

        // 4. Mod-menu SMX HARDWARE section (GLOBAL SETTINGS): the two
        //    light toggles + pad style, live-applied and persisted back to
        //    the `smx_hardware` config section.
        config::latch(&settings);
        register_menu_rows(&settings);

        ACTIVE.store(true, Ordering::Release);
        log_info!(
            "SmxHardware: enabled (output_lights={}, cabinet_lights={}, force_gold={}; touch via touch-controls; cabinet hot-plugs at runtime)",
            settings.output_lights,
            settings.output_cabinet_lights,
            settings.force_gold_cabinet
        );
    }

    fn disable(&mut self) {
        crate::mods::mod_menu::remove_rows_for(&MENU_ROW_KEYS);
        input_inject::deactivate();
        let id = CLOSE_PATH_CONSUMER.swap(usize::MAX, Ordering::AcqRel);
        if id != usize::MAX {
            touch_input::remove_consumer(id);
        }
        lights_read::set_capture_enabled(false);
        cabinet_force::set_force_enabled(false);
        transport::set_poll_ark(false);
        transport::shutdown();
        ACTIVE.store(false, Ordering::Release);
        log_info!("SmxHardware: disabled (game input/lights back to stock)");
    }

    fn is_active(&self) -> bool {
        ACTIVE.load(Ordering::Acquire)
    }
}
