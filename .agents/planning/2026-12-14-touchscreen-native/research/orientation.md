# Orientation

Blind-spot pass for the touchscreen-native mod. The mechanism-level research is
`docs/touchscreen_native_research.md` (cited below as **R§n**); this file
records what the maintainer's three constraints (every build, any touchscreen,
mouse too) add to it.

## What already exists and must be reused

| Piece | Where | Relevance |
|---|---|---|
| Window subclass + touch capture (press/release only, 16:9 mapping only) | `src/mods/smx_hardware/touch.rs` | Becomes the shared capture service; it also owns the SC_CLOSE / WM_CLOSE force-exit path (must move with it). R§7 |
| Delivery probe | `src/mods/smx_hardware/touch_probe.rs` | Temporary diagnostic; lives inside the SMX subclass |
| Ark-level menu / pinpad / card injection | `src/services/input_manager.rs` | Universal actuation seam, but its menu producer is single-slot and gated on SMX being active. R§8.1 |
| Topmost / aux overlay emitters | `src/services/overlay_draw/mod.rs` (`set_topmost_emitter`, `set_aux_anchor`) | Single-consumer today (the SMX overlay). R§10 |
| Present policy (16:9 / SD crop / SD letterbox) | `src/mods/custom_resolution/{plan,letterbox}.rs` | Needed for correct client→canvas mapping on non-16:9 output. R§6.1 |
| Scene ids + transitions | `src/services/scene_manager.rs`, `docs/ddr_world_scene_ids.md` | Scene allowlists, cancel-on-transition |
| Side attribution | `src/services/stage_records.rs` (`side_entered`), `multiplayer_bot::is_bot_side` | R§12 |
| Song-select anchors | `selectmusic_model_anchor`, `selectmusic_view_child_offset`, `options_scroll`, `custom_options` | Reuse rather than re-derive |
| RTTI vtable helper | `src/core/signatures.rs::find_vtable_by_rtti` | **Wrong for multiple-inheritance classes** (picks the first COL, a secondary base on every UI class, all 7 builds). R§11.2 |
| Scripted cabinet navigation | `scripts/game_nav/` (SpiceAPI) | Can press cabinet buttons and screenshot; **cannot click or touch** |
| Mod defaults | `src/mods/mod_trait.rs::DEFAULT_OFF_MODS` | `smx-hardware` is default-off |

## What the constraints change

### "Any touchscreen"

The capture layer cannot assume the device class. Four classes reach a Win32
window (R§2.1, R§7):

1. A real Windows touch digitizer (HID usage page 0x0D): `WM_POINTER` with
   `PT_TOUCH` on Win8+, `WM_TOUCH` when registered, promoted mouse messages
   tagged with the MI_WP signature. Multi-contact.
2. A frame in **mouse-emulation mode** (HID absolute mouse): plain mouse
   messages only, one contact, no signature — indistinguishable from a mouse.
   This may well be the SMX monitor (the maintainer says it acts as a mouse on
   the desktop; the probe will tell).
3. A pen (`PT_PEN`).
4. A real mouse or trackpad.

So every gesture must work **single-contact through the mouse path**, and
multi-contact is an enhancement. IR flutter can happen on any of these, so
debounce is per-device-class configuration, not SMX-specific code. Nothing in
the design hinges on which class the SMX monitor turns out to be.

### "Mouse too, for local MacBook testing"

Findings not in the research note:

- **The cursor is invisible.** The game registers its window class with
  `hCursor = 0` and calls `SetCursor(0)` in fullscreen setup
  (`decomp:src/gamemdx/me/Fw/me__fw.cpp`, `decomp:src/gamemdx/Game/render_system_init.cpp`).
  Clicking blind is not testable. A mod-drawn cursor is needed when the active
  source is a mouse.
- **The activating click.** Under CrossOver (windowed) the first click on an
  unfocused game window both focuses it and arrives as `WM_LBUTTONDOWN`. That
  click must not become a tap.
- **Mouse-only affordances come for free:** `WM_MOUSEWHEEL` (a MacBook
  trackpad's two-finger scroll arrives as wheel deltas, often below 120 per
  message) maps naturally onto list scrolling; right-click can mean "back".
  The game's window proc does not consume either, so we can claim them.
- **Hover exists for a mouse but not for touch.** Keeping behaviour identical
  across sources means not using hover for anything functional.
- **Automated testing gap.** `scripts/game_nav` can only press cabinet
  buttons. A test-only scripted-input source (e.g. a SpiceAPI-adjacent or
  file-driven "synthetic contact" channel) would let the dev loop drive taps
  and drags deterministically and screenshot the result.

### "Every supported build"

The 7-build sweep (R§11) shows the Component framework anchors, the selection
primitive, `send_key_event`, the song-select event bus, and the
`GridPanel`/`View` field offsets are stable everywhere. Gaps: 20250805 lacks
`LoginCard` (different entry flow), 20250805/20260224 lack the dan-entrance
panels, 20261124 removed `SelectMusicTerminateSequence`, and several screen
handlers (entry steps, result/game-over updates, BreakTime input) still need
per-build AOBs. Every controller must degrade to plain "tap = button press" or
to doing nothing when an anchor misses.

## Unknowns

| Unknown | Settled by | Blocks design? |
|---|---|---|
| SMX monitor's device class (touch digitizer vs mouse mode); triple delivery on real Windows; DPI | The probe | No: the capture handles every class; only defaults change |
| Whether actuating from the frame pump (mid layer-walk) is safe, or must move into an `InputEventDispatcher::onUpdate` detour | An early implementation spike | No: the design isolates actuation behind one scheduling seam |
| Component-rect fidelity at SD layouts | Live rect-outline overlay | No: per-screen controllers can fall back to AFP bounds |
| Wheel row pitch and pixel-follow drag behaviour | Live | No: the stepped drag ships first |
| Whether the replacement libafp runtime implements the bounds params identically | Live | Only for AFP-bounds screens; S1 fallback exists |

## Proposed sequence

Clarification first (the register in `idea-honing.md` is the long pole), with
no further research needed before design: the deep dive already covers the
mechanisms. The probe result and the first spike feed back into defaults and
the scheduling seam, not into the requirements.
