# Progress: component-keys

- [x] RE (decomp + Ghidra, 20250805 / 20260915 / 20261124): `send_key_event` 0x4e640 builds and
      frees the `InputEvent` with the game CRT and calls `target->vtbl[4]`; dispatcher
      `onUpdate` gates `enabled` (+0xC0) and `player_enabled[p]` (+0xE8) — 20250805 uses R12 as
      the base (SIB), hence a byte walk instead of one AOB.
- [x] `send_key_event_body` signature; `derive_component_keys` → `send_key_event`,
      `dispatcher_{enabled,player_enabled}_offset`; RTTI classes OptionForm, OptionTab,
      FilterCategoryButton, FilterButton, BreakTimeSequence.
- [x] Pure `src/services/ui_tree/key_gate.rs` (TDD); `ui_tree::component_key_gate`,
      `grid_children`; `semantic::send_component_key`; `ActuationCmd::ComponentKey` with
      `KeyRequire`; `AfterCond::Landed` (per-outcome landed flag).
- [x] Sweep: every new name resolves on all 7 builds, values identical (send_key_event
      0x4dfa0 … 0x4e640; gates 0xC0 / 0xE8); missing counts unchanged vs. the pre-step sweep.
- ProbeKey not added: no consumer in Steps 12–13 (deviation recorded in the feature progress).

Status: Complete (uncommitted — maintainer commits manually)
