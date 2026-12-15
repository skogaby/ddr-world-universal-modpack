# Context: gameplay-controller

- Task: `.agents/tasks/2026-12-14-touchscreen-native/step08/task-02-gameplay-controller.code-task.md`
  (code-task-generator 2026-12-14; plan + design Approved). Depends on task 01 (complete).
- Build / test: as task 01 + `cargo check --target x86_64-pc-windows-msvc`, `cargo fmt`,
  `ONLY=dll ./build.sh`; live via `scripts/game_nav/` (SpiceAPI + debug input file only).

## Files
- `src/mods/quick_restart_or_fail.rs` — `ENABLED` + `is_enabled()`.
- `src/mods/training_mode/mod.rs` — `is_enabled()` (ACTIVE && gesture surface live).
- `src/mods/touch_controls/mod.rs` — `GAMEPLAY_GESTURES` mirror + `gameplay_gestures()`.
- `src/mods/touch_controls/controllers/{gameplay.rs, mod.rs}`, `router.rs`.

## Facts
- `request_pinpad_injection()` is already called in `TouchControlsMod::enable`.
- `request_pinpad_pulse(side, key)`: 120 ms "down" in the 10-key impl detour; the modpack poll
  sees one Pressed edge; a repeat inside the pulse merges.
- A1 (decomp 20260915): ten-key bits (PadClock 9..20, filled by `pads_poll` via
  `arkMDXGet10Key`) are read by `result::WindowActor` (bit 10), the results graph tab (bit 14)
  and the `InputEventDispatcher` group 2 — dispatchers exist only in song select, mode select
  and dan break time. `Game/Sequence/Dance/` reads only bits 21–25 (ControlSpeedActor hi-speed,
  CoverActor lane cover) and bit 0 in TalentMeasurementSequence (scene 44). Gameplay (28)
  reads no ten-key bit.
- Modpack pinpad listeners for 1/3/7/9: quick_restart_or_fail (28 only), training_mode (28
  only), quick_logout (9×3, song select only), mod_menu input (1/3 only while the menu is
  open — the router is gated off then).
- Double trigger: one Swipe per contact (closing event); one DoubleTap per pair; 300 ms per-key
  interval in the logic; plus the mods' own guards (restart: `song_reset::reset_in_flight`,
  READY window; fail: leaves the scene / natural fallback; scrub: run_in_song + one in flight).
