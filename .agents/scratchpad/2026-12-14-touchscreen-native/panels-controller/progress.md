# Progress: panels-controller (Step 7 task 04)

- [x] `song_select.rs`: `window_of → (Window, Panels)`; per-tick `track_window` (window change
      → clip cache forget, difficulty targets reset, folder focus forgotten; folder frame armed
      → `shapes()` = swipe only); `difficulty_tap` (gated on `is_active`, slot owner must be a
      human side, `tap_at` spot rule) + `drive_difficulty` (one paced action per side per
      frame; refused press drops the target); `legend_tap` (music / folder / difficulty
      windows, owner must be human, `PinpadPulse{side, k}`); `folder_tap` (`FolderCard` hit cut
      to the art, `GridSelect` + `FolderSwitchSound` behind `Changed`, commit START behind the
      selection; armed frame modal: tap = START ≥ 500 ms apart); `on_swipe` (armed frame:
      LEFT / RIGHT).
- [x] Gate: `cargo check` 0 warnings, `cargo fmt`, `ONLY=dll ./build.sh` clean (`logs/build.log`),
      harness 181/181.

Status: Complete (uncommitted — maintainer commits manually)
