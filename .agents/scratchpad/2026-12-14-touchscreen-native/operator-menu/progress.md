# operator-menu (Step 22, R68 / E11 / G-P1-9 + v3 release integration)

Status: Complete (uncommitted — maintainer commits manually)

- Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step22/` (01 detection, 02 widgets,
  03 v3 release). Approval: plan + design `Status: Approved`; standing autonomous instruction.
- RE: `arkGetCurrentMode` returns `MainMode.state` (storage +0x11a8 = MainMode at +0x1168,
  state +0x40). Maker switch `0x66d0` (20260915): 1 diagnosis, 2 EA licence, 3 game,
  4 `ArkTestModeInstance` (test menu), 5 error, 6 `ArkQcMode`. Game → 4 on IO +0x160 (TEST).
  Export body identical on the 20250805 / 20260224 / 20260721 / 20260915 arks.
- Native buttons: `fn_f7e0` defaults, 72×72 `arkdata/arkmdx/testmode/common/button_*.dds`,
  drawn centred (`draw_texture_centered`) at percent of the back-buffer; override node
  `common/testButton` absent from the shipped arkdata.
- TDD: `operator_logic` 7 tests + `coords` 1 (red → green with the implementation);
  harness 375/375.
- Gate: harnesses green, `cargo check` 0 warnings, fmt, both DLL builds clean, sweep ALL
  GREEN ×7, ark leg OK ×4.
