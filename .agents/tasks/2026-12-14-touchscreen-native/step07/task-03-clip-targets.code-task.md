# Task: AFP Clip Targets — layer discovery, visibility, per-window cache, outlines

## Description
Make `ui_tree::clip_rect` safe for touch targets and add the reads Step 7 needs: a clip is
visible only when every path component is visible (0x1007) and its layer is visible;
`clip_visible` for the difficulty "current" marker; BM2D pool discovery of the difficulty
panel's layer and the ten-key legend's layer by their child clips (no offsets), cached per
window open and re-validated per use; one WARN when the exports or the layers are missing.
Draw the clip targets in the `debug_outlines` overlay.

## Technical Requirements
1. `afp_bounds::{clip_rect (ancestor visibility), clip_visible}`; `bm2d_api::find_layer_by_children`
   / `layer_has_children` (no `unwrap` on the pool lock).
2. `controllers/song_select_clips.rs`: `ClipCache` (layer ids per kind, invalidated on window
   change / reset, rediscovery at most every 500 ms on a miss), `difficulty_slots(side)`,
   `current_slot(side)`, `tenkey_rects()`; bounded per call.
3. Diagnostics: clip-target outlines (green) while outlines are on in song select.

## Acceptance Criteria
1. `cargo check` clean; live: outlines frame the difficulty slots and legend keys over their art.

## Metadata
- **Complexity**: Medium
- **Labels**: afp, ui_tree, touch
- **Required Skills**: Rust
