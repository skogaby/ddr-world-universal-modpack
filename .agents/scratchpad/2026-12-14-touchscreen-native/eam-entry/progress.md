# Progress: eam-entry (Step 18)

- [x] RE (decomp 20260915 + capstone parse of all 7 builds): `EAmEntryWindowActor::onUpdate` =
      primary-vtable slot 6 (0x88560 @20260915) builds `EntryStep[68]` on its stack (RSP+0x50 /
      RBP−0x80…, RBP = RSP+0x100); index = scene-state stack state (+0x5c, cur +0x2a) = the ark
      entry-flow scene; step stack +0x88; player +0x110; kbLayer +0xc8. The id → function
      partition is identical ×7; 20250805 has `return_true` at ids 4 / 5 and an eapass_wait
      without cards (START = guest, Ghidra). eapass_wait (20260224+) = 12-case jump table,
      options = case 1 (`se_common_move_02`), reader 7/8, 2D code 9–11 (DOWN = cancel in 8 / 11).
      new-pass select choice +0x1bc (1 sign up / 2 transfer); agreement reads `btn_yes_no_usr`
      frame vs `yes` / `no`. Root `entry_windows` vector +0x98 (found by structure).
- [x] task-01 `core::entry_steps` (parser + fingerprint, 6 tests), `eam_entry_step_head`,
      RTTI ×2, `derive_eam_entry` / `derive_eam_login` / `derive_eam_signup_choice`,
      `EamEntryLayout`, ALT groups; sweep ALL GREEN ×7, shape_diff clean.
- [x] task-02 `ui_tree::eam_entry` (`eam_windows`, `agreement_focus`, `eam_family`).
- [x] task-03 pure `entry_logic` (10 tests) + `controllers/entry.rs`, gates, router admission.

Status: Complete (uncommitted — maintainer commits manually)
