# Context: touch-controls-settings

Task: `.agents/tasks/2026-12-14-touchscreen-native/step03/task-02-touch-controls-settings.code-task.md`
Approval provenance: as in `../menu-button-producer/context.md`.

## Build / test
- `./scripts/validate_touch_controls.sh` (harness crate now depends on `serde_json`, like
  `validate_series_expansion.sh`); `cargo check --target x86_64-pc-windows-msvc`.

## Interpretation
- `ConfigFile.touch_controls` is a raw `serde_json::Value` so the writer can carry through
  every non-DLL key of the enable-time snapshot (design §5.5: operator keys incl. future
  `afp_inspector` / `pin_pad_shuffle`) without a typed struct dropping unknown keys.
- Clamps (not in the design, conservative): graces 0..=1000 (design), slops 1..=200 px,
  long press 100..=5000 ms, fling 50..=20000 px/s, rows per notch 1..=10.
- "smx-hardware enabled" for the `mouse_is_touchscreen` default = the config `mods` toggle
  (operator intent at boot; `mod_enabled_in_config`).
