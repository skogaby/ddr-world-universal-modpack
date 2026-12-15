# Task: Lane Cover by Direct Drag (R94)

## Description
With `gameplay_lane_gestures` on, a vertical drag on a player's lane half keeps that player's
lane-cover edge under the finger every frame. Replaces Step 24's swipe-to-step; the two-finger
tap toggle, Quick Restart / Fail swipes and the training double-taps are unchanged.

## Background
Research H §B. The cover value is the player's option (+0x70 / +0x74 / +0x78; 0..100, both
0..50); `CoverActor::onReceiveMessage(0x1041, Δ)` adds Δ (negated for kind 1), clamps, writes
through the setter and re-places the layers at once — only while the cover is visible. Edges:
top `h·p/100`, bottom `h − h·p/100` (h = the layer height, 720). `CoverActor::onUpdate` is the
stock UP / DOWN sender (`node_send_message(this, 0x1041, ∓1, 0)`); nobody hooks it.

## Reference Documentation
**Required:**
- Design §2.14 R94; research H §B (anchors table)
- `.agents/summary/interfaces.md` (hook ownership)

## Technical Requirements
1. Pure `services/lane_cover_logic.rs`: kind, finger y → value (kind 2 = nearer edge), the
   two-message landing (clamp to 0, then the value; mirrored for kind 1), height fallback.
2. `signatures.rs`: AOB `cover_actor_update`; `derive_lane_cover` (RTTI vtable slot 6 = it;
   active / owner from its bytes; `node_send_message` from its 0x1041 send; kind / visible from
   slot 8; layer vectors from slot 5) → `lane_cover_layout()`.
3. `services::lane_cover`: the sole `CoverActor::onUpdate` detour (installed on request,
   panic-contained): after the original, publish per side (player index) kind / active /
   visible / height + a timestamp; apply that side's pending finger y (only when the value
   changes) through `node_send_message`.
4. Gameplay: drags requested only with the lane gestures on; a drag whose slop exit is more
   vertical than horizontal, on a side (swipe side rule) whose cover is shown, sets the finger
   target every Drag and clears it at the end; its follow-up Swipe is dropped. Up / Down swipes
   map to nothing. Router: the Swipe that follows a DragEnd is delivered.

## Dependencies
- Step 24 (lane gestures setting, two-finger toggle).

## Acceptance Criteria
1. **Edge under the finger** — Given SUDDEN+ shown, When a finger drags vertically on its half,
   Then the cover edge follows the finger's y each frame.
2. **Hidden cover** — Given the cover toggled off, Then a vertical drag does nothing.
3. **Swipes unchanged** — Given the lane gestures on, Then a horizontal swipe still restarts /
   fails and a double-tap still scrubs.
4. **Versus** — Each half drags its own side's cover; never the bot side.

## Metadata
- **Complexity**: High
- **Labels**: touch, gameplay, hooks, signatures
- **Required Skills**: Rust, RE
