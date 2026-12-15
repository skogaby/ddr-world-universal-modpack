# Task: Operator Instant Select (R90)

## Description
On the ark TEST menu's Instance menus (`mainMenu`, `ioCheck`) a tap on an enabled row writes
`list/itemCursor` directly instead of walking the cursor with paced P1 UP / DOWN steps. The write
path must never target a disabled row (that hangs the game); anything unknown keeps the Δ-step.

## Background
Decomp `arkmdx/units/ArkTestModeInstance.cpp`: `activateItem` computes `delta` once and loops
`cursor = (cursor + count + delta) % count` while the item is missing, `event_mode` without
(free play ∧ idle), `game_mode` without idle, or `testModeItemEnabled` fails (`ecomodeOptions`
outside region J, `<EX SCORE>`); with no press (`delta == 0`) the loop never ends on such a row.
`updateItemColors` draws the same predicate: white (`ff ff ff ff`) enabled, grey (`ff 80 80 80`)
disabled, red (`ff ff 00 00`) the cursor row (state unknown). `event_mode` / `game_mode` depend on
run-time flags (busy / free play) and can change between a capture and a write.

## Reference Documentation
**Required:**
- Design: .agents/planning/2026-12-14-touchscreen-native/design/detailed-design.md (§2.14 R90, R85)
- .agents/scratchpad/2026-12-14-touchscreen-research/G_operator_menu_rows.md (§2.3)

## Technical Requirements
1. `operator_rows_logic::Row::write` — directly writable: Step screen with the capture, every
   joined draw white, one of them the item's own label, action static (non-empty, not
   `event_mode` / `game_mode`), not `<EX SCORE>`. Write pages: always (unchanged). Tree fallback:
   never.
2. `move_how(screen, row)` → Write / Step / Nothing; a `WriteWatch` that falls back to the
   Δ-step when the cursor has not arrived a few ark frames after the request.
3. `ark_test_menu::request_menu_cursor(node, index, label)`: applied on the ark thread only on a
   `menu` node still current, re-verifying the tree item (label, static action) and the latest
   capture (white at the item's position with its label) via a pure `ark_test_menu_logic` guard;
   otherwise dropped with one log line.

## Dependencies
- Step 27 (`services::ark_test_menu`, `operator_rows_logic`).

## Implementation Approach
TDD the pure guard / flags / watch; then the service write and the controller.

## Acceptance Criteria
1. **White static rows write** — Given the main menu drawn with GAME OPTIONS white, When it is
   tapped from I/O CHECK, Then the plan is a direct write.
2. **Grey / red / dynamic rows never write** — Given EVENT MODE grey or white, GAME MODE white,
   a red row, `<EX SCORE>`, or no capture, Then the plan is the Δ-step or nothing.
3. **Ark-thread guard** — Given a write request whose item changed or was not drawn white, Then
   nothing is written.
4. **Fallback** — Given a write that did not land within the watch window, Then a Δ-step starts.

## Metadata
- **Complexity**: Medium
- **Labels**: touch, operator-menu, ark
- **Required Skills**: Rust, RE
