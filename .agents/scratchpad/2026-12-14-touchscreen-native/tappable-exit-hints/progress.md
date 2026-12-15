# Progress: tappable button-hint lines (R91)
- [x] RE: input / foot panel / sensor checks exit on `exitArmed && TEST level (v57, +0x617) &&
      SERVICE edge (v46)`; the panel check's CLEAR needs both START edges on one poll; IC card
      check exits on SERVICE; gamemdx `set_guide_text` rewrites 16 `TOUCH …` hints (mirrored).
      `+0x617` is rewritten from the board every update (island14HwioPanel), so a post-dispatch
      write lasts exactly one frame.
- [x] TDD `operator_hints_logic` (+5), `menu_pacing::Chord` (+2), `ark_operator_logic::
      test_level_ok` (+1); `ark_check.py` mirrors the TEST level (+0x617 on all five arks).
- [x] `input_manager`: `OperatorInput::TestHeld`, `request_operator_pulses` (one atomic mask),
      `request_menu_chord` (own leaf lock after the pacers); `ark_test_menu` hint capture;
      controller hint targets after the rows.
- [x] Live 2026-12-15: ioCheck "TEST BUTTON = SELECT ITEM" → TEST edge, cursor +1; INPUT CHECK
      and FOOT PANEL CHECK "TEST + SERVICE BUTTON = EXIT" → `[TestHeld, Service]` → back to I/O
      CHECK.
- Not live: the P1 + P2 START CLEAR chord (it would clear the cabinet's real panel counters).
Status: Complete (uncommitted — maintainer commits manually)
