# Task: Direct Options-Tab Jump (R93)

## Description
A tap on an options-overlay tab header lands on that tab in one step: the tab cursor is moved
with the game's own `move_cursor` once, and the tab's own update fires the (hooked) tab filter
once, so no intermediate tab is ever shown. The LEFT / RIGHT walk stays as the fallback.

## Background
Research `.agents/scratchpad/2026-12-14-touchscreen-research/H_tabs_and_lane_cover.md` §A.
`OptionTab+0x1f8` holds the tab cursor (`OptionState<int>`: +0 index, +0x10 value, +0x18 locked,
+0x19 wrap, +0x20 / +0x28 slots of 0x10 → item {+0 enabled, +4 value}). LEFT / RIGHT / START all
call `move_cursor(cursor, steps)`, which walks |steps| enabled slots and only writes index +
value; `OptionTab::onUpdate` (`settle_cursor`, then the item `ReactiveAction`) runs the change
callback = `tab_filter_fn` on the next update. With wrap set and no enabled slot it never returns.

## Reference Documentation
**Required:**
- Design: .agents/planning/2026-12-14-touchscreen-native/design/detailed-design.md (§2.14 R93, R82)
- Research H §A (anchors table)

## Technical Requirements
1. `signatures.rs`: AOBs `option_tab_update` and `option_cursor_move`; `derive_option_tab_cursor`
   (slot 7 of `ui_vt_option_tab` = the update; state disp32 at +12; `settle_cursor` = CALL at +16;
   `move_cursor` = settle's CALL after `MOV EDX,1` = the AOB) → `option_tab_cursor_layout()`.
2. Pure `options_logic::cursor_jump_steps(index, slots, target)`: the enabled-slot count straight
   across (±), `None` when the target slot is missing / disabled.
3. `ui_tree::option_tab_jump(tab, target)`: re-validate the OptionTab, probe the cursor, refuse
   while locked, plan, call `move_cursor` once (panic-contained), confirm the value.
4. `ActuationCmd::OptionTabJump { tab, side, target, walk }`: on any refusal it requests the
   walk instead (same pacing as today); options controller uses it behind the tab-row selection.

## Dependencies
- Step 26 (R82 tab strip, `TabJump` plan).

## Implementation Approach
TDD the step planner; derivation + sweep; service call; controller wiring.

## Acceptance Criteria
1. **One move** — Given tab 1 live, When tab 5's header is tapped, Then one `move_cursor(+4)` runs
   (after the tab row is selected) and the value reads 5.
2. **Enabled slots only** — Given a disabled slot between, Then the step count skips it.
3. **Fallback** — Given a missing anchor, a locked cursor or a missing target slot, Then the
   LEFT / RIGHT walk runs as before.

## Metadata
- **Complexity**: Medium
- **Labels**: touch, options, signatures
- **Required Skills**: Rust, RE
