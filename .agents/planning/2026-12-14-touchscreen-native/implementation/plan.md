# Implementation Plan: Touch Controls

Status: Approved 2026-12-14 (touch-widget layer built at its first use in Step 15 rather than in v1 — maintainer-approved deviation from design R42). Amendments 3–4 (2026-12-14/15, maintainer-directed): Step 14 ran after Step 7; Steps 19–20 re-scoped; Step 23+ coverage gaps and a final playtest added; v2/v3 delivered back to back without agent live runs until the final playtest

Design: `design/detailed-design.md` (approved 2026-12-14, incl. Amendment 1).
Register: `idea-honing.md`. Cabinet and Mac observations go in `progress.md`
(this directory) as each step lands. The maintainer commits; agents never do.
`R`/`A` ids refer to the design's requirements and assumptions.

Every step ends with the repository readiness gate: `cargo check` clean →
`cargo fmt` (whole crate) → `./build.sh` clean → signature sweep green when
signatures changed → the step's harness legs green.

**v1**

- [x] Step 1: Pure input core — coordinates, contacts, gestures, attribution, commit rule + harness
- [x] Step 2: `touch_input` service — capture moved out of `smx_hardware`, SMX overlay as a consumer
- [x] Step 3: First end-to-end — `touch-controls` mod, router, menu-button producer, tap-to-advance, Mac click scripts
- [x] Step 4: UI-tree reading — RTTI fix, Component anchors, discovery, rect-outline + tap-logger diagnostics
- [x] Step 5: Song select tap / decide — actuation queue, grid selection, scheduling spike
- [x] Step 6: Wheel motion — row-stepped drag, fling, mouse wheel, long press, right-click back
- [x] Step 7: Difficulty window, ten-key legend, folder window — AFP clip bounds
- [x] Step 8: Gameplay gestures
- [x] Step 9: Mod menu by touch and mouse
- [x] Step 10: Feedback visuals and software cursor
- [x] Step 11: v1 release integration — defaults from the probe, README, cross-device pass (Mac pass done; defaults provisional pending the SMX probe — cabinet / Windows touch / SD passes with the maintainer)

**v2**

- [x] Step 12: Component keys and the options overlay (song select + dan break time)
- [x] Step 13: Filter overlay, sort, stage skip
- [x] Step 14: Pixel-follow drag — song wheel and folder carousel (ran after Step 7: Amendment 3; + D34 difficulty-list motion)
- [x] Step 15: Touch widgets and results detail (+ sweep G-P1-11, G-P2-4; offline-validated, live in the v2 playtest)
- [x] Step 16: Mode select and language select
- [x] Step 17: libafp inspector and v2 release integration

**v3**

- [x] Step 18: e-amusement entry framework — step ids, advance steps, login options, two-choice steps (+ sweep G-P1-2/3/5; offline-validated, live in the v3 playtest)
- [x] Step 19: Touch pad overlay — per-side pinpad + INSERT CARD, lower hot corners; upper corners for the mod menu (Amendment 4: R70, R71)
- [x] Step 20: Instant dancer-name typing and region selection (Amendment 4: R72, R73)
- [x] Step 21: Payment window with CONFIRM
- [x] Step 22: Operator menu and v3 release integration
- [x] Step 23: Special song-select folders and side items (sweep G-P1-6/7/8/12, G-P2-2/3)
- [x] Step 24: Gameplay extras — training markers, opt-in hi-speed / lane cover (sweep G-P1-10, G-P2-6)
- [x] Step 25: Operator and session utilities — coin / service / TEST, END SESSION (sweep G-P0-1, G-P1-9, G-P2-7)
- [x] Step 26: Playtest fixes — SMX-style pad, payment tap-again, direct option tabs, mod-menu value affordances (Amendment 5: R80–R84)
- [x] Step 27: Tappable operator-menu rows (Amendment 5: R85)
- [x] Step 28: Operator instant select + exit hints; SMX-complete touch pad (Amendment 6: R90–R92)
- [x] Step 29: Direct options-tab jump; lane cover by direct drag (Amendment 6: R93, R94)
- [x] Step 30: Retire the SMX touch overlay; SMX forces touch-controls on (Amendment 7: R100, R101)
- [x] Step 99: Final live playtest (one agent run, full touch-only session) and morning report

---

## Step 1: Pure input core — coordinates, contacts, gestures, attribution, commit rule + harness

**Objective.** Land every decision-making piece of the input layer as
`crate::`-free pure files with host tests, before any Win32 or game code
depends on them.

**Guidance.** Create `src/services/touch_input/{coords,contacts,gesture}.rs`
and `src/mods/touch_controls/{attribution,focus}.rs` as pure files (design
§4.1, §4.3, §5.1, §5.3). Include `ShapeSet` gating, swipe and double-tap
shapes, the provisional-Up re-attach, the activation-click flag, per-source
slop/grace (`mouse_is_touchscreen`), and the R44 pending-focus rule. Add
`scripts/validate_touch_controls.sh` following the existing `validate_*.sh`
pattern (throwaway crate, `#[path]` mounts). The files are not yet wired into
the DLL beyond `mod` declarations.

**Tests.** Coordinate mapping for windowed / monitor-cover × Linear / SdCrop
/ SdLetterbox (bars rejected, drags clamped); contact traces: IR flutter
re-attach, flutter never forming a double-tap, activation click ignored,
three-source duplicate of one finger yields one contact when the policy is
applied, cancel; gestures: tap / long press / drag start without a jump /
fling threshold and cap / swipe geometry and 700 ms limit / hold > 1 s and
second contact disqualify; attribution for every entered/bot/versus
combination; focus: focus → commit, pending-focus commit within 400 ms,
double-tap after grace, money exception.

**Integration.** None yet (foundation).

**Demo.** `./scripts/validate_touch_controls.sh` green; the crate builds.

## Step 2: `touch_input` service — capture moved out of `smx_hardware`, SMX overlay as a consumer

**Objective.** One owner for the window subclass with the full source policy,
and the SMX overlay running on it unchanged. This is the riskiest
refactor of existing behaviour, so it lands first.

**Guidance.** Create `src/services/touch_input/{mod,capture}.rs` (design
§4.1, R5–R10): move discovery, subclass, the close / force-exit path and the
fullscreen monitor-rect mapping verbatim from `src/mods/smx_hardware/touch.rs`;
add the Win8+ pointer-consume policy (dynamic `GetPointerType`), Win7
WM_TOUCH, MI_WP-filtered mouse with capture/cancel, wheel and right-click,
activation-click suppression, gesture-feedback disabling, the bounded raw
queue, the consumer registry, the per-frame drain via `input_manager::on_frame`.
Fold the probe (`src/mods/smx_hardware/touch_probe.rs`) in behind `log_input`
with its scene-19 redaction (R41 via a first `privacy` atomic) and delete it
from `smx_hardware`. Rework `smx_hardware/touch.rs` into a priority-0 consumer
(Down → overlay hit-test → Claimed; Up/Cancel → release; its debounce row sets
the shared grace). In `src/mods/custom_resolution/letterbox.rs` publish the
effective present mode (R9).

**Tests.** Step 1 harness extended with the queue overflow policy (drop oldest
Move only). Cabinet/Mac checks recorded in `progress.md`.

**Integration.** Uses the Step 1 pure files. SMX overlay is the only consumer.

**Demo.** On the Mac (CrossOver, mouse): with `smx-hardware` enabled, overlay
buttons, pinpad and card button work as before; closing the window still exits;
`log_input` shows mouse events with canvas coordinates and `redacted` during
entry. On the SMX cabinet (when available): same, plus the delivery trace.

## Step 3: First end-to-end — `touch-controls` mod, router, menu-button producer, tap-to-advance, Mac click scripts

**Objective.** The thinnest complete path: a click or touch on a safe screen
presses START through the game's own input.

**Guidance.** Add the R40 producer to `src/services/input_manager.rs`
(`request_menu_injection`, `request_menu_pulse`, `request_menu_hold`, per-player
FIFO, timing per R17; split the pacing model into a pure file if practical).
Create `src/mods/touch_controls/{mod,router,actuation}.rs` and
`controllers/advance.rs`: mod id, `DEFAULT_OFF_MODS` entry, `touch_controls`
config section with whole-section writer and operator-only carry-through
(R3), GLOBAL SETTINGS rows, router gates (enabled, menu-open stub, scene known,
cancel on scene change), attribution, the `Controller` trait with
`ShapeSet`/`widgets` defaults, an actuation queue that executes `MenuPulse` /
`MenuHold` / `MenuSteps` / `PinpadPulse`, and the R20 allowlist. Register the
mod in `src/lib.rs`. Add `scripts/game_nav/{click,drag,scroll}.sh` (canvas →
CrossOver window coordinates, real macOS mouse events; R39).
*(2026-12-14 approved deviation, maintainer constraint "no real mouse/focus
takeover": the scripts write commands for a debug synthetic contact source in
`touch_input` instead — see `progress.md`.)*

**Tests.** Pacing model unit tests (3-frame hold, re-press spacing, never
opposites, START < 500 ms); config round-trip keeps operator-only keys;
router gate table (scene allowlist, unknown scene = off).

**Integration.** Consumer at priority 100 on the Step 2 service; menu presses
reach every screen through the existing ark override path.

**Demo.** `scripts/game_nav/launch.sh` then `click.sh 640 360` on the title
screen starts entry exactly like START; on the final results and game-over
screens a click advances; in versus results nothing happens; SMX overlay still
works alongside.

## Step 4: UI-tree reading — RTTI fix, Component anchors, discovery, rect-outline + tap-logger diagnostics

**Objective.** Read the game's UI rectangles on every build and see them on
screen, before any controller relies on them.

**Guidance.** Fix `find_vtable_by_rtti` to select the offset-0 COL (R19;
re-verify `option_tab_vtable` has no consumer). Add the §4.6 v1 signatures and
derivations (Component AOBs, primary vtables, `grid_find_nearest_valid`,
`grid_cur_index_offset`, `component_children_offset`, size/enable offsets
shape-checked). Create `src/services/ui_tree/` (design §4.2): `NodeRef`, class
table, bounded walk, `rect`, `visible`, `hit`, `song_select_view` (reusing
the existing view-vtable / child-offset walk), `current_sequence`, `discover`,
the `DerivedField` framework (no fields yet), `clip_rect`. Make the
`overlay_draw` topmost emitter an ordered multi-subscriber list (SMX at 100).
Add the operator-only diagnostic: outline every visible hit-testable rect and
log each tap's hit (class, name, rect, child index), redacted per R41.

**Tests.** `validate_signatures.sh` on all seven builds green for every new
anchor; `shape_diff.py` on every derived offset; pure tests for any rect /
walk math split out (parent-chain sum, depth and node budgets).

**Integration.** The tap logger is driven by the Step 3 router for every
scene; nothing actuates yet.

**Demo.** On song select, mode select and results, the outline overlay frames
the cards, headers, folder cards, mode panels and result windows exactly over
their art at 16:9 and at an SD present mode (A3); clicks log the right class
and index. Recorded in `progress.md` with screenshots.

## Step 5: Song select tap / decide — actuation queue, grid selection, scheduling spike

**Objective.** The headline interaction: tap a card to highlight it, tap
again (or double-tap) to pick it — and settle where game actions may run.

**Guidance.** Implement `GridSelect` with the §5.4 re-validation and
`MoveSound`, the `After` command for commits queued behind a focus, and
`controllers/song_select.rs` for the wheel (R21, R26 window detection by
enabled panel, R44 via `focus.rs`). Spike R16: run `GridSelect` from the frame
pump and watch for render glitches, AFP asserts, crashes, wrong highlight or
preview; if any appear, move `Executor::drain` into a detour on
`InputEventDispatcher::onUpdate` (primary-vtable slot 7, owned by this mod)
and record the decision in the design's assumptions and `progress.md`.

**Tests.** Pure: the song-select target classification and focus decisions
from synthetic hit results. Live: scripted `click.sh` sequences (select far
card, decide, double-tap, tap header cards, tap during the 1 s relayout busy
window, tap after an overlay opened).

**Integration.** Builds on Steps 3–4; START commits use the Step 3 producer.

**Demo.** On the Mac: clicking any visible card jumps the highlight there
instantly with preview and info panel updating; clicking it again (or
double-clicking) opens the difficulty window; "Back" returns to folders;
"Random" picks a song.

## Step 6: Wheel motion — row-stepped drag, fling, mouse wheel, long press, right-click back

**Objective.** Scroll the wheel by finger, flick and trackpad, and the two
shortcut gestures.

**Guidance.** `controllers/wheel_math.rs` (pure) and the song-select drag,
fling, wheel and long-press handling (R22–R24, R28); fling pacing in
`Controller::tick`; read the live row pitch (open question from the
research) and log it once.

**Tests.** Pure: row pitch from rects, nearest-column target, full-width
header rows, wrap, fling decay schedule, wheel accumulation of sub-notch
deltas. Live: `drag.sh` and `scroll.sh` sequences, including a drag that
leaves the window and a scene change mid-fling.

**Integration.** Same controller as Step 5; uses `GridSelect`.

**Demo.** Dragging up scrolls to later rows one row per pitch, a flick keeps
going and slows, trackpad two-finger scroll moves rows, holding on the wheel
opens options, right-click goes back.

## Step 7: Difficulty window, ten-key legend, folder window — AFP clip bounds

**Objective.** The rest of song-select core: per-player difficulty taps, the
on-screen shortcut pad, and the folder carousel.

**Guidance.** Wire `ui_tree::clip_rect` (exports by name, visibility check)
into song select for `difficulty%dp_usr/dif%02d_usr` and the ten-key legend
clips; difficulty current-slot detection with the step-by-step fallback
(R25); folder window and the confirmation frame (R27).

**Tests.** Pure: slot / key name tables and delta-to-steps; live: both
players' slots in versus, doubles, a folder with a confirmation frame.

**Integration.** Same controller; difficulty uses `MenuSteps`, legend uses
`PinpadPulse`.

**Demo.** Tapping P2's EXPERT moves only P2's difficulty there, tapping it
again readies P2; tapping legend key 6 opens the filter; tapping a folder
highlights it, again opens it.

## Step 8: Gameplay gestures

**Objective.** Swipe to restart / end early, double-tap halves to scrub.

**Guidance.** `controllers/gameplay.rs` (R30–R32) requesting swipe +
double-tap shapes; add `is_enabled()` to `src/mods/quick_restart_or_fail.rs`
and `src/mods/training_mode/mod.rs`; `gameplay_gestures` row.

**Tests.** Pure: the gameplay side rule; shape tests already in Step 1.
Live: each gesture with the owning mod on and off, versus (fail uses the
presser's skip-results option), a hold-then-swipe that must not fire, the
training scrub indicator.

**Integration.** Uses `PinpadPulse`; all other touches are dropped in
GAMEPLAY.

**Demo.** Mid-song, swipe left restarts instantly, swipe right ends to song
select, double-tap right fast-forwards, left rewinds; with the mods off nothing
happens.

## Step 9: Mod menu by touch and mouse

**Objective.** Open, operate and close the mod menu without buttons.

**Guidance.** `src/mods/mod_menu/touch.rs` (design §4.4) with a pure hit map
from the `render.rs` constants; router exclusivity while open (R34–R35); the
corner long-press detector (R33) in the router.

**Tests.** Pure: hit map for tabs, rows (both row origins), value halves,
scrollbar, outside; corner detector timing. Live: every tab, scalar and enum
rows, PLAYER side selector, scroll on a long tab, close by outside tap and
right-click, toggle by corner hold in song select and in gameplay.

**Integration.** The router forwards everything while open; game input stays
suppressed by the existing menu path.

**Demo.** Hold the top-left corner one second: the menu opens; tap through
tabs and toggle a mod; hold the corner again: it closes.

## Step 10: Feedback visuals and software cursor

**Objective.** Visible response to every touch and a usable mouse cursor.

**Guidance.** `src/mods/touch_controls/feedback.rs` (R37–R38) on its topmost
subscriber (order 50); `scripts/gen_touch_feedback_atlas.py` →
`data_mods/touch_controls/touch_feedback_atlas.png` with the generated-UV
module (the `overlay_atlas` pattern); untextured fallback; `feedback` and
`cursor` rows.

**Tests.** Pure: ripple lifetime/alpha curve and cursor visibility state
machine (mouse vs touch source, 3 s idle). Live: z-order (above game UI,
below the SMX overlay, none in gameplay), DLL-only deploy without the atlas.

**Integration.** Reads controller `highlight()` and `touch_input::cursor_state`.

**Demo.** Clicks ripple, a held card shows a press highlight, the cursor
follows the mouse and hides on idle or touch.

## Step 11: v1 release integration — defaults from the probe, README, cross-device pass

**Objective.** Ship v1.

**Guidance.** Set `mouse_is_touchscreen` / grace defaults from the SMX probe
result (A5); README "Touch Controls" section (devices, gestures, settings,
Windows edge-swipe policy); full regression list from design §7 item 9 on the
Mac, a Windows touch monitor and the SMX cabinet; sweep green; update
`progress.md`.

**Tests.** Whole harness, sweep, regression pass recorded.

**Integration.** Release archive includes `data_mods/touch_controls/`.

**Demo.** A fresh install with `touch-controls` enabled runs title → song
select by buttons, song select → gameplay → results → song select by touch
on all three device classes.

## Step 12: Component keys and the options overlay (song select + dan break time)

**Objective.** Tap rows and values in the options overlay; break time by
touch.

**Guidance.** `ComponentKey` and `ProbeKey` in `semantic.rs` with their
derivations (§4.6 v2); `controllers/options.rs` (R50) delegated from song
select when the overlay is the enabled panel, cooperating with
`options_scroll`; `controllers/break_time.rs` (R58) reusing it.

**Tests.** Pure: value-third zones, form side from rect. Live: native and
modpack `custom_options` rows, masked rows not hit, tabs, close, break time
continue / long press / rows; sweep for new anchors.

**Integration.** Song-select controller delegation; break time is a new
controller.

**Demo.** Open options by long press, tap a row, tap its right third to step
the value, tap a tab to switch, tap outside to close; between dan stages tap to
continue.

## Step 13: Filter overlay, sort, stage skip

**Objective.** The remaining song-select overlays.

**Guidance.** `controllers/filter.rs` with the focus-flag spike (R51) and its
LEFT/RIGHT fallback; Sort header → pinpad 3 (R52); `controllers/stage_skip.rs`
(R53).

**Tests.** Live: category → item → toggle → return; deselect all; physical
buttons still navigate correctly after touch use (the spike's pass
criterion); sort cycling; stage skip stepper and buttons.

**Integration.** Song-select delegation.

**Demo.** Filter to a level and a series by taps only, sort by a tap, skip
to a later stage by taps.

## Step 14: Pixel-follow drag — song wheel and folder carousel

**Order (Amendment 3, maintainer playtest 2026-12-14):** runs immediately after
Step 7, before Step 8. Also delivers D32 (folder carousel drag / fling / wheel
incl. horizontal wheel) and investigates the magenta panel outline seen on the
folder window with `debug_outlines`.

**Objective.** The wheel follows the finger continuously.

**Guidance.** `controllers/pixel_drag.rs` + `pixel_drag_math.rs` (R54); the
follow rate/offset derivations; restore guard on every exit path; falls back
to Step 6's row-stepped drag when any derivation misses.

**Tests.** Pure: re-basing and momentum. Live: drag across wrap boundaries,
drag then overlay open, scene change mid-drag, mod disable mid-drag,
`fps-unlock` on.

**Integration.** Replaces row-stepped drag in the song-select controller when
available.

**Demo.** Cards track the finger; release settles on the nearest card; a
flick coasts and settles.

## Step 15: Touch widgets and results detail

**Objective.** The mod-drawn widget layer (its first users) and results by
touch.

**Guidance.** `widgets.rs` (R42: specs, hit-test, atlas quads, 16-slot
`TextWidget` pool created once, pressed flash, hidden while the menu is open);
`ResultTab` semantic command and the results derivations; `controllers/
results.rs` (R57) with the versus CONTINUE widget, replacing the v1 results
entry in `advance.rs`.

**Tests.** Pure: widget hit-testing and layout. Live: window phase per side,
tab swipe / header jump / scroll, versus CONTINUE, single-player tap-to-close,
phase-derivation fallback; sweep.

**Integration.** Router hit-tests widgets before game targets.

**Demo.** In versus, each player swipes their own tabs and taps a header to
jump; CONTINUE closes both.

## Step 16: Mode select and language select

**Objective.** Pick a mode and a language by touch.

**Guidance.** `controllers/mode_select.rs` (R55, discovery of the root and row
grids, side rules, payment windows block touch); `LanguageStep` semantic
command + language derivations; `controllers/language.rs` (R56) with walk
fallback.

**Tests.** Live: every mode panel incl. the battle row when shown, START side
rules with both sides, payment window ignoring touch; language instant jump and
the single-voice check (A6); sweep.

**Integration.** New controllers; R20's exclusion of scenes 20 and 42 is
lifted for these controllers only.

**Demo.** Tap ENGLISH from JAPANESE: it lights instantly; tap again to
continue. Tap DUO, tap again: duo play starts.

## Step 17: libafp inspector and v2 release integration

**Objective.** Ship v2, with the clip-name authoring tool.

**Guidance.** `ui_tree` inspector (R59) gated on the original libafp; README
updates; v2 regression on the three device classes; sweep.

**Tests.** Inspector inert on the replacement libafp; redaction in scene 19.

**Integration.** Operator-only `afp_inspector` key.

**Demo.** With the inspector on, every tap logs its clip path; v2 features
pass the regression list.

## Step 18: e-amusement entry framework — step ids, advance steps, login options, two-choice steps

**Objective.** Entry by touch up to the PIN.

**Guidance.** Entry derivations for both build families (20250805 vs
20260224+); `controllers/entry.rs` (R60–R62, R66) with per-window side, step
dispatch, START rate limit.

**Tests.** Live on 20250805 and a current build: login options (absent on
20250805), sign-up/transfer, agreement YES/NO rules, popups and errors; sweep
for every entry anchor.

**Integration.** Lifts R20's exclusion of scene 19 for this controller.

**Demo.** Choose guest / e-pass by tapping a card, answer the agreement by
taps, advance popups by tapping your own side.

## Step 19: PIN pad

**Objective.** Enter a PIN on screen, safely.

**Guidance.** PIN-pad widget (R63) in `entry.rs`; `smx_hardware` exposes
`pinpad_visible(side)`; `pin_pad_shuffle`; extend `privacy.rs` with the
PIN-pad-visible condition (R41).

**Tests.** Pure: pad layout, shuffle, CLEAR/CANCEL mapping. Live: PIN entry
on both sides, CLEAR, CANCEL, SMX overlay pinpad suppresses ours, and a
`log_input` + tap-logger run that shows no coordinates or keys.

**Integration.** Uses `PinpadPulse`, `MenuPulse`, `MenuHold`.

**Demo.** Log in with an e-amusement card and a PIN typed on the touch pad.

## Step 20: Dancer-name keyboard and region walks

**Objective.** Create a profile by touch.

**Guidance.** `keyboard_walk.rs` and `region_walk.rs` (pure, R64–R65) driving
`MenuSteps`; key/region rects from the body clips.

**Tests.** Pure: shortest paths with wrap and the skip rule against the
game's key table; region rows, partial last page, arrow row. Live: type a
name, back, decide; pick a region on another page.

**Integration.** Part of `entry.rs`.

**Demo.** A new profile's name and region entered entirely by taps.

## Step 21: Payment window with CONFIRM

**Objective.** Pay by touch, only on an explicit confirm.

**Guidance.** `PaymentCursor` semantic command + payment derivations;
`controllers/payment.rs` (R67) inside the mode-select scene, with the CONFIRM
widget.

**Tests.** Live: instant cursor jumps over unaffordable items, CONFIRM
required for every money item (double-tap on an item never buys), "return"
by tap-again, both sides.

**Integration.** Mode-select controller stops blocking touch while a payment
window is present and delegates to payment.

**Demo.** Tap a play type, tap CONFIRM: the session starts with that payment.

## Step 22: Operator menu and v3 release integration

**Objective.** Ship v3.

**Guidance.** `controllers/operator.rs` (R68) with the operator-menu-active
derivation or its fallback; README; v3 regression on the three device classes;
sweep.

**Tests.** Live: navigate and change a setting in the operator menu by the
widgets; full regression.

**Integration.** Last controller; all phases complete.

**Demo.** Every screen in the game flow, from operator menu to game over, is
usable by touch.


---

## Coverage-sweep fold-ins (Amendment 4, R75; source `.agents/scratchpad/2026-12-14-touchscreen-research/F_coverage_sweep.md`)

Each listed step also delivers these gap ids (details, routes and derivations in the sweep file §3 and design checks in §4):

- Step 12: G-P1-1 (break time: panel open → outside = pinpad 7; closed → START).
- Step 15: G-P1-11 (versus count-up / talent-measurement / extra-stars per-side START phases), G-P2-4 (e-amusement send pin 1, graph type pin 5).
- Step 18: G-P1-2 (reader prompt / 2D code: cancel = DOWN, own-half tap does nothing), G-P1-3 (20250805 family: own-half tap = START = guest), G-P1-5 (NOENTRY window: own-half tap = START).
- Step 19 (R70 pad): G-P2-5 (tap the card number = START on the PIN step), G-P0-2 / G-P2-11 (optional U/D/L/R/START cluster per side), plus sweep §4.3 (PIN CANCEL = START and RIGHT on the same poll) and §4.7 (a corner hold swallows its contact; exclude scenes 28 and 52; auto-show the pad on PIN steps).
- Step 20: G-P1-4 (name confirm window: own-half tap outside the keyboard = START), sweep §4.1 (R72 = cursor write + the game's old/new relabel + START) and §4.2 (R73 uses the game's region-highlight routine; page swipes walk to the arrow row).
- Step 21: G-P2-1 (receipt/balance: own-half tap = START).
- Step 22: G-P1-9 (operator menu detection via `arkGetCurrentMode()`, any scene; the test menu is mode 4, not 6 — progress.md Step 22 deviations).

## Step 23: Special song-select folders and side items

**Objective.** Galaxy Brave and dan (Grade) folders and the remaining song-select side items are fully tappable.

**Guidance.** Sweep G-P1-6 (GalaxyBraveCard / trial icons), G-P1-7 (GradeCard list, dan entrance VirtualButtons via their clips), G-P1-8 (mod BACK widget when the wheel has no Back header), G-P1-12 (difficulty option row items → pin 9 / pin 7; side-panel header → pin 1), G-P2-2 (folder confirm per-button), G-P2-3 (rival item → pin 0). Builds without the Grade classes (20250805/20260224) degrade cleanly.

**Tests.** Pure planners (Δ steps, class lists, widget gating); sweep for new RTTI.

**Integration.** Song-select controller and touch widgets.

**Demo.** A Galaxy Brave trial and a dan course can be entered and backed out of by touch alone.

## Step 24: Gameplay extras

**Objective.** Training markers by touch; optional lane-cover / hi-speed gestures.

**Guidance.** Sweep G-P1-10 (while training-mode is enabled: a 3-key A / RESET / B pad shown by the lower corner hold in gameplay, pins 4/5/6) and G-P2-6 (opt-in row: vertical swipe on own lane = cover up/down via menu UP/DOWN mirrors; default off). Keep every other gameplay touch ignored.

**Tests.** Pure gating; the gameplay dispatch table.

**Integration.** Gameplay controller + touch widgets.

**Demo.** Mid-song, set A and B by touch and loop.

## Step 25: Operator and session utilities

**Objective.** A buttonless cabinet can take a coin / service credit, open the test menu and end a session.

**Guidance.** Sweep G-P0-1 (operator-only mod-menu action rows "Insert coin", "Service credit", "Open test menu", hidden unless `touch_controls.operator_actions`; new `input_manager` seams on the ark coin / service / test exports — derive like the existing 10-key seam), G-P1-9 if not already in Step 22, G-P2-7 ("END SESSION" action on song select via `quick_logout`'s trigger).

**Tests.** Pure row gating; sweep for the ark seams (`scripts/sig_harness/ark_check.py`).

**Integration.** Mod menu rows + input_manager.

**Demo.** On a coin-mode config, insert a coin and start a game by touch; open the test menu by touch.

## Step 26: Playtest fixes (Amendment 5: R80–R84)

**Objective.** Fix the four items of the maintainer's 2026-12-15 playtest.

**Guidance.** R80: the touch pad takes the SMX overlay's pinpad and INSERT CARD button geometry from `smx_hardware::overlay_model` (shared, not copied; smx behaviour byte-identical) and their atlas cells (`smx_overlay_atlas.png`; missing → the touch widget atlas, one WARN); fixed per-side placement at the SMX scale; no PIN-step move; CLEAR / CANCEL continue the SMX top stack below the pinpad. R81: payment drops CONFIRM; money items follow tap / tap-again, a commit only when the live cursor already sits on the item and its focus has settled. R82: the options overlay's tab headers (`<prefix>/tab_usr/tab<N>_usr/base_usr` on the form's layer, cached by `custom_options`' tab filter) are separate targets; a tap walks the tab cursor with LEFT / RIGHT from the live tab. R83: mod-menu bool rows toggle anywhere on the row; scalar / enum values sit centred between `<` `>` arrows (selected row) that step them; an enum's value text = next. R84 (folded in mid-step): the operator (TEST) menu's buttons are the SMX overlay's menu-button clusters from the same shared model / art (both press P1).

**Tests.** `pad_logic` (layout = the SMX model's rects at any scale, keys per state), `payment_logic` / `select_taps` / `focus` (fast double tap focuses only, slow second tap buys), `options_logic` (tab hit + step plan), `touch_map` (row tap table).

**Integration.** Touch widgets draw a second atlas; `custom_options` exposes the tab strip; mod-menu render adds two arrow widgets.

**Demo.** PIN entry on the SMX-styled pad; buy with tap + tap again; tap tab 4 from tab 1; step a scalar by its arrows.

## Step 27: Tappable operator-menu rows (Amendment 5: R85)

**Objective.** In the ark TEST menu a tap on a row moves the cursor there; a tap on the focused row is ENTER.

**Guidance.** Research `.agents/scratchpad/2026-12-14-touchscreen-research/G_operator_menu_rows.md`. A new `services::ark_test_menu` is the sole owner of gamemdx's ark draw callback `drawFont` (name-table derivation in `signatures.rs`: `ark_draw_font`, `ark_get_draw_font_size`) and captures every drawn text (top-left + size in screen percent, colour) per ark frame; on the ark thread (a pre-original hook in `input_manager`'s IO-dispatcher detour) it reads the current node (`ArkTestModeInstance` global + node field, derived from the ark's bytes and RTTI, mirrored in `ark_check.py`) and its `list/item<i>` / `itemCursor` through libavs' property exports, and applies cursor writes. Pages are classified by node name: `mainMenu` / `ioCheck` (Instance menus) move with paced P1 UP / DOWN steps, re-checked per step, aborting when the game skips past the row (a direct write onto a disabled row hangs the game); the option pages, lamp check and clock take a direct `itemCursor` write; every other page keeps the buttons only. Rows are the drawn items (grey = disabled, not a target), joined to the tree items by position, with generous column-wide bands; without the capture the tree positions serve the Instance menus. A tap on the focused row presses P1 START through the existing ENTER pacing (not on `value` rows: values stay on the cluster's P2 LEFT / RIGHT); YES / NO prompts are tappable choices. The router hands non-widget taps to `controllers::operator` (clusters first); the pressed row is the feedback highlight.

**Tests.** `operator_rows_logic` (classification, item ↔ draw join, bands / hit test, Δ-step plan with the disabled-row abort, tap plan), `ark_test_menu_logic` (byte decoders); the sweep (gamemdx name table + the ark leg).

**Integration.** `input_manager` ark-frame hook; router operator gate; touch-controls enable requests the service.

**Demo.** In the TEST menu tap GAME OPTIONS, tap it again to open it, tap EXIT, tap it again.

## Step 28: Operator instant select + exit hints; SMX-complete touch pad (Amendment 6: R90–R92)

**Objective.** Instance-menu row taps land at once, drawn button-hint lines inject their combination, and the touch pad is the SMX overlay's full per-side set without gaps.

**Guidance.** R90: the ark's `activateItem` loops forever with no press on a missing / disabled row (`event_mode` without free play ∧ idle, `game_mode` without idle, `ecomodeOptions` outside region J, `<EX SCORE>`); `updateItemColors` draws exactly those grey and the others white (red = the cursor row, state unknown). A row is directly writable only when drawn white this capture with its own label, its action static (not `event_mode` / `game_mode`, not empty) and not `<EX SCORE>`; `ark_test_menu` re-verifies the item from the tree and its latest capture on the ark thread before writing (`menu` nodes only), else drops it; the controller falls back to the Δ-step when the cursor did not arrive. R91: the capture keeps the hint lines (`y ≥ 85 %`) apart; a pure parser maps `TEST` / `SERVICE` / `[PLAYER1|PLAYER2|P1|P2] START` tokens (gamemdx's `TOUCH …` rewrites applied first) to a press set — TEST in a combination = the TEST level (`arkMDXGetTestButton`'s hold slot, mirrored in `ark_check.py`), SERVICE = its edge, START = that player's START; `/` alternatives, `HOLD DOWN`, other buttons or a mix of operator and START tokens → not tappable. Operator sets land on one IO frame (one atomic pending mask); a two-player START set is a menu chord (both down on the same dispatcher frame). Hint bands span the hint column half-way to the neighbouring lines. R92: per side HIDE OVERLAY (hides that side's pad, as the corner hold), INSERT CARD (card id only), pinpad, CLEAR / CANCEL on PIN steps — all SMX atlas cells at the SMX opacity (CLEAR / CANCEL utility cells added to `gen_smx_overlay_atlas.py` in free atlas space: atlas size and existing cells unchanged); without INSERT CARD the pinpad moves up into its slot; CLEAR / CANCEL stack one gap below the pinpad.

**Tests.** `operator_rows_logic` (writable rows), `operator_hints_logic` (parser over the real hint strings, bands, hit), `ark_test_menu_logic` (the write guard), `ark_operator_logic` (TEST level), `menu_pacing` (chord), `pad_logic` (card / no card × PIN / not × arrows, no gaps, no overlaps, HIDE).

**Integration.** `ark_test_menu` hint capture + guarded Instance writes; `input_manager` multi-pulse + TEST level + chord; operator controller; pad + widgets.

**Demo.** Tap GAME OPTIONS from I/O CHECK: the cursor jumps; open INPUT CHECK and tap "TEST + SERVICE BUTTON = EXIT"; show the pad without a card id: HIDE OVERLAY above the pinpad, no gap.

## Step 29: Direct options-tab jump; lane cover by direct drag (Amendment 6: R93, R94)

**Objective.** An options-overlay tab tap lands on its tab at once (no visible walk), and a vertical drag on a player's lane half puts that player's lane-cover edge under the finger.

**Guidance.** Research `.agents/scratchpad/2026-12-14-touchscreen-research/H_tabs_and_lane_cover.md`. R93: the tab is an `OptionTab` whose live tab is a cursor at `*(tab + state)`; LEFT / RIGHT / START all call `move_cursor(cursor, steps)`, which only writes the index and value — the tab's own next `onUpdate` runs its change callback once (the hooked `tab_filter_fn`). Derive `OptionTab::onUpdate` (AOB, = `ui_vt_option_tab` slot 7) → the state disp32 → `settle_cursor` (its first CALL) → `move_cursor` (the CALL after `MOV EDX,1`, = its own AOB). A new executor command, behind the tab-row selection (same frame, `After … Landed`), re-validates the tab, finds the enabled slot whose value is the target and calls `move_cursor` once with the enabled-slot count (pure plan in `options_logic`); never call the filter directly. Any miss (anchors, lock, slot, the value not landing) falls back to today's LEFT / RIGHT walk. The stock tab sound is not played (A5). R94: a new `services::lane_cover` is the sole owner of `CoverActor::onUpdate` (AOB, = RTTI slot 6); after the original it publishes the actor's per-side state (kind, active, visible, layer height) and applies a pending finger target there through the game's `node_send_message(actor, 0x1041, Δ)` — two messages (clamp to 0, then the value; kind 1 mirrored) so the current value is never read; fields and `node_send_message` derived from the actor's own update / message / terminate bodies. Gameplay requests drags only with `gameplay_lane_gestures` on; a drag whose slop exit is more vertical than horizontal, on a side whose cover is shown, is a cover drag (its follow-up swipe is dropped); everything else keeps the swipes (the router now delivers the Swipe that follows a DragEnd). Step 24's swipe-to-step is removed; the two-finger toggle stays.

**Tests.** `options_logic` (enabled-slot jump steps), `lane_cover_logic` (finger y → value per kind, nearest edge for both covers, the two-message landing), `gameplay_logic` (drag classification, side rule, swipe suppression); the sweep (new names on all 7 builds; shape_diff for the match+N reads).

**Integration.** `ui_tree` tab jump + actuation command; `services::lane_cover` requested by touch controls; gameplay controller + router.

**Demo.** Tap tab 5 from tab 1: tab 5 appears with no intermediate tab. Mid-song with SUDDEN+ drag the cover edge up and down under a finger.

## Step 30: Retire the SMX touch overlay; SMX forces touch-controls on (Amendment 7: R100, R101)

**Objective.** One touch layer: `smx-hardware` keeps stage pads, stage + cabinet lights and the Gold-cabinet force; its touch overlay is gone and `touch-controls` (forced on while `smx-hardware` is enabled) owns the pad, its look, scale / opacity, card ids and lift grace.

**Guidance.** R101: `FORCED_DEPENDENCIES` gains `("smx-hardware", "touch-controls")` (one-way); a forced enable must not record the dependency's intent as ON (the next menu toggle would persist it). The rule moves into a pure, harness-mounted file. R100: delete the overlay (drawing, consumer, buttons, rows, `pinpad_visible`); `smx_hardware`'s writer stops emitting the overlay keys (old keys in configs are ignored); `input_inject` feeds panels only and `input_manager`'s provider slots shrink to the four panels (menu / pinpad / card for touch come from the producer API). Move `overlay_model.rs` → `touch_controls/pad_model.rs`, `overlay_atlas.rs` → `touch_controls/pad_atlas.rs`, `gen_smx_overlay_atlas.py` → `gen_touch_pad_atlas.py`, the PNG → `data_mods/touch_controls/touch_pad_atlas.png` (pixels byte-identical; the stem follows the basename). `touch_controls` gains DLL-written `pad_scale`, `pad_opacity`, `pad_arrows` (rows "Pad Scale", "Pad Opacity", "Pad Arrows", live) — absent → `smx_hardware.overlay_scale` / `overlay_opacity`, else defaults; `lift_grace_ms` absent → `smx_hardware.touch_debounce_ms`; card ids keep the `smx_hardware` fallback. Docs: README SMX + Touch Controls, `docs/smx_hardware_research.md`.

**Tests.** The forced-dependency rule (owner on / off, one-way, intent), the settings migration (each fallback, explicit values win, the writer emits every DLL key), the pad layout suites against the moved model.

**Integration.** Mod registry boot enable; touch-controls settings / rows / pad / widgets / operator clusters; smx_hardware enable / disable / writer; input_manager provider.

**Demo.** With `smx-hardware` on and `touch-controls` off in the config: touch-controls runs, no SMX overlay is drawn, a lower-corner hold shows the pad at the old overlay scale / opacity, INSERT CARD works from the old card id.

## Step 99: Final live playtest and morning report

**Objective.** One agent-run live session of the whole game by touch only (debug input channel), then the final deploy (DLL + `data_mods/touch_controls/`, maintainer mod-config untouched) and a concise report for the maintainer.
