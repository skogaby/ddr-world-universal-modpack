# Task: Tappable Button-Hint Lines (R91)

## Description
The TEST menu's drawn hint lines that name a button press or combination ("TEST + SERVICE BUTTON
= EXIT", "PLAYER1 START BUTTON + PLAYER2 START BUTTON = CLEAR", "SERVICE BUTTON = EXIT", the
rewritten "START BUTTON = …") become tap targets injecting exactly that set on one poll.

## Background
arkmdx decomp: the input / panel / sensor checks exit on `exitArmed && TEST level (v57) &&
SERVICE edge (v46)`; the panel check clears on `START(0) && START(1)` edges; IC card / touch
checks exit on the SERVICE edge. gamemdx `set_guide_text` rewrites `TOUCH …` hints (e.g.
`TOUCH ENTER = EXIT` → `START BUTTON = EXIT`, `TOUCH U/D = SELECT ITEM` → `PLAYER1 LEFT/RIGHT =
SELECT ITEM`) inside `drawFont`, i.e. after our capture. Operator pulses today write the TEST /
SERVICE / coin edges post-dispatch; the TEST level comes from `arkMDXGetTestButton`'s first
(hold) slot.

## Reference Documentation
**Required:**
- Design §2.14 R91; research `G_operator_menu_rows.md` §2.2

## Technical Requirements
1. New pure `controllers/operator_hints_logic.rs`: `rewrite_touch`, `parse(text) -> Option<Combo>`
   (tokens TEST / SERVICE / START / PLAYER1|P1 START / PLAYER2|P2 START, optional ` BUTTON`;
   `/`, `HOLD DOWN`, unknown tokens, duplicates, operator + START mixes → `None`), hint targets
   + bands + hit.
2. `ark_test_menu` captures hint lines (`y ≥ 85 %`, incl. `TOUCH …`) into `Snapshot::hints`.
3. `input_manager`: `OperatorInput::TestHeld` (TEST level byte, derived + validated, mirrored in
   `ark_check.py`), `request_operator_pulses(&[..])` landing together (one atomic mask);
   `request_menu_chord` for a cross-player START set (pure `menu_pacing::Chord`).
4. Operator controller: hint taps after rows, pressed-hint highlight, paced against repeats.

## Dependencies
- task-01 (controller structure).

## Acceptance Criteria
1. **Exit** — Given INPUT CHECK, When "TEST + SERVICE BUTTON = EXIT" is tapped, Then TEST level +
   SERVICE edge are written on one IO frame.
2. **Clear** — "PLAYER1 START BUTTON + PLAYER2 START BUTTON = CLEAR" → both STARTs down on one frame.
3. **Not tappable** — "PLAYER1 LEFT/RIGHT = SELECT ITEM", "10 KEY PAD = …", "HOLD DOWN L1 …".

## Metadata
- **Complexity**: High
- **Labels**: touch, operator-menu, input
- **Required Skills**: Rust, RE, Python
