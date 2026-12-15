# Summary: Touch Controls (PDD, 2026-12-14)

## Artifacts

| File | Contents |
|---|---|
| `rough-idea.md` | The idea and the maintainer's constraints (every build, any touchscreen, mouse for Mac testing) |
| `research/orientation.md` | What exists, what the constraints change, unknowns |
| `idea-honing.md` | Decision register D1–D30 and Amendment 1 (E1–E13); `Readiness Confirmed 2026-12-14` |
| `design/detailed-design.md` | Approved design: v1, v2, v3 phases on one set of interfaces |
| `implementation/plan.md` | Approved 22-step plan (v1 Steps 1–11, v2 12–17, v3 18–22) |
| `progress.md` | Live resume point |

Background: `docs/touchscreen_native_research.md` (deep dive) and
`.agents/scratchpad/2026-12-14-touchscreen-research/` (working notes).

## Design in brief

A new default-off mod `touch-controls` makes the game's own UI respond to
touch, pen and mouse on any device class. `services/touch_input` owns the one
window subclass (taken over from `smx_hardware`, close path included),
de-duplicates Windows' pointer/touch/mouse delivery, maps client pixels to the
1280×720 canvas for every present mode, absorbs IR flutter per contact and
recognizes taps, long presses, drags, flings, swipes, double-taps, wheel and
right-click. `services/ui_tree` reads the game's Component rectangle tree and
named Flash-clip bounds. The mod's router gates by scene and mod-menu state,
attributes each touch to a player, and hands it to one per-screen controller,
which acts through synthesized menu buttons, pinpad pulses, the game's own
`find_nearest_valid` selection, and (v2/v3) a few game routines. Tap focuses,
tapping the focused item (or double-tapping) commits; money needs an explicit
CONFIRM. v1: tap-to-advance, song select core, gameplay gestures (swipe to
restart / end, double-tap to scrub), the mod menu, feedback and cursor. v2:
song-select overlays, pixel-follow drag, mode/language select, results tabs,
break time. v3: e-amusement entry incl. a PIN pad, payment, operator menu.

## Next steps

1. Run the **code-task-generator** sop against
   `.agents/planning/2026-12-14-touchscreen-native/implementation/plan.md`,
   one step at a time starting with Step 1.
2. Run the **code-assist** sop on each generated task in order, keeping
   `progress.md` current after each step.
3. Run the SMX cabinet probe when convenient; its result sets Step 11's
   defaults.

## Assumptions to watch

- A3 Component rects match the art (checked in Step 4 at 16:9 and SD).
- A6 Repeated self-contained steps in one frame give one audible voice/sound
  (Step 16, Step 21).
- R16 actuating from the frame pump is safe (Step 5 spike; fallback is an
  `InputEventDispatcher::onUpdate` detour).
- Entry flow differs on 20250805 (Step 18 handles both build families).


## Implementation status (2026-12-15)

All plan steps are complete and uncommitted (maintainer commits): v1 Steps 1–11 (+7b two-finger tap, Step 14 pixel-follow drag pulled forward), v2 Steps 12–17, v3 Steps 18–22, coverage-sweep Steps 23–25, Step 99 final touch-only playtest (3 bugs found and fixed live). Final gate: touch harness 402/402, mod-menu harness 57/57, `cargo check` 0 warnings, `cargo fmt` clean, normal and Win7 DLL builds clean, 7-build signature sweep ALL GREEN (40 gaps, all covered by alternates/`INTRODUCED_IN`). Final DLL + `data_mods/touch_controls/` deployed to the local install; maintainer `mod-config.json` untouched. Open items, observations and the hand-test list: `progress.md` → "Step 99 final playtest" and the v2 / v3 playtest checklists.
