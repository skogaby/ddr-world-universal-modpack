# Step 19 — touch pad overlay (code-assist, auto)

Status: Complete (uncommitted — maintainer commits manually)

- TDD: menu_pacing combo (2 tests), corner (7), pad_logic (11), widgets_logic flash (1),
  settings card ids / keys (1 + extended), entry_logic card number (1), gates pads (1).
  Harness 336/336; mod menu 54/54.
- `cargo check --target x86_64-pc-windows-msvc`: 0 warnings; `cargo fmt`; `ONLY=dll
  ./build.sh` clean. No signature change → no sweep.
- Atlas regenerated (`gen_touch_widget_atlas.py`, START label); deploy needs
  `data_mods/touch_controls/` too.
- Found while reading gesture.rs: with TAP_ONLY shapes an unrequested long still press
  ends in a **Tap** (not a Cancel as the Step 2 note implied) — hence the explicit swallow.
