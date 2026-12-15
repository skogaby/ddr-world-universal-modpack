# Progress: operator row taps (R85)
- [x] Controller + router wiring; touch-controls enable requests / disable releases the service.
- [x] Live (Mac CrossOver, 16:9, gamemdx 20260915 family, ~10 min, temporary `debug_input_file`
      / `operator_actions` / `log_input`): Open Test Menu → MAIN MENU rows live (19 from the tree
      the first frame, then 18 drawn — `<EX SCORE>` not drawn with free play off); tap GAME
      OPTIONS from I/O CHECK → 6 paced DOWN steps, "reached row 6"; tap again → Enter → GAME
      OPTIONS; tap MAX STAGE → `cursor -> 0 (written)`, red moved, hints switched to the value
      hints; tap it again → Nothing (value row, value unchanged); EXIT → written; again → back to
      MAIN MENU; GAME MODE from GAME OPTIONS → the shorter up-path wrapped, "reached row 17";
      again → left the test menu. No panic / new WARN, crash log only install lines.
- Fix found live: with grey EVENT MODE dropped from the rows, its band was split between SYSTEM
  INFORMATION and GAME MODE — a tap on it could walk to GAME MODE (one tap from leaving the
  menu). Disabled rows now stay rows (`Row::enabled = false`, plan Nothing, no highlight) so they
  keep their band; re-checked live: EVENT MODE tap → Nothing.
- Not live: the YES / NO prompts, the clock / lamp / ecomode / coin pages, a 4:3 output, a
  Δ-step abort on a skipped row (needs free play + a busy menu), 20250805.
Status: Complete (uncommitted — maintainer commits manually)
