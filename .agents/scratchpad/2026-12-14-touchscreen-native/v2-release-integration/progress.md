# Progress: v2-release-integration (Step 17, task 02)

Status: Complete (uncommitted — maintainer commits manually)

- README Touch Controls: language / mode select (battle page hint), options overlay, filter,
  stage skip, sort strip, dan break time, pixel-follow wording, results (swipe left = next tab,
  content-following; versus CONTINUE), diagnostics incl. `afp_inspector`, v3 pending list;
  mods-table and config-table rows.
- `//!` docs: `ui_tree` (module list), `touch_controls` (controllers / overlays / semantic /
  diagnostics), `diagnostics` (inspector).
- Gate: harnesses touch 298, mod menu 54, custom_resolution 24, fps_unlock 16, overlay_draw 29,
  training_mode 27, frame_pump 8, frame_consumers 9 (both scripts are tracked non-executable —
  run with `bash`), scene_layout 8; `cargo check` 0 warnings; fmt clean; `ONLY=dll ./build.sh`
  and `ONLY=dll ./build_win7.sh` clean (0 warnings); sweep ALL GREEN ×7 (34 gaps, unchanged).
- `progress.md`: one "v2 playtest checklist (Steps 12–17)" section; Step 17 ticked.
