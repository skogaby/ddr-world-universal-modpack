# payment-window-derivations (Step 21, R67 / R74 / G-P2-1)

Status: Complete (uncommitted — maintainer commits manually)

- Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step21/` (01 derivations, 02 pure logic,
  03 controller). Approval: plan + design `Status: Approved`; breakdown under the standing
  autonomous instruction.
- RE (decomp 20260915 + raw byte scans of all 7 builds): `PaymentWindowActor::onUpdate` is
  primary-vtable slot 6 on every build (jump table on the +0x58 stack, `DEC EDX` → table index
  = state − 1, 13 cases); state 3 = list (rep → `payment_window_move_cursor`, START buys /
  chooses / returns), 7 = PASELI receipt (`!idle && !START` waits). Cursor −2 = nothing (set by
  message 0x1015), −1 = return. `payment_slots_refresh` writes slot+2 = "cursor stops here"
  (types 0–2: credit test; 3–7: always) — the same test move_cursor skips on.
- Values (sweep, all 7 builds identical): stack 0x58, cur 0x2a, count 14, select 3, receipt 7,
  player 0xa0, layer 0x90, types 0xa8, cursor 0xc8, slot flag 0xe6, stride 8, move_cursor
  checked. shape_diff: move_cursor identical through 0x200.
- Found: `validate_signatures.sh` swept with the previous harness binary when the harness failed
  to compile (exit 0, ALL GREEN) — fixed (checked second build), learnings entry.
