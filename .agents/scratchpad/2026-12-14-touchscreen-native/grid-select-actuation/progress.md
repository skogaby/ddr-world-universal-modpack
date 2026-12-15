# Progress: grid-select-actuation

- [x] `ui_tree`: `parent`, `music_panel_grid`, `music_panel_input_ready`,
      `select_grid_child(grid, index, child) -> Result<Selected{before, after}, SelectReject>`
      (§5.4: both handles re-validate, grid class + visible-last-frame, `children[index] ==
      child`, MusicPanel parent not in its busy window, then `find_nearest_valid`); Context
      carries `find_nearest_valid` / `music_ready` / `music_grid`; init log line extended.
- [x] `semantic.rs`: `init(signatures)` (mod init) + `play_move_sound()` — SSO key/fallback
      strings on our stack, the returned string freed with the panel's game-CRT delete when
      heap-allocated, the TR1 shared_ptr released with the panel's own sequence, default name
      when the item is null / empty / implausible; panic-contained.
- [x] `actuation.rs`: `CmdId`, `push_tracked`, a 16-slot outcome ring (`state(id)` →
      Queued / Ran(Outcome) / Unknown), `GridTarget`, `GridSelect`, `MoveSound`,
      `After{id, when: Succeeded|Changed, then}`; `ActuationCmd` is `Clone` (boxed `then`).

Deviation: `After` carries a condition (`AfterCond`) — the design's `After{id, then}` could
not express "move sound only when the selection moved" next to "START when it ran".

Status: Complete (uncommitted — maintainer commits manually)
