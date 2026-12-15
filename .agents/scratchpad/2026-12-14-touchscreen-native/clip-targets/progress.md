# Progress: clip-targets (Step 7 task 03)

- [x] `ui_tree::afp_bounds`: `clip_visible` (every clip on the path), `clip_rect` now requires
      the whole path visible, `clip_draw_rect` (0x102E drawn bounds).
- [x] `bm2d_api::{find_layer_by_children, layer_has_children}` (no panic on a poisoned lock).
- [x] `controllers/song_select_clips.rs`: `ClipCache` (layer per kind found by child clips,
      re-validated per use, rescan ≤ every 500 ms, WARN once after two misses, hidden layer =
      no targets), `slots` (`base_usr` drawn rect), `current_slot` (`current_ef1_usr` visible),
      `tenkeys`; shared `CACHE` via `with_cache` (try_lock).
- [x] Diagnostics: clip targets outlined green while `debug_outlines`.
- Live finding: 0x1025 boxes were unusable (legend key ~700 px off-panel via a mask child;
  difficulty slot boxes overlapped neighbours) → drawn bounds + `base_usr`. Temporary probe
  logging used to measure it was removed.

Status: Complete (uncommitted — maintainer commits manually)
