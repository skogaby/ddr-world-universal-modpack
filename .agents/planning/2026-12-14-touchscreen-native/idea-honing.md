# Idea Honing: Touchscreen-Native Controls

Decision register. `Status`: Proposed / Accepted / Overridden / Assumed / Open.
`R§n` references point into `docs/touchscreen_native_research.md`.
★ = a decision the maintainer has probably not considered yet.

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D1 | Mod identity and default | Registry, config, user-visible | New mod `touch-controls` ("Touch Controls"), **default OFF**, cabinet-wide, independent of `smx-hardware` | Accepted |
| D2 | v1 scope | Bounds everything | v1 = shared infrastructure + tap-to-advance on safe screens + **song select core** (wheel tap/decide/drag/fling/scroll-wheel, header and function cards, difficulty panel, side-panel ten-key legend, folder window) + **mod menu by touch/mouse**. v2 = song-select overlays (filter, options, sort, stage skip), mode select, language, results tabs, break time. v3 = e-amusement entry, payment, operator menu | Accepted |
| D3 | Capture ownership | One-owner rule; the close path | New `services/touch_input` owns the **single** window subclass (moved out of `smx_hardware/touch.rs`, close/force-exit path and the probe included). The SMX overlay becomes a consumer with first claim on contacts | Accepted |
| D4 | Input sources and de-duplication | "Any touchscreen" | Device-agnostic: `WM_POINTER` (touch/pen) is canonical on Win8+ and consumed so Windows doesn't also promote it; `WM_TOUCH` only on Win7; mouse accepted only when not touch-promoted (MI_WP signature). Everything works single-contact through the mouse path; multi-contact is a bonus | Accepted |
| D5 ★ | Mouse-specific semantics | Mac dev loop; consistency | Left button = a contact (tap/drag/long-press identical to touch). **Wheel / two-finger trackpad scroll** = scroll the list under the cursor (one row per notch, sub-notch deltas accumulated). **Right-click = back**. No functional hover. **Ignore the click that activates an unfocused window** | Accepted |
| D6 ★ | Software cursor | The game hides the cursor (`hCursor = 0`, `SetCursor(0)`) — clicking is blind | Draw a mod cursor at the mouse position while the last input came from a mouse; hide after 3 s idle or on any touch/pen input. Toggle in the mod menu | Accepted |
| D7 | Tap semantics on lists | Feel; accidental song starts | Tap an unselected item = **select** it; tap the selected item = **decide**. Long-press on song select = the game's long-START (open options). No single-tap select+decide | Accepted |
| D8 | Gameplay | Score integrity; accidents | Ordinary taps, ripples and navigation are ignored during GAMEPLAY (canonical 28/52); contacts that started earlier are cancelled. **Gameplay gestures** (maintainer 2026-12-14): **swipe left = Quick Restart**, **swipe right = Quick Fail / end early** (only while `quick-restart-or-fail` is enabled); **double-tap right half = fast-forward**, **double-tap left half = rewind** (only while `training-mode` is enabled). Each gesture sends that mod's existing pinpad key (1 / 3 / 9 / 7) through `input_manager::request_pinpad_pulse`, so the mod's own gates, taint and side rules apply unchanged. One "Gameplay gestures" row (default ON) turns them all off | Overridden |
| D9 | Actuation policy | Hook surface; risk | Synthesized menu buttons through a **new generic `input_manager` producer** by default (SMX unchanged). Semantic primitives (`find_nearest_valid`, logical keys to the View, difficulty step, tab jump) only where buttons can't express it. Component-level events only after modality checks. Never write `PadClock` | Accepted |
| D10 | Spatial backbone | Robustness across builds | Component rects (primary); AFP bounds by `_usr` clip name for sub-elements and non-Component screens; static rects for tap-anywhere and as the fallback; the libafp hit-test is a later debug inspector only. R§6 | Accepted |
| D11 | Wheel drag model | The headline interaction | v1: **row-stepped drag** (each row pitch crossed = one native row jump, the game's own easing animates) + **fling** as decaying row steps. Pixel-follow drag is a later upgrade | Accepted |
| D12 | Side attribution | Versus correctness | The element's own side → the only entered human side → screen half (x < 640 = P1). The bot side is never chosen. Versus: one primary contact per screen half | Accepted |
| D13 | Tap-anywhere allowlist | Money/accounts; the "START closes both sides" trap | v1 tap-anywhere = START only on: attract band, title, how-to-play, talent intro, matching caution, result windows (own side fast-forward), final results, game over. Results tab phase: tap anywhere only when one human side is entered; in versus, nothing in v1 (the timer advances). Never on payment, agreement, PIN | Accepted |
| D14 ★ | Lift grace (IR flutter) when a touchscreen looks like a mouse | A mouse-mode frame can't be told apart from a mouse | Per-contact lift grace: **touch/pen default 150 ms; mouse default 0**, with a mod-menu row "Mouse is a touchscreen" that applies the touch defaults (lift grace, 20 px slop) to the mouse. It defaults to ON when `smx-hardware` is enabled | Accepted |
| D15 | SMX overlay coexistence | Existing feature | Overlay hit-test first; a contact the overlay claims never becomes a gesture. The overlay keeps its menu/pinpad/card buttons and works with `touch-controls` on or off. Its debounce row maps onto the shared lift grace | Accepted |
| D16 | Feedback visuals | Polish; needs `overlay_draw` work | Tap ripple + press highlight of the hit element, topmost, default ON, mod-menu toggle. Requires making the topmost emitter multi-subscriber (SMX overlay drawn last) | Accepted |
| D17 | Mod menu by touch/mouse | Touch-only rigs need settings | The menu is fully touch/mouse reactive: tap a tab, a row or the side selector; tap the left/right half of a value to step it; drag or wheel to scroll; tap outside the modal or right-click to close. **A 1 s long-press in the top-left corner toggles it** (opens and closes), in any scene, like the pinpad 0-0-0 it mirrors. While open, touch is exclusive to the menu (no game navigation, no gameplay gestures) | Accepted |
| D18 ★ | Automated dev loop on the Mac | `scripts/game_nav` can press buttons but can't click | Add `scripts/game_nav/click.sh` / `drag.sh` that drive **real macOS mouse events** into the CrossOver window (canvas coordinates → window coordinates), so the real capture path is exercised. No debug input channel inside the DLL unless that proves unworkable | Accepted |
| D19 | Configuration | DLL-written section rules | `touch_controls` section, written whole by its owner: `feedback`, `cursor`, `right_click_back`, `mouse_is_touchscreen`, `lift_grace_ms`, `mouse_lift_grace_ms`. Operator-only (never written): `tap_slop_px`, `long_press_ms`, `fling_min_px_s`, `wheel_rows_per_notch`, `log_input` | Accepted |
| D20 | Build coverage | "All versions" | Every v1 feature resolves on all 7 builds or its controller degrades (button-press fallback or inert) with one WARN; the signature sweep must be green for every new anchor | Accepted |
| D21 | `find_vtable_by_rtti` fix | Correctness of every Component vtable | Fix the helper in place to select the primary COL (offset 0). Only `option_tab_vtable` (no consumer) changes. R§11.2 | Accepted |
| D22 | Scheduling seam | Unknown: is actuating mid layer-walk safe? | One actuation queue drained on the game thread from the frame pump. An **early spike** decides whether it must move into an `InputEventDispatcher::onUpdate` detour owned by the touch router | Accepted |
| D23 | Coordinate mapping | Non-16:9 output | Windowed, fullscreen (monitor rect), 16:9, SD crop and SD letterbox; points in bars rejected. `custom_resolution` publishes the effective present mode | Assumed |
| D24 | The delivery probe | Diagnostic lifecycle | Folded into `touch_input` as the operator-only `log_input` switch (default off); removed from `smx_hardware` | Assumed |
| D25 | Gesture thresholds | Feel | Canvas pixels and QPC time. Slop: touch 20 px, mouse 8 px. Long press 500 ms. Fling ≥ 800 px/s over the last 100 ms. Double-tap only in gameplay (D29). No multi-finger gestures | Assumed |
| D26 | Song select outside scene 25 | `SelectMusicSequence` also runs at canonical 47/49 | Controllers key on the live sequence/View class, not the scene id | Assumed |
| D27 | Menu-button producer and SMX | Refactor scope | The new generic producer sits beside the SMX provider; SMX is not migrated onto it in this project | Assumed |
| D28 | Frame rate | `fps-unlock` speeds up the game's per-frame easing | Our timing (fling decay, grace, long press) is time-based; we never compensate the game's own per-frame easing | Assumed |
| D29 ★ | Gameplay gesture shapes | A dancer's arm or a lean must not restart a song | Swipe: one contact, horizontal travel ≥ 320 px (a quarter of the canvas), vertical drift < half the horizontal, done within 700 ms. Double-tap: two taps ≤ 400 ms and ≤ 80 px apart, the second down after the lift grace (so IR flutter can't fake one), left/right half by the first tap. A contact held > 1 s, or a second simultaneous contact, never forms a gameplay gesture. No ripple feedback in gameplay; the mods' own feedback (the RW/FF indicator, the scene cut) is the confirmation | Accepted |
| D30 | Gameplay gesture side | Quick Fail reads the presser's side (its "skip results on fast exit" option is per player) | Swipe: the only entered human side, else the screen half where the swipe started. Double-tap: the only entered human side, else P1 (training mode's versus policy is "P1 governs") | Accepted |

## Details

### D8 — Gameplay (overridden 2026-12-14)
Maintainer: "during gameplay, we can have a touch gesture to trigger song
restart and song end if the quick restart/quick exit mod is enabled … swipe
left to restart, swipe right to end early … double tap the right half of the
screen to fast forward and the left half to rewind, if those mods are enabled
as well." Sending the owning mod's pinpad key (rather than calling into the
mod) keeps one code path per action: `quick_restart_or_fail` and
`training_mode` already handle in-flight guards, eligibility, the score taint
and versus policy for pinpad presses, and both already accept presses from
either side's pinpad. Stock gameplay reads no ten-key bits, so the pulse has no
other effect. Score integrity is unchanged: both mods taint themselves.

### D17 — Mod menu
The corner long-press mirrors pinpad 0-0-0, which already works in every
scene, so it does too. Tap-outside and right-click close it; the corner
gesture toggles. The menu's own model (`src/mods/mod_menu/model.rs`) is ours,
so touch drives it with direct calls rather than synthesized buttons.

### D1 — Mod identity and default
Default OFF because a desktop or Mac user gets clicks acting on the game the
moment they touch the window. Rejected: default ON gated on
`SM_MAXIMUMTOUCHES > 0` — that misses mouse-mode frames and enables mouse
behaviour nobody asked for.

### D2 — v1 scope
v1 stops at song select, gameplay and the mod menu. Entry (19), mode select
and payment (20) and language select (42) stay on cabinet buttons (or the SMX
overlay's on-screen menu buttons) in v1: tap-anywhere = START is unsafe there
(D13 — START answers the agreement, buys on the payment window, and can begin
a side's entry), so they need dedicated targets, which are v2/v3. Correction
2026-12-14 (design review): an earlier draft of this note claimed tap = START
would carry a touch-only player through those screens; it can't, by D13.

### D3 — Capture ownership
Two independent subclasses would each need the close/force-exit logic, and
their order in the chain would decide who sees what. One owner, consumers in
priority order.

### D4 — Sources
Win8+ promotion turns one finger into up to three contacts (R§7.2). Consuming
pointer messages for touch/pen stops the promotion; the mouse path then only
sees real mice and mouse-mode frames.

### D5 — Mouse semantics
Right-click = back is a mouse-only shortcut with no touch equivalent; touch
users use the on-screen Back header card or the ten-key legend's 7. Rejected:
hover highlights — they would make the mouse behave differently from touch,
which defeats the point of testing on a Mac.

### D7 — Tap semantics
Select-then-decide matches how the cabinet works (the highlight starts the
preview) and avoids starting a song with a stray touch. Rejected: single tap
decides immediately (too easy to mis-start on a 55″ IR frame).

### D11 — Wheel drag
Row-stepped drag uses only the game's own jump primitive and easing, so it can't
desynchronise the layout. Pixel-follow writes the grid's scroll offset and rate
every frame and must restore them on every exit path — worth doing, but after
the basics are proven.

### D13 — Tap-anywhere allowlist
START on the results tab phase closes both players' tabs, and START on payment
spends money. Those need dedicated targets (v2/v3), not tap-anywhere.

### D14 — Lift grace
The only signal distinguishing a mouse-mode IR frame from a mouse is the
operator. 150 ms of extra tap latency is fine on a touchscreen and annoying on
a mouse, so the default splits by source with one override.

### D18 — Automated dev loop
Driving real macOS clicks into the CrossOver window tests the exact path a
mouse-mode touchscreen uses, with zero test-only code in the DLL. Fallback if
macOS input automation can't target the window reliably: a debug-only
file-driven synthetic contact source.

### D22 — Scheduling seam
Selecting a card re-labels AFP clips. The frame pump runs during the render
layer walk, where `bm2d_api` already calls libafp safely, but that's not proof
for selection callbacks. Isolating actuation behind one queue keeps the answer
to a one-file change.

Readiness Confirmed 2026-12-14

## Amendment 1 (2026-12-14): v2/v3 in the same design

Raised after the v1 design was approved, so v2 and v3 can ship right behind
v1 without reworking v1 interfaces. All accepted by the maintainer
2026-12-14.

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| E1 | Shape of v2/v3 | Delivery cadence | v2 and v3 specified in full as phases of the same design; one plan covering v1 → v2 → v3 | Accepted |
| E2 | Mod-drawn tap targets | v2/v3 need buttons the game doesn't have (versus CONTINUE, payment CONFIRM, PIN pad, operator-menu pad) | A shared touch-widget layer (atlas art, label, pressed state, hit-test), defined in v1, first used in v2 | Accepted |
| E3 | Commit rule | Consistency; accidental commits | Everywhere outside gameplay: tap = focus, tap the focused item = commit. **Double-tap an element = tap + START** (a tap on an item whose focus is still being applied counts as commit; the START queues behind the focus). Money adds an explicit mod-drawn CONFIRM that a double-tap never skips. The second tap must start after the lift grace. Changes v1's song select: double-tapping a card selects and decides it | Accepted |
| E4 | PIN pad (v3) | Account security on a shared screen | Mod-drawn 3×4 pad over the PIN window's side, fixed layout (shuffled as an operator option), neutral flash only, never logged; not drawn when the SMX overlay's pinpad is showing for that side | Accepted |
| E5 | Results in versus (v2) | START closes both sides' tabs | Mod-drawn CONTINUE at bottom centre; swipe on own half = tab; tap a tab header = jump; vertical swipe = scroll | Accepted |
| E6 | Mode select (v2) | Side rules can begin an entry | Tap a panel = focus, tap again = START for the touching side, under the game's own side rules | Accepted |
| E7 | Screen roots and state | "Every build" without per-screen hardcoding | Generic class-scan discovery from the live sequence object; actor cursor/state fields derived per build and shape-checked | Accepted |
| E8 | Gesture shapes | Swipes are needed outside gameplay | Each controller requests the shapes it needs (swipe, double-tap, long-press, drag); nothing is gameplay-only | Accepted |
| E9 | Targeted UI actions | v2 overlays need component-level actions | `ComponentKey` (the game's `send_key_event`) and a dry-run probe added to the action types; first used in v2 | Accepted |
| E10 | Log privacy | PIN leakage through input logs | No touch coordinates or hit identities in any log during e-amusement entry or while a PIN pad is shown | Accepted |
| E11 | Operator menu (v3) | Scope | Button presses only, through touch widgets at the menu's native touch-button positions; no fake ark touch device | Accepted |
| E12 | Language select / break time (v2) | Feel | Language: tap a language = **instant select** through the game's own `lang_select_switch` (called once or twice in one frame), button-walk fallback; tap the selected language (or double-tap) = START. Break time: tap = continue (press + release), long-press = options toggle, option rows as song select's | Accepted |
| E13 | Instant first | "Tap any item regardless of the highlight" | Taps jump straight to the item wherever the game has a safe select primitive (Component grids via `find_nearest_valid`, result tabs via move-by-delta, language select, probably the payment cursor). Cursor walks with button presses only as the fallback or where the display can't follow a jump (the dancer-name keyboard; revisited in v3) | Accepted |

## Amendment 2 (2026-12-14, maintainer-directed)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D31 | Two-finger tap | A touch equivalent of right-click / back | A two-finger tap is recognized as the `Secondary` input (the same event a right-click produces), so on song select it sends pinpad 7 and in the mod menu it closes the menu. Shape: a second contact goes down within 150 ms of the first and within 400 canvas px of it, neither moves beyond the tap slop, both lift within 500 ms of the first Down; both fingers' taps are suppressed. Only where the active controller requests it (song select, mod menu). Needs a multi-contact digitizer; mouse-mode frames can't produce it. Exception to R11's "no multi-finger gestures" | Accepted |

## Amendment 3 (2026-12-14, maintainer playtest feedback)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D32 | Folder carousel motion | "Dragging the list and scrolling left or right should work, similar to the music wheel" | The folder window gets the wheel's motion set along its horizontal axis: drag, fling, and mouse wheel / trackpad scroll (vertical wheel and horizontal wheel `WM_MOUSEHWHEEL` both step the carousel). Same commit rule; same pacing | Accepted |
| D33 | Pixel-follow drag in v1 | "The songs themselves should directly track my finger, like a scrollview on a mobile app" | Plan Step 14 (pixel-follow drag) runs next, ahead of Step 8, extended to the folder carousel. Contents track the finger continuously from the first pixel of movement past the slop, the selection moves with the content, release settles on the nearest item through the game's own easing, a flick coasts with momentum (time-based friction) and settles. The current fling feel (approved in playtest) is the reference for flick distance. Row-stepped motion stays as the fallback when a derivation misses | Accepted |
| D34 | Difficulty window motion | "The same scroll wheel mechanics on the difficulty selection screen" (maintainer, 2026-12-14) | Per player: vertical drag on that player's difficulty list steps one difficulty per slot pitch crossed (the game's own slide animation plays each step); a flick steps with the same decaying schedule, clamped to the list; mouse wheel / trackpad scroll over a player's list steps it. Pixel-follow is not used here: the difficulty list is one Flash-animated clip without a scroll offset the mod could drive, so each step is the game's own animation. Side = the list under the finger | Accepted |

## Amendment 4 (2026-12-15, maintainer-directed)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D35 | Per-side touch pad overlay | Touch-only sessions; the SMX overlay may be retired later | A 1 s hold in the **lower-left** (P1) / **lower-right** (P2) corner toggles that side's touch pad: pinpad (0–9, 00) + INSERT CARD (no menu navigation / START). The same hold hides it, for that side only. Available in every scene except gameplay (pinpad shortcuts on song select and results become usable too). INSERT CARD uses card ids from the `touch_controls` section (`p1card`/`p2card`, DLL-carried operator keys), falling back to `smx_hardware.p1card/p2card`. Replaces R63's PIN-step-only pad; R41 privacy and E4 rules (neutral flash, never logged, optional shuffle) apply; not drawn for a side whose SMX overlay pinpad is visible | Accepted |
| D36 | Mod-menu hot corners | Both players can reach it | A 1 s hold in **either upper** corner toggles the mod menu; pinpad 0-0-0 still works (the upper-right corner overlaps the SMX P2 HIDE OVERLAY button, accepted like option A) | Accepted |
| D37 | Instant name typing | "Type by tapping any key without a scroll animation" | Tapping a dancer-name key types it immediately (no visible cursor walk): through the game's own typing routine or by moving the cursor and relabelling the old/new key clips exactly as the game does — whichever the decomp shows is safe; walk only as fallback | Accepted |
| D38 | Region select | Comfort | Paged 3×5 grid (not a wheel): tap a region = instant focus (game-consistent relabel), tap again = confirm; swipe left/right = previous/next page; page arrows tappable | Accepted |
| D39 | Payment | "Tap any button on any screen and select that option" | Tap any payment item = instant focus; CONFIRM widget buys (E3 money rule); "return" by tap-again | Accepted |
| D40 | Coverage principle | "The whole game playable on a touchscreen comfortably" | Every selectable option on every screen can be tapped to select it directly (instant where a safe primitive exists) and committed per E3; the coverage sweep (`F_coverage_sweep.md`) is the completeness check and its P0/P1 gaps become plan steps after Step 22 | Accepted |

## Amendment 5 (2026-12-15, maintainer playtest feedback)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D41 | Touch pad look and placement | "Pretty large and awkward placement, shifting on the PIN screen" | The R70 touch pad reuses the SMX overlay's pinpad exactly: same atlas art, key size and fixed per-side position (and its INSERT CARD button art/position); no PIN-step repositioning. Hot-corner toggle, privacy and auto-show stay | Accepted |
| D42 | Payment commit | "Why spawn a CONFIRM button? Tap once to highlight and again to select, like the other buttons" | Drop the CONFIRM widget. Payment items follow the standard commit rule (tap = focus, tap the focused item = START), with one money safeguard: a commit only counts once the game's cursor is on that item (no START queued behind a pending focus), so a too-fast double tap focuses but doesn't buy. Supersedes E3's money clause / R67 / R74's CONFIRM | Accepted |
| D43 | Options overlay tabs | "Tap individual tabs to navigate immediately" | Each tab header in the options overlay is its own tap target; a tap jumps straight to that tab (the game's own routine if one exists, else paced START steps around the tab ring) | Accepted |
| D44 | Mod menu value editing by touch | "Left side doesn't toggle booleans; not obvious where to tap to change scalars" | Bool rows: a tap anywhere on the row toggles. Scalar and enum rows: the value is drawn with visible ‹ › arrows that are the decrease / increase tap targets (enum wraps, scalar clamps); a tap on an enum's value text = next. Button editing unchanged | Accepted |
| D45 | Operator-menu buttons | "Awkward to use; reuse the SMX overlay buttons" | While the test menu is active, the touch navigation buttons are the SMX overlay's menu-button cluster (art, size, per-side placement via the shared SMX layout), replacing R68's widgets at the ark's percentage positions | Accepted |
| D46 | Tappable operator-menu items | "I'd prefer the menu items themselves to be tappable" | Each row of the ark test-menu page is a tap target: tap a row = move the cursor to it (instant if the ark's item cursor can be set the way the ark does, else paced UP/DOWN), tap the focused row = ENTER (START); value changes stay on the buttons. Row geometry and the cursor come from RE of the ark's test-mode page drawing (arkmdx). Pages whose layout can't be derived keep buttons only | Accepted |

## Amendment 6 (2026-12-15, maintainer playtest feedback)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D47 | Operator menu instant select | No visible crawl through interim rows | On the instance menus (main menu, I/O check) a tap on an **enabled** row writes `itemCursor` directly (the hang only occurs for disabled rows; enabled state from the drawn-text capture colour, plus the tree where readable); stepping only as the fallback when a row's enabled state is unknown | Accepted |
| D48 | Tappable exit hints | "TEST + SERVICE = EXIT"-style lines should exit | Hint lines naming a button combination are tap targets that inject that exact combination on one poll (TEST / SERVICE via the Step 25 operator seams, START / menu buttons via the menu producer), parsed from the drawn hint text; unknown tokens → not tappable | Accepted |
| D49 | Touch pad keeps HIDE OVERLAY | Parity with the SMX overlay | The SMX HIDE OVERLAY button is part of the pad; it hides that side's pad (same as the corner hold) | Accepted |
| D50 | Touch pad layout and style | Gaps and mismatched CLEAR / CANCEL | HIDE OVERLAY and INSERT CARD always shown (INSERT CARD only when a card id exists), CLEAR / CANCEL only during PIN entry; every pad button uses the same SMX style and opacity; no gaps in any configuration (compact when INSERT CARD is absent) | Accepted |
| D51 | Options tab jump without the walk | Comfort | Jump straight to the tapped tab through a direct tab-set route if the decomp offers a safe one (no visible LEFT/RIGHT walk); the paced walk stays as the fallback | Accepted |
| D52 | Lane cover by direct drag | "All or nothing"; the cover should follow the finger | During gameplay (with lane gestures enabled) a vertical drag on your own lane half positions the lane cover's edge exactly under the finger, continuously, wherever it is released (absolute positioning through the cover's own position state or message path, per the decomp); replaces swipe-to-step; the two-finger-tap toggle stays | Accepted |

## Amendment 7 (2026-12-15, maintainer-directed)

| ID | Decision | Why it matters | Recommendation | Status |
|---|---|---|---|---|
| D53 | Retire the SMX touch overlay | One generic touch layer | `smx-hardware` loses its touch overlay entirely (drawing, touch consumer, menu-nav / START / visibility / pinpad / card buttons, overlay rows and keys); stage pads, stage + cabinet lights and the Gold-cabinet force stay. The overlay's layout model and atlas move to `touch-controls` (the touch pad keeps the identical look); pad scale / opacity become `touch-controls` rows initialised from the old `smx_hardware.overlay_scale/opacity` when absent; card ids read `touch_controls.p1card/p2card` with the `smx_hardware` fallback; the SMX "Touch Debounce" row is replaced by `touch-controls`' lift-grace row (inheriting `touch_debounce_ms` when absent). The pad's arrow + START cluster becomes a visible "Pad Arrows" row (default OFF) — the on-screen fallback the coverage sweep (G-P0-2) asked for once the overlay is gone | Accepted |
| D54 | SMX forces touch on | Touch is how SMX cabinets are operated | `FORCED_DEPENDENCIES` gains `("smx-hardware", "touch-controls")`: while `smx-hardware` is enabled, `touch-controls` is enabled whatever its own toggle says; one-way (`touch-controls` never enables `smx-hardware`) | Accepted |
