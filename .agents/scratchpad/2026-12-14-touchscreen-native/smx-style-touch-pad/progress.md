# Progress: SMX-style touch pad (R80) + operator cluster (R84)

- [x] `pad_logic` over the shared SMX model (tests first for the new layout; the impl and tests
      landed together in one edit — recorded)
- [x] Widget SMX art + second atlas, `pad.rs` wiring, config scale/opacity
- [x] R84 operator cluster (folded in mid-task by the maintainer)
- [x] Harness 401→404 green, `cargo check` 0 warnings, fmt, `ONLY=dll ./build.sh` clean
- [x] Live check (Mac CrossOver, 2026-12-15, no other game running): pad = SMX pinpad + INSERT
      CARD at 90 % / 75 % (maintainer SMX config), atlas resolved; TEST menu: both clusters drawn
      as SMX diamonds + START square, P1 RIGHT / P2-cluster LEFT move the cursor, UP wraps to GAME
      MODE, START square exits.

## Deviations
- SD 4:3 crop: the pad sits at x < 160 like the SMX overlay (old SAFE_X rule dropped for the pad);
  the operator clusters shift into the visible columns.
- CLEAR / CANCEL: card-sized (120×30) touch-atlas buttons stacked below the pinpad with the SMX
  stack gap (the SMX atlas has no such cells; regenerating it would change smx_hardware's art).
  With `pad_arrows` above ~145 % scale CANCEL meets the menu-nav cluster (documented).
- Blank decimal key added (pinpad 11, as the SMX overlay sends).
- Menu lamps are not crossfaded on the touch copies (the SMX overlay's dimlamp lit cells).
- Operator keys (maintainer follow-up, binary-verified ark map `G_operator_menu_rows.md`): from
  either cluster UP / DOWN / START → P1, LEFT / RIGHT → P2 (the ark's only value change);
  `operator_logic::keys_press_the_side_the_ark_menu_reads`. The P2 remap is not live-tested.

Status: Complete (uncommitted — maintainer commits manually)
