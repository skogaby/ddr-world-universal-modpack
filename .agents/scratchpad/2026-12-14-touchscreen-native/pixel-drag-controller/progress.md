# Progress: pixel-drag-controller

- [x] `controllers/pixel_drag.rs`: one process-wide held (grid, rate); `release_all(why)`
      (restores only if the grid validates and the rate reads 0); `PixelDrag::{begin, drag,
      release, touch_down, contact_ended, stopped_by, end, tick}` + Drop; selection steps
      (GridSelect + move / switch sound), one in flight, 150 ms retry after a drop, unexpected
      index change ends the drag.
- [x] Song select: `Surface` at Down; wheel (y) and folder carousel (x) pixel drag, stepped
      fallbacks (`stepped_motion` for rows and columns), wheels over the carousel (vertical
      away = left, horizontal right = right), window / armed-frame ownership check each tick,
      coast stop by a touch with tap swallow.
- [x] Router: `release_all` on the scene callback and deactivate; `contain` around controller
      callbacks (panic → release + reset).
- [x] Diagnostics: GridPanels not outlined (the magenta band, see pixel-drag-live).

Status: Complete (uncommitted — maintainer commits manually)
