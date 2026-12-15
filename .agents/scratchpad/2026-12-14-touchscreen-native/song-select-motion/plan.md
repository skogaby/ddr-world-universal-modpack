# Plan: song-select-motion

Status: Approved 2026-12-14 (upstream plan + design approved; auto mode)

## Tests (pure, harness)
- `debug_script`: `wheel X Y COUNT DELTA` parses / schedules ±DELTA events; DELTA 0, 121,
  negative, 5 args rejected; drag ends / move / up may be off-canvas (≤ one canvas), downs
  and drag starts may not.
- `song_select_logic`: `on_wheel` (window + band), `Presses` (Down facts kept, bounded,
  end/clear), `forget_focus` (a quick re-tap selects instead of committing).

## Impure (cargo check + live, task-03)
- `ui_tree::grid_items_around`, controller wiring per the task's requirements.
