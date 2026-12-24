//! The config `mods` map → which mods run (pure; `std` only, no `crate::`
//! imports — mounted by `scripts/validate_mod_menu.sh`).
//!
//! A mod's own toggle is its `mods` entry, or its default when absent (ON
//! unless listed in [`DEFAULT_OFF_MODS`]). A mod is enabled at boot when its
//! own toggle is ON or an enabled owner forces it on
//! ([`FORCED_DEPENDENCIES`]). A forced enable never changes the
//! dependency's own intent ([`boot_intent`]): the mod menu persists every
//! mod's intent, and a forced ON written back as the operator's would keep
//! the dependency on after its owner is turned off.

use std::collections::HashMap;

/// Mods that default OFF when absent from the config `mods` map (every
/// other mod defaults ON). Three families belong here:
/// * hardware-specific mods that are meaningless — or actively wrong — on
///   cabinets without that hardware (`smx-hardware`);
/// * pure-preference mods that REMOVE stock information an operator may
///   rely on (`hide-bottom-text` blanks the credit / PASELI / ONLINE
///   readouts) — a fresh install must keep those until the operator opts in;
/// * input mods that change what a touch or click on the game window does
///   (`touch-controls`) — off until the operator opts in (design R1), or
///   forced on by `smx-hardware` (below).
///
/// (`gameplay-timing-fixes` sat here for its first cabinet build; promoted to
/// default ON 2026-09-10 once the tester run confirmed it — maintainer
/// decision. `ddr-selection` sat here through its phased rebuild; promoted
/// to default ON 2026-09-25 — maintainer decision; it changes nothing until a
/// player picks an era on its option row.)
pub const DEFAULT_OFF_MODS: &[&str] = &[
    "smx-hardware",
    "hide-bottom-text",
    "background-dancers",
    "touch-controls",
    "online-battle",
];

/// `(owner, dependency)`: while `owner` is enabled, `dependency` is enabled
/// whatever its own toggle says, because the owner cannot work without it
/// (StepMania Packs' only wheel entry point is its STEPMANIA folder, which
/// `folder-expansion` builds — with that mod off the folder never exists and,
/// the exclusion hooks being its too, the songs spill into ALL MUSIC; its
/// songs carry the STEPMANIA series value, which only `series-expansion`
/// teaches the game about; an SMX cabinet is operated by its touchscreen —
/// the pad, the mod menu and every screen go through `touch-controls`).
/// One-way: a dependency never enables its owner.
pub const FORCED_DEPENDENCIES: &[(&str, &str)] = &[
    ("stepmania-packs", "folder-expansion"),
    ("stepmania-packs", "series-expansion"),
    ("smx-hardware", "touch-controls"),
];

/// The mod's own toggle (or its default when the key is absent).
pub fn toggle_in_config(config: &HashMap<String, bool>, id: &str) -> bool {
    let default_on = !DEFAULT_OFF_MODS.contains(&id);
    config.get(id).copied().unwrap_or(default_on)
}

/// The enabled mod that overrides `id`'s own OFF toggle, if any.
pub fn forced_on_by(config: &HashMap<String, bool>, id: &str) -> Option<&'static str> {
    if toggle_in_config(config, id) {
        return None;
    }
    FORCED_DEPENDENCIES
        .iter()
        .find(|(owner, dep)| *dep == id && toggle_in_config(config, owner))
        .map(|(owner, _)| *owner)
}

/// Whether a mod is enabled by the config `mods` map (or its default when
/// the key is absent), including a forced enable. The same rule
/// `ModRegistry::enable_with_config` applies; exposed so boot-time services
/// that must install BEFORE the registry exists can honour the mod toggle.
pub fn mod_enabled_in_config(config: &HashMap<String, bool>, id: &str) -> bool {
    toggle_in_config(config, id) || forced_on_by(config, id).is_some()
}

/// The operator intent to record for `id` after the boot enable pass: its
/// own toggle — a forced enable is not the operator's choice.
pub fn boot_intent(config: &HashMap<String, bool>, id: &str) -> bool {
    toggle_in_config(config, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(entries: &[(&str, bool)]) -> HashMap<String, bool> {
        entries.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn defaults_apply_when_absent() {
        let c = cfg(&[]);
        assert!(!mod_enabled_in_config(&c, "smx-hardware"));
        assert!(!mod_enabled_in_config(&c, "touch-controls"));
        assert!(mod_enabled_in_config(&c, "folder-expansion"));
        assert!(mod_enabled_in_config(&c, "fast-bootup"));
    }

    #[test]
    fn smx_forces_touch_controls_on() {
        for c in [
            cfg(&[("smx-hardware", true)]),
            cfg(&[("smx-hardware", true), ("touch-controls", false)]),
        ] {
            assert!(mod_enabled_in_config(&c, "touch-controls"));
            assert_eq!(forced_on_by(&c, "touch-controls"), Some("smx-hardware"));
            // The operator's own intent is kept.
            assert!(!boot_intent(&c, "touch-controls"));
        }
        // An explicit ON is not a forced enable.
        let c = cfg(&[("smx-hardware", true), ("touch-controls", true)]);
        assert!(mod_enabled_in_config(&c, "touch-controls"));
        assert_eq!(forced_on_by(&c, "touch-controls"), None);
        assert!(boot_intent(&c, "touch-controls"));
    }

    #[test]
    fn smx_off_leaves_touch_controls_to_its_toggle() {
        let c = cfg(&[("smx-hardware", false)]);
        assert!(!mod_enabled_in_config(&c, "touch-controls"));
        let c = cfg(&[("smx-hardware", false), ("touch-controls", true)]);
        assert!(mod_enabled_in_config(&c, "touch-controls"));
        assert_eq!(forced_on_by(&c, "touch-controls"), None);
    }

    #[test]
    fn forcing_is_one_way() {
        let c = cfg(&[("touch-controls", true)]);
        assert!(!mod_enabled_in_config(&c, "smx-hardware"));
        assert_eq!(forced_on_by(&c, "smx-hardware"), None);
        let c = cfg(&[("folder-expansion", true), ("series-expansion", true)]);
        assert_eq!(forced_on_by(&c, "stepmania-packs"), None);
    }

    #[test]
    fn stepmania_dependencies_unchanged() {
        let c = cfg(&[
            ("stepmania-packs", true),
            ("folder-expansion", false),
            ("series-expansion", false),
        ]);
        assert_eq!(
            forced_on_by(&c, "folder-expansion"),
            Some("stepmania-packs")
        );
        assert_eq!(
            forced_on_by(&c, "series-expansion"),
            Some("stepmania-packs")
        );
        assert!(!boot_intent(&c, "folder-expansion"));
        let c = cfg(&[("stepmania-packs", false), ("folder-expansion", false)]);
        assert!(!mod_enabled_in_config(&c, "folder-expansion"));
    }

    #[test]
    fn every_dependency_names_two_distinct_mods() {
        for (owner, dep) in FORCED_DEPENDENCIES {
            assert_ne!(owner, dep);
            // No cycles: a dependency never owns its owner.
            assert!(!FORCED_DEPENDENCIES.contains(&(dep, owner)));
        }
    }
}
