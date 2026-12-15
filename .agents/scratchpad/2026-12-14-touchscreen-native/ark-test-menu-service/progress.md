# Progress: ark_test_menu service (R85)
- [x] Pure decoders + tests (written with the implementation in one pass — a deviation from
      test-first; the decoders mirror shapes already verified offline). Harness 420 → 425.
- [x] `signatures.rs` `derive_ark_draw_callbacks`: sweep ALL GREEN (40 gaps, unchanged);
      `ark_draw_font` / `_center` / `ark_get_draw_font_size` on all 7 gamemdx (table 0x2c24d0 …
      0x2e16f0). Ark leg: test-menu anchors OK ×5 (instance global − 0x30, node 0x1e8 / 0x1c8 on
      20250805, vtables = research R1, property exports XCnbrep7).
- [x] Service + `input_manager::set_ark_frame_hook`; `cargo check` 0 warnings.
- Live (Mac, 2026-12-15): anchors derived at boot, capture detour installed; draws and the ark
  hook on the same thread (208); `screen mainMenu / gameOptions` transitions; writes applied.
Status: Complete (uncommitted — maintainer commits manually)
