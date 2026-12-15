# Progress: mac-click-scripts

- [x] `scripts/game_nav/mouse.swift` + `click.sh` / `drag.sh` / `scroll.sh` + `lib.sh`
      `game_mouse` + README section
- [x] Mapping verified: `game_mouse window` = hook client rect; clicks at (640,360) → hook
      (640,359)/(640,360); (67,67) hit the P1 INSERT CARD overlay button; (235,627) the P1
      START overlay button
- [x] Live demo (feature `progress.md` → Deploy & test log)
- [x] `drag.sh` (Down → Cancel: drag not requested) and `scroll.sh` (`Wheel rows=1` ×2, `rows=-1`) live; off-canvas point rejected

## Deviations
- Mapping uses the window-server bounds minus the native title bar, not Wine's frame insets
  (context.md). First attempt (Wine frame insets) mapped the centre right by coincidence and
  was replaced before any off-centre use.
- Activation through System Events (NSRunningApplication alone did not raise the window).

Superseded 2026-12-14 by ../debug-input-source/ (maintainer constraint: no real mouse/focus takeover; `mouse.swift` deleted).

Status: Complete (uncommitted — maintainer commits manually)
