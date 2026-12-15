# Detailed Design: Touch Controls (touchscreen-native DDR World)

Status: Approved 2026-12-14 (v1 approved, then Amendment 1 — v2/v3 phases,
E1–E13 — approved the same day; Amendment 2 — two-finger tap, R11a —
maintainer-directed the same day; Amendment 3 — folder carousel motion and
pixel-follow drag moved into v1, D32/D33, and difficulty-window motion,
D34 — from the maintainer's playtest the same day; Amendment 4 — hot
corners, touch pad overlay, instant name/region/payment, coverage principle,
D35–D40 — maintainer-directed 2026-12-15; Amendment 5 — SMX-style pad,
no payment CONFIRM, direct option tabs, mod-menu value affordances, D41–D44 —
maintainer playtest 2026-12-15; Amendment 6 — D47–D52, maintainer playtest
2026-12-15)

## 1. Overview

`touch-controls` makes DDR World respond to touch and mouse input on the
game's own UI. A player taps a song card to highlight it and taps it again to
pick it; drags or flicks the wheel; scrolls it with a mouse wheel or trackpad;
taps a difficulty, the side panel's ten-key legend, a folder; swipes during
gameplay to restart or end the song early; and runs the mod menu by touch.

It works with any input device a Windows window can receive — a real touch
digitizer (capacitive or IR), a touch frame that presents itself as a mouse,
a pen, or a plain mouse/trackpad (so it can be developed on a MacBook under
CrossOver) — and on every supported `gamemdx` build (20250805 → 20261124).

The game has **no pointer input of its own**: it imports no pointer APIs and
its window procedure discards mouse messages. All behaviour is built from
three things the game already has:

1. **A rectangle tree.** Every `sequence::Component` (the retained UI
   framework behind song select, mode select, results windows, …) stores its
   parent-relative position and size in the logical 1280×720 canvas and draws
   its Flash clip at exactly that rectangle every frame.
2. **A selection primitive.** `CandidatePicker::find_nearest_valid(grid, i)`
   moves a `GridPanel`'s selection to child *i* and runs the game's own
   deselect/select callbacks; the game uses it to restore the wheel cursor
   after every relayout.
3. **One input bus.** Every screen reads the menu buttons, foot panels and
   ten-key from one per-frame poll fed by the ark IO layer, which the modpack
   already injects into (the StepManiaX overlay's menu buttons and pinpad).

The design ships in three phases built on one set of interfaces, delivered
back to back:

- **v1** — shared infrastructure (capture, recognition, UI-tree reading,
  touch widgets, the action queue); tap-to-advance on safe screens; song
  select core; gameplay gestures; the mod menu.
- **v2** — the song-select overlays (options, filter, sort, stage skip),
  pixel-follow wheel drag, mode select, language select, results tabs, dan
  break time, and a libafp debug inspector.
- **v3** — e-amusement entry (login options, agreement, PIN pad, dancer
  name, region, popups), the payment window, and the operator menu.

Every later phase only adds controllers, widgets, derivations and semantic
commands to the v1 interfaces (§4.9 lists the extension points).

## 2. Detailed Requirements

### 2.1 Identity, scope and configuration

- **R1 (D1).** New mod `touch-controls` ("Touch Controls"), **default OFF**
  (added to `DEFAULT_OFF_MODS`), cabinet-wide, independent of `smx-hardware`.
- **R2 (D2, E1).** v1 delivers: the shared capture service; tap-to-advance
  (R20); song select core (R21–R27); gameplay gestures (R30–R32); the mod
  menu by touch/mouse (R33–R35); feedback visuals, the software cursor and
  the touch-widget layer (R42). v2 (§2.10) and v3 (§2.11) follow on the same
  interfaces. In every phase, screens outside the allowlists ignore touch
  (cabinet buttons and the SMX overlay keep working everywhere).
- **R3 (D19).** Config section `touch_controls`, rewritten whole by its owner
  on every mod-menu edit. DLL-written keys: `feedback` (bool, default true),
  `cursor` (bool, default true), `right_click_back` (bool, default true),
  `mouse_is_touchscreen` (bool; default true when `smx-hardware` is enabled,
  else false), `lift_grace_ms` (u32, default 150, 0..=1000),
  `mouse_lift_grace_ms` (u32, default 0, 0..=1000), `gameplay_gestures`
  (bool, default true). Operator-only keys (read, never written):
  `tap_slop_px` (default 20), `mouse_slop_px` (8), `long_press_ms` (500),
  `fling_min_px_s` (800), `wheel_rows_per_notch` (1), `log_input` (false).
- **R4 (D20).** Every v1 feature either resolves its anchors on all seven
  supported builds or its controller degrades (to synthesized button presses
  or to inert) with one WARN per boot. Every new signature passes the
  cross-build sweep.

### 2.2 Capture

- **R5 (D3).** A new service `services::touch_input` owns the **only** window
  subclass. It takes over `smx_hardware/touch.rs`'s window discovery (largest
  visible in-process client ≥ 320×240, owner walk past spice2x's
  `D3DProxyWindow`, console exclusion, failed-window blocklist) and its
  SC_CLOSE / WM_CLOSE / WM_DESTROY → SMX transport shutdown → 1.5 s →
  `TerminateProcess` path, unchanged. It installs when any consumer
  registers.
- **R6 (D4).** Source policy, one canonical source per contact:
  - Win8+ (`GetPointerType` resolvable): `WM_POINTER*` with `PT_TOUCH` /
    `PT_PEN` is handled and **consumed** (return 0), so Windows promotes
    nothing; `RegisterTouchWindow` is not called. `PT_MOUSE` pointer messages
    are forwarded and ignored (the mouse path owns them).
  - Win7 (no `GetPointerType`): `RegisterTouchWindow(TWF_WANTPALM)` and
    `WM_TOUCH` including MOVE.
  - Mouse (`WM_LBUTTON*`, `WM_MOUSEMOVE`): accepted only when
    `GetMessageExtraInfo() & 0xFFFFFF00 != 0xFF515700` (i.e. not synthesized
    from pen/touch). `SetCapture` on button down, `ReleaseCapture` on up;
    `WM_CAPTURECHANGED` / `WM_CANCELMODE` cancel the contact.
  - Every gesture works single-contact through the mouse path; multiple
    simultaneous contacts are used only where noted (R14).
- **R7.** System touch affordances off for the game window: answer
  `WM_TABLET_QUERYSYSTEMGESTURESTATUS` with press-and-hold, tap feedback,
  barrel feedback and flicks disabled; call `SetWindowFeedbackSetting`
  (resolved dynamically) to disable contact visualisation, tap, double-tap,
  press-and-hold and right-tap feedback. Edge swipes cannot be disabled per
  window; the README documents the `AllowEdgeSwipe=0` policy.
- **R8 (D5).** Mouse extras: `WM_MOUSEWHEEL` deltas (including sub-notch
  trackpad deltas, accumulated per 120) become wheel events at the cursor;
  `WM_MOUSEHWHEEL` deltas become horizontal wheel events (D32);
  right-button down+up becomes a *secondary click* (back, when
  `right_click_back`); no functional hover; **a left click that activates an
  unfocused window is swallowed** (down arriving while the window is not the
  foreground window, or within 250 ms of `WM_ACTIVATE`/`WM_SETFOCUS`, is
  marked and its whole contact ignored).
- **R9 (D23).** Client pixels map to canvas pixels for windowed and
  fullscreen (monitor-rect) windows and for the 16:9, SD crop (960-px centre
  crop) and SD letterbox (width fit) present modes; points in letterbox bars
  are rejected for new contacts and clamped for drags in progress.
  `custom_resolution` publishes the effective present mode; when it is
  unavailable the 16:9 mapping is used.
- **R10 (D24).** The delivery probe (`smx_hardware/touch_probe.rs`) moves into
  `touch_input` behind `log_input` (default off) and is removed from
  `smx_hardware`.

### 2.3 Gesture recognition

- **R11 (D25, D28, E8).** Thresholds in canvas pixels and wall-clock time
  (QPC): tap slop 20 px (8 px for a mouse unless `mouse_is_touchscreen`),
  long press 500 ms within slop, drag after leaving slop (deltas measured
  from the exit point, no jump), fling on release when the speed over the
  last 100 ms ≥ 800 px/s (capped at 6000). No multi-finger gestures except the two-finger tap (R11a). The
  active controller declares the shapes it wants recognized (`ShapeSet`:
  drag, long press, swipe, double-tap, two-finger tap); shapes it doesn't request are never
  emitted, so e.g. a swipe is only a swipe where a controller asked for one.
  Double-tap *events* are requested only by the gameplay controller;
  elsewhere double-tap = tap + START falls out of the commit rule (R44).
- **R11a (D31, maintainer-directed 2026-12-14).** Two-finger tap = the
  `Secondary` event (same as a right-click): a second contact down within
  150 ms and 400 canvas px of the first, neither moving beyond the tap slop,
  both lifted within 500 ms of the first Down; both fingers' taps are
  suppressed. Emitted only when the active controller requests it (song
  select, mod menu). Requires a multi-contact digitizer.
- **R12 (D14).** Per-contact **lift grace**: an Up is provisional; a Down
  within the grace and within 40 px of it re-attaches to the same contact (IR
  beam flutter becomes one continuous contact). Taps emit when the grace
  expires. Grace: `lift_grace_ms` for touch/pen, `mouse_lift_grace_ms` for the
  mouse, or `lift_grace_ms` for the mouse too when `mouse_is_touchscreen`
  (which also applies the touch slop to the mouse).
- **R13.** All contacts and gestures are cancelled on every scene transition,
  on mod-menu open/close, on capture loss, and on GAMEPLAY entry. A contact
  that began in one scene never acts in another.
- **R14 (D12).** Side attribution: the element's own side → else the only
  entered human side → else the screen half (x < 640 = P1). The multiplayer
  bot's phantom side is never chosen. In versus, one primary contact per
  screen half may be active at once; elsewhere a second contact is ignored.

### 2.4 Actuation

- **R15 (D9).** Default actuation is a synthesized menu button press through
  a new producer-agnostic `input_manager` API (R40). Semantic calls into the
  game are used only where no button sequence expresses the action (jump to a
  list item). No writes to the game's pad-state block.
- **R16 (D22).** All game-state actions go through one actuation queue
  drained on the game thread. v1 drains it from the per-frame pump. An early
  spike (plan step 2) confirms this is safe for selection callbacks or moves
  the drain into an `InputEventDispatcher::onUpdate` detour owned by the
  touch-controls router.
- **R17.** Synthesized presses respect the game's input model: hold 3 frames,
  release ≥ 3 frames before re-pressing the same button, START held < 500 ms
  (long-press only when intended), consecutive steps ≥ 100 ms apart, never
  LEFT+RIGHT or UP+DOWN together.

### 2.5 Spatial mapping

- **R18 (D10).** Hit-testing sources in priority order: (1) the Component
  rectangle tree (`world_pos` + size, visible-last-frame flag, effective
  enable); (2) bounds of named Flash clips (`*_usr`) via the exported libafp
  getters; (3) static canvas rectangles. A controller states which it uses
  per element and its fallback.
- **R19 (D21).** `SignatureStore::find_vtable_by_rtti` returns the primary
  vtable (CompleteObjectLocator offset 0) for multiple-inheritance classes.

### 2.6 Screens (v1)

- **R20 (D13).** Tap anywhere = START for the attributed side on: the attract
  band and logos (canonical 7–16, 37), title (14), in-flow how-to-play (23),
  talent-measurement intro (44), matching caution (45, 58), final results
  (32, 56), game over (35); results detail (30, 54) **only when exactly one
  human side is entered**. Never on e-amusement entry (19), mode select and
  payment (20), language select (42) in v1.
- Song select (any scene whose live sequence is `SelectMusicSequence`,
  i.e. canonical 25, 47, 49 — D26):
  - **R21 (D7, E3).** Tap an unselected selectable wheel item (song card,
    "Back" header, Filter/Sort headers, "Menu", "Random", "Skip") = select it
    (`find_nearest_valid`, plus the game's move sound). Tap the selected item
    = START (decide / activate) for the attributed side. Double-tapping an
    item selects and activates it (R44).
  - **R22 (D11).** Vertical drag on the wheel = row steps: each time the
    finger travels one row pitch, the selection jumps to the nearest
    selectable item in the adjacent row (the game's own easing animates).
    Finger up = later rows, natural scrolling. Fling continues as decaying
    row steps until the speed falls below the threshold or a new contact
    lands.
  - **R23 (D5).** Mouse wheel over the wheel = `wheel_rows_per_notch` rows
    per notch.
  - **R24 (D7).** Long-press on the wheel = a 700 ms START hold for the
    attributed side (the game's own long START opens the options overlay).
  - **R25.** Difficulty window: tap a player's difficulty slot = step that
    player's difficulty to it with UP/DOWN presses; tap the current slot =
    START (ready) for that player.
    **(D34)** Drag, flick and mouse wheel / trackpad scroll over a player's
    difficulty list step that player's difficulty (one per slot pitch, the
    game's own slide animation per step, clamped to the list); no
    pixel-follow (the list is a single Flash-animated clip).
  - **R26.** Side panel ten-key legend: tap key *k* = that side's pinpad *k*
    (the legend is the game's on-screen shortcut pad; the game ignores
    unavailable keys).
  - **R27.** Folder window: tap an unselected folder card = select; tap the
    selected card = START. **(D32)** The carousel also takes the wheel's
    motion set along its horizontal axis: drag, fling, and mouse wheel /
    trackpad scroll (vertical and horizontal wheel both step it). While the folder confirmation frame is armed: swipe
    left/right = LEFT/RIGHT, tap the frame = START.
  - **R28 (D5).** Right-click (`right_click_back`) = pinpad 7 (back) for the
    attributed side.
  - **R29.** In v1 the options, filter, sort and stage-skip overlays ignore
    touch (they are v2, R50–R53); while one is open the wheel ignores touch
    too (the game disables it).
- Gameplay (canonical 28 only — the gameplay mods' own scene gate):
  - **R30 (D8).** With `gameplay_gestures` on: swipe left = Quick Restart
    (pinpad 1) and swipe right = Quick Fail (pinpad 3), only while
    `quick-restart-or-fail` is enabled; double-tap the right half =
    fast-forward (pinpad 9) and double-tap the left half = rewind (pinpad 7),
    only while `training-mode` is enabled. Every other touch is ignored.
  - **R31 (D29).** Swipe: one contact, horizontal travel ≥ 320 px, vertical
    drift < half the horizontal travel, completed within 700 ms. Double-tap:
    two taps ≤ 400 ms and ≤ 80 px apart, the second down after the lift grace;
    the half is the first tap's. A contact held > 1 s, or any second
    simultaneous contact, disqualifies the gesture. No feedback visuals.
  - **R32 (D30).** Swipe side: the only entered human side, else the half
    where it started. Double-tap side: the only entered human side, else P1.
- Mod menu:
  - **R33 (D17).** A 1 s long-press inside the top-left 64×64 canvas px toggles
    the mod menu in any scene (the pinpad 0-0-0 equivalent; the attributed
    side becomes the PLAYER SETTINGS default).
  - **R34.** While the menu is open, touch is exclusive to it: tap a tab, a
    row or the side selector; tap the left/right half of a row's value = step
    down/up; vertical drag or wheel = scroll; tap outside the modal or
    right-click = close.
  - **R35.** No game navigation or gameplay gesture fires while the menu is
    open.

### 2.7 Coexistence, feedback, cursor, testing

- **R36 (D15).** The SMX overlay sees every contact first and may claim it on
  Down; a claimed contact never reaches touch-controls. The overlay works
  with `touch-controls` on or off. Its "Touch Debounce" row drives the shared
  `lift_grace_ms`.
- **R37 (D16).** Feedback (`feedback` on): a ripple at each tap and a press
  highlight over the hit element's rectangle while a contact is down; drawn
  above game UI, below the SMX overlay; none in gameplay.
- **R38 (D6).** Software cursor (`cursor` on): drawn at the mouse position
  while the most recent input came from a mouse that is not a touchscreen,
  hidden after 3 s without mouse movement and immediately on touch/pen input.
- **R39 (D18).** `scripts/game_nav/click.sh` and `drag.sh` drive real macOS
  mouse events into the CrossOver game window from canvas coordinates.

### 2.8 Assumptions

- A1. Stock gameplay reads no ten-key bits, so a pinpad pulse in GAMEPLAY only
  reaches the modpack's own listeners (verified in the decompilation:
  gameplay reads only menu-button mirrors for hi-speed and lane cover).
- A2. Quick Restart/Fail and Training Mode's scrub accept a press from either
  side's pinpad and apply their own guards (verified in their module docs).
- A3. The Component rectangle equals the drawn rectangle for the v1 targets
  (verified in code for song/folder/header/function cards; live-checked in
  plan step 3 with a rectangle-outline overlay).
- A4. `custom_resolution` can publish the present mode it passes to the
  engine's letterbox function; with `custom_resolution` disabled the output is
  16:9.
- A5. The SMX monitor's device class doesn't change requirements; the probe
  result only tunes `mouse_is_touchscreen` and grace defaults.
- A6. Multi-step game routines that are self-contained per step (they relight
  the old and the new item themselves) can be called several times in one
  frame to jump instantly: `lang_select_switch` (language window) and
  `payment_window_move_cursor` (payment window) are of this kind (read in the
  decompilation). Whether two voice/sound starts in one frame are audible as
  one is checked live.

### 2.9 Rules for every phase

- **R40 (D9).** `input_manager` gains a producer-agnostic menu-button API
  (pulse, hold, paced steps) beside the SMX provider, used by every
  controller.
- **R41 (E10).** No log line (`log_input`, the tap logger, controller debug
  output) contains touch coordinates, hit rectangles, hit element identities
  or pinpad key indices while the scene is e-amusement entry (canonical 19)
  or a PIN pad widget is visible; such lines carry `redacted` instead.
- **R42 (E2).** A touch-widget layer draws mod-owned tap targets (atlas art,
  optional text label, pressed flash, per-side placement) and hit-tests them
  before the active controller's game targets. Controllers declare their
  widgets each frame. v1 ships the layer; v2/v3 add the first widgets
  (versus CONTINUE, payment CONFIRM, PIN pad, operator-menu pad).
- **R43 (E7).** Screen roots and actor objects are found by a generic,
  bounded class scan from the live sequence object (pointer fields whose
  target's primary vtable matches a resolved class, two levels deep), never by
  per-screen hardcoded offsets. Actor cursor/state fields are derived per
  build from the functions that read them and shape-checked; a controller
  whose derivations miss degrades.
- **R44 (E3).** Commit rule outside gameplay: tap an item = focus it; tap
  the focused item = commit (START for the attributed side). A tap on an item
  whose focus is still being applied (queued steps in flight, or within
  400 ms of being focused by a tap) also commits, with the START queued behind
  the focus — so a quick double-tap is always "this one, go". The second tap
  must begin after the lift grace. Money (payment) commits only through an
  explicit mod-drawn CONFIRM widget, which a double-tap on the item never
  triggers.
- **R45 (E13).** Instant first: a tap jumps straight to the tapped item when
  the game has a safe select primitive (Component grids via
  `find_nearest_valid`; result tabs via `result_window_actor_move_index`;
  language and payment cursors via repeated self-contained steps in one
  frame, A6). Cursor walks with paced button presses are used only as the
  fallback when a derivation misses, or where the display only follows the
  game's own input path (the dancer-name keyboard and the region grid).
- **R46 (E9).** Besides button presses and grid selection, the action queue
  supports `ComponentKey` (deliver one logical key to one Component through
  the game's own `send_key_event`, after modality checks) and `ProbeKey`
  (the game's dry-run "would this key be accepted now?"), first used in v2.

### 2.10 v2 requirements

- **R50 (options overlay).** One `OptionForm` per playing side, each holding
  a wrapping vertical row grid. Tap a row = select it (`find_nearest_valid`
  on that form's grid); tap the left / right third of the focused row's value
  area = LEFT / RIGHT for that form's side (works for game rows and modpack
  `custom_options` rows alike); tap a tab row = START (next tab); vertical
  drag / wheel = row steps; tap outside the forms or right-click = back
  (pinpad 7). Rows masked by `options_scroll` are disabled and therefore not
  hit; the scroll service follows the cursor as it does for buttons. The form
  side is the side of the screen its rectangle sits on.
- **R51 (filter overlay).** Category grid (category buttons + the "return"
  and "deselect all" virtual buttons) and item grid. Tap a category = select
  + `ComponentKey(START)` on it (moves focus to its items); tap an item =
  select it in the item grid + `ComponentKey(START)` (toggle); "return" /
  "deselect all" are tapped through their clip rects and actuated by selecting
  their virtual button + START; tap outside = back. A spike in the step
  confirms the panel's own focus flag follows component-level activation (if
  not, the fallback walks focus with LEFT/RIGHT presses).
- **R52 (sort).** Tap the Sort header card on the wheel = pinpad 3 (the
  game's sort step) for the attributed side.
- **R53 (stage skip).** Tap the left / right half of the stage stepper clip
  (`skip_stage_usr`) = LEFT / RIGHT; tap the go / back buttons
  (`button_r_usr` / the left button clip) = select their virtual button +
  START.
- **R54 (pixel-follow drag; moved into v1 by D33, applies to the song wheel
  and the folder carousel).** Replaces the row-stepped drag (R22, R27) when
  its derivations resolve: during a drag the wheel grid's follow rate is set
  to 0 and its scroll offset is written so the cards track the finger; each
  half-row crossed moves the selection one row (`find_nearest_valid`) and
  re-bases the offset so the motion stays continuous; on release the rate is
  restored and the game's easing settles the card; a fling adds momentum with
  friction (time-based) before release-settling. The rate is restored on
  every exit path (release, cancel, scene change, overlay open, mod disable,
  any panic-contained error). Song previews are allowed to change per row as
  with buttons (no preview suppression in v2).
- **R55 (mode select, E6).** Tap a mode panel = focus it (selection in the
  panel's row grid and the root grid, instant); tap the focused panel =
  START for the touching side under the game's own side rules. The battle row
  is tappable only when the game shows it. Touches on an open payment window
  are ignored until v3.
- **R56 (language select, E12).** Tap a language = select it instantly
  (`lang_select_switch` called |Δ| times in one frame; walk fallback); tap the
  selected language (or double-tap) = START. Item rectangles come from the
  language clips' bounds. Only while the window is in its choosing state.
- **R57 (results detail, E5).** Window-queue phase: tap your own half =
  START for that side (fast-forward your window). Tab phase, per side: swipe
  left/right on your half = previous / next tab; tap a tab header = jump to
  it (`result_window_actor_move_index`); vertical swipe = scroll the tab
  (UP/DOWN steps). Closing: one human side entered → tap anywhere outside
  the tab headers = START (v1 behaviour); versus → a mod-drawn CONTINUE
  widget at bottom centre = START. The phase comes from the derived result
  sequence state; if that misses, the controller keeps the v1 behaviour.
- **R58 (dan break time).** Tap outside the option panel = START (press +
  release, < 500 ms); long-press = 700 ms START hold (the game's options
  toggle); option rows as R50.
- **R59 (libafp inspector).** An operator-only debug switch logs the `_usr`
  clip path under each tap (original libafp only; inert otherwise), subject
  to R41. Used to author and verify clip-name tables.

### 2.11 v3 requirements

- **R60 (e-amusement entry, per side).** Each entry window serves one side;
  a touch acts on the window under it (by half), and only for that window's
  side. The window's current step is read from its derived step state;
  unrecognized steps ignore touch.
- **R61 (login options).** The three login cards are Components in a grid:
  tap = focus (instant), tap the focused card = START. On builds without the
  login-card row (20250805), this step ignores touch.
- **R62 (two-choice steps).** New-pass sign-up vs transfer and the agreement
  YES/NO: tap an option = focus (LEFT/RIGHT press), tap the focused option =
  START. Agreement: START is only sent when YES is focused or the player
  explicitly taps the focused NO (R44); never from tap-anywhere.
- **R63 (PIN pad, E4).** During a PIN step a mod-drawn 3×4 pad (1–9, CLEAR,
  0, CANCEL) appears over that side's window, unless the SMX overlay's pinpad
  is visible for that side. Digits = `request_pinpad_pulse(side, digit)`;
  CLEAR = LEFT; CANCEL = START held + RIGHT (the game's cancel combination).
  Fixed layout by default; an operator-only `pin_pad_shuffle` key shuffles
  the digits per PIN step. Pressed keys show only a neutral flash of the
  whole pad. R41 applies.
- **R64 (dancer name).** Tap a keyboard key = walk the cursor to it with
  paced presses along the shortest path on the 10×5 wrap grid (the game's
  skip rule for empty/duplicate cells mirrored in a pure planner), then START
  (type it). `_back` and `_decision` keys work the same way. Worst case about
  0.7 s.
- **R65 (region).** Tap a region = walk (≤ 6 presses) + START; tap a page
  arrow = walk to the arrow row + START.
- **R66 (advance steps).** Credit ready, popups, league report, save result,
  guide, takeover, transfer info, connection errors: tap your own half =
  START for that side. START is rate-limited to one per 500 ms per side and
  never queued (a tap while a press for that side is still in flight is
  dropped), so taps can't pile up behind the game's network waits.
- **R67 (payment, E3).** Tap an item = move the cursor to it instantly
  (`payment_window_move_cursor` repeated in one frame, honouring the game's
  skip of unaffordable items; walk fallback); a mod-drawn CONFIRM widget
  appears beside the focused item; tapping CONFIRM = START for that side.
  The "return" item commits by tap-again (no money involved).
- **R68 (operator menu, E11).** In the operator/test menu, touch widgets at
  the menu's own touch-button positions (Up 86%,5% · Down 86%,21% · Left
  80%,13% · Right 92%,13% · Enter 80%,21% of the screen) send P1 UP / DOWN /
  LEFT / RIGHT / START. No tap-on-row in v3.

### 2.12 Amendment 4 (maintainer-directed 2026-12-15)

- **R70 (D35).** Per-side **touch pad overlay** (touch widgets): pinpad 0–9 /
  00 + INSERT CARD, toggled for one side by a 1 s hold in the lower-left (P1)
  or lower-right (P2) corner, in every scene except gameplay. Digits =
  `request_pinpad_pulse(side, k)`; INSERT CARD = `request_card_scan(side, uid)`
  with the uid from `touch_controls.p1card/p2card` (operator keys carried by
  the writer) or `smx_hardware.p1card/p2card`. Supersedes R63's PIN-step-only
  pad (R63's CLEAR/CANCEL become pad keys only while a PIN step is active).
  R41 privacy, neutral flash, optional shuffle, and suppression while the SMX
  pinpad for that side is visible.
- **R71 (D36).** R33 extends to both upper corners.
- **R72 (D37).** Replaces R64's walk: a tap on a dancer-name key types it at
  once (the game's own typing routine, or cursor move + the same key-label
  relabel the game performs, then START), walk only as fallback.
- **R73 (D38).** Replaces R65's walk: tap a region = instant focus with the
  game's own highlight relabel; tap again = confirm; horizontal swipe = page.
- **R74 (D39).** R67 confirmed: instant focus on any payment item, CONFIRM
  widget buys.
- **R75 (D40).** Coverage principle: every selectable option on every screen
  is directly tappable; gaps found by the coverage sweep become plan steps
  after Step 22.

### 2.13 Amendment 5 (maintainer playtest 2026-12-15)

- **R80 (D41).** The R70 pad reuses the SMX overlay's pinpad art, key size and
  fixed per-side placement (and its INSERT CARD button); no PIN-step shift.
- **R81 (D42).** Payment: no CONFIRM widget; tap = focus, tap the focused item
  = START, a commit counting only once the game's cursor is on the item.
- **R82 (D43).** Options overlay: tapping a tab header jumps straight to that
  tab.
- **R84 (D45).** Operator menu: the navigation buttons are the SMX overlay's
  menu-button cluster (shared SMX layout/art), replacing R68's widgets.
- **R85 (D46).** Operator menu rows are tap targets (tap = move the cursor
  there, tap the focused row = ENTER); geometry and cursor from the ark's
  test-mode page drawing; underivable pages keep buttons only.
- **R83 (D44).** Mod menu by touch: bool rows toggle on a tap anywhere on the
  row; scalar/enum values show ‹ › arrows as the decrease/increase targets;
  tapping an enum's value text = next (wrap).

### 2.14 Amendment 6 (maintainer playtest 2026-12-15)

- **R90 (D47).** Operator instance menus: a tap on an enabled row writes the
  cursor directly; stepping only when a row's enabled state is unknown.
- **R91 (D48).** Drawn exit-hint lines ("TEST + SERVICE = EXIT" etc.) are tap
  targets injecting that combination on one poll.
- **R92 (D49, D50).** The touch pad is the SMX overlay's full set: HIDE
  OVERLAY, INSERT CARD (if a card id exists), pinpad; CLEAR / CANCEL during PIN
  entry only; one style and opacity; no gaps in any configuration.
- **R93 (D51).** Options overlay tab taps jump directly (no visible walk) where
  a safe direct route exists; walk as fallback.
- **R94 (D52).** Lane cover: vertical drag on your own lane half positions the
  cover edge under the finger continuously (replaces swipe steps); two-finger
  tap still toggles.

### 2.15 Amendment 7 (maintainer-directed 2026-12-15)

- **R100 (D53).** The SMX touch overlay is retired. `touch-controls` owns the
  pad's layout model, atlas, scale / opacity rows, card ids and lift grace;
  "Pad Arrows" row (default off) provides an on-screen arrow + START cluster.
  `smx-hardware` keeps pads, lights and the Gold-cabinet force only.
- **R101 (D54).** `smx-hardware` enabled ⇒ `touch-controls` enabled (one-way
  forced dependency).

## 3. Architecture Overview

```mermaid
flowchart TB
    subgraph WT["Window thread (WndProc subclass)"]
        WP["touch_input::capture<br/>WM_POINTER / WM_TOUCH / mouse / wheel"]
    end
    Q[("raw event queue<br/>bounded, drop oldest Move")]
    WP --> Q
    subgraph GT["Game thread — input_manager::on_frame (per frame)"]
        C["coords: client → canvas"]
        CT["contacts: ids, lift grace"]
        G["gesture: tap / long-press / drag / fling / swipe / double-tap / wheel / secondary"]
        D{"dispatch by claim"}
        SMX["smx_hardware overlay<br/>(claims on Down)"]
        R["touch_controls router<br/>gates · attribution · controllers"]
        MM["mod_menu::touch"]
        TW["touch widgets<br/>(mod-drawn targets)"]
        CTL["controllers: advance · song_select · gameplay<br/>(v2: overlays · mode · language · results · break time)<br/>(v3: entry · payment · operator menu)"]
        AQ[("actuation queue")]
        EX["executor (scheduling seam)"]
        FB["feedback + cursor state"]
    end
    Q --> C --> CT --> G --> D
    D --> SMX
    D --> R
    R --> MM
    R --> TW
    R --> CTL
    TW --> AQ
    CTL --> AQ --> EX
    UT["services::ui_tree<br/>Component walk · class-scan discovery · AFP bounds"] --> CTL
    EX --> IM["input_manager<br/>menu pulses/holds · pinpad pulses"]
    EX --> GP["grid_select → find_nearest_valid"]
    EX --> SC["semantic commands<br/>component keys · language/payment/tab steps · pixel drag"]
    IM --> ARK["ark IO override → pads_poll → every screen"]
    FB --> OD["overlay_draw topmost emitters"]
    TW --> OD
```

Layering follows the repository's placement rules: device capture and
recognition are game-agnostic (`services/touch_input`), reading the game's UI
is a game-system integration (`services/ui_tree`), and policy is the mod
(`mods/touch_controls`). The mod menu's touch handling lives in the mod menu,
which owns its layout.

### 3.1 Per-frame flow

```mermaid
sequenceDiagram
    participant W as WndProc (window thread)
    participant F as frame pump (game thread)
    participant S as SMX overlay
    participant R as router
    participant C as controller
    participant X as executor
    participant G as game (next frame)
    W->>W: classify message, push RawEvent
    F->>F: drain queue → canvas → contacts → gestures
    F->>S: Down(contact)
    S-->>F: claimed? (stop here)
    F->>R: TouchEvent
    R->>R: gates (enabled, scene, menu, gameplay)
    R->>C: event + attributed side
    C->>C: hit-test ui_tree, decide
    C->>X: push ActuationCmd
    X->>X: execute (same drain, or deferred to the seam)
    X-->>G: ark override / pinpad pulse / grid selection
    F->>F: update feedback + cursor state
```

The frame pump runs after the game's own update and before the frame
finishes rendering, so Component rectangles read there are this frame's.
Synthesized presses are seen at the next frame's input poll (one frame of
latency).

## 4. Components and Interfaces

### 4.1 `services/touch_input` (new)

```
src/services/touch_input/
  mod.rs         public API, consumer registry, per-frame drain (game thread)
  capture.rs     WndProc subclass, discovery, close path, source policy, probe (log_input)
  coords.rs      client → canvas mapping                                    [pure]
  contacts.rs    contact ids, lift grace, move coalescing, velocity ring    [pure]
  gesture.rs     recognizer                                                  [pure]
```

Public API (all game-thread except where noted):

```rust
pub fn register_consumer(priority: i32, consumer: fn(&TouchEvent) -> Claim) -> usize;
pub fn remove_consumer(id: usize);
pub fn set_params(params: GestureParams);           // thresholds, grace, mouse_is_touchscreen
pub fn cursor_state() -> Option<CursorState>;       // latest mouse position/time (for R38)
pub fn set_shapes(shapes: ShapeSet);                // the active controller's requested shapes (R11)
pub fn cancel_all(reason: CancelReason);            // scene change, menu toggle, gameplay entry
pub fn installed() -> bool;
```

Consumers are called in priority order; on `TouchEvent::Down` a consumer that
returns `Claim::Claimed` owns the contact (later events of that contact go
only to it). The SMX overlay registers at priority 0, touch-controls at 100.

- **capture.rs.** Moves `smx_hardware/touch.rs`'s discovery, subclass,
  close/force-exit path and fullscreen monitor-rect mapping verbatim. Adds
  the R6 source policy, R7 feedback disabling, R8 wheel / right-click /
  activation-click handling, and pushes `RawEvent`s into a bounded queue
  (capacity 256; on overflow drop the oldest Move, never a Down/Up/Cancel).
  The WndProc body stays panic-contained and does no other work.
  Win8+/Win10 APIs (`GetPointerType`, `SetWindowFeedbackSetting`,
  `GetPointerInfo`) are resolved with `GetProcAddress` so the Win7 build
  loads. The probe's capability dump and message trace move here behind
  `log_input`.
- **coords.rs.** `CanvasMap::new(client: Rect, window: Rect, monitor: Rect,
  present: PresentMode) -> CanvasMap`; `map(client_pt) -> Option<CanvasPt>`
  (None in bars) and `map_clamped(client_pt) -> CanvasPt`. Formulas:

  | Present mode | canvas from client `(cx, cy)` in a `W×H` area |
  |---|---|
  | `Linear` (16:9) | `x = cx·1280/W`, `y = cy·720/H` |
  | `SdCrop` | `x = 160 + cx·960/W`, `y = cy·720/H` |
  | `SdLetterbox` | `s = W/1280`, `bar = (H − 720·s)/2`, `x = cx/s`, `y = (cy − bar)/s`, reject `y ∉ [0, 720)` |

  "Area" is the client rect for windowed play and the monitor rect when the
  outer window covers the monitor (the existing fullscreen rule).
- **contacts.rs.** Tracks up to 16 contacts keyed by `(Source, raw id)`;
  provisional Up with re-attach (R12); one-shot ignore for the activation
  click (R8); per-contact ring of the last 120 ms of samples for velocity.
- **gesture.rs.** Per-contact state machine (§5.3) emitting `TouchEvent`s;
  swipe and double-tap are recognized here as well and only emitted when the
  active controller's `ShapeSet` requests them (R11). Drag and long press are
  also requestable, so a controller that doesn't drag gets taps without the
  slop-exit latency mattering.

### 4.2 `services/ui_tree` (new)

```
src/services/ui_tree/
  mod.rs         init from SignatureStore, availability
  component.rs   NodeRef, walk, rect, class lookup
  classes.rs     RTTI-resolved primary vtables → UiClass
  afp_bounds.rs  named clip → canvas rect via exported libafp getters
```

```rust
pub struct NodeRef { ptr: usize, vtable: usize }        // validated on every use
pub fn class_of(n: NodeRef) -> UiClass;                 // MusicCard, GridPanel, … or Unknown
pub fn rect(n: NodeRef) -> Option<Rect>;                // world_pos + size, canvas px
pub fn visible(n: NodeRef) -> bool;                     // effective enable && last_visible
pub fn children(n: NodeRef) -> ChildIter;               // bounded (≤ 4096 nodes per walk)
pub fn hit(root: NodeRef, p: CanvasPt, accept: impl Fn(UiClass) -> bool) -> Option<Hit>;
pub fn grid_cur_index(grid: NodeRef) -> Option<usize>;
pub fn clip_rect(layer_root_clip: i32, path: &str) -> Option<Rect>;  // "*_usr" path
pub fn song_select_view() -> Option<NodeRef>;           // via the transition sequence
pub fn current_sequence() -> Option<ObjRef>;            // the live scene sequence object
pub fn discover(root: ObjRef, class: UiClass) -> SmallVec<[ObjRef; 4]>;  // class scan (R43)
pub fn derived_field<T>(obj: ObjRef, field: DerivedField) -> Option<T>;   // per-build actor state
```

`discover` scans the first 0x600 bytes of `root` at pointer alignment for
pointers to objects whose primary vtable is `class` — directly, or one level
through a `shared_ptr`/`unique_ptr` (pointer to a control block or to an
object holding the pointer) — validating every pointer with
`memory::is_readable`. Results are cached per scene and dropped on scene
change. `ObjRef` is `NodeRef` for non-Component actors (pointer + vtable,
validated on use). `DerivedField` names a per-build offset resolved in
`SignatureStore` from the function that reads it (§4.6); the accessor
returns `None` when unresolved or the object fails its vtable check.

Component facts the module relies on (all builds; offsets are taken from the
derivations in §4.6, never hardcoded):

| Field | Meaning |
|---|---|
| `+0x00` | primary vtable |
| `+0x60` | parent |
| `+0x68` | children (`std::vector<Component*>`) |
| `+0x88 / +0x90` | position relative to parent (f64) |
| `+0xA0 / +0xA8` | size (f64) |
| `+0xB8` | own enable (effective = AND up the parent chain) |
| `+0xB9` | enabled and on screen as of the last update |

- `rect` = `[world_pos, world_pos + size]`, computed by walking parents
  (bounded depth 32) rather than calling the game's `world_pos`.
- `hit` walks depth-first, skips subtrees that are not effectively enabled or
  not visible, tests children before parents and later siblings first, and
  returns the deepest node whose class is accepted, with its parent grid and
  child index.
- Every pointer read is guarded by `memory::is_readable` and the node's
  vtable must be in the resolved class table or have `update_visibility` in
  slot 5 (the shared Component update), else the node is skipped.
- `song_select_view` reuses the existing loader-chain walk: the current
  transition sequence's active child, the derived
  `selectmusic_view_child_offset`, identity-checked against the derived
  `selectmusic_view_vftable`.
- `clip_rect` resolves a clip with `afp_layer_mc_refer`, reads
  `afp_mc_get_param(0x1025)` (own-space bounds `l, r, t, b`) and
  `afp_mc_get_param(0x100F)` (global 2×3 matrix including the layer
  placement), transforms the four corners and returns their bounding box. It
  also requires `afp_mc_get_param(0x1007)` (visible). Exports are resolved by
  name.

### 4.3 `mods/touch_controls` (new)

```
src/mods/touch_controls/
  mod.rs          Mod impl, enable/disable, config load/persist, mod-menu rows
  router.rs       gates, attribution, controller selection, consumer callback
  attribution.rs  side rule                                                  [pure]
  actuation.rs    ActuationCmd queue, executor, scheduling seam, pacing
  semantic.rs     game-routine commands (component keys, probes, language/payment/tab steps, pixel drag)
  focus.rs        commit rule: focused / pending-focus tracking (R44)            [pure]
  widgets.rs      touch-widget layer: layout, hit-test, pressed state, rendering (R42)
  privacy.rs      redaction predicate shared by every log path (R41)
  controllers/
    advance.rs      R20
    song_select.rs  R21–R29
    wheel_math.rs   row-step / fling planning                                [pure]
    gameplay.rs     R30–R32
    options.rs      v2 R50, R58 (shared option-row handling)
    filter.rs       v2 R51
    stage_skip.rs   v2 R53
    pixel_drag.rs   v2 R54 (+ pixel_drag_math.rs, pure)
    mode_select.rs  v2 R55
    language.rs     v2 R56
    results.rs      v2 R57
    break_time.rs   v2 R58
    entry.rs        v3 R60–R66 (+ keyboard_walk.rs, region_walk.rs, pure)
    payment.rs      v3 R67
    operator.rs     v3 R68
  feedback.rs     ripple, press highlight, cursor (topmost emitter)
```

- **Router.** Registered as a `touch_input` consumer at priority 100. Gates,
  in order: mod enabled; `mod_menu::is_open()` → forward to `mod_menu::touch`
  and stop; the corner long-press detector (R33) observes every contact that
  starts in the corner; scene known (`scene_manager::current_scene() ≥ 0`);
  pick the controller whose `accepts(scene, &context)` is true (at most one);
  otherwise ignore. Within the chosen controller, its declared widgets are
  hit-tested before its game targets (R42). Controllers may delegate to
  sub-controllers for sub-screens: song select hands events to `options.rs`,
  `filter.rs` or `stage_skip.rs` while that overlay is the effectively
  enabled panel (v2), and break time hands its option panel to `options.rs`.
  On `scene_manager::on_scene_change` → `touch_input::
  cancel_all` and clear controller state. Attribution (R14, R32) computed with
  `stage_records::side_entered` and `multiplayer_bot::is_bot_side`.
- **Controllers** implement:

  ```rust
  trait Controller {
      fn accepts(&self, scene: i32, ctx: &FrameContext) -> bool;
      fn on_event(&mut self, ev: &TouchEvent, ctx: &mut FrameContext, out: &mut ActuationQueue);
      fn tick(&mut self, now_ms: u64, ctx: &mut FrameContext, out: &mut ActuationQueue) {} // fling, pacing
      fn highlight(&self) -> Option<Rect> { None }
      fn shapes(&self) -> ShapeSet { ShapeSet::TAP_ONLY }
      fn widgets(&self, _ctx: &FrameContext, _out: &mut WidgetList) {}
      fn on_widget(&mut self, _id: WidgetId, _ctx: &mut FrameContext, _out: &mut ActuationQueue) {}
  }
  ```

- **advance.rs** — `accepts` for the R20 scene list; `Tap` → `MenuPulse{side,
  Start}`; results detail only when exactly one human side is entered.
- **song_select.rs** — `accepts` when `ui_tree::song_select_view()` resolves.
  Each event finds the active window by which panel under the View is
  effectively enabled (`MusicPanel`, `FolderPanel`, `DifficultyPanel`) — no
  View field offsets are needed, because the game disables every hidden panel
  and the wheel while an overlay is open.
  - *Wheel* (MusicPanel → its `GridPanel` → items): hit-test classes
    `MusicCard, FolderHeaderCard, FilterCard, SortCard, FunctionMenuCard,
    FunctionCard, EmptyContentCard`. Tap on child *i* ≠ current →
    `GridSelect{wheel, i}` + `MoveSound`, recorded in `focus.rs`; tap on the
    current child, or on the child still pending focus from a previous tap
    (R44) → `MenuPulse{side, Start}` queued behind the selection. Shapes:
    drag, long press, and swipe while the folder frame is armed. Long-press → `MenuHold{side, Start, 700 ms}`.
    Drag/fling/wheel → `wheel_math` plans row steps from the item rectangles:
    the row pitch is the distance between the current item's top and the
    nearest top in the adjacent row, and the target is the selectable item in
    that row whose centre x is nearest the current item's; each planned step
    is a `GridSelect`. Fling steps are spaced 60 ms, growing ×1.25 per step,
    until the planned speed drops below `fling_min_px_s`.
  - *Difficulty window*: per side *p*, slot rects from `clip_rect` on
    `difficulty%dp_usr/dif%02d_usr` in the panel's root clip
    (`music_difficulty_root`); the current slot is the slot whose clip shows
    the selected label (falls back to: tap = UP/DOWN toward the tapped slot
    one step at a time, re-evaluated each step). Tap current → `MenuPulse{p,
    Start}`; other slot → `MenuSteps{p, Up|Down, n}`.
  - *Ten-key legend*: rects from `clip_rect` on
    `side_%dp_usr/tenkey%dp_usr/tenkey<k>_usr` in `select_music_root`;
    tap → `PinpadPulse{p, k}`.
  - *Folder window*: FolderPanel → `GridPanel` → `FolderCard`s as for the
    wheel; while a `FolderFrame` child is effectively enabled, horizontal
    swipe → `MenuPulse{side, Left|Right}` and tap on its rect →
    `MenuPulse{side, Start}`.
  - *Secondary click* → `PinpadPulse{side, 7}` when `right_click_back`.
- **gameplay.rs** — `accepts` scene 28 when `gameplay_gestures` and at least
  one of the two mods is enabled; requests `ShapeSet { swipe, double_tap }`
  (no drag, no long press); `Swipe{Left}` → `PinpadPulse{side, 1}`, `Swipe{Right}` →
  `PinpadPulse{side, 3}` (if `quick_restart_or_fail::is_enabled()`);
  `DoubleTap` right/left → `PinpadPulse{side, 9 / 7}` (if
  `training_mode::is_enabled()`). Single taps, drags and long presses are
  dropped.
- **focus.rs** (pure) — per controller, the item focused by the last tap and
  its deadline: `on_tap(item, now) -> TapIntent { Focus | Commit }` where
  Commit = the item is the game's current selection, or equals the pending
  item and `now < deadline` (focus actions still queued, or within 400 ms of
  being applied). Every controller with focusable items uses it, so the
  commit rule is identical everywhere.
- **widgets.rs** — `WidgetSpec { id, rect, art: WidgetArt, label:
  Option<&'static str>, side: Option<usize> }` collected from the active
  controller each frame; hit-tested by the router before the controller's
  game targets; a tap calls `Controller::on_widget`. Rendering: atlas quads on
  the touch-controls topmost emitter plus a pool of 16 `TextWidget`s created
  once at enable on the render thread and reused (the game never returns
  widget nodes). A widget's pressed state flashes ≥ 150 ms. Widgets are
  hidden while the mod menu is open. v1 ships the layer with no widgets in
  use.
- **privacy.rs** — `redact() -> bool` (scene 19, or any PIN-pad widget
  visible) consulted by every log statement that would carry a coordinate,
  rectangle, hit identity or key index (R41); the capture's `log_input` uses
  the same predicate through an atomic the router updates.
- **semantic.rs** — game routines behind `ActuationCmd::Semantic` (§5.2):
  `send_key_event` for `ComponentKey`, the game's dry-run routine for
  `ProbeKey`, `lang_select_switch`, `payment_window_move_cursor`,
  `result_window_actor_move_index`, and the pixel-drag offset/rate writes.
  Each command re-validates its target object's vtable and the screen's
  state (§5.4 pattern) before calling, and each resolves to "unavailable"
  (controller falls back) when its derivation missed.
- **actuation.rs** — a FIFO of `ActuationCmd` executed by
  `Executor::drain()`. v1 calls `drain()` at the end of the frame pump's
  touch processing (same frame, same thread). Multi-step commands
  (`MenuSteps`, fling steps) are paced by `tick`. `GridSelect` re-validates its
  target before calling (§5.4). If the step-2 spike shows the frame pump is
  unsafe, `drain()` moves into a detour on `InputEventDispatcher::onUpdate`
  (primary-vtable slot 7, owned by this mod) and nothing else changes.
- **feedback.rs** — one topmost emitter (§4.5) drawing, from atomics written
  by the frame pump: ripples (≤ 8 live, 250 ms, radius 0→48 px, alpha
  fading), the controller's `highlight()` rectangle (translucent fill +
  2-px outline, held ≥ 150 ms), and the cursor (R38). Textures come from a
  generated atlas `data_mods/touch_controls/touch_feedback_atlas.png`
  (ring + arrow), produced by `scripts/gen_touch_feedback_atlas.py`; when the
  atlas is missing, untextured square outlines and a crosshair are drawn
  instead.
- **mod.rs** — reads/persists `touch_controls` (R3, whole section); registers
  GLOBAL SETTINGS rows: Feedback, Cursor, Right-click = Back, Mouse is a
  touchscreen, Lift grace, Mouse lift grace, Gameplay gestures; registers the
  consumer and the frame callback; `is_active()` = capture installable and
  `input_manager` available.

### 4.4 `mod_menu::touch` (new file in the existing mod)

```rust
pub fn toggle_from_touch(side: usize);                  // R33
pub fn on_touch(ev: &TouchEvent) -> bool;               // R34, true = consumed (always while open)
```

Hit-tests the menu's own layout constants in `src/mods/mod_menu/render.rs`
(modal 60,60 1160×600; tab labels from x 100, pitch 260, y 116; rows from
y 156 (190 on PLAYER), pitch 34, 12 visible; value area = right half of the
row bar; scrollbar x 1200) and drives the existing model: `TabNav::set_active`,
the navigator's selection, `activate_selected(false/true)`,
`follow_scroll`/page scroll, `try_switch_player_side`, close. Rows are
re-hit-tested after every rebuild. `open()`/`close()` become callable through
`toggle_from_touch`.

### 4.5 Changes to existing components

| Component | Change |
|---|---|
| `src/services/input_manager.rs` (R40) | Producer-agnostic menu injection beside the SMX provider: `request_menu_injection()` (declares a consumer, forces the lazy IO-dispatcher detour install like `request_pinpad_injection`), `request_menu_pulse(player, MenuButton)` (held 3 dispatcher frames, then released ≥ 3), `request_menu_hold(player, MenuButton, ms)`. OR'd into the menu override independently of `SMX_INJECTION_ACTIVE`. Per-player FIFO so steps are separated. SMX's provider path is unchanged |
| `src/services/overlay_draw/mod.rs` | Topmost emitter becomes an ordered list: `add_topmost_emitter(order, fn()) -> id`, `remove_topmost_emitter(id)`. SMX overlay order 100 (drawn last), touch feedback order 50. The old setter becomes a thin wrapper until SMX migrates (same change) |
| `src/mods/smx_hardware/` | `touch.rs` loses capture (moved) and keeps its overlay hit-test/press logic as a `touch_input` consumer at priority 0 (down → hit-test → Claimed; up/cancel → release). Its debounce row writes `touch_input`'s grace. `touch_probe.rs` removed. v3: exposes `pinpad_visible(side)` |
| `src/mods/custom_resolution/letterbox.rs` | Publishes the effective present mode passed to the engine (atomic, per call) via `custom_resolution::present_mode() -> PresentMode` |
| `src/mods/quick_restart_or_fail.rs`, `src/mods/training_mode/mod.rs` | `pub fn is_enabled() -> bool` (their enable state) |
| `src/core/signatures.rs` | R19 fix; new signatures and derivations (§4.6) |
| `src/mods/mod_trait.rs` | `touch-controls` added to `DEFAULT_OFF_MODS` |
| `src/lib.rs` | construct/register the mod; `ui_tree::init` and `touch_input` init after the signature scan |
| `scripts/game_nav/` | `click.sh X Y`, `drag.sh X1 Y1 X2 Y2 [ms]`, `scroll.sh X Y notches` (canvas coords → CrossOver window via macOS UI scripting or `cliclick`) |
| `README.md` | Touch Controls section: devices, gestures, settings, Windows edge-swipe policy |

### 4.6 Signatures and derivations

All are added to `src/core/signatures.rs` and swept across the seven builds
(`scripts/validate_signatures.sh`, plus `scripts/sig_harness/shape_diff.py`
for every byte read at `match+N`). Values verified during research:

| Name | Route | 20250805 | 20260915 | 20261124 |
|---|---|---|---|---|
| `component_world_pos` | AOB `40 53 48 83 EC 40 48 8B 81 88 00 00 00 48 8B DA 48 89 02 48 8B 81 90 00 00 00 48 89 42 08 48 8B 81 98 00 00 00 48 8B 49 60 48 89 42 10 48 85 C9` (unique ×7; pins `+0x60/+0x88/+0x90/+0x98`) | `0x455d0` | `0x467a0` | `0x45800` |
| `component_in_view` | AOB `48 81 EC 88 00 00 00 48 8B 81 88 00 00 00 0F 29 74 24 70 4C 8B C1 48 89 44 24 20` (unique ×7); size offsets `+0xA0/+0xA8` from its `ADDSD` operands (shape-checked) | `0x458c0` | `0x46a90` | `0x45af0` |
| `component_update_visibility` | AOB `48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 80 B9 BA 00 00 00 00 48 8B D9 75 ?? C6 81 BA 00 00 00 01 48 8B 49 60` (unique ×7); `+0xB8/+0xB9` from its body (shape-checked) | `0x459d0` | `0x46ba0` | `0x45c00` |
| primary vtables | `find_vtable_by_rtti` (fixed) on `.?AV<Class>@…@sequence@@` for Component, GridPanel, InputEventDispatcher, View, MusicPanel, MusicCard, FolderHeaderCard, FilterCard, SortCard, FunctionMenuCard, FunctionCard, EmptyContentCard, FolderPanel, FolderCard, FolderFrame, DifficultyPanel, SidePanel | present ×7 | | |
| `grid_find_nearest_valid` | 5th direct `E8` call in `GridPanel::onUpdate` (primary vtable slot 7) | `0x48800` | `0x49850` | `0x48940` |
| `grid_cur_index_offset` | the only `[rcx+disp32]` field in `grid_find_nearest_valid` (`0x168` ×7) | `0x168` | `0x168` | `0x168` |
| `component_children_offset` | the `vector` begin/end pair read by `update_visibility`'s child loop (`0x68` expected), shape-checked | | | |
| existing | `selectmusic_view_vftable`, `selectmusic_view_child_offset`, the transition-sequence active-child walk, `input_manager`'s ark derivations | | | |

v2/v3 derivations (each added and swept in the plan step that first needs it;
addresses @20260915 from the decompilation; "×7" = already confirmed unique
on all seven builds):

| Phase | Name | Route |
|---|---|---|
| v2 | `send_key_event` | body AOB `8B 79 0C 8B 71 08 45 33 E4 4C 89 65 E0 41 8D 4C 24 20 E8` at function+0x24 (`0x4e640`; ×7) |
| v2 | `send_key_to_grandparent` (dry-run probe) | callee of the TenkeyPanel legend's getter lambda (`0x1a5d20`) |
| v2 | grid follow rate / scroll offset (`+0x120`, `+0x150/+0x158`) | operands of `follow_target_offset` (1st call of `GridPanel::onUpdate`; field set identical ×7) |
| v2 | OptionPanel, OptionForm, OptionTab, FilterPanel, FilterCategoryButton, FilterButton, VirtualButton, VirtualSelectBox, StageSkipPanel, StylePanel, SelectStyleSequence, TabHeader, BreakTimeSequence | primary vtables via RTTI (present ×7) |
| v2 | LanguageWindowActor, `lang_select_switch` (`0xa5cb0`), its index field (`+0xc0`, read by it), the window's state-stack state | RTTI; AOB on the switch's body; operand derivation |
| v2 | ResultSequence state, `result::WindowActor`, `result_window_actor_move_index` (`0xc6270`; prologue matches 20261124 `0xc6010`, 20250805 `0xbc3f0`), tab index (`+0xc8`) | RTTI; AOB; operand derivations from the state-machine switch and the move function |
| v3 | EAmEntryWindowActor, its player (`+0x110`), current step id, keyboard cursor (`+0x1fc`), region index / row / page (`+0x200/+0x204/+0x208`), LoginCard | RTTI; operands of the step dispatcher (`0x88560`) and of the name/region step functions (prologues differ on 20250805/20261124: AOBs per build family) |
| v3 | PaymentWindowActor, `payment_window_move_cursor` (`0xac7c0`), cursor (`+0xc8`), item types (`+0xa8`) | RTTI; AOB; operands |
| v3 | operator menu active | ark test-mode state (derivation chosen in the v3 step; fallback: widgets only after the operator's TEST press is seen in scene 1) |

### 4.7 v2 controllers

- **options.rs** (song-select options overlay and dan break time's panel):
  discover `OptionPanel` under the View; its `OptionForm`s; each form's row
  `GridPanel` (the form's only GridPanel child). Tap row → `GridSelect` +
  focus; tap a value third → `MenuPulse{form_side, Left|Right}` after the
  row is current (queued behind the selection); tab row → `MenuPulse{side,
  Start}`; drag/wheel → row steps; outside → `PinpadPulse{side, 7}`. Form side
  = `rect.x + rect.w/2 < 640 ? P1 : P2`.
- **filter.rs**: discover `FilterPanel`; its two grids identified by their
  children's classes (category buttons vs filter buttons). Tap category →
  `GridSelect(category grid)` + `ComponentKey{category button, START}`; tap
  item → `GridSelect(item grid)` + `ComponentKey{filter button, START}`;
  "return" / "deselect all" → their virtual buttons via `GridSelect` +
  `ComponentKey(START)`, hit through `button_return_usr` and
  `switch_usr/button_usr` clip rects. Spike: does the panel's focus flag
  follow? Fallback: LEFT/RIGHT walk between grids.
- **stage_skip.rs**: `skip_stage_usr` halves → LEFT/RIGHT; `button_r_usr` /
  left button clip → select the virtual button + START.
- **pixel_drag.rs**: owns the wheel drag when its fields resolve (R54);
  writes the scroll offset from the frame pump (the next `GridPanel::onUpdate`
  lays out from scratch and adds the offset, so the write is consumed in
  order) and restores `rate = 0.75`-as-read on every exit path through a
  drop guard plus scene/menu/disable hooks. `pixel_drag_math.rs` (pure):
  offset re-basing on row crossings, momentum with friction.
- **mode_select.rs**: discover `SelectStyleSequence`'s root `GridPanel` and its
  two row grids; StylePanel rects; tap → `GridSelect(row grid)` and
  `GridSelect(root grid, row)`; commit → `MenuPulse{touching side, Start}`.
  The `PaymentWindowActor`s' presence (discovered) blocks touch until v3.
- **language.rs**: discover `LanguageWindowActor`; require the choosing
  state; item rects from the language clips' bounds (names from the game's
  language-name table, verified with the inspector); tap → `Semantic::
  LanguageStep{dir, count}` (instant) with a `MenuSteps` fallback; commit →
  `MenuPulse{side, Start}` (cabinet-wide screen: attributed side).
- **results.rs**: discover `ResultSequence` and its two `result::WindowActor`s;
  phase from the derived state; tab headers are `TabHeader` Components in the
  actor's tab grid; tap header → `Semantic::ResultTab{actor, delta}`; swipe →
  `MenuPulse{side, Left|Right}`; vertical swipe → `MenuSteps{side, Up|Down}`;
  versus CONTINUE widget → `MenuPulse{side, Start}`.
- **break_time.rs**: tap → `MenuPulse{side, Start}`; long press →
  `MenuHold{side, Start, 700}`; option panel delegated to options.rs.
- **inspector** (debug, in `ui_tree`): the libafp internal hit-test (walker
  AOB, current-layer global, recursive hit-test) logging the `_usr` path,
  guarded by R41.

### 4.8 v3 controllers

- **entry.rs**: discover both `EAmEntryWindowActor`s; window under the touch
  by its side; dispatch on the derived step id:
  - login options → `LoginCard` grid: `GridSelect` + commit START;
  - sign-up/transfer, agreement → LEFT/RIGHT focus, START commit (agreement
    START only per R62); option rects from the body clip's bounds;
  - PIN steps → PIN pad widget (R63) over the window's rect, digits
    `PinpadPulse`, CLEAR `MenuPulse(Left)`, CANCEL `MenuHold(Start)` +
    `MenuPulse(Right)`; hidden when the SMX overlay pinpad for that side is
    visible (`smx_hardware` exposes `pinpad_visible(side)`);
  - dancer name → `keyboard_walk.rs` (pure: shortest wrap path with the skip
    rule, input = cursor, target, the grid's key table) → `MenuSteps` + START;
  - region → `region_walk.rs` (pure: the game's row/column/arrow-row moves)
    → `MenuSteps` + START;
  - advance steps → own-half tap = START, rate-limited (R66).
- **payment.rs**: discover `PaymentWindowActor`s; item rects from the
  window's clips; tap → `Semantic::PaymentCursor{actor, target}` (instant,
  repeated `payment_window_move_cursor` in one frame until the cursor equals
  the target or a full cycle passes) with a `MenuSteps` fallback; CONFIRM
  widget beside the focused item → `MenuPulse{side, Start}`; "return" commits
  by tap-again.
- **operator.rs**: five widgets at the native touch-button percentages
  (R68) → `MenuPulse{P1, …}`.

### 4.9 Extension points (what later phases add, and nothing else)

| Later phases add | Through |
|---|---|
| A new screen | a `Controller` impl + its `accepts` gate + entries in the router's list |
| Mod-drawn targets | `Controller::widgets` / `on_widget` and atlas cells |
| New gestures | a `ShapeSet` request; recognizer shapes already exist |
| New game actions | an `ActuationCmd::Semantic` variant in `semantic.rs` |
| New screen objects / state | `UiClass` entries, `discover`, `DerivedField` entries |
| New clip targets | `clip_rect` name tables |
| New settings | rows + keys in the `touch_controls` section writer |

The capture, recognition, coordinate mapping, router gates, attribution,
commit rule, privacy predicate and feedback rendering are complete in v1 and
are not modified by v2/v3.

## 5. Data Models

### 5.1 Events

```rust
pub enum Source { Touch, Pen, Mouse }

pub enum RawKind { Down, Move, Up, Cancel, Wheel { delta: i32 }, Secondary }

pub struct RawEvent { source: Source, id: u32, kind: RawKind, client: (i32, i32), qpc_ms: u64 }

pub struct CanvasPt { x: f32, y: f32 }                 // 1280×720 logical canvas

pub enum TouchEvent {
    Down      { contact: u32, at: CanvasPt, source: Source },
    Tap       { contact: u32, at: CanvasPt },
    LongPress { contact: u32, at: CanvasPt },
    DragStart { contact: u32, at: CanvasPt },
    Drag      { contact: u32, at: CanvasPt, delta: (f32, f32) },
    DragEnd   { contact: u32, at: CanvasPt, velocity: (f32, f32) },
    Swipe     { contact: u32, start: CanvasPt, dir: Direction },      // only if requested
    DoubleTap { at: CanvasPt },                                       // only if requested
    Wheel     { at: CanvasPt, rows: i32 },
    Secondary { at: CanvasPt },
    Cancel    { contact: u32 },
}

pub enum Claim { Pass, Claimed }

pub struct GestureParams {
    tap_slop: f32, mouse_slop: f32, long_press_ms: u32, fling_min: f32,
    grace_touch_ms: u32, grace_mouse_ms: u32, mouse_is_touchscreen: bool,
    wheel_rows_per_notch: i32,
}

pub struct ShapeSet { drag: bool, long_press: bool, swipe: bool, double_tap: bool, two_finger_tap: bool }

pub enum Direction { Left, Right, Up, Down }
```

### 5.2 Actuation

```rust
pub enum MenuButton { Start, Left, Right, Up, Down }

pub enum ActuationCmd {
    MenuPulse   { side: usize, button: MenuButton },
    MenuHold    { side: usize, button: MenuButton, ms: u32 },
    MenuSteps   { side: usize, button: MenuButton, count: u32 },   // paced ≥ 100 ms apart
    PinpadPulse { side: usize, key: usize },                       // 0..=9, 10 = "00"
    GridSelect  { target: GridTarget },
    MoveSound,
    ComponentKey { target: NodeRef, key: i32, side: usize },       // v2: send_key_event
    ProbeKey    { target: NodeRef, key: i32, reply: ProbeSlot },   // v2: dry-run, result read next frame
    Semantic    (SemanticCmd),                                     // v2/v3
    After       { id: CmdId, then: Box<ActuationCmd> },            // commit queued behind a focus (R44)
}

pub enum SemanticCmd {
    LanguageStep  { window: ObjRef, dir: MenuButton, count: u32 },  // one frame, A6
    PaymentCursor { window: ObjRef, target: i32 },                  // one frame, A6
    ResultTab     { actor: ObjRef, delta: i32 },
    PixelDrag     { grid: NodeRef, offset_y: f64 },                 // rate forced to 0 while held
    PixelRelease  { grid: NodeRef },                                // restore rate
}

pub struct GridTarget {
    grid: NodeRef,           // the GridPanel
    index: usize,            // child index
    child: NodeRef,          // the child seen at hit-test time (identity check)
}

pub enum TapIntent { Focus, Commit }                // focus.rs (R44)

pub struct WidgetSpec {                             // widgets.rs (R42)
    id: WidgetId, rect: Rect, art: WidgetArt,
    label: Option<&'static str>, side: Option<usize>,
}

pub enum DerivedField {                             // ui_tree (R43), resolved per build
    LanguageIndex, LanguageState, ResultPhase, ResultTabIndex,
    EntryStep, EntryPlayer, NameCursor, RegionIndex, RegionRow, RegionPage,
    PaymentCursor, PaymentTypes,
}
```

### 5.3 Contact / gesture state machine

```mermaid
stateDiagram-v2
    [*] --> Pressed: Down (Tap/press highlight starts)
    Pressed --> LongPressed: still ≥ long_press_ms within slop
    Pressed --> Dragging: moved beyond slop
    Pressed --> Lifted: Up (provisional)
    Lifted --> Pressed: Down within grace and 40 px (re-attach)
    Lifted --> [*]: grace expired → Tap
    LongPressed --> [*]: Up → (LongPress already emitted)
    Dragging --> Dragging: Move → Drag
    Dragging --> [*]: Up → DragEnd (+ fling velocity) / Swipe if shape matches
    Pressed --> [*]: Cancel
    Dragging --> [*]: Cancel
    LongPressed --> [*]: Cancel
```

Double-tap (gameplay only): two Tap results within 400 ms and 80 px, the
second Down after the first contact's grace expired.

### 5.4 GridSelect execution

```mermaid
flowchart LR
    A[GridSelect] --> B{grid and child readable,<br/>vtables match?}
    B -- no --> X[drop, debug log]
    B -- yes --> C{grid effectively enabled<br/>and visible?}
    C -- no --> X
    C -- yes --> D{children[index] == child?}
    D -- no --> X
    D -- yes --> E["find_nearest_valid(grid, index)"]
    E --> F[MoveSound if cur_index changed]
```

`MoveSound` plays the folder's move sound through the same path the panel
uses after a real step (resolved in plan step 4; if unavailable, the jump is
silent).

### 5.5 Configuration

```json
"touch_controls": {
  "feedback": true,
  "cursor": true,
  "right_click_back": true,
  "mouse_is_touchscreen": false,
  "lift_grace_ms": 150,
  "mouse_lift_grace_ms": 0,
  "gameplay_gestures": true
}
```

Operator-only keys (`tap_slop_px`, `mouse_slop_px`, `long_press_ms`,
`fling_min_px_s`, `wheel_rows_per_notch`, `log_input`, and from v2/v3
`afp_inspector` and `pin_pad_shuffle`) may appear in the same
section; the writer carries them through unchanged from the enable-time
snapshot so a mod-menu edit never drops them.

## 6. Error Handling

| Failure | Behaviour |
|---|---|
| Game window not found | Paced 2 s retries (existing logic); nothing else runs |
| `SetWindowLongPtrW` fails | Blocklist the window, try the next candidate (existing logic) |
| Pointer APIs missing (Win7, Wine) | WM_TOUCH / mouse paths only; one INFO line |
| Raw queue overflow | Drop the oldest Move; Down/Up/Cancel never dropped; one WARN per boot |
| Panic in WndProc or frame pump | `catch_unwind`; message forwarded unchanged / frame skipped; one WARN |
| `ui_tree` anchor missing on a build | `ui_tree::available()` false → song-select taps fall back: wheel tap = nothing, drag/wheel = UP/DOWN `MenuSteps`, tap on the wheel area = START; one WARN |
| `grid_find_nearest_valid` missing | same fallback as above for selection only |
| AFP clip not found / not visible | that element is not tappable; one debug line per clip per scene |
| libafp bounds getters missing | difficulty slots and ten-key legend not tappable; WARN once |
| `input_manager` IO-dispatcher detour unavailable | menu-button actuation unavailable → only pinpad/semantic actuation; `is_active()` false if both are unavailable |
| Pinpad injection unavailable | ten-key legend, right-click back and gameplay gestures inert; WARN once |
| Node pointer stale at execution | `GridSelect` dropped (§5.4) |
| `custom_resolution` present mode unknown | 16:9 mapping; INFO once |
| Scene unknown (`-1`) | all controllers off |
| Mod menu open | router exclusive to `mod_menu::touch` |
| Game-thread work budget | drain + hit-test + execute bounded: ≤ 64 raw events, ≤ 4096 nodes walked per frame; overflow defers to the next frame |
| `discover` finds no object / more than one candidate | controller inert for that scene (more than one: the first whose vtable re-validates), one WARN per scene class |
| `DerivedField` unresolved on a build | the feature that needs it falls back (instant select → button walk; phase-aware results → v1 behaviour; entry step → that window ignores touch); one WARN per field per boot |
| Semantic routine missing | same fallback as its derivation; `semantic.rs` never calls an unresolved address |
| Pixel drag interrupted (cancel, scene change, overlay open, panic, mod disable) | the grid's follow rate is restored before anything else runs; if the grid object is gone, nothing is written |
| Component key bypasses modality | `ComponentKey` only after modality checks: target effectively enabled and visible, its panel the one the game currently routes input to (the only effectively enabled overlay/window) |
| PIN pad shown while the SMX pinpad is visible | not drawn (R63) |
| Payment window without CONFIRM | money items never commit by tap; only the CONFIRM widget sends START |

Rules carried from the repository: no `unwrap`/`expect`/indexing in hook or
frame callbacks; every game pointer probed before dereference; no lock held
across `widget_renderer::run_on_render_thread`; never actuate from init or a
background thread.

## 7. Testing Strategy

1. **Pure host tests** (`scripts/validate_touch_controls.sh`, mounting the
   `crate::`-free files by `#[path]`): `coords.rs` (all present modes, bars,
   fullscreen offsets), `contacts.rs` (flutter re-attach, activation-click
   ignore, id collisions across sources), `gesture.rs` (tap/long-press/drag/
   fling/swipe/double-tap thresholds, flutter never forming a double-tap,
   held > 1 s disqualifying a swipe, cancel), `attribution.rs` (every
   entered/bot/versus combination), `wheel_math.rs` (row pitch, nearest
   column, header rows, wrap, fling decay), the `mod_menu::touch` hit
   mapping, and the `input_manager` pulse/hold pacing model if it is split
   into a pure file. Synthetic traces include the Win8+ triple-delivery case.
2. **Signature sweep** for every new anchor and derived offset on all seven
   builds, with `shape_diff.py` on every derived offset.
3. **Diagnostic overlays** (debug rows, operator-only): outline every
   visible hit-testable Component rect and every resolved clip rect; log each
   tap's canvas point, hit class, rect, child index and resulting command.
4. **Mac dev loop**: CrossOver + mouse, driven by `scripts/game_nav/click.sh`
   / `drag.sh` / `scroll.sh` plus `screenshot.sh`, for title → song select →
   tap/drag/decide → gameplay swipe/double-tap → results.
5. **Windows touch monitor** (capacitive): pointer path, multi-contact versus
   halves, feedback disabling, DPI.
6. **SMX cabinet**: the probe log first (device class, delivery paths, DPI),
   then IR flutter tuning, SMX overlay coexistence and the close path.
7. **v2/v3 pure tests** in the same harness: `focus.rs` (focus/commit,
   pending focus, double-tap within/after grace, money exception),
   `pixel_drag_math.rs` (offset re-basing, momentum, wrap),
   `keyboard_walk.rs` (shortest path with wrap and the skip rule against the
   game's key table), `region_walk.rs` (page arrows, partial last page),
   widget hit-testing and PIN-pad layout/shuffle, the privacy predicate.
8. **v2/v3 live checks**, each in its own plan step: filter focus after a
   component key; one audible voice per instant language jump; payment cursor
   jumps over unaffordable items; results phase derivation; entry step ids on
   both build families (20250805 vs 20260224+); the PIN pad never logs.
9. **Regression**: SMX overlay buttons and pinpad, mod menu by buttons,
   quick restart/fail and training scrub by pinpad, `options_scroll`,
   `custom_options`, `fps-unlock`, versus/doubles/bot sides, 4:3 SD output.

## 8. Appendix A — Research findings the design rests on

### A.1 The game's input pipeline

Each frame `pads_poll` reads the ark exports (`arkMDXGetStart/Left/Right/Up/
Down`, panels, `arkMDXGet10Key`, the e-amusement hold) into a 29-button state
per player. Older screens read its trigger/repeat words directly; the three
`sequence::` screens with an `InputEventDispatcher` (song select, mode
select, dan break time) turn the held bits into `InputEvent { set<int> keys;
int player; int consumed; bool pressed }` — no coordinates. START fires on
release on dispatcher screens (a hold ≥ 500 ms is a long press instead);
other keys auto-repeat after 200 ms, throttled to one step per 0.2 s. When
LEFT+RIGHT or UP+DOWN are both held, the earlier-pressed one is dropped.
Synthesized presses at the ark level reach every screen and the operator
menu; the modpack already does this for the SMX overlay.

### A.2 The Component framework

`sequence::Component` is a rectangle tree in the 1280×720 canvas (fields in
§4.2). The owner updates the root once per frame; each node's visibility
flag is "effectively enabled and within the screen widened by 20%". Visual
components place their clip at the rect each frame. Selection in a
`GridPanel` (`cur_index +0x168`) always goes through a deselect/select pair
whose callbacks carry the side effects (selecting a `MusicCard` sets the
current song and starts the preview); writing `cur_index` directly skips
them. `find_nearest_valid(grid, i)` is the game's own "select child i".
Input reaches the focused leaf first and the first matching handler wins;
the song-select View only forwards input to the shown panel, and hidden
panels are disabled.

### A.3 Song select structure

`SelectMusicSequence` → `View` (a full-screen Component) → panels
(MusicPanel, FolderPanel, DifficultyPanel, SidePanel, MusicInfoPanel, the
overlays). The wheel is `MusicPanel` (402×720 at x 439) → `GridPanel`
(3 columns, vertical flow, optional wrap) → items: a full-width "Back" header,
in ALL MUSIC the Filter and Sort headers, `MusicCard`s (134×190), blanks, and
in ALL MUSIC a "Menu" row with "Random" and "Skip" cards. Scrolling eases the
current card's top edge toward y ≈ 280 by a factor of 0.75 per frame
(frame-rate dependent). Two players share one wheel cursor; difficulty,
the difficulty window and the side panels are per player. The difficulty
slots and the ten-key legend are drawn inside single Flash clips
(`difficulty%dp_usr/dif%02d_usr`, `side_%dp_usr/tenkey%dp_usr/tenkey%s_usr`),
so their tap targets come from clip bounds. Ten-key shortcuts on song select:
1 side-panel item, 2/5 difficulty, 3 sort, 4 flare, 6 filter, 7 back,
8 single/double, 9 options.

### A.4 The authored Flash UI cannot react to a pointer

A parse of all 504 UI archives (3,365 movies) found no button characters, no
mouse/press/release event triggers and no mouse-handler names; feeding the
Flash runtime's mouse API would do nothing. Clip bounds are still readable
through exported getters (`afp_mc_get_param` 0x1025 own bounds, 0x100F
global matrix, 0x1007 visibility), which the game itself uses for layout.

### A.5 Gameplay

Stock gameplay has no menu or exit and reads only the menu-button mirrors
(hi-speed, lane cover). Quick Restart / Quick Fail (`quick-restart-or-fail`)
fire on pinpad 1 / 3 and Training Mode's scrub on pinpad 7 / 9 during
GAMEPLAY, from either side's pinpad, with their own in-flight guards,
eligibility, score taint and versus policy.

### A.6 Platform

Win8+ delivers touch as `WM_POINTER` first; unhandled, it is promoted to
`WM_TOUCH` (registered windows) or gestures, then to mouse messages tagged
`0xFF515700` in `GetMessageExtraInfo`. Under CrossOver on macOS only mouse
messages arrive (single contact); a MacBook trackpad's two-finger scroll
arrives as `WM_MOUSEWHEEL`. The game window's class has no cursor and
fullscreen setup hides it. spice2x attaches no touch handling for DDR; its
ImGui overlay hooks the window for mouse input behind the modpack's subclass.
On StepManiaX cabinets the touchscreen is the main display (an IR frame whose
beam plane causes down/up/down flutter on a single press).

### A.7 Cross-build stability

Across 20250805, 20260224, 20260721, 20260825, 20260915, 20261027 and
20261124: the Component AOBs are unique, the primary-vtable slot layout of
every UI class is identical, `find_nearest_valid` is always the 5th call of
`GridPanel::onUpdate` and reads only `+0x168`, and every v1 RTTI class exists
(the dan-entrance panels are missing on the two oldest builds; they are not v1
targets). For multiple-inheritance classes the first CompleteObjectLocator in
`.rdata` is a secondary base on every build, which is why R19 is required.

## 9. Appendix B — Alternatives considered

| Alternative | Why not |
|---|---|
| Feed the Flash runtime's mouse API | The UI movies contain no handlers (A.4) |
| Install a fake ark touch device | Only the operator menu reads it |
| Synthesize `InputEvent`s at the dispatcher for every action | Covers 3 screens only and re-implements repeat/lock semantics; ark-level presses cover all screens. Kept for v2 targeted cases |
| Use the libafp internal point hit-test as the backbone | Non-exported, three internal derivations, absent from the replacement libafp runtime; kept as a later debug inspector |
| Pixel-follow wheel drag in v1 | Writes the grid's scroll offset/rate every frame and must restore them on every exit path; row-stepped drag uses only the game's own primitive. Planned upgrade |
| Single tap = select + decide | Too easy to start a song by accident on a large IR frame |
| Second independent window subclass for touch | Duplicates the close/force-exit path and makes behaviour depend on subclass order |
| A debug input channel inside the DLL for automated tests | Real macOS clicks test the exact mouse-mode path with no test-only code; kept as a fallback |
| Default ON when a digitizer is detected | Misses mouse-mode frames and surprises mouse users |

## 10. Appendix C — v2/v3 screen findings

Read in the 20260915 decompilation; offsets are that build's and are derived
per build (§4.6).

| Screen | Structure | Input model | What the design uses |
|---|---|---|---|
| Options overlay (song select, break time) | `OptionPanel` → one `OptionForm` per playing side → a wrapping vertical `GridPanel` of rows (`OptionTab` + `OptionElement<T>`, plus modpack `custom_options` rows appended to the same list). `options_scroll` disables rows outside its 7-row window | Component tree; a form only accepts its own side's events; LEFT/RIGHT step the current row's value, START steps rows / next tab, the last ("exit") tab's START closes | grid selection for rows; LEFT/RIGHT per side; START on tabs |
| Filter overlay | `FilterPanel` with a category grid (category buttons 232×32 + "return" and "deselect all" virtual buttons) and an item grid (filter buttons, cells 220/108/72/54/42 × 26); a focus flag chooses the grid | START on a category moves focus to items; LEFT/RIGHT at the item grid's edge returns; START toggles an item | grid selection + component START |
| Stage skip | `StageSkipPanel`: a `VirtualSelectBox` (LEFT/RIGHT within a range) and two virtual buttons; visuals `skip_stage_usr`, `button_r_usr` and the left button clip | Component tree | clip rects + LEFT/RIGHT / START |
| Wheel scroll model | `GridPanel` follow-target: `offset += ((target − current) − offset) × rate` per frame, rate 0.75, snap within 1 px; layout recomputed from scratch every frame, then the offset added | — | pixel drag writes offset with rate 0 |
| Mode select | `SelectStyleSequence`: root `GridPanel` (vertical) of two row grids (solo/duo; battle single/double/duo, shown only when pairing allows); `StylePanel`s place their clip at their rect; focus *is* the selection (sets style, bottom clips, voice) | dispatcher handles LEFT/RIGHT as one paged list; START is polled directly by the side-entry logic, which can begin the pressing side's entry | grid selection; START for the touching side |
| Language select | `LanguageWindowActor` (polls the pad, either player): ≤ 3 languages; `lang_select_switch(window, dir)` turns the old item off, moves the index ±1 (clamped), lights the new one and plays its voice + select sound; START (choosing state) decides; timeout cancels | actor poll | instant multi-step in one frame |
| Results detail | `ResultSequence`: a window-queue phase (per side, START fast-forwards that side's popup window) then a tab phase (per side `result::WindowActor`: LEFT/RIGHT tab via move-by-delta, UP/DOWN scroll; START from either side closes both) | actor poll building `InputEvent`s for windows | phase from state; tab jump; versus CONTINUE |
| Dan break time | `BreakTimeSequence` with a dispatcher: START (on release) continues; long START toggles the option panel; UP+DOWN closes it | dispatcher | START press+release; START hold |
| e-amusement entry | Two `EAmEntryWindowActor`s (one per side) dispatching on the ark entry-flow step; each step polls its own player's pad. Login options = a `GridPanel` of three `LoginCard`s (guest / cardless / reader), absent on 20250805. PIN: digits only from the ten-key bits, LEFT clears, START-held + RIGHT cancels; the screen shows dots only (no on-screen pad). Dancer name: 10×5 keyboard (`keyboard_usr/keyNN_usr`), cursor `+0x1fc`, keys relabelled only when the step's own input moves the cursor. Region: 15 per page (3×5) + page-arrow row, highlight changed only inside the step's own input handling | actor poll per side | step id + per-step handling; PIN pad widget; cursor walks |
| Payment | `PaymentWindowActor` per side: ≤ 4 items + "return" (cursor −1); `payment_window_move_cursor(window, up|down)` relights old and new and skips items the player can't afford; START buys or chooses (coin credit, PASELI, free modes) | actor poll per side | instant multi-step cursor; CONFIRM widget |
| Operator menu | ark framework; native touch-button sprites Up/Down/Left/Right/Enter at percent positions (86,5) (86,21) (80,13) (92,13) (80,21); input on MDX = P1 LEFT/RIGHT/UP/DOWN and START through the ark | ark | widgets at those positions → menu pulses |
