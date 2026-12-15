# Progress: canvas-coordinate-mapping

- [x] Harness `scripts/validate_touch_controls.sh` (temp host crate, nested `touch_input` / `touch_controls` mounts)
- [x] coords tests written first — red: `Rect`/`CanvasMap`/`PresentMode` unresolved (logs/validate.log of the red run superseded)
- [x] `CanvasMap` implemented — 8/8 green
- [x] `src/services/touch_input/mod.rs` skeleton; `touch_input` registered in `src/services/mod.rs` (+ doc bullet)

## Deviations
- `CanvasMap::new` returns `Option<CanvasMap>` (None for an empty area, e.g. minimized) instead of
  the design's `-> CanvasMap` — conservative; a degenerate map has no meaningful clamp.
- `client` = client area in screen coordinates; `map` also rejects points outside the window
  (mouse capture), not only letterbox bars; SdCrop visible x is [160, 1120).
- Harness: macOS bash 3.2 + `set -u` needs `${arr[@]+"${arr[@]}"}` for possibly-empty arrays.

Status: Complete (uncommitted — maintainer commits manually)
