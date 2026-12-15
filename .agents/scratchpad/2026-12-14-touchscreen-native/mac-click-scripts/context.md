# Context: mac-click-scripts

Task: `.agents/tasks/2026-12-14-touchscreen-native/step03/task-04-mac-click-scripts.code-task.md`
Approval provenance: as in `../menu-button-producer/context.md`.

## Build / test
- `scripts/game_nav/mouse.swift` compiled on demand by `lib.sh` `game_mouse` (swiftc) into
  `${GAME_NAV_CACHE:-~/Library/Caches/ddr_game_nav}` keyed by the source hash.
- Live: `$DDR_WORLD_INSTALL` (CrossOver, local server), `scripts/game_nav/*`.

## Findings that shaped the mapping
- The window server reports the CrossOver window as client + a 28-pt native title bar:
  bounds (4,39) 1920×1034 vs the hook's `client 1920x1006 at (4,67)` (Wine's own frame rect
  `(0,37)-(1928,1077)` is not what macOS shows). So client = bottom H points of the bounds, H
  from the hook's geometry log when the widths match, else bounds − 28.
- `NSRunningApplication.activate` is ignored for a background caller on current macOS; System
  Events (`set frontmost … unix id`) raises the game reliably.
