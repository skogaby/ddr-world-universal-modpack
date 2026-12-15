# Progress: mod-menu-touch

- [x] Task 01 — `layout.rs`, `touch_map.rs` (7 tests), `Navigator::scroll_to/scroll_by` +
      clamp change (3 tests); render uses `layout`. `validate_mod_menu.sh` 50/50.
- [x] Task 02 — `corner.rs` (4 tests); `validate_touch_controls.sh` 228/228.
- [x] Task 03 — `mod_menu/touch.rs`, router changes; live-found fix: a scene change behind the
      open menu no longer orphans the menu's contacts (a tap landing across the attract loop's
      scene change was dropped on the first DLL).
- [x] Gate: harnesses green, `cargo check` 0 warnings, `cargo fmt`, `ONLY=dll ./build.sh`
      clean (logs/). Live: see the feature `progress.md` Deploy & test log (Step 9 entry).

## Deviations
- Boolean rows toggle on a tap anywhere in the value area (the value text is right-aligned, so
  its "left half = OFF" would sit on empty space); scalar / enum rows use the halves.
- Tap on the side selector = focus + switch to the other side when both are editable.
- Tap on the scrollbar jumps (thumb centre under the finger); a drag starting on it follows.
- Scene changes behind the open menu keep its contacts live (R13's orphaning applies to the
  controllers; the menu outlives scenes).

Status: Complete (uncommitted — maintainer commits manually)
