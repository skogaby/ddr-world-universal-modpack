# Plan: menu-button-producer

Status: Approved 2026-12-14 (verified upstream approval — see context.md)

## Tests (`src/services/menu_pacing.rs`, harness)
- pulse 60 Hz → held frames 0..2, released at 3; 144 Hz → ≥ 3 frames and ≥ 50 ms;
  1–30 Hz → START pulse < 500 ms (one frame at ≤ 2 Hz); Hold 700 → 700–720 ms;
  Steps(Down,3) → 3 presses ≥ 100 ms and ≥ 3 released frames apart; same-button re-press gap
  ≥ 3 frames at 30/60/240 Hz; FIFO order, Left/Right never overlap; external LEFT blocks RIGHT;
  external START delays START; queue cap 16; clear keeps the press in flight only; clamps.

## Implementation
- `PlayerPacer::frame(now, external_mask)`; release decided at frame start, new press started
  the same frame; released-frame counters advance for every button not held.
- input_manager: `MENU_PACERS` (try_lock in the detour, last-frame fallback atomics), the
  public API, `synthesize_menu_edges` for every producer, card episodes SMX-only,
  `IO_DISPATCH_INSTALLED` → `menu_injection_state()`.
