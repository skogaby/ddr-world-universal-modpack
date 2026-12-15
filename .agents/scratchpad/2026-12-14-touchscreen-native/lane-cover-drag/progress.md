# Progress: lane cover by direct drag (R94)
- [x] RE re-checked (decomp `CoverActor.cpp`, Ghidra 20260915): onUpdate / onReceiveMessage /
      onTerminate bodies; fields owner 0x88, kind 0x90, visible 0x99, active 0x9a, layer vectors
      0xc8 / 0xe8; `node_send_message(MessageNode*, int, void*, int)`.
- [x] TDD pure `services/lane_cover_logic.rs` (9 tests: finger y → value per kind, nearer edge
      for both covers, round trip through the edge formula, two-message landing from any value).
- [x] TDD `gameplay_logic`: drags requested with the lane gestures, `is_vertical`, `LaneDrags`
      (cover drag / swipe swallow / sides / bot), vertical swipes map to nothing (Step 24's
      CoverMove removed).
- [x] `signatures.rs`: AOB `cover_actor_update`; `derive_lane_cover` (RTTI vtable slots 5 / 6 / 8)
      → `lane_cover_layout()`; 7/7 builds.
- [x] `services::lane_cover`: sole `CoverActor::onUpdate` detour (installed on request);
      publishes per-player state, applies a finger target via two `0x1041` messages.
- [x] Router: the Swipe that follows its own DragEnd is delivered (else drag + swipe in one
      controller loses every swipe).
- [x] Live 2026-12-15 (SUDDEN+, single P1): layer height 720 read live; a vertical drag moved the
      cover value 18 → 58 frame by frame, the edge drawn at canvas ≈ 303 for value 58 (finger 306);
      two-finger tap hid / showed the cover; a drag while hidden did nothing; a horizontal drag
      still = Quick Restart (pinpad 1, in-place reset).
Status: Complete (uncommitted — maintainer commits manually)
