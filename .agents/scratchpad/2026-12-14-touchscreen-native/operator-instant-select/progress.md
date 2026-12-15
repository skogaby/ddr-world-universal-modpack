# Progress: operator instant select (R90)
- [x] RE (arkmdx `ArkTestModeInstance.cpp`): `activateItem` computes the press delta once and
      loops `cursor = (cursor + count + delta) % count` while the item is missing, `event_mode`
      without free play ∧ idle, `game_mode` without idle, or `testModeItemEnabled` fails
      (`ecomodeOptions` outside region J, `<EX SCORE>`) — with delta 0 on such a row it never
      returns. `updateItemColors` draws the same predicate: `ff ff ff ff` white = enabled,
      `ff 80 80 80` grey = disabled, `ff ff 00 00` red = the cached cursor row (state unknown).
- [x] TDD `operator_rows_logic`: `Row::write`, `static_action`, `move_how`, `WriteWatch` (+4 tests);
      `ark_test_menu_logic::instance_write_safe` (+1).
- [x] `ark_test_menu::request_menu_cursor` (menu nodes only, item re-read + latest capture ≤ 2
      frames old, else dropped); controller: direct write → watch → Δ-step fallback.
- [x] Live 2026-12-15: MAIN MENU "18 (17 stops, 15 direct)"; GAME OPTIONS from I/O CHECK →
      `mainMenu cursor -> 6 (written)` / "selected directly"; I/O CHECK, ioCheck rows (INPUT,
      FOOT PANEL, EXIT) the same; GAME MODE (dynamic) → stepped, "walk reached row 17".
- Note (live): the first draw after an Instance-menu node change uses the previous node's cached
  count / cursor (5 of mainMenu's rows, row 4 red) — colours still follow the static predicate,
  so a write stays safe; the next frame is complete.
Status: Complete (uncommitted — maintainer commits manually)
