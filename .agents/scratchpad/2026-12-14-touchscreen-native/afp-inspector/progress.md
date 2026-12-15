# Progress: afp-inspector (Step 17, task 01)

Status: Complete (uncommitted — maintainer commits manually)

- RE (Ghidra, libafp 2.13.7t1): walker 0x1bf10 (current layer `[rip]` → 0x245028, `E8` +0x82 →
  hit-test 0xf06c0, protocol `(node, x, y, NULL, 1, NULL)`); `afp_layer_set_mouse_status`
  0x1bfe0 = walker + 0xD0 (tables 0x244fd0, i16 counts 0x244fe0, image-base `LEA R11`);
  `afp_do_display` filter 0x1a85c (state +4 > 0, flags +8 & 0x10 clear, attr +0 & 1, priority
  +0xC ascending, group +0xE); path builder 0xdd040 (+0x30 / +0x34 / +0x8A / +0x50 / +0x70,
  0x4000000 named; recursive). The hit-test body references no libafp global itself; its
  callees use the current-layer global (root matrix) and the balanced matrix stack.
- Code: pure `src/services/ui_tree/afp_inspector_logic.rs` (9 tests), game-facing
  `afp_inspector.rs`, `module_resolver::resolve_libafp_module`, settings key `afp_inspector`,
  `diagnostics::inspect_tap` (Tap only; R41 → one `redacted` line, no hit-test).
- Offline: `scripts/sig_harness/afp_inspector_check.sh` → RESOLVED on all four original copies
  (backup 2,579,096 B and the 2,579,116 B variant); ABSENT (walker 0 matches) on libafputils,
  libavs, gamemdx. **The installed `modules/libafp-win64.dll` is now the original** (same sha1
  as `backup_20260915`), not the replacement runtime the research saw — no replacement binary
  exists on this machine, so "inert on the replacement" is shown by the fail-closed unit tests
  and non-libafp DLLs only.
