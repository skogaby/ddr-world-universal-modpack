//! Resolved runtime settings for the `smx-hardware` mod (defaults applied
//! over the operator's `smx_hardware` config section) + the section
//! persist helper for the mod-menu-editable knobs.
//!
//! The section's old touch-overlay keys (`overlay_scale`, `overlay_opacity`,
//! `touch_debounce_ms`, `overlay_enabled`) are no longer read here or
//! written: the overlay is retired (R100) and `touch-controls` reads the
//! first three once as the starting values of its own pad / grace keys.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::mods::config as mod_config;

/// Effective settings, read once at mod enable (next-launch semantics for
/// the fixed fields; the light toggles and pad style are also live-editable
/// from the mod menu's SMX HARDWARE section, which persists back).
#[derive(Clone, Debug)]
pub struct SmxSettings {
    /// The operator's card ids (carried through the writer; touch-controls'
    /// INSERT CARD falls back to them).
    pub p1card: Option<String>,
    pub p2card: Option<String>,
    /// Static pad accent is Platinum (silver/chrome) instead of Gold.
    pub pad_platinum: bool,
    pub output_lights: bool,
    pub output_cabinet_lights: bool,
    pub force_gold_cabinet: bool,
}

impl Default for SmxSettings {
    fn default() -> Self {
        Self {
            p1card: None,
            p2card: None,
            pad_platinum: false,
            output_lights: true,
            output_cabinet_lights: true,
            force_gold_cabinet: true,
        }
    }
}

/// Load the operator's `smx_hardware` section with defaults for absent keys.
pub fn load() -> SmxSettings {
    let defaults = SmxSettings::default();
    let Some(section) = mod_config::get().and_then(|c| c.smx_hardware.as_ref()) else {
        return defaults;
    };
    SmxSettings {
        p1card: section.p1card.clone().filter(|s| !s.is_empty()),
        p2card: section.p2card.clone().filter(|s| !s.is_empty()),
        pad_platinum: match section.pad_style.as_deref() {
            None | Some("gold") => false,
            Some("platinum") => true,
            Some(other) => {
                crate::log_warn!("SmxHardware: unknown pad_style {:?} -- using gold", other);
                false
            }
        },
        output_lights: section.output_lights.unwrap_or(defaults.output_lights),
        output_cabinet_lights: section
            .output_cabinet_lights
            .unwrap_or(defaults.output_cabinet_lights),
        force_gold_cabinet: section
            .force_gold_cabinet
            .unwrap_or(defaults.force_gold_cabinet),
    }
}

// ── Section persistence (mod-menu rows) ──────────────────────────────
//
// `save_json_key` replaces the whole top-level section, so every field is
// serialized on each change (the quick_restart/overlay_menu pattern). The
// operator-authored fields (cards, gold force) are carried from the
// enable-time snapshot; the live knobs come from their runtime state.

/// Enable-time snapshot for the persist carry-through.
static SNAPSHOT: Mutex<Option<SmxSettings>> = Mutex::new(None);
/// Live mirrors of the light toggles (the persist reads them; transport
/// owns the effective gates).
static LIGHTS_STAGE: AtomicBool = AtomicBool::new(true);
static LIGHTS_CABINET: AtomicBool = AtomicBool::new(true);
/// Live mirror of the pad accent style (true = Platinum).
static PAD_PLATINUM: AtomicBool = AtomicBool::new(false);

/// Latch the enable-time settings (call from the mod's enable, after
/// `load()`).
pub fn latch(settings: &SmxSettings) {
    LIGHTS_STAGE.store(settings.output_lights, Ordering::Relaxed);
    LIGHTS_CABINET.store(settings.output_cabinet_lights, Ordering::Relaxed);
    PAD_PLATINUM.store(settings.pad_platinum, Ordering::Relaxed);
    if let Ok(mut s) = SNAPSHOT.lock() {
        *s = Some(settings.clone());
    }
}

/// Live light-toggle mirrors (mod-menu rows write these alongside the
/// transport gates so the persist snapshot stays truthful).
pub fn set_lights_stage(on: bool) {
    LIGHTS_STAGE.store(on, Ordering::Relaxed);
}

pub fn set_lights_cabinet(on: bool) {
    LIGHTS_CABINET.store(on, Ordering::Relaxed);
}

/// Live pad-accent mirror (the mod-menu "Pad Style" row).
pub fn set_pad_platinum(platinum: bool) {
    PAD_PLATINUM.store(platinum, Ordering::Relaxed);
}

/// Persist the whole `smx_hardware` section from the live state (mod-menu
/// row edits). File write only — safe off the render thread.
pub fn persist() {
    let base = SNAPSHOT
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .unwrap_or_default();
    mod_config::save_json_key(
        "smx_hardware",
        serde_json::json!({
            "p1card": base.p1card.clone().unwrap_or_default(),
            "p2card": base.p2card.clone().unwrap_or_default(),
            "pad_style": if PAD_PLATINUM.load(Ordering::Relaxed) { "platinum" } else { "gold" },
            "output_lights": LIGHTS_STAGE.load(Ordering::Relaxed),
            "output_cabinet_lights": LIGHTS_CABINET.load(Ordering::Relaxed),
            "force_gold_cabinet": base.force_gold_cabinet,
        }),
    );
}
