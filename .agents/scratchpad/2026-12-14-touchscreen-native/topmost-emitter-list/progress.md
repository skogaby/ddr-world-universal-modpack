# Progress: topmost-emitter-list

- [x] `overlay_draw::add_topmost_emitter(order, fn()) -> Option<u32>` /
      `remove_topmost_emitter(id)`; ≤ 8 entries, ascending order, stable; render path
      snapshots with `try_lock`, each call panic-contained.
- [x] `set_topmost_emitter` / `clear_topmost_emitter` removed; SMX overlay at order 100.
- [x] Live: diagnostics emitter (order 90) drew every frame; SMX path not exercised live this
      step (smx-hardware off in the test config).

Status: Complete (uncommitted — maintainer commits manually)
