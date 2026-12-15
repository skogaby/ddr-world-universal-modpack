# Plan: canvas-coordinate-mapping

Status: Approved 2026-12-14 (covered by the approved design + plan; auto mode)

## Test scenarios (coords.rs `#[cfg(test)]`)
1. Linear windowed 1920×1080 at screen (100,50): (960,540) → (640,360); (0,0) → (0,0).
2. SdCrop 1024×768: (0,0) → (160,0); (512,384) → (640,360); (1023, y) → x < 1120.
3. SdLetterbox 1024×768: s = 0.8, bar = 96: (512,96) → (640,0); (512,384) → (640,360);
   (512,50) → None (top bar); (512,700) → None (bottom bar); clamped (512,50) → y = 0,
   clamped (512,700) → y = 720.
4. Fullscreen: monitor (0,0)-(1920,1080), window (-8,-31)-(1928,1088) covering, client
   screen origin (0,23) size 1920×1057: client (960, 517) → screen y 540 → canvas (640,360).
5. Non-covering window uses the client rect.
6. Outside-window point under capture: (-10, 10) → None; clamped → x = 0.
7. Degenerate client (0×0) → `new` returns None.

## Implementation
- `Rect { left, top, right, bottom }` i32 + `width()/height()`; `CanvasPt`; `PresentMode`;
  `CanvasMap { origin_x, origin_y (area origin relative to client origin), w, h, mode }`.
- `raw(cx,cy)` per formula → `map` checks visible bounds, `map_clamped` clamps.
- Harness first (it mounts files that exist; contacts/gesture/attribution/focus added as
  their tasks land — the script lists all five, so files are created as stubs-free empty
  modules? No: the harness lists only files that exist yet; later tasks extend the list).
