# Progress: panels-logic (Step 7 task 01)

- [x] `src/mods/touch_controls/controllers/song_select_panels.rs` (pure): clip name tables
      (`difficulty_slot_path`, `difficulty_card_path` = `<slot>/base_usr`,
      `difficulty_current_path` = `<slot>/current_ef1_usr`, `tenkey_path` incl. "00" = key 10),
      `steps_to`, `to_list_button` (P1 RIGHT / P2 LEFT), `area_hit`, `folder_card_hit_rect`
      (top 200/242 of the rect), `frame_action`, `DifficultyTargets` (focus rule per side, one
      re-evaluated action per `next`, settle 120 ms, ≤ 6 actions, 3 s deadline, ready lockout
      1 s, `tap_at` spot rule for the scrolling list).
- [x] `song_select_logic::WheelTaps::plan_in(expect, …)`; `plan` = Music.
- [x] Harness mount; 17 new tests; harness 181/181 (`logs/harness.log` from the first run: 180).

## TDD record
- Tests and implementation drafted in one edit (new module); first run green. The spot-rule
  test (`a_double_tap_readies_the_slot_the_list_moved_away`) was added after the live run
  showed the second tap of a double-tap landing on the next slot; it was written against the
  new `tap_at` API before the controller used it.

Status: Complete (uncommitted — maintainer commits manually)
