# Progress: smx-overlay-consumer

- [x] `src/mods/smx_hardware/touch.rs` rewritten as the priority-0 consumer
- [x] `src/mods/smx_hardware/touch_probe.rs` deleted (moved to `src/services/touch_input/probe.rs`)
- [x] `src/mods/smx_hardware/mod.rs` / `overlay.rs` updated (frame callback, docs, `clock_ms` gone)
- [x] Gate green (see ../touch-input-service/progress.md)
- [x] Live: toggle, card button, START (incl. 1 s hold), pinpad PIN entry, menu Up/Down, unclaimed
      pass-through, redaction, window close — all as before (feature progress.md)

## Deviations
- `mouse_is_touchscreen` set by the overlay until Step 3 (see context.md).

Status: Complete (uncommitted — maintainer commits manually)
