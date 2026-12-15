# Rough Idea: Touchscreen-Native Controls

Make DDR World touchscreen-native from inside the modpack: tap the game's own
on-screen elements instead of navigating to them with menu buttons, swipe /
drag / flick the song wheel and other scrollable lists, tap difficulties,
panels, option rows, result tabs, and so on.

Constraints from the maintainer (2026-12-14):

- Works on **every supported `gamemdx` build** (anchors derived, never
  hardcoded).
- **Any kind of touchscreen**, not just the StepManiaX cabinet's monitor (the
  maintainer's own rig): capacitive or IR, real Windows touch digitizers and
  frames that present themselves as a mouse.
- **Responds to mouse input too**, so it can be developed and tested locally
  on a MacBook under CrossOver.

Background research: `docs/touchscreen_native_research.md` (deep dive,
2026-12-14) and its working notes in
`.agents/scratchpad/2026-12-14-touchscreen-research/`. A delivery probe for
the SMX cabinet exists (`src/mods/smx_hardware/touch_probe.rs`); its result
tunes defaults but does not gate the design.
