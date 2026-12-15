# Context: multi-contact-debug-input (Step 7b task 02)

Approval basis: as task 01 (`../two-finger-tap-recognition/context.md`).

- Build/test: `./scripts/validate_touch_controls.sh` (mounts `debug_script.rs`); shell scripts
  checked with `bash -n`; live via `scripts/game_nav/` + SpiceAPI only.
- Requirements: `touch2 X1 Y1 X2 Y2 [MS [STAGGER]]` (defaults 100 / 30; MS ≤ 10 s, STAGGER ≤ 1 s),
  `touch:N down|move|up X Y` (N 1..=9; move/up without a Down refused at queue time),
  `scripts/game_nav/tap2.sh`, README row, `lib.sh` comment.
- Paths: `src/services/touch_input/debug_script.rs`, `scripts/game_nav/{tap2.sh,lib.sh,README.md}`.
- Assumption: labelled steps keep the normal 100 ms command gap (documented); `touch2` gives the
  tight timing.
