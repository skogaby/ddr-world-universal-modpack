# Touchscreen-Native DDR World — Deep-Dive Research

Research record for the question: **what would it take to make DDR World a
touchscreen-native game** — tap the game's own on-screen elements instead of
navigating to them with buttons, drag/flick the song wheel and every other
scrollable list, tap difficulties, filter chips, option rows, result tabs —
built into the modpack so **every supported `gamemdx` build** (20250805 →
20261124) benefits.

This note supersedes `docs/touchscreen_native_feasibility.md` (20260721,
disassembly-only, written before the decompilation existed). That note's
strategic conclusion ("feasible, incremental, no architectural cliff") stands;
many of its mechanism-level claims were wrong or unproven and are corrected in
§3. Its open questions 1–6 and 8 are now answered.

**Sources.** The maintainer's C++ decompilation of `gamemdx` 20260915
(`decomp:src/gamemdx/…`) and of the ark IO module (`decomp:src/arkmdx/…`);
Ghidra on `gamemdx` 20250805 / 20260915 / 20261124, `arkmdxbio2` 20260915 and
the original `libafp-win64.dll` (AFP 2.13.7t1); an offline byte/RTTI sweep over
seven `gamemdx` builds (20250805, 20260224, 20260721, 20260825, 20260915,
20261027, 20261124); an in-place parse of every `data/arc/bm2d/*.arc` UI
archive; Microsoft / spice2x / StepManiaX public documentation; and the
modpack's own sources and research notes. The per-area working notes, with
full evidence trails, are in
`.agents/scratchpad/2026-12-14-touchscreen-research/` (A–E, see Appendix B).

**Conventions.** Addresses are RVAs (file-relative to `0x180000000`), tagged
with their build: `0x49850 @20260915`. The decomp's addresses are 20260915
RVAs. Scene ids are canonical (`docs/ddr_world_scene_ids.md`). **VERIFIED** =
read in decomp source and/or disassembly; **SWEPT** = additionally confirmed by
byte/RTTI scan on all seven builds; **INFERENCE** = reasoned, not observed;
**LIVE** = needs a cabinet run to settle.

Nothing in this note has been cabinet-tested. It is a design-grade research
record, not a validated implementation.

---

## Table of Contents

0. [Verdict](#0-verdict)
1. [The problem, decomposed](#1-problem)
2. [Hardware & platform reality](#2-hardware)
3. [Corrections to the 20260721 feasibility note](#3-corrections)
4. [The game's input architecture](#4-input)
5. [The `sequence::Component` UI framework](#5-component)
6. [Spatial mapping: from a touch point to a UI element](#6-spatial)
7. [Touch capture and gesture recognition](#7-capture)
8. [Actuation: making the game respond](#8-actuation)
9. [Per-screen design](#9-screens)
10. [Touch feedback rendering](#10-feedback)
11. [Cross-version support](#11-cross-version)
12. [Safety, integrity and security](#12-safety)
13. [Proposed modpack architecture](#13-architecture)
14. [Phasing and effort](#14-phasing)
15. [Validation plan](#15-validation)
16. [Open questions / live-verification tasks](#16-open)
17. [Appendix A — key addresses](#17-addresses)
18. [Appendix B — working notes](#18-working-notes)

---

## 0. Verdict <a name="0-verdict"></a>

**Feasible, and substantially cheaper and lower-risk than the 20260721 note
estimated.** The decomp turned three of the old note's "hoped-for" mechanisms
into verified, build-stable facts and killed two dead ends:

1. **The game already knows where everything is.** Every `sequence::Component`
   is a rectangle in the logical 1280×720 canvas — local position `+0x88/+0x90`,
   size `+0xa0/+0xa8`, parent `+0x60`, children `+0x68`, "enabled and on screen
   last frame" `+0xb9` — and every visual component places its Flash clip at
   exactly that rect each frame. Song cards, folder cards, filter chips, option
   rows, mode-select panels, login cards, result windows: all hit-testable by a
   plain tree walk with **no AFP involvement**. The three primitives
   (`world_pos`, `in_view`, `update_visibility`) have AOBs that are unique on all
   seven builds and embed the field offsets (§5.2, §11). SWEPT.
2. **The game already has a "select element i" primitive.**
   `CandidatePicker::find_nearest_valid(grid, i)` is what the game itself calls
   to restore the wheel cursor after every relayout. It runs the game's own
   deselect/select callbacks (current song, preview, info panel, hover art).
   Derivable on all seven builds as the 5th direct call of `GridPanel::onUpdate`
   (§8.3). SWEPT. This is tap-to-select for every list/grid in the game.
3. **The game already synthesizes input events** (`send_key_event`, its own
   auto-repeat path) and has a **dry-run probe** ("would anything accept key k
   right now?") used by the song-select ten-key legend (§5.5). Unique body AOB
   on all seven builds. SWEPT.
4. **Every screen reads one input bus** (`pads_poll` → `PadClock`), which the
   modpack already injects into at the ark level (SMX menu override words,
   pinpad pulses, card scans). So "synthesized button" actuation reaches every
   screen — including the operator menu — with no new game hooks (§4, §8.1).
5. **Dead ends, now closed:** the AFP mouse pipeline can never self-actuate (0
   button characters and 0 mouse handlers in 3,365 UI movies; §6.5), and
   `InputEvent` carries no coordinates (§4.3). The ark touch device is only
   reachable from the operator menu (§2.3).

**What remains genuinely new work:** a proper multi-contact capture layer with
move/cancel and correct letterbox/crop mapping (the SMX capture code is
press/release-only and maps 4:3 wrong; §7), a scene-aware router with
per-screen controllers (§13), a bespoke drag/fling controller for the wheel
(§9.1), AFP-bounds tables for the screens that are not Component-based (§6.4),
and per-screen gating for modality, timers, money and side attribution (§12).

**Scope estimate:** ~2–3 months of focused work for the whole game, shippable
incrementally; the first useful slice (tap-to-advance on the linear flow + tap
a visible song + tap to decide) is ~2–3 weeks including the shared
infrastructure (§14). The largest single item is still the song wheel's drag
gesture.

---

## 1. The problem, decomposed <a name="1-problem"></a>

Touch-native UI is four independent sub-problems:

| # | Sub-problem | Status |
|---|---|---|
| 1 | **Capture** — get per-contact down/move/up/cancel into the process, in canvas coordinates | Partially built (`smx_hardware/touch.rs`: press/release only, 16:9 mapping only). Needs a rewrite into a shared service (§7). |
| 2 | **Spatial mapping** — "which element is under this point?" | Solved in principle by the Component rect tree (§6.3) + AFP bounds-by-name for non-Component screens (§6.4). |
| 3 | **Actuation** — make the game respond *as if* the player navigated to and activated the element | Three verified mechanisms: synthesized buttons via ark (§8.1), component-level synthetic events (§8.2), semantic primitives (`find_nearest_valid`, the song-select event bus, `step_difficulty_sides`, `result_window_actor_move_index`; §8.3). |
| 4 | **Feedback** — the UI visibly reacts | Mostly free: actuation moves the game's own cursor/focus, which animates itself. Mod-drawn ripples/press highlights via `overlay_draw` (§10). |

The SMX touch overlay (`smx-hardware`) solves 1+3+4 by bypassing 2 (it draws its
own buttons). Touch-native means solving 2 against the game's own layout and
upgrading 3 from "button presses" to "semantic actions" wherever the
interaction demands it (jump to a distant card, drag a list).

---

## 2. Hardware & platform reality <a name="2-hardware"></a>

### 2.1 Where a touchscreen actually exists

| Setup | Touch hardware | Delivery | Notes |
|---|---|---|---|
| **StepManiaX cabinet** (43″ Compact / 55″ Standard / 65″ Deluxe) | The **main game display** is an IR-frame touchscreen | Real Windows: `WM_POINTER*` (Win8+) / `WM_TOUCH` (Win7) / promoted mouse | The primary target. One logical pixel ≈ 0.74 mm (43″) … 1.12 mm (65″). IR frames flutter on press (beam plane above the glass) and produce ghost second contacts. |
| Stock DDR cabinet (Gold / White / SD) | **None** | — | Touch-native is not meaningful here; the feature must be inert. |
| Home / dev touch monitor (Windows) | Capacitive, multi-touch | `WM_POINTER*` | Secondary target; the easiest test rig. |
| CrossOver / Wine on macOS | Trackpad / mouse only | **Mouse messages only, single contact** (cabinet-observed, `docs/smx_hardware_research.md` §4) | The dev loop. Gesture code must work single-contact. |
| Proton / Linux Wine | X11/Wayland touch | Recent Wine synthesizes `WM_POINTER`/`WM_TOUCH` | Keep the mouse fallback. |

### 2.2 The game has no pointer input at all (VERIFIED)

- `gamemdx` 20260915 / 20261124 import 37 USER32 functions and **none** read a
  pointer (no `GetCursorPos`, `ScreenToClient`, `RegisterTouchWindow`,
  `GetTouchInputInfo`, `GetPointer*`, raw input). No dynamic resolution either
  (strings absent).
- The game's window procedure `window_proc` (`0x2459a0 @20260915`,
  `decomp:src/gamemdx/me/Fw/me__fw.cpp`) **returns 0** for `WM_MOUSEMOVE` and
  `WM_[LR]BUTTON*`, and has no `WM_TOUCH`/`WM_POINTER`/`WM_GESTURE` case. The
  DirectInput8 system mouse is created and never consumed.
- `gamemdx` does not import libafp ordinals 12/13
  (`afp_layer_set_mouse_status` / `_wheel`).
- The window chain today is: modpack subclass (`smx_hardware/touch.rs`) →
  spice2x ImGui hook → `me::hid::impl::Notifier_` hook (HID hot-plug) →
  `window_proc_forward` → `window_proc`.

So **all** touch handling is ours; there is no stock behavior to preserve or
conflict with, other than spice2x's own overlay (§7.5).

### 2.3 The ark touch subsystem is operator-menu-only (VERIFIED)

`DefaultArkCoreIO::touch` (`0x9d10 @arkmdxbio2_20260915`, core-IO vtable
`+0x260`) returns `pSubIOTouch_` (`this+0x88`, null on MDX). Its six indirect
call sites are all operator test-mode / calibration code (TOUCHPANEL CHECK,
`CalibrationTouch`, the test-settings "touchpanelCheck" branch). The operator
menu framework is natively touch-first: five on-screen touch-button sprites
(`buttonUp/Down/Left/Right/Enter`, percent positions from
`common/testButton/testButton*/positionX|Y`), an on-screen TenKey page
(`ArkTestModePage::virtual_45`, `0x524a0`) that calls `getTouchPanel()->isTouched`,
and "TOUCH U/D = SELECT ITEM" hints that `gamemdx` rewrites to button hints
(`0x2e0e38 @20260915`). A fake ark touch device could light the operator menu
up natively; nothing in the game flow would notice it.

---

## 3. Corrections to the 20260721 feasibility note <a name="3-corrections"></a>

| Feasibility-note claim | Reality (20260915 decomp + 7-build sweep) |
|---|---|
| `InputEvent +0x20/+0x24/+0x28` "tempting to read as x/y/flag" | `InputEvent = { std::set<int> keys @0; int player_side @0x20; int consumed @0x24; bool is_pressed @0x28 }` (0x30 B). **No coordinates.** |
| The event carries a "response-arbitration map" with priority "slots 0, 1, 2" | There is no response map. `input_event_fire_on_key(ev, key, fn)` fires the **first** matching handler in traversal order and marks the event consumed. The "slots 0, 1, 2" were **key codes** (START, LEFT, RIGHT). |
| Dispatcher "initial delay 500 ms, repeat 200 ms" | 500 ms = START **long-press** threshold; 200 ms = default hold threshold after which other keys auto-repeat; repeat interval = per-player `InputLock` 0.2 s. START's "press" fires **on release** on dispatcher screens. |
| VirtualButton `+0xF8` = action callback, `+0xD8` = enable predicate | Those offsets were read relative to the `+0x28` ISelectable sub-object. Real layout: enabled predicate `+0xe8`, **hover** callback `+0x108` (what "+0xF8" pointed at), **action** `onInput` `+0x128`. The two 20260721 vtables were swapped. |
| VirtualButton "the smoking gun" general touch abstraction; width/height "may exist for the touch builds" | VirtualButtons exist in only four places (filter return / deselect-all / per-group reset, dan entrance ×3, stage skip ×2). Their 10×10 is the generic Component size used for grid **layout/navigation**; their visuals are separate hand-placed clips. Not a general touch layer. The general layer is the **Component rect** (which the old note didn't know existed). |
| Song wheel = `music_card_scroll_root` / `scroll_usr` scroll child | In World the wheel is a C++ `GridPanel` of `MusicCard` Components (3 columns, vertical, eased follow-target offset). `music_card_scroll_root`/`scroll_usr` is only the scroll **bar**. |
| Song select is "the wheel responds to MENU LEFT/RIGHT" | Cards are a 3-wide grid: LEFT/RIGHT step ±1 selectable child, UP/DOWN move a row (nearest column). |
| Use the libafp hit-test as "the long-term backbone" | Correct and version-matched, but internal (non-exported), needs three derivations, and the dev cabinet's active `libafp-win64.dll` is a different 1.8 MB runtime that doesn't contain it. **Demoted to a debug inspector**; the Component tree + exported AFP bounds getters are the backbone (§6). |
| Scene table: Title 14, Mode select 20, Caution 21 … "Stage indicator 27, Gameplay 28" | Mostly right; additionally Language select is **42**, e-amusement entry **19**, dan break time **40**, and **`SelectMusicSequence` also runs at canonical 47 and 49** — controllers must key on the sequence class, not on scene 25 alone. |
| `docs/input_system_research.md`: `PadClock` blocks 0/1 = "P1 left/right (doubles)" | Blocks 0/1 = live P1/P2; 2/3 (+0x930/+0xdc8) = committed P1/P2. |
| `bm2d_api::mc_get_param` comments: `0x1008` = size, `0x1015/0x1016` = X/Y | `0x1008` = global position; `0x1015/0x1016` = width/height (§6.4). |

---

## 4. The game's input architecture <a name="4-input"></a>

### 4.1 Per-frame order (VERIFIED, `Application::v5` `0x3070 @20260915`)

```
pump_messages            PeekMessage → DispatchMessage → (our WndProc subclass) → game window_proc
FRAME_STEP 0x72a         hid sweep; refresh_input_masks(); refresh_ready();
                         pads_poll()                 ← ark exports → PadClock (THE game read)
FRAME_STEP 0x72f         status_texts_step()         (lights, arkMDXUpdate)
FRAME_STEP 0x73c         root->sendMessage(0x102); task_update_tree(root)
                         ← sequences, actors, Components run here;
                           InputEventDispatcher::onUpdate emits InputEvents
FRAME_STEP 0x749         11-layer walk → layer->v4() ← overlay_draw's layer-dispatcher detour
                           → widget_renderer::dispatch_frame → input_manager::poll()   (MODPACK)
FRAME_STEP 0x769         arkMDXDraw …
```

Consequence: the modpack's frame pump runs **after** the game consumed this
frame's input and **after** Components updated their positions. Rects read
there are fresh; anything injected there is seen on the next frame (~1 frame
latency — irrelevant for menus).

### 4.2 `pads_poll` and the key-code space (VERIFIED, SWEPT layout)

`pads_poll` (`0x23820 @20260915`, `decomp:src/gamemdx/Game/arrow_renderer_draw.cpp`)
calls the ark exports every frame and fills `pad_states` (a `PadClock*`,
`0x6f2cf0 @20260915`): per player a `PlayerPad { hold +0, trg +4, rep +8,
rel +0xc, PadButton btn[29] +0x10 }`, live blocks at `+0`/`+0x498`, committed
blocks at `+0x930`/`+0xdc8` (byte-identical layout on 20250805 / 20260915 /
20261124).

| Bit = InputEvent key | Source | Meaning |
|---|---|---|
| 0 | `arkMDXGetStart` | START |
| 1 / 2 / 3 / 4 | `arkMDXGetLeft/Right/Up/Down` | menu LEFT / RIGHT / UP / DOWN |
| 5..8 | `arkMDXGetPanel*` | foot panels L/D/U/R — **never** dispatched as InputEvents |
| 9..18 | `arkMDXGet10Key` keys[0..9] | ten-key 0–9 |
| 19 / 20 | keys[10] / keys[11] | ten-key "00" / "." |
| 21..25 | mirrors of R/L/START/U/D | gameplay hi-speed (21/22), lane cover (23/24/25); 24/25 have fast repeat |
| 26 / 27 | `pad_states_commit` | synthetic: credit change w/o credit; START-that-can-begin-a-game — **never synthesize** |
| 28 | `arkGetIOEAmusementHold` | card on reader — only via `request_card_scan` |

- `pad_button_update` derives edges itself; repeat is **frame-counted**
  (defaults 20 / 30 / then every 2 frames; 24/25: 10 / 11 / 1).
- `pad_states_commit` settles opposites: if LEFT+RIGHT (or UP+DOWN) are both
  held, the earlier-pressed loses trg/rep. **Never assert opposites together.**
- `input_manager`'s slot order (Start, Up, Down, Left, Right) and digest masks
  (Start 0x01, Left 0x02, Right 0x04, Up 0x08, Down 0x10) differ from the game
  order — map explicitly.

### 4.3 `sequence::InputEventDispatcher` (VERIFIED, SWEPT vtable)

Only three sequences own one: song select (`selectmusic::View`), mode select
(`entry::SelectStyleSequence`) and dan break time (`dance::BreakTimeSequence`).
Each frame (`onUpdate`, primary vtable slot 7, `0x4d1d0 @20260915`), per
enabled player (`player_enabled[p] +0xe8`, master `enabled +0xc0`), it reads
the **committed hold bits** via `update_pad_hold_times` and emits **at most one
event class per player per frame**, in priority order:

1. `code+0x80` — long press ended (long-press-enabled keys only: START)
2. **chord** — `{i, j}` (two keys of 0..4: one fresh while the other is held)
3. `code+0x40` — long press began (START ≥ 500 ms; others ≥ 200 ms)
4. `code` — press (rising edge) for keys without long-press semantics
5. START: `code+0x20` on release, plus `code` on release **if it was not a long press**
6. auto-repeat of `code` while held past the threshold, throttled by the
   per-player `InputLock` (0.2 s)

Group 2 (ten-key 9..19) runs the same classes without chords, only while that
player's `InputLock` is unlocked. Sequences rewrite events into **virtual
codes**: song select `{1,2}`→`0x0f`, `{3,4}`→`0x10`, long START→`0x12`;
BreakTime `{3,4}`→`0x10`, long START→`0x12`.

**Implication for synthesized START on dispatcher screens:** it must be a press
**and** a release, held < 500 ms.

### 4.4 Propagation and arbitration (VERIFIED)

`InputEvent`s travel **innermost-first along the focus path**; the first
`input_event_fire_on_key` match consumes them. In song select: dispatcher →
`View::handleInput` → `SidePanel` → `shown_widget` (only the *shown* panel) →
View fallbacks. `GridPanel::handleInput` forwards to the **selected child
first**, then registers its own UP/DOWN/LEFT/RIGHT movers. Panels ignore input
while their "ready" latch is clear (MusicPanel `+0x129` for 1 s after a
relayout, FolderPanel `+0xd0`, FilterPanel `+0x110`, OptionPanel `+0xc0`,
DifficultyPanel `+0x2e0`) — the game's own "busy" swallow. `InputLock` is a
time throttle, not a focus/modality mechanism; modality is "only
`shown_widget` gets events" plus `open_widget` (`View +0x3c0`) for overlays.

### 4.5 The two repeat models (VERIFIED)

| Screens | Model | Cadence |
|---|---|---|
| Actor-poll screens (entry, payment, results tabs, name keyboard…) | `PadClock` `rep` bits | frame-counted: ~333 ms, ~167 ms, then every ~33 ms at 60 fps (faster at higher fps) |
| Dispatcher screens (song select, mode select, break time) | `InputEventDispatcher` | 200 ms hold threshold, then one step per `InputLock` 0.2 s (song select's dispatcher is updated twice per frame, so effectively ~0.1 s — INFERENCE, LIVE) |

---

## 5. The `sequence::Component` UI framework <a name="5-component"></a>

### 5.1 Layout (sizeof 0xC0; VERIFIED ctor `0x3d850 @20260915`; offsets SWEPT via AOBs)

| Off | Field |
|---|---|
| +0x00 | primary vftable (ITag base) |
| +0x08 | `std::set<size_t>` tags (FNV-1a hashes: `"Reset"`, `"System"`, …) |
| +0x28 | ISelectable sub-vftable (slot 0 `isSelectable()`, slot 1 `select(bool)`) |
| +0x30 / +0x31 | `selected` / `muted` |
| +0x38 | `std::string` name (e.g. `"main_solo"`) |
| +0x60 | parent |
| +0x68 | `std::vector<Component*>` children |
| **+0x88 / +0x90 / +0x98** | **local position x / y / z** (doubles, relative to parent; the decomp header mislabels these) |
| **+0xa0 / +0xa8** | **size w / h** (the decomp header calls this `pos`) |
| +0xb8 | own enabled flag (effective = AND up the parent chain, `chain_flag`) |
| **+0xb9** | **`last_visible`** = effectively enabled ∧ `in_view()` as of the last update |
| +0xba | initialized latch |

Primary vtable slots (identical indices on all seven builds): 0 `onTagsChanged`,
1 dtor, 2 `setActive(bool)`, 3 `rebuildLayers(bool visible)` (visual
components create/release their AFP clips here), **4 `handleInput(InputEvent&)`**,
**5 `update()` = `update_visibility`** (shared by ~70 classes), 6 `OnStart()`,
**7 `onUpdate()`**, 8/9 BaseButton `createLayer`/`releaseWidgets`.

The owner calls the root's slot 5 once per frame; `update_visibility` recurses
into every child, calls slot 7 for effectively-enabled nodes, and flips slot 3
when visibility changes. 94 Component-derived classes on 20260721+ (88 on
20250805), spanning `sequence`, `entry` (StylePanel, LoginCard),
`selectmusic` (~45 classes) and `result` (tabs and windows).

### 5.2 Geometry is real and drawn (VERIFIED, SWEPT)

- **Rect** = `[world_pos(), world_pos() + size]` in canvas pixels, where
  `world_pos()` (`0x467a0 @20260915`) sums `+0x88/+0x90/+0x98` up the `+0x60`
  chain. This is precisely the framework's own `in_view()` (`0x46a90`) test,
  against `view_size` = (1280.0, 720.0) widened 20% per side.
- **It's live:** `GridPanel::onUpdate` re-runs `layout_items` and adds its
  eased scroll offset to every child's `+0x88/+0x90` every frame, so card rects
  follow the animated scroll.
- **It's what's drawn:** `BaseButton`, `MusicCard`, `StylePanel`,
  `FolderCard`, `FunctionMenuCard`, option rows, `ScrollBar`, the result
  `WindowActor` etc. place their clip at `world_pos` (+ `size/2` for
  centred clips) via `afp_layer_set_position` each frame.
- **Exceptions:** `VirtualButton` / `VirtualSelectBox` are invisible
  navigation nodes (rect is logical layout); `DifficultyPanel`'s five slots are
  drawn inside one AFP layer (no per-slot Component); small-screen layouts
  (`screen_state_query` 0/1) scale some *root movies* (`select_mode_root` 0.75
  at (160,90), `title_root` 0.8 at (127,71)) independently of the Component
  rects — LIVE-verify on an SD configuration.

### 5.3 Selection model (VERIFIED)

`GridPanel` (0x240 B; layout SWEPT): `use_y_axis +0xc0`, `columns +0xc4`,
spacing `+0xd0`, margin `+0xe8`, follow-target `+0xe8/+0xf0` (target),
`follow +0x100`, `rate +0x120` (0.75), `wrap +0x12c`, `scroll offset
+0x150/+0x158`, **`cur_index +0x168`**, `prev_index +0x16c`, dirty `+0x170`,
movers `+0x178/+0x198/+0x1b8/+0x1d8` (keys 3/4/1/2), current child `+0x200`,
scroll range `+0x220`.

Moving the selection always ends in `update_selection` (`0x4b840`):
ring-wrap compensation → `old->setSelected(false)` → `new->setSelected(true)`
→ `prev_index = index`. The `select(bool)` callbacks carry the side effects
(MusicCard: `set_current_song`, levels, preview event 7, clip labels;
VirtualButton: hover art; StylePanel: style + bottom clips + voice).
**Never write `cur_index` directly** — it skips deselect/select and the wrap
fix, and `GridPanel::onUpdate`'s dirty path only `selectQuietly()`s the new
child without deselecting the old one.

### 5.4 Activation (VERIFIED)

"Activate" = deliver key 0 (START) to the selected child, normally by sending it
to the owning panel (GridPanel forwards to the selected child first):
`Button` → `callback +0xf8`; `VirtualButton` → play `se +0xc0`, then
`onInput +0x128`; `MusicCard` → `music_card_decide_label`; `FolderCard` →
event 0xa or arm `FolderFrame` confirm; `OptionTab` → next tab.

### 5.5 Synthetic events are a supported in-engine pattern (VERIFIED, SWEPT)

| Site @20260915 | Use |
|---|---|
| `send_key_event({target, key, player})` `0x4e640` | builds a pressed one-key event on the game heap, calls `target->vtbl[4]`, frees it — the dispatcher's own auto-repeat path. Unique body AOB at `+0x24` on all seven builds. |
| `KeySet::KeySet(key, player)` `0x4cbb0` | out-of-line `InputEvent` ctor; used by `EAmEntryWindowActor` (login cards), `ResultSequence` (result windows) |
| `TotalResultSequence` `0xca1d0`, FilterPanel `reset_tagged_children` `0x136a40` | hand-built events to specific components |
| TenkeyPanel `send_key_to_grandparent` `0x1a5d20` | **dry-run probe**: `is_pressed=false` event; `consumed>0` ⇒ "something would accept this key now" (drives the ten-key legend's lit/unlit state) |

Allocator rule: the event's `std::set` nodes belong to the **game CRT heap**.
Use `send_key_event` (allocator-correct by construction); if a custom event is
ever needed (chord, dry-run), build the VC10 tree with `game_malloc` and free
with the game's `free` (`.agents/steering/rust-hooking.md`).

---

## 6. Spatial mapping: from a touch point to a UI element <a name="6-spatial"></a>

### 6.1 One coordinate space (VERIFIED)

All game UI lives on the **logical 1280×720 canvas**: Component space,
AFP layer root matrices, BM2D group rects, the command-list 2D context records,
and the modpack's own `overlay_draw`. Custom resolution never changes it
(`src/mods/custom_resolution/logical_screen.rs`). The whole problem reduces to
**client pixels → canvas**, a function of the present policy:

| Present policy | canvas from client `(cx, cy)` in a `W×H` client |
|---|---|
| 16:9 (stock HD, every 16:9 custom plan) | `x = cx·1280/W`, `y = cy·720/H` |
| 4:3 `Sd(Crop)` (mode 1 — **also stock SD-cabinet behavior**, re-selected every scene) | `x = 160 + cx·960/W`, `y = cy·720/H` |
| 4:3 `Sd(Letterbox)` (mode 0, width fit; also what the TEST menu requests) | `s = W/1280`, `bar = (H − 720·s)/2`, `x = cx/s`, `y = (cy − bar)/s`; reject `y ∉ [0,720)` |

Plus the fullscreen quirk already solved in `touch.rs::client_to_model` (map
via the monitor rect). **Gap:** `client_to_model` implements only the 16:9 row.
`custom_resolution::letterbox` must publish the effective mode it passes to the
engine (one atomic per call) and the machine type for the stock-SD case.

### 6.2 Four spatial sources

| # | Source | Fidelity | Robustness | Use for |
|---|---|---|---|---|
| S1 | Static rect tables (per screen, 1280×720) | Low | Highest (no game reads) | "Tap anywhere" screens; degrade path |
| **S2** | **Live Component rects** (§5.2) | Highest; semantic (the node *is* the card/button/row) | High: 3 AOBs unique ×7 builds, offsets embedded | Every Component screen — the **primary backbone** |
| **S3b** | **AFP bounds by name, exports only** (§6.4) | High (authored timelines, in/out animations) | High: exports by name; names are authored data | Sub-elements inside one clip (difficulty slots, ten-key legend, tab headers) and Actor/AFP-only screens (entry bodies, payment, language, results windows) |
| S3a | libafp internal point hit-test (§6.6) | Highest geometric (z, masks, triangles) | Low: non-exported, 3 derivations, original libafp only | Opt-in **debug inspector** to author S3b name tables |

### 6.3 S2 — the Component hit-test

```
hit(node, p):
    if !chain_flag(node) or !node.last_visible(+0xb9): return None   // skip hidden subtrees
    for child in node.children (+0x68) reversed:                       // later children assumed on top (INFERENCE)
        if h = hit(child, p): return h
    r = [world_pos(node), world_pos(node) + size(node)]
    return node if p ∈ r and node is a classified target else None
```

- Classify nodes by **primary vtable** (RTTI-resolved table: MusicCard,
  FolderCard, FilterButton, FilterCategoryButton, OptionElement<T>, StylePanel,
  LoginCard, TabHeader, …) and/or `name +0x38` / tags.
- Read on the game thread from the frame pump (positions are post-update; §4.1).
- z across overlapping panels: prefer the subtree of View's `shown_widget`
  (`+0x3d0`) / `open_widget` (`+0x3c0`); this is also the modality rule (§8.4).
- Roots: song select = `View` (`SelectMusicSequence +0xb8` on ≥20260421, `+0x90`
  on ≤20260324 — the modpack already derives this as
  `selectmusic_view_child_offset`); mode select = `SelectStyleSequence +0x228`
  root grid; result = `ResultSequence +0x498` window actors (`WindowActor +0x78`
  tab GridPanel); entry = `EAmEntryWindowActor +0x1a8` login-card grid. A
  build-independent alternative: RTTI-guided pointer scan of the sequence object
  for a field whose `*vptr` is View's / GridPanel's primary vtable, with
  `memory::is_readable` guards.

### 6.4 S3b — AFP bounds by name (VERIFIED, libafp 2.13.7t1)

`afp_mc_get_param(mc, param, out)` is exported (ordinal 115, `gamemdx` imports
it) and self-contained (it sets and restores libafp's current layer itself).

| Param | Out | Meaning |
|---|---|---|
| `0x1000` | f32[2] | local translation |
| `0x1007` | u8 | `_visible` |
| `0x1008` | f32[2] | **global** position (not "size") |
| `0x100F` | f32[6] `a,b,c,d,tx,ty` | **global matrix**, including the layer root/placement matrix ⇒ canvas pixels |
| `0x1015` / `0x1016` | f32 | width / height in parent space (not "X/Y") |
| `0x1017` | f32[4] `l,r,t,b` | bounds in parent space |
| `0x1025` | f32[4] `l,r,t,b` | **own-space bounds** (union of children) |
| `0x1033` | f32[16] | 4×4 incl. 3D |

**Canvas quad of a named element** = the four corners of `0x1025` transformed
by `0x100F`; its AABB is the hit rect. Find the clip with
`afp_layer_mc_refer(layer, "x_usr")` (ordinal 103) on the owning layer (the
Component's own `BM2D::CLayer`, or a content-based search via
`bm2d_api::find_wrapper_by_children`). `gamemdx` itself reads `0x1025` in every
result window and `0x1008` in `league_status_build` / `LifeGaugeActor`, so the
getters are battle-tested. Visibility gating: Component `+0xb9`, layer
`afp_layer_get_info` attribute bits (`1` visible, `0x1000` hidden), clip
`0x1007`; alpha-faded clips still report bounds (read `0x100A` global colour
if a screen fades instead of hiding).

**Naming convention:** every clip the C++ addresses by name ends in `_usr`
(`difficulty%dp_usr/dif%02d_usr`, `side_%dp_usr/tenkey%dp_usr/tenkey%s_usr`,
`keyboard_usr/key%s_usr`, `region%02d_usr`, `tab_%dp_usr`, `window_%dp_usr`,
`btn_yes_no_usr`, …). These are the natural, build-stable keys for S3b tables
(all checked strings exist in 20250805, 20260915 and 20261124, except the newer
login-option bodies).

### 6.5 The authored UI movies cannot self-actuate (VERIFIED, exhaustive)

In-place parse of every `$DDR_WORLD_INSTALL/data/arc/bm2d/*.arc` (bemaniutils
AFP parser, nothing extracted): 504 arcs, 3,365 movies (26 movies + 1 IFS
unparsed). **0** `AP2_DEFINE_BUTTON` tags; **0** mouse/press/release/roll
clip-event triggers (all 51,242 are `ON_LOAD`); **0** occurrences of
`onPress`/`onRelease`/`onRollOver`/`onMouse*`/`hitTest`/`_xmouse`/`startDrag`/…
in any string table. Feeding `afp_layer_set_mouse_status` would do nothing.

### 6.6 S3a — the libafp hit-tester (VERIFIED; debug-only)

In the original Konami `libafp-win64.dll` (2.13.7t1): topmost walker
`0x1bf10` (unique AOB, 0xD0 before the `afp_layer_set_mouse_status` export),
current-layer global via its RIP disp32 (`0x245028`), recursive hit-test
`0xf06c0` via `E8 rel32` at walker+0x82: `node* HIT(node*, int x, int y,
node* exclude, u32 flags, list* out)`, integer **canvas** pixels,
triangle-accurate (not alpha-accurate), returns the deepest MovieClip; names via
`node+0x70` when `node+0x30 & 0x4000000`, parent `node+0x50`. No locks; game
thread only; never from inside a libafp callback; caller must save/restore the
current-layer global.

**Caveat:** the dev cabinet's *active* `modules/libafp-win64.dll` is a different
1,843,200-byte runtime (also reporting 2.13.7t1) that lacks the walker; the
Konami original sits in `modules/backup*`. Anything libafp-internal must
degrade cleanly; exports are the only surface guaranteed on both runtimes (and
the replacement must implement params `0x1025/0x100F` identically — LIVE).

---

## 7. Touch capture and gesture recognition <a name="7-capture"></a>

### 7.1 What exists (`src/mods/smx_hardware/touch.rs`, VERIFIED)

Robust window discovery (largest visible client in-process, `GW_OWNER` walk
past spice2x's `D3DProxyWindow`, conhost blocklist), a panic-contained
`SetWindowLongPtrW` subclass, `RegisterTouchWindow`, three delivery paths
(WM_TOUCH consumed; WM_POINTERDOWN/UP and WM_LBUTTON* observed and forwarded),
release-by-contact, per-button IR debounce (150 ms), and ownership of the
SC_CLOSE/WM_CLOSE → transport shutdown → `TerminateProcess` path.

### 7.2 Gaps a gesture layer must close

1. **No move tracking** (WM_POINTERUPDATE, `TOUCHEVENTF_MOVE`, WM_MOUSEMOVE all
   ignored) and no cancel events (capture loss, `POINTER_FLAG_CANCELED`).
2. **Contacts are recorded only if the down hit an overlay button.**
3. **Triple delivery on real Windows (INFERENCE, LIVE):** forwarded
   WM_POINTER → promoted WM_TOUCH (registered) → promoted WM_LBUTTON (tagged
   `GetMessageExtraInfo() & 0xFFFFFF00 == 0xFF515700`). One finger can become
   three contacts — harmless for buttons, fatal for gestures.
4. **4:3 present modes are mis-mapped** (§6.1).
5. Contact-id namespaces collide (pointer id / touch `dwID` / mouse `u32::MAX`).
6. DPI virtualization on scaled displays (LIVE).

### 7.3 Proposed capture (one canonical source per boot)

- **Win8+:** handle `WM_POINTER*` fully for `PT_TOUCH`/`PT_PEN` and return 0 (no
  promotion); do **not** `RegisterTouchWindow`. Resolve pointer APIs with
  `GetProcAddress` (Win7 build must still load; the `windows` crate here lacks
  `Win32_UI_Input_Pointer`).
- **Win7 build:** `RegisterTouchWindow(TWF_WANTPALM)`, WM_TOUCH incl. MOVE.
- **Mouse:** accept only messages *without* the MI_WP signature (CrossOver,
  desktop dev); `SetCapture` on down / `ReleaseCapture` on up;
  WM_CAPTURECHANGED / WM_CANCELMODE = cancel.
- Disable press-and-hold/flicks/visuals: answer
  `WM_TABLET_QUERYSYSTEMGESTURESTATUS` with the `TABLET_DISABLE_*` flags and
  call `SetWindowFeedbackSetting(… FEEDBACK_TOUCH_* …, FALSE)` once.
- Edge swipes cannot be disabled per window — operator README item
  (`AllowEdgeSwipe=0` policy / kiosk mode).
- Output: `RawEvent{source, id, Down|Move|Up|Cancel, client_px, qpc_ts}` into a
  bounded queue (drop oldest *Move*, never Up/Cancel); the WndProc does nothing
  else. Keep owning the close path.

### 7.4 Gesture recognizer (pure, harness-testable)

Thresholds in logical canvas pixels, tuned for a 55″ IR frame (INFERENCE —
tune on hardware):

| Parameter | Value |
|---|---|
| Tap slop | 20 px (≈19 mm @ 55″) |
| Drag start | cross slop; emit deltas from the crossing point (no jump) |
| Axis lock | opt-in per controller; lock when `|major| > 2·|minor|` |
| Fling | release velocity over last 80–100 ms ≥ 800 px/s; cap 6000 px/s |
| Long press | 500 ms within slop (matches the game's START long press) |
| Double tap | **not supported** (adds latency; no DDR action needs it) |
| Lift grace (IR debounce) | 150 ms default (existing `touch_debounce_ms`), 0 for mouse |

**Debounce moves from button level to contact level:** an Up is provisional; a
Down within `grace_ms` and 40 px of it re-attaches to the same contact (the
flutter becomes one continuous contact and the move stream continues). Taps
are emitted when the grace expires (~150 ms extra tap latency on IR frames —
fine for menus; drags and long presses are unaffected).

**Contact policy:** hover is impossible (every highlight is the game's own
cursor moving on tap); primary contact only, except one primary per screen half
in versus scenes; **cancel all gestures on every scene transition**, mod-menu
open, capture loss and GAMEPLAY entry; a contact that started in one scene
never acts in another; points in letterbox bars / crop margins are rejected
as tap targets (drags continue, clamped).

### 7.5 spice2x interplay

spice2x attaches its touch stack only to touch titles (none for DDR — confirm
via `log.txt`, LIVE). Its ImGui overlay hooks the game window for mouse input;
our later subclass sits in front of it, so the touch router must stand down
while the spice overlay is open (no public query exists — heuristic or operator
note; §16).

---

## 8. Actuation: making the game respond <a name="8-actuation"></a>

Four mechanisms, from most general to most targeted:

### 8.1 (B) Synthesized buttons at the ark — the universal path

The modpack's existing seam — ark digest override words + post-dispatcher edge
bytes (`input_manager::io_dispatch_detour`, `write_menu_override`) — reaches
`pads_poll` (every game screen), ark-internal scenes and the operator menu. It
is cabinet-proven for SMX.

**Required generalization (VERIFIED blockers in `src/services/input_manager.rs`):**
the single `InjectionProvider` slot is owned by SMX, and menu override /
edge synthesis only runs while `SMX_INJECTION_ACTIVE`. Add a producer-agnostic
API modelled on `request_pinpad_pulse`:

```
request_menu_injection()                                // declares a consumer → forces the lazy install
request_menu_pulse(player, button, frames)              // one edge
set_synthetic_menu_hold(player, mask)                   // hold-to-repeat walks
```

OR'd into `menu_held_snapshot()` independently of the SMX gate.

**Timing rules:** hold ~3 frames, release ≥3 frames before re-pressing the same
button; START < 500 ms (dispatcher screens fire START on release; actor screens
on press — a 3–6 frame pulse satisfies both); space walk steps 80–120 ms (or use
a synthetic hold and the game's own repeat); never opposites together; a press
on a side whose `player_enabled` is false is ignored by dispatcher screens.

### 8.2 (C1) Component-level synthetic events

`send_key_event({target, key, player})` delivers a logical key straight to a
component's `handleInput`. Use it when the target is known and modality has been
validated — e.g. START to a specific panel, LEFT/RIGHT to a focused option row.
It bypasses the dispatcher's `enabled`/`player_enabled`/`InputLock` gates and
View's routing (a tap could reach through an overlay), so the router must check
them (§8.4). It needs no long-press/release choreography (the event *is* the
tap) and has no frame of latency. For keys that physically exist, prefer (B)
unless there's a reason not to.

### 8.3 (C2) Semantic primitives — what buttons cannot express

| Primitive @20260915 | Does | Derivation (all SWEPT on 7 builds unless noted) |
|---|---|---|
| **`find_nearest_valid(GridPanel*, int i)`** `0x49850` | set selection to child i (nearest selectable outward), run deselect/select callbacks, cache current; next frame's easing scrolls there. Game precedents: `restoreSelection`, FilterPanel, FolderPanel, result `WindowActor`. Does **not** play the panel's "move" SE | 5th direct `E8` call of `GridPanel::onUpdate` (primary vtable slot 7) — 20250805 `0x48800` … 20261124 `0x48940` |
| **song-select event bus** `play_sound_effect(mgr+0xc0, id)` `0xfc8f0` | fire a View action: 9 folder window, 0xb music window, 0xc song decided, 0xd difficulty window, 0xe difficulty decided, 8 back, 0x11 close overlay, 0x12/0x14/0x16 open options/filter/stage-skip, 0x18 sort step, 7 preview | unique 24-byte prologue on all 7 builds. **Handlers don't re-check View's gates** — prefer logical keys |
| `step_difficulty_sides(panel, p, delta)` `0x114cf0` | move a player's difficulty by any delta, coupled-lock aware | needs a per-build AOB (not yet swept) |
| `result_window_actor_move_index(actor, delta)` `0xc6270` | jump result tab; visuals refresh via `needs_refresh +0x69` (not diff-trapped) | 20-byte prologue matches 20261124 `0xc6010`, 20250805 `0xbc3f0` |
| `send_key_to_grandparent(side_child, key)` `0x1a5d20` | dry-run "is key k accepted now?" | callee of the TenkeyPanel getter lambda; AOB TBD |
| `input_event_fire_on_key` `0x460f0` | (internal) | the `E8` target called 4× in `GridPanel::handleInput` |

### 8.4 Modality & readiness gates (VERIFIED mechanics; the router must replicate them for C1/C2)

- target `chain_flag` true and `last_visible (+0xb9)` true;
- target's panel ancestor is View's `shown_widget (+0x3d0)` or `side_panel
  (+0x420)` (offsets SWEPT stable on all 7 builds); `open_widget (+0x3c0)` empty
  unless the target is inside it;
- the panel's ready latch is set (§4.4); song select `View +0x1e0`
  (difficulty decided) clear;
- dispatcher `enabled +0xc0` and `player_enabled[p] +0xe8`;
- the mod's own rate limit (injected events don't take the 0.2 s `InputLock`);
- use the dry-run probe when in doubt.

### 8.5 (D) Native ark touch device — operator menu only

Install a stub touch panel at `core_io+0x88` (and `TouchCalibrator`) to light up
the operator menu's native touch buttons and TenKey page. Opt-in experiment;
not on the game path.

### 8.6 Selection matrix

| Interaction | Default | Why |
|---|---|---|
| Tap = START / advance | B | universal, zero game anchors |
| Tap a short list item (≤ ~4 steps) on actor-poll screens | B (cursor walk) | diff-driven displays (name keyboard) require real cursor movement |
| Tap a list/grid item (any distance) on Component screens | C2 `find_nearest_valid` | instant, native callbacks, no walk |
| Tap the selected item again (decide) | B START, or C1 START to the panel | |
| Drag / fling a list | C2 (stepped) or GridPanel offset (pixel) — §9.1 | no button equivalent |
| Option ± | B LEFT/RIGHT for the form's player, or C1 to the row | works for native and modpack rows alike |
| Shortcuts (filter, sort, options, back) | B ten-key / chord or C1 logical key to the View | View applies all gates |
| PIN digits | mod overlay pinpad → `request_pinpad_pulse` | no native on-screen PIN pad exists |

---

## 9. Per-screen design <a name="9-screens"></a>

Effort: **S** = days, **M** = 1–2 weeks, **L** = multi-week.

### 9.0 Master table

| Canon. | Screen (class) | Input model | Touch interaction | Spatial | Actuation | Effort |
|---|---|---|---|---|---|---|
| 1 | Operator / test menu (ark) | ark | tap row = walk + execute; value zones ±; native TenKey | S1 (percent layout) | B; D spike | M |
| 7–13, 15–16, 37 | Warning, logos, licenses, attract, demo, advertise (`EntryableAdaptor`) | poll (bit 27 = coin-gated START) | tap = START for the touched side | S1 | B | S |
| 14 | Title (`TitleSequence`) | poll | tap = START (side by half) | S1 | B | S |
| 42 | Language select (`PreEntrySequence` + `LanguageWindowActor`) | poll, either pad | tap a language = walk ≤2 + START | S3b `lang_root` items | B | S |
| 19 | e-amusement entry (`EAmEntryWindowActor` ×2) | poll per side (+ login-card GridPanel) | login cards; new/transfer; agreement YES/NO; PIN via overlay; name keyboard; region grid; tap-to-advance popups | S2 (login cards) + S3b bodies | B (+C1 for login cards) | M (+M keyboard/region) |
| 20 | Mode select (`SelectStyleSequence` + `StylePanel` grid + IED) + payment windows | IED for focus, poll for decide; poll for payment | tap panel = focus, tap again = decide (side-attributed); payment: tap item, **explicit confirm** | S2 (`+0x228` root grid) + S3b payment | C2 focus; B decide/payment | M |
| 21, 26, 27, 34 | Caution, song→stage, stage indicator, logout save | none | — | — | — | — |
| 23 / 44 | In-flow how-to-play / talent measurement intro | poll | tap = skip / START own side | S1 | B | S |
| **25, 47, 49** | **Song select** (`SelectMusicSequence`) | IED + Component tree | §9.1 | S2 + S3b | C2 + B + C1 | **L** |
| 28 / 52 | Gameplay | poll (hi-speed, lane cover only) | **off by default**; opt-in swipe = cover/speed | S1 lane halves | B | S (opt-in) |
| 40 | Dan break time (`BreakTimeSequence`, IED) | IED | tap = continue (press+release); options affordance; option rows like song select | S2 | B / C1 | M |
| 45 / 58 | Matching caution | poll | tap = START (don't dismiss "no match" too fast) | S1 | B | S |
| 30 / 54 | Results detail (`ResultSequence`, `WindowActor` tabs, popup windows) | poll → hand-built events | tap own window = fast-forward; swipe L/R = tab, tap header = jump; swipe U/D = scroll; deliberate "continue" | S2 + S3b `tab_%dp_usr` | C2 `move_index`; B | M |
| 32 / 56, 35 | Final results, game over | poll | tap = START (side by half) | S1 | B | S |
| — | Modpack overlay menu (`src/mods/mod_menu/`) | ours (exclusive consumer) | tap tab / row / ± halves; swipe scroll; touch-only open gesture (corner long-press) | ours (constants in `render.rs`) | direct model calls | S–M |

### 9.1 Song select (centerpiece)

**Object graph (VERIFIED, `View::OnStart 0x10b2e0`).** `SelectMusicSequence`
→ `+0xb0` `SelectMusicManager` (modpack's "SelectMusicModel"; current chart
`+0x1b0`, per-player difficulty `+0x04[p]`, timer `+0xb0`, **event bus `+0xc0`**,
`window_mode +0x128`: 0 folder / 1 music / 2 difficulty) → `+0xb8` `View`
(dispatcher `+0xc0`, `difficulty_entered +0x1e0`, `open_widget +0x3c0`,
`shown_widget +0x3d0`, panels: GuideFrame `+0x400`, MusicInfoPanel `+0x410`,
SidePanel `+0x420`, FolderPanel `+0x430`, MusicPanel `+0x440`,
DifficultyPanel `+0x450`, FilterPanel `+0x460`, SortPanel `+0x470`,
OptionPanel `+0x480`, StageSkipPanel `+0x490`). Every panel is a full-screen
1280×720 Component at (0,0); its children carry the geometry. **Two players
share one wheel cursor**; difficulty, the difficulty panel, option forms and
side panels are per player.

**The wheel (VERIFIED).** `MusicPanel` (402×720 at x = 439) owns a
`GridPanel` at `+0xc0`: vertical flow, 3 columns, optionally wrapping (a
wrapping list is the chart list repeated until it exceeds the extent). Children,
in order: "Back" `FolderHeaderCard` (full row), [ALL MUSIC: `FilterCard`,
`SortCard`], `MusicCard` × N (134×190), blanks, [ALL MUSIC: "Menu"
`FunctionMenuCard`, `FunctionCard`s "Random"/"Skip"]. Scroll is GridPanel's
follow-target: each frame `offset += ((target − current.pos) − offset) × 0.75`,
snapping within 1 px, target y = **280** (the current card's top edge sits at
y≈280). **Per-frame, not dt-scaled** — it settles faster at higher frame rates
(relevant with `fps-unlock`). Selecting a card fires preview immediately (no
"settle" event). `ClampedStepper` (`MusicPanel +0xe0`) is a purely visual
panel nudge on rapid UP/DOWN.

| Touch | Implementation | Gates / risk |
|---|---|---|
| **Tap a visible song card** | S2 hit → child index i → `find_nearest_valid(*(MusicPanel+0xc0), i)`; play `se_select_music_move` ourselves (or accept silence) | mode 1, no `open_widget`, `MusicPanel+0x129`, card selectable. **Low** — the game's own relayout path |
| **Tap the selected card** (decide) | START (B) or C1 START to the View → MusicCard decide → event 0xc → difficulty window | `View+0x1e0` clear. Low |
| Tap Back header / Random / Skip / Menu | select + START | Low |
| **Drag — stepped (ship first)** | accumulate dy; each ±190 px (row pitch, LIVE: grid spacing `+0xd0/+0xd8`) → `find_nearest_valid` to the same column's next/previous row. Native easing animates. Fling = decaying row steps | preview restarts per row exactly as holding UP/DOWN; rate-limit ~1 row/frame. Low–Med |
| **Drag — pixel-follow (upgrade)** | during drag set `rate +0x120 = 0`, write `offset.y +0x158 = (target.y − cur.y) + drag_dy` each frame before `GridPanel::onUpdate`; on crossing half a row, move the cursor one row and subtract the pitch from `drag_dy` (offset stays continuous). On release restore 0.75 and let it ease; flick = momentum on `drag_dy` with friction, crossing rows as it goes | **must restore the rate on every exit path** (scene change, panel opens, cancel). Suppress preview churn until release by coordinating with `movie_policy`/`song_rate` owners (no new detour). Med |
| Tap difficulty (mode 2, `DifficultyPanel`) | S3b `difficulty%dp_usr/dif%02d_usr` slot k (per side) → `step_difficulty_sides(panel, p, k − *(panel+0x1b0+4p))`, or |Δ| × UP/DOWN for p; tap again / "ready" = START for p | `is_active +0x2e0`, row `+0x1a8[p]==0`, k < `+0x1b8` count. Slot k ↔ `difficulty_values[k]`, **not** the difficulty id |
| Difficulty in the wheel (mode 1) | ten-key 2/5 (codes 0xb/0xe) for p | View gates |
| Options / filter / sort / back | logical key 0x12 / 0x0f / 0x0c / 0x10 (or ten-key 9 / 6 / 3 / 7 via pinpad pulses) | View applies all gates |
| **Tap the side panel's ten-key legend** | it already *is* an on-screen shortcut pad: S3b `side_%dp_usr/tenkey%dp_usr/tenkey<k>_usr` → ten-key k for that side; lit/unlit = the dry-run probe | Low — great early win |
| Folder window (mode 0) | horizontal `GridPanel` at `FolderPanel+0xc0` (244×270 cards): tap card → `find_nearest_valid` + START; `FolderFrame` confirm = two tap targets | `FolderPanel+0xd0` |
| Filter overlay | category grid `+0x220` (232×32) / item grid `+0x228` (FilterButtons 220/108/72/54/42 × 26); focus flag `+0x230`. Tap = set focus grid, `find_nearest_valid`, START | `+0x110`; range-select anchor `+0x218` must be −1. Med |
| Options overlay | one `OptionForm` per playing side; row list = wrapping vertical GridPanel at `OptionForm+0x230`. Tap row → `find_nearest_valid`; tap ± zones → LEFT/RIGHT for that form's player; tab = START steps | cooperate with `options_scroll` (it masks rows outside its 7-row window with `+0xb8=0`; masked rows have stale geometry — route through the scroll driver). Works for modpack `custom_options` rows (their slot 4 is the modpack trampoline). Med |
| Stage skip | `VirtualSelectBox` (LEFT/RIGHT) + two VirtualButtons (visuals `button_l…`/`button_r_usr`) | S3b on the clips; select VB + START |

**Timer & lock-outs:** the select timer (`mgr+0xb0`) auto-decides at 0; "back"
is offered only while `+0xb0 > +0xb8`; after event 0xe nothing is processed.
**Also `SelectMusicSequence` runs at canonical 47 and 49** (other flows) — the
controller keys on the View being present, not on scene 25.

### 9.2 e-amusement entry (19)

`EAmEntryWindowActor::onUpdate` (`0x88560`) dispatches on the ark entry-flow
scene; each step polls **its own player's pad** (`+0x110`). Notable steps:
login-options card row (`GridPanel` of 3 `LoginCard`s: guest / cardless /
"touch" = *tap a card on the reader*; absent on 20250805, whose flow differs);
new-pass sign-up/transfer (L/R + START); agreement (L/R YES/NO + START — require
an explicit tap on YES); **PIN** (digits from ten-key bits only; **no native
on-screen pad** — mod overlay → `request_pinpad_pulse` for the window's side;
"clear" = LEFT, "cancel" = START-held + RIGHT); dancer-name keyboard (50 keys
`keyboard_usr/keyNN_usr`, cursor `+0x1fc`); region (3×5 pages + arrows).

**Keyboard trap (VERIFIED):** `update_entry_dancer_name` captures `old =
cursor` on entry and re-labels keys only if the cursor moved *within that call*;
an external cursor write leaves the old key lit. **Walk the cursor with
synthesized presses** (shortest path on the 10×5 wrap grid with the game's skip
rule), then START.

### 9.3 Mode select (20) and payment

Root `GridPanel` (`+0x228`) of two row grids (`+0x238` solo/duo, `+0x240`
battle single/double/duo; battle row conditional on pairing); focus *is* the
selection (`StylePanel::select` sets style, bottom clips, voice); START is
polled directly by `player_side_entry_decide` (`0xb2a20`) with side rules that
can **begin an entry for the side that pressed it**. Tap a panel = focus (C2 or
≤4 B steps); tap again = START **attributed to the touching side**.
`PaymentWindowActor` (per side, ≤4 items + return, `cursor +0xc8`) spends coin
credit or PASELI → **never on a single tap**: focus, then a dedicated confirm.

### 9.4 Results (30/54, 32/56)

Popup window queue (state 18): per side, START → `window->handleInput(InputEvent(0, side))`
= fast-forward; container windows forward to their own queue. Tabs (state 20):
`result_windows_pad_input` (`0xbf570`; bytes identical on 20261124 / 20250805)
— L/R tab, U/D scroll, **START from either side closes both sides** — so a tap
on one half must not steal the other player's reading time: use a deliberate
"continue" target or only close when the touching side is the only entered
side. Ten-key 1 = e-amusement send now; ten-key 5 = GraphTab mode.

### 9.5 Mod menu

Our own code (pure model in `model.rs`): tap tab → `TabNav::set_active`; tap
row → navigator selection; tap left/right half of the value →
`activate_selected(false/true)`; swipe = page scroll; tap outside = close. Needs
a touch-only open gesture that can't collide with tap-to-START (e.g. 1 s
long-press in a screen corner). While open the router is exclusive, mirroring
`set_exclusive_consumer`.

---

## 10. Touch feedback rendering <a name="10-feedback"></a>

Author feedback in canvas coordinates; the engine handles resolution and
present mode (under SD crop, content outside x 160..1120 is cropped for
everyone, so feedback stays aligned).

| Surface | z | Notes |
|---|---|---|
| `overlay_draw` **topmost** emitter | above all game UI and the mod menu | untextured/textured quads, shader consts; **single consumer today (SMX overlay)** — make it an ordered multi-subscriber list first |
| `overlay_draw` **aux anchor** | mid widget layer | also single-consumer; identity-gated anchor is load-bearing (learnings: same list ≠ same z) |
| `ImageWidget` / `TextWidget` | widget layer | **node pool is finite and `destroy()` never returns nodes** — create once, reuse; render thread only; never hold a Mutex across `run_on_render_thread` |
| The game's own cursor/focus | native | free whenever actuation moves the game's selection — the primary "highlight" |

Recommended: tap ripple (expanding ring, ~250 ms, topmost); press highlight
(translucent rect at the hit element's rect while down, ≥150 ms minimum flash —
the SMX overlay idiom); optional drag indicator (or rely on the game's own
ScrollBar). Feedback is an optional, toggleable layer.

---

## 11. Cross-version support <a name="11-cross-version"></a>

### 11.1 RTTI census (SWEPT, 7 builds)

178 `sequence::` classes across the builds; 167 present on all seven. All core
UI classes are present everywhere. Gaps:

| Class | Missing on |
|---|---|
| `GradeCard`, `GradeListGenerator`, `GradePanel`, `GradePreparePanel`, `GradeMedalWindow`, `GradeUnlockWindow`, `IOptionElement` | 20250805, 20260224 (dan entrance is newer) |
| `LoginCard` | 20250805 (older entry flow) |
| `SelectMusicTerminateSequence` | 20261124 (removed) |

The primary-vtable slot indices of Component, InputEventDispatcher, GridPanel,
VirtualButton, Button, View, MusicPanel, MusicCard, DifficultyPanel,
StylePanel, OptionForm, FilterPanel, FolderPanel are identical on all seven
builds; only function RVAs move.

### 11.2 Prerequisite fix: `find_vtable_by_rtti` and multiple inheritance (SWEPT)

`src/core/signatures.rs::find_vtable_by_rtti` takes the **first**
CompleteObjectLocator whose TypeDescriptor matches and never checks the COL's
`offset` field (+0x04). For **every** multiple-inheritance UI class checked
(Component, InputEventDispatcher, GridPanel, VirtualButton, View, MusicPanel,
MusicCard, DifficultyPanel, StylePanel, FolderPanel: first COL `offset 0x28`;
OptionForm, FilterPanel: first COL `offset 0xc0`) the first COL in `.rdata` is
a **secondary base** on all seven builds — the helper would return the
ISelectable / second-base sub-vtable. Single-inheritance actors
(`LayoutActor`, `ComboActor`, `OptionIconActor`, …) are unaffected.

One existing caller is affected today: `find_option_tab_vtable` resolves
`.?AVOptionTab@selectmusic@sequence@@`, whose COLs appear in the order
`0xc8, 0xc0, 0x28, 0x0` on all seven builds — so `option_tab_vtable` is the
`+0xc8` sub-vtable, not the primary. It currently has no consumer
(`grep option_tab_vtable` → only the resolver), so nothing misbehaves; but it
must be fixed before any Component vtable is relied upon. Fix: select the COL
with `offset == 0` (or take an explicit offset parameter).

### 11.3 Anchor table (SWEPT on 20250805 / 20260224 / 20260721 / 20260825 / 20260915 / 20261027 / 20261124)

| Anchor | Route | 20250805 | 20260915 | 20261124 |
|---|---|---|---|---|
| `Component::world_pos` | AOB `40 53 48 83 EC 40 48 8B 81 88 00 00 00 48 8B DA 48 89 02 48 8B 81 90 00 00 00 48 89 42 08 48 8B 81 98 00 00 00 48 8B 49 60 48 89 42 10 48 85 C9` (unique ×7) | `0x455d0` | `0x467a0` | `0x45800` |
| `Component::in_view` | AOB `48 81 EC 88 00 00 00 48 8B 81 88 00 00 00 0F 29 74 24 70 4C 8B C1 48 89 44 24 20` (unique ×7) | `0x458c0` | `0x46a90` | `0x45af0` |
| `Component::update_visibility` (slot 5) | AOB `48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 80 B9 BA 00 00 00 00 48 8B D9 75 ?? C6 81 BA 00 00 00 01 48 8B 49 60` (unique ×7) | `0x459d0` | `0x46ba0` | `0x45c00` |
| InputEventDispatcher primary vt / `onUpdate` (slot 7) | RTTI, COL offset 0 | `0x340778` / `0x4c300` | `0x35fe08` / `0x4d1d0` | `0x35fe08` / `0x4c860` |
| GridPanel primary vt / `handleInput` / `onUpdate` | RTTI | `0x340628` / `0x48020` / `0x4acb0` | `0x35fcb8` / `0x49010` / `0x4bd90` | `0x35fcb8` / `0x48100` / `0x4ae80` |
| `find_nearest_valid` | 5th `E8` of `GridPanel::onUpdate` (uses `+0x168` ×7) | `0x48800` | `0x49850` | `0x48940` |
| `follow_target_offset` | 1st `E8` of `GridPanel::onUpdate` (field set `+0x100..+0x170` identical ×7) | `0x4a9f0` | `0x4bad0` | `0x4abc0` |
| `input_event_fire_on_key` | `E8` target called 4× in `GridPanel::handleInput` | `0x44ed0` | `0x460f0` | `0x45100` |
| `update_pad_hold_times` | 2nd `E8` of `IED::onUpdate` | `0x21720` | `0x21fc0` | `0x214b0` |
| `send_key_event` | body AOB `8B 79 0C 8B 71 08 45 33 E4 4C 89 65 E0 41 8D 4C 24 20 E8` at fn+0x24 (unique ×7) | `0x4dfa0` | `0x4e640` | `0x4dcd0` |
| song-select event bus | prologue `48 89 5C 24 18 89 54 24 10 57 48 83 EC 20 48 8B 59 08 4C 8D 44 24 38 48` (unique ×7) | `0x1032c0` | `0xfc8f0` | `0xfcc30` |
| View primary vt / `handleInput` | RTTI; reads `+0x3d0` / `+0x420` on all 7 | `0x34e348` / `0x1027e0` | `0x36efa8` / `0x10efa0` | `0x36efa8` / `0x10f620` |
| MusicPanel / MusicCard primary vt | RTTI | `0x354da8` / `0x3548b8` | `0x376d78` / `0x376888` | `0x376d68` / `0x376878` |
| VirtualButton `handleInput` | slot 4 (`cmp [rcx+0x140],0`) | `0x127350` | `0x4fff0` | `0x4f620` |
| `result_windows_pad_input` | bytes identical | `0xb5d20` | `0xbf570` | `0xbf350` |

(20260224 / 20260721 / 20260825 / 20261027 values are in the working notes and
the sweep scripts' output; all resolved.)

Not yet swept (need AOBs or xref derivations before use):
`step_difficulty_sides`, `send_key_to_grandparent`, `KeySet::KeySet`,
`update_selection`, `result_window_actor_move_index` beyond three builds,
`player_side_entry_decide`, the entry step functions (several prologues differ
on 20250805/20261124), `ResultSequence::onUpdate`, `GameOverSequence::onUpdate`,
`BreakTimeSequence::register_input`. Per-build *data* offsets inside
`EAmEntryWindowActor`, `SelectStyleSequence`, `PaymentWindowActor`,
`DifficultyPanel`, `FilterPanel`, `OptionForm` must be derived from their
ctors/handlers, not hardcoded. libafp: exports by name only for production.

All new signatures go through `src/core/signatures.rs` and the
`validate_signatures.sh` + `shape_diff.py` sweep (the local module set covers
all seven builds; drop one `libafp-win64.dll` alongside).

---

## 12. Safety, integrity and security <a name="12-safety"></a>

- **Score integrity.** Navigation-only synthesis through the ark override is
  indistinguishable from cabinet buttons and alters no song outcome — **no
  `score_guard` taint needed** as long as the layer (a) never feeds panel slots
  5–8, (b) never emits pinpad keys during GAMEPLAY (the modpack's
  quick-restart/fail gestures live there and taint themselves), and (c) is
  gated by a **scene allowlist** per controller (unknown scene ⇒ off). Optional
  in-gameplay cover/speed gestures are stock features (no taint) and opt-in.
- **Money.** Payment window (coin credit, PASELI): focus by tap, purchase only
  on an explicit confirm target. Title-band START begins a credit-consuming
  session — gate exactly like a physical START (the game already does);
  optionally require a hold.
- **Account actions.** Agreement YES, PIN set, dancer name, region, takeover:
  explicit targets, no "tap anywhere" on those steps; respect network locks
  (don't spam START while `ark_network_lock` is pending).
- **PIN on a shared screen.** Overlay pinpad sends pulses only to the side that
  owns the PIN window; no per-digit highlight (neutral flash at most); **never
  log digits**; optional shuffled layout.
- **Side attribution.** Order: element declares its side → the only entered
  human side → screen half (x < 640 ⇒ P1). Never choose the multiplayer-bot
  phantom side (`multiplayer_bot::is_bot_side`). On mode select a wrong-side
  START begins that side's entry — attribute carefully.
- **Mod menu.** Game-side reads are zeroed while it's open, but injected presses
  still reach the modpack's own poll and its exclusive consumer — the touch
  router must stand down (or route to the mod-menu controller), and should tag
  injected events `synthetic` if any modpack gesture needs to tell them apart.
- **SMX overlay priority.** If a down hits an SMX overlay button, the overlay
  owns that contact; no gesture starts.
- **FFI discipline.** WndProc and frame callbacks `catch_unwind`-wrapped and
  panic-free; no locks across `run_on_render_thread`; frame-callback work O(contacts),
  well under 1 ms; every game pointer probed with `memory::is_readable` and
  vtable-identity-checked; never actuate from init or a background thread (gate
  on a hook-fired ready latch).

---

## 13. Proposed modpack architecture <a name="13-architecture"></a>

```
services/touch_input/           (NEW — owns the window subclass; smx_hardware becomes a consumer)
  capture.rs     WndProc subclass, one canonical source per boot (§7.3), close-path ownership
                 (moved from smx_hardware/touch.rs), gesture-feedback disabling, RawEvent queue
  coords.rs      client → canvas incl. SD crop / letterbox, bar rejection           [pure]
  contacts.rs    per-source id tagging, contact-level lift grace, move coalescing,
                 velocity sample ring                                               [pure]
  gesture.rs     Down → Tap | LongPress | DragStart→Drag*→DragEnd(+Fling) | Cancel  [pure]
  mod.rs         drains the queue on input_manager::on_frame (game thread)

services/touch_router/          (NEW — scene-aware dispatch)
  gates: scene allowlist, mod_menu::is_open(), spice overlay heuristic, cancel-all on
         scene change; SMX overlay hit-test first
  attribution: element side → single entered human side → screen half
  controller registry: trait TouchController { fn handles(&Scene) ; fn on_gesture(..) }
  component_tree.rs: S2 walker (world_pos/in_view/update_visibility anchors, RTTI class table)
  afp_bounds.rs:     S3b `_usr` name → canvas rect (afp_layer_mc_refer + afp_mc_get_param)
  inspector.rs:      opt-in S3a debug logger ("_usr path under each tap"), original libafp only

services/touch_router/controllers/
  advance.rs        tap = START (attract band, title, how-to-play, results, game over, …)
  song_select.rs    wheel tap/decide/drag/fling, difficulty, panels, options, filter, folder,
                    ten-key legend
  mode_select.rs, entry.rs (+ PIN overlay), results.rs, break_time.rs, language.rs,
  operator_menu.rs, mod_menu.rs

src/services/input_manager.rs   (CHANGE) generic menu producer: request_menu_injection,
                                request_menu_pulse, set_synthetic_menu_hold — independent of the
                                SMX provider/gate
src/services/overlay_draw/      (CHANGE) topmost / aux emitters → ordered multi-subscriber
src/mods/custom_resolution/     (CHANGE) publish the effective present mode + machine type
src/core/signatures.rs          (CHANGE) find_vtable_by_rtti offset-0 fix; new anchors (§11.3)
src/mods/touch_native/          (NEW mod, default-off) — enables the router + controllers;
                                cabinet-wide mod-menu rows (feedback on/off, debounce, slop,
                                drag mode stepped/pixel, gameplay gestures opt-in)
```

Hook ownership (one detour per target, ever): the touch layer needs **no new
game detours** for B/C1/C2 actuation or S2/S3b mapping — it runs from the
existing frame pump. Two candidates, add only if needed:
`InputEventDispatcher::onUpdate` (if actuation must run inside the update phase
rather than during the layer walk — §16 #2) and a GridPanel pre-update hook for
pixel-follow drag (or write the offset from the frame pump and accept one frame
of lag). If added, `touch_router` owns them as services.

Pure files (`coords.rs`, `contacts.rs`, `gesture.rs`, the drag→row-step
logic, the keyboard shortest-walk, side attribution) stay `crate::`-free and
get a `scripts/validate_touch_input.sh` harness with synthetic traces
(flutter, drag, fling, cancel, triple-path duplicate, SD crop/letterbox).

---

## 14. Phasing and effort <a name="14-phasing"></a>

| Phase | Content | Effort | Ships |
|---|---|---|---|
| **0 — Infrastructure** | `touch_input` capture rewrite (move/cancel, single source, SD mapping, contact-level debounce) + pure harness; `input_manager` generic menu producer; `find_vtable_by_rtti` fix; Component-tree walker + 3 anchors + sweep; `touch_router` skeleton with gates, attribution and the advance controller; overlay_draw multi-subscriber | 1.5–2.5 weeks | SMX overlay keeps working on the new capture |
| **1 — Linear flow** | tap = START on attract/title/how-to-play/talent/matching/results/final/game-over; language select; result-window fast-forward | 3–5 days | most of the game's linear flow tappable |
| **2 — Song select, core** | tap card (`find_nearest_valid`), tap-to-decide, Back/Random/Skip/Menu cards, ten-key legend, difficulty panel taps (S3b), stepped drag + fling | 1.5–2 weeks | the headline feature |
| **3 — Song select panels** | folder window, filter overlay, options overlay (with `options_scroll`), sort, stage skip, side panels | 1.5–2 weeks | |
| **4 — Mode select + results tabs + break time** | StylePanel focus/decide with side rules, payment confirm UX, tab jump/scroll, BreakTime | 1–1.5 weeks | |
| **5 — e-amusement entry** | login cards, agreement, PIN overlay, popups; then name keyboard + region | 1–2 weeks | |
| **6 — Polish** | pixel-follow drag with momentum, feedback visuals, mod-menu touch, operator-menu B (+ optional D spike), S3a inspector | 1–2 weeks | |

Total ≈ **9–13 weeks** for the full vision. Phases 1–2 alone (≈3–4 weeks with
Phase 0) deliver the core experience. Each phase stands alone.

---

## 15. Validation plan <a name="15-validation"></a>

1. **Host:** `validate_touch_input.sh` (pure capture/gesture/coords/walk logic)
   and the signature sweep for every new anchor (`validate_signatures.sh` +
   `shape_diff.py` for anything read at `match+N`).
2. **Diagnostic build first** (per AGENTS.md rule 9). The delivery half
   exists: `src/services/touch_input/probe.rs` (observe-only, bounded,
   runs inside the `touch_input` subclass behind `log_input`, opt-in with
   `DDR_TOUCH_PROBE=1` until the `touch_controls` config section exists) logs
   `SM_DIGITIZER`/`SM_MAXIMUMTOUCHES`, the raw-input device list (HID usage
   pages), DPI awareness, and a timestamped trace of every pointer / WM_TOUCH /
   mouse (with the `GetMessageExtraInfo` touch-promotion signature) / gesture
   message, then periodic counts. Still to build: a debug mod-menu toggle for
   a **tap logger** that prints
   the canvas point, the S2 hit (class, name, rect, child index) and (if the
   original libafp is present) the S3a `_usr` path. This doubles as the
   authoring tool for S3b tables.
3. **Rect-fidelity pass:** draw the S2 rects of song select / mode select /
   results as topmost outlines and compare with the art at 16:9 and SD
   crop/letterbox (`screen_state_query` 0/1).
4. **Cabinet tests:** CrossOver mouse (dev loop), a Windows touch monitor, then
   the SMX cabinet (IR flutter, triple delivery, 55″ slop tuning). Record each
   deploy in the feature's `progress.md`.
5. **Regression:** SMX overlay buttons, mod menu, quick-restart/fail gestures,
   `options_scroll`, `custom_options` rows, `fps-unlock` (per-frame easing),
   versus/doubles/bot sides.

---

## 16. Open questions / live-verification tasks <a name="16-open"></a>

Ordered by how load-bearing they are:

1. **Real-Windows delivery on the SMX cabinet** — which of pointer / touch /
   promoted mouse fire (confirms §7.2 #3 before the single-source rewrite);
   DPI virtualization of pointer vs `TOUCHINPUT` coordinates.
2. **Where to actuate.** Calling `find_nearest_valid` (which re-labels AFP
   clips) from the frame pump runs mid layer-walk. Confirm it's safe (bm2d_api
   already calls libafp there), or move actuation into an
   `InputEventDispatcher::onUpdate` detour / a deferred next-update hook.
   Also confirm `send_key_event` is safe from outside the dispatcher's own
   `onUpdate`.
3. **Rect fidelity** of S2 for MusicCard, FolderCard, FilterButton, option
   rows, StylePanel, LoginCard, TabHeader — including SD small-screen layouts
   where root movies are scaled.
4. **Wheel constants live:** grid spacing `+0xd0/+0xd8` (row pitch assumed
   190), visible-row count, behavior of pixel-follow drag with wrap
   compensation and relayouts, and the effective repeat cadence (dispatcher
   double update).
5. **`afp_mc_get_param 0x100F` translation** equals the position the Component
   wrote, on both the original and the replacement libafp; which libafp real
   cabinets run.
6. **Present-mode feed:** effective SD crop/letterbox per scene and the TEST
   menu's own letterbox request.
7. **Mode select START path** (`player_side_entry_decide`) side rules under
   synthesized input; BreakTime press+release timing.
8. **Payment item type → on-screen label map** before any touch purchase UX.
9. **20250805 entry flow** (no `LoginCard`, different EAPASS_WAIT) and the
   20250805/20261124 prologue misses listed in §11.3.
10. **spice2x:** confirm no touch handler attaches for DDR; find a signal for
    "spice overlay open".
11. **Operator menu (D):** what `getTouchPanel()` returns on MDX, whether the
    `button*` sprites exist in MDX resources.
12. The 26 unparsed AFP movies (byte search for tag `0x7B` / mouse trigger bits —
    near-certainly no change to §6.5).

---

## 17. Appendix A — key addresses (@20260915 unless noted) <a name="17-addresses"></a>

### gamemdx — input

| Symbol | RVA |
|---|---|
| `Application::v5` (frame) | `0x3070` |
| `pads_poll` / `pad_button_update` / `pad_states_commit` / `set_defaults` | `0x23820` / `0x234d0` / `0x235d0` / `0x23310` |
| `pad_states` (PadClock*) | `0x6f2cf0` |
| ark export slots Start/Left/Right/Up/Down; 10-key | `0x6f2298/2278/2280/2288/2290`; `0x6f22e8` |
| `update_pad_hold_times` / `link_cell_pair` | `0x21fc0` / `0x222f0` |
| `InputEventDispatcher` ctor / `handleInput` / `onUpdate` / vt | `0x4cdf0` / `0x4d1a0` / `0x4d1d0` / `0x35fe08` |
| `InputLock` ctor / `lock_input` | `0x4cc20` / `0x4cc60` |
| `KeySet::KeySet` / `send_key_event` | `0x4cbb0` / `0x4e640` |
| `input_event_fire_on_key` / `_once` / `_pair` | `0x460f0` / `0x461e0` / `0x50b20` |
| game `window_proc` / `window_proc_forward` / `window_class_proc` | `0x2459a0` / `0x245d50` / `0x245dc0` |

### gamemdx — Component framework

| Symbol | RVA |
|---|---|
| `Component` ctor / vt / `world_pos` / `in_view` / `update_visibility` / `chain_flag` / `component_set_flag` | `0x3d850` / `0x35f2f8` / `0x467a0` / `0x46a90` / `0x46ba0` / `0x46800` / `0x468d0` |
| `view_size` (1280.0, 720.0) | `0x468000` |
| `GridPanel` ctor / `handleInput` / `onUpdate` / `follow_target_offset` / `layout_items` | `0x48cb0` / `0x49010` / `0x4bd90` / `0x4bad0` / `0x4ad10` |
| `find_nearest_valid` / `update_selection` / `select_first_matching_child` / `find_nearest_value_change_index` | `0x49850` / `0x4b840` / `0x49930` / `0x4a5b0` |
| `Button::handleInput` / `BaseButton::createLayer` / `onUpdate` | `0x119e70` / `0x45a40` / `0x45ee0` |
| `VirtualButton` vt / `handleInput` / `isSelectable` / `select` | `0x35fed8` / `0x4fff0` / `0x4ffd0` / `0x50200` |

### gamemdx — song select

| Symbol | RVA |
|---|---|
| `SelectMusicSequence` vt / ctor / `onUpdate` | `0x36e638` / `0xfc1b0` / `0xfc420` |
| `View` ctor / `OnStart` / `onUpdate` / `handleInput` / vt | `0x10adf0` / `0x10b2e0` / `0x10ee30` / `0x10efa0` / `0x36efa8` |
| event bus `play_sound_effect` / `add_keyed_callback` | `0xfc8f0` / `0x51f10` |
| `open_folder/music/difficulty_select_window` | `0x10c6a0` / `0x10cd10` / `0x10d430` |
| `play_select_music_sounds` (song decided) / `view_enter_difficulty` / `view_on_back` | `0x10d0b0` / `0x10d740` / `0x10d9d0` |
| `MusicPanel` ctor / relayout / `onUpdate` / `handleInput` | `0x1609b0` / `0x160f90` / `0x161470` / `0x160c50` |
| `MusicCard` `handleInput` / decide / `select` / `onUpdate` | `0x15c840` / `0x15c890` / `0x15d1d0` / `0x15cf00` |
| `set_current_song` / `restoreSelection` / `MusicListGenerator::generate` | `0xffe30` / `0x19ac00` / `0x1996a0` |
| `DifficultyPanel` create / `handleInput` / `step_difficulty_sides` / decide | `0x115410` / `0x1147d0` / `0x114cf0` / `0x114930` |
| `FilterPanel` `handleInput` / build; `FolderPanel` build; `FolderCard::handleInput` | `0x136050` / `0x137370`; `0x146eb0`; `0x13ff30` |
| `OptionForm` input / `OptionElement<int>::handleInput` / `OptionTab::handleInput` | `0x18e1d0` / `0x163400` / `0x161a50` |
| `send_key_to_grandparent` (dry-run probe) / `SidePanel::handleInput` | `0x1a5d20` / `0x1a2370` |

### gamemdx — other screens

| Symbol | RVA |
|---|---|
| `EntryableAdaptor::onUpdate` / `TitleSequence::onUpdate` | `0x7f8f0` / `0x83970` |
| `EAmEntryWindowActor::onUpdate` / EAPASS_WAIT / existing-pass PIN / dancer name / region | `0x88560` / `0x89ca0` / `0x8ed90` / `0x9d8d0` / `0x9f8d0` |
| `LanguageWindowActor` step / `PreEntrySequence::onUpdate` | `0xa5250` / `0xadd60` |
| `PaymentWindowActor::onUpdate` / `move_cursor` | `0xa8c50` / `0xac7c0` |
| `SelectStyleSequence` init / `onUpdate` / `register_page_callbacks` / `player_side_entry_decide` | `0xaece0` / `0xb0bf0` / `0xb0640` / `0xb2a20` |
| `BreakTimeSequence` step / `register_input` | `0x51ac0` / `0x51c70` |
| `ResultSequence::onUpdate` / `result_windows_pad_input` / `result_window_actor_move_index` | `0xbc160` / `0xbf570` / `0xc6270` |
| `TotalResultSequence::onUpdate` / `GameOverSequence::onUpdate` | `0xca1d0` / `0xb41c0` |
| `ControlSpeedActor::onUpdate` / `CoverActor::onUpdate` | `0x56dc0` / `0x682a0` |

### libafp-win64 (original, 2.13.7t1)

| Symbol | Address |
|---|---|
| `afp_mc_get_param` (ord 115) / param table | `0x18003e370` / `0x1801caae0` |
| `afp_layer_get_info` (71) / `afp_layer_mc_refer` (103) / `afp_mc_traversal` (106) / `afp_mc_mc_list` (122) | `0x180014d00` / `0x180037fa0` / `0x180038b10` / `0x180044040` |
| `afp_layer_set_mouse_status` (12) / `_wheel` (13) | `0x18001bfe0` / `0x18001c0b0` |
| topmost walker / recursive hit-test / current-layer global | `0x18001bf10` / `0x1800f06c0` / `0x180245028` |

### arkmdxbio2 20260915

| Symbol | Address |
|---|---|
| `DefaultArkCoreIO::touch` (core-IO vt +0x260) / `pSubIOTouch_` string | `0x180009d10` / `0x1800fa908` |
| MdxHWIO vtable / IO dispatcher (+0x28) | `0x1800f7c98` / `0x1800d0e90` |
| TOUCHPANEL CHECK / `CalibrationTouch` ctor / TenKey page / touch sprites | `0x180068ab0` / `0x1800ba4f0` / `0x1800524a0` / `0x1800406b0` |

---

## 18. Appendix B — working notes <a name="18-working-notes"></a>

`.agents/scratchpad/2026-12-14-touchscreen-research/` holds the per-area
research notes behind this document, each with its own evidence tags, anchor
tables and open questions:

| File | Area |
|---|---|
| `A_component_framework.md` | `sequence::Component` layout/vtable/tree, input routing, focus model, synthetic events, roots, RTTI anchors |
| `B_song_select.md` | song select object graph, wheel model, event bus, difficulty, panels, options, ten-key, timers, interaction → entry-point table |
| `C_other_screens.md` | every other screen: input model, elements, selection models, hazards, per-screen anchors |
| `D_input_pipeline.md` | `pads_poll`/PadClock, key codes, injection seams, capture-layer audit, Windows/Wine/spice2x/SMX platform behavior, gesture thresholds |
| `E_spatial_mapping.md` | coordinate spaces and present modes, AFP placement, `afp_mc_get_param` bounds, libafp hit-test, authored-AFP scan, feedback rendering |

Where this document and a working note disagree, this document wins (it
reconciles the notes and adds the seven-build sweep).
