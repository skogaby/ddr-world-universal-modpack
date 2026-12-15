//! Input injection — wires the SMX transport's per-pad panel masks into
//! `input_manager`'s injection seam (the ark IO vtable's panel getters).
//!
//! The provider is a plain `fn` (no captures — it's called from inside the
//! game's ark input reads) that maps an `inject_slot::PANEL_*` slot to the
//! live panel state. Menu buttons, the pinpad and card scans on an SMX
//! cabinet come from `touch-controls` (its touch pad, through
//! `input_manager`'s producer API) since the SMX touch overlay was retired
//! (R100).

use crate::services::input_manager::{self, inject_slot};
use crate::services::smx::{input_map, transport};

/// The injection provider registered with `input_manager`. Panic-free, O(1):
/// one atomic load + a bit test per query.
fn provider(player: usize, slot: usize) -> bool {
    match slot {
        inject_slot::PANEL_UP => panel(player, input_map::PanelDir::Up),
        inject_slot::PANEL_DOWN => panel(player, input_map::PanelDir::Down),
        inject_slot::PANEL_LEFT => panel(player, input_map::PanelDir::Left),
        inject_slot::PANEL_RIGHT => panel(player, input_map::PanelDir::Right),
        _ => false,
    }
}

fn panel(player: usize, dir: input_map::PanelDir) -> bool {
    input_map::panel_held(transport::input_mask(player), dir)
}

/// Register the provider and turn panel injection on.
pub fn activate() {
    input_manager::set_injection_provider(provider);
    input_manager::set_injection_active(true);
}

/// Turn injection off (the getter detours revert to stock behavior).
pub fn deactivate() {
    input_manager::set_injection_active(false);
}
