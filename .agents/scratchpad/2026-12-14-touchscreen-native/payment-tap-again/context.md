# Context: payment tap-again (Step 26 task 02, R81)
Approved lineage as task 01 (plan + design `Status: Approved`, generator line). Files:
`src/mods/touch_controls/{focus.rs,controllers/select_taps.rs,controllers/payment{,_logic}.rs,
controllers/mode_select.rs}`. Tests: `./scripts/validate_touch_controls.sh`.
Requirement: no CONFIRM; money commit only when the live cursor is on the item as the tap
arrives, its focus settled, never queued behind a focus.
Assumption: "settled" = the tap's contact came down ≥ `MONEY_SETTLE_MS` (300) after the focus was
applied; a too-soon tap on the already-current item keeps the settle clock (steady 400 ms taps
still buy on the second).
