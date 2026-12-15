# Progress: song-select-motion

- [x] Debug language: `wheel X Y COUNT DELTA`; off-canvas `drag` ends / `move` / `up`
      (tests first: 2 new + extended malformed list; harness 161/161). `scroll.sh --delta D`,
      `drag.sh` signed X2/Y2, README rows.
- [x] Pure logic: `on_wheel`, `Presses`, `WheelTaps::forget_focus` (3 tests, red on the
      missing items, then green; harness 164/164).
- [x] `ui_tree::grid_items_around` (one `with_tree` read, mod-count window, ≤ 32 each side).
- [x] `song_select.rs`: shapes drag + long press; Down → `Presses` + motion stop; DragStart /
      Drag / DragEnd → `WheelMotion` (fling with `touch_input::params().fling_min`); tick →
      one `GridSelect` + MoveSound per frame from live geometry; stops on dropped step,
      window change, end of list, new contact, reset; pitch logged once per boot; long press
      → `MenuHold{side, Start, 700}`; Secondary → `PinpadPulse{side, 7}` (music / folder /
      difficulty, `right_click_back`); `touch_controls::right_click_back()`.
- [x] Gate: `cargo check` 0 warnings; `cargo fmt`; `ONLY=dll ./build.sh` clean.

## Deviations
- The row-step trace carries `t=<ms>` (added after the first live boot to show the fling's
  gaps); no coordinates.

Status: Complete (uncommitted — maintainer commits manually)
