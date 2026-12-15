# Progress: debug-input-source

- [x] `src/services/touch_input/debug_script.rs` (12 tests) + `CanvasMap::unmap` (1 test);
      harness 104/104
- [x] `src/services/touch_input/debug_input.rs`, drain wiring, `set_debug_input`, env override
- [x] `touch_controls.debug_input_file` (operator key; settings tests extended)
- [x] Scripts: `click.sh` / `hold.sh` / `drag.sh` / `scroll.sh` / `rclick.sh` + `lib.sh`
      `touch_cmd`; `mouse.swift` and the cached helper binary deleted; README
- [x] Gate: `cargo check` 0 warnings, fmt, `ONLY=dll ./build.sh` clean
- [x] Live (feature progress.md, Deploy & test log)

## Deviations
- Map-cache skew found live and fixed (context.md).

Status: Complete (uncommitted — maintainer commits manually)
