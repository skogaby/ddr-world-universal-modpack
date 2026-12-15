# Progress: release-docs (plan Step 11, task 01)

Context: task `.agents/tasks/2026-12-14-touchscreen-native/step11/task-01-release-docs.code-task.md`
(code-task-generator 2026-12-15; plan and design `Status: Approved`) — code-assist `auto`. Docs only:
no tests to write (validation = review against the code + the live pass in task 02).

- [x] Defaults kept as designed (`mouse_is_touchscreen` = on with smx-hardware, grace 150 touch /
      0 mouse); recorded as provisional pending the SMX cabinet probe in the feature `progress.md`;
      README documents the probe path (`log_input` / `DDR_TOUCH_PROBE=1`).
- [x] `README.md`: "Touch Controls" section (enable, devices, per-screen gestures, feedback /
      cursor, settings rows + DLL-written vs operator-only keys, the probe, the Windows edge-swipe
      policy, what is not touch-enabled); mods-table row; `touch_controls` config-table row; Mod
      Menu and SMX sections cross-link it.
- [x] `//!` headers: `src/mods/touch_controls/mod.rs` (ownership, emitter orders, threads,
      degradation, controller order), `src/services/touch_input/mod.rs` (subclass owner, threads,
      degradation), `src/services/ui_tree/mod.rs` (later helpers, the three state-changing calls,
      ownership, degradation).
- [x] `docs/smx_hardware_research.md` §4: the subclass now lives in `services::touch_input`.
      AGENTS.md: no line names `smx_hardware/touch.rs` as the owner — unchanged.
- [x] `scripts/game_nav/README.md`: password examples — verified live that the scripts work with
      no `--password` against a `launch.sh`-started game; documented that the password is the
      running game's (`-apipass`), kept the `--password` form.

Deviations: none.

Status: Complete (uncommitted — maintainer commits manually)
