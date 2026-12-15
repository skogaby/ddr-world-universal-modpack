# Progress: SMX forces touch-controls on (R101)
- [x] TDD pure `src/mods/mod_toggles.rs` (6 tests in `scripts/validate_mod_menu.sh`: smx forces
      touch on, explicit ON is not forced, smx off leaves the toggle, one-way, stepmania deps
      unchanged, no cycles); `DEFAULT_OFF_MODS`, `FORCED_DEPENDENCIES`, `toggle_in_config`,
      `forced_on_by`, `mod_enabled_in_config`, `boot_intent` moved out of `mod_trait`
      (re-exports `mod_enabled_in_config`).
- [x] `("smx-hardware", "touch-controls")` added.
- [x] `ModRegistry::enable_with_config`: a forced enable records `requested` = the mod's own
      toggle (was: true, so the next menu toggle persisted the forced ON — also fixes the
      stepmania-packs dependencies).
- [x] Live: "Mod 'touch-controls' is off in config but required by 'smx-hardware' -- enabling
      it". The persisted-intent fix is harness-tested only (no MODS-tab toggle was made live).
- Note: runtime toggles keep the old semantics (forcing applies at boot; turning smx-hardware
  on from the menu enables touch-controls at the next launch).
Status: Complete (uncommitted — maintainer commits manually)
