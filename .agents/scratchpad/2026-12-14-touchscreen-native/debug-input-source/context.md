# Context: debug-input-source

Task: `.agents/tasks/2026-12-14-touchscreen-native/step03/task-05-debug-input-source.code-task.md`
Approval: maintainer change request 2026-12-14 ("no real mouse/focus takeover"; the design's
D18 debug-input fallback, specified in the request). Plan/design approvals as in
`../menu-button-producer/context.md`.

## Build / test
- `./scripts/validate_touch_controls.sh` (mounts `debug_script.rs`), `cargo check`, `cargo fmt`,
  `ONLY=dll ./build.sh`; live with SpiceAPI presses + screenshots only.

## Choices
- Inject before mapping (canvas → client via `CanvasMap::unmap`, then the normal drain), so
  mapping, lift grace, gestures and consumers are all exercised; skips only the window-message
  policy (MI_WP, foreground/activation, capture). The map used for unmapping is the engine's
  own (refreshed with the same 200 ms rule) — a first version used the separate map cache and
  skewed one tap by ~7 % (683 for 640) after a geometry change.
- File claim by rename + delete after reading; writers create the name with `ln` (exclusive), so
  nothing is lost or half-read; a busy file makes the writer wait ≤ 3 s.
- Mouse id 0; each touch Down a new id. Commands sequential, 100 ms apart.
- Synthetic events don't update `cursor_state` (no capture involved).
