# Context: present-mode-publish

Task: `.agents/tasks/2026-12-14-touchscreen-native/step02/task-02-present-mode-publish.code-task.md`
Approval provenance: as in `../raw-queue-and-contact-ends/context.md`.

## Build / test
- `cargo check --target x86_64-pc-windows-msvc` (repo root). Engine-facing: no harness; the live
  run exercises Linear (the Mac install runs 16:9).

## Requirements
R9, A4, §4.5 custom_resolution row, §6 "present mode unknown → 16:9".

## Interpretation
- The detour exists only for `Sd(Letterbox)`. When it is installed the published mode is the last
  mode passed to the engine (1 = SdCrop, other = SdLetterbox; before the first call: the policy's
  mapping of the game's usual mode 1).
- Not installed: Stock (or mod off — POLICY default) → Linear; SD policy without the detour (SD
  crop, or the letterbox install failed — "the stock crop applies") → SdCrop. The brief said
  "Linear when not installed"; SdCrop for an SD plan is the conservative reading (a 4:3 crop is
  what the engine then shows; Linear would mis-map every touch by the crop). Known gap: the TEST
  menu's own mode-0 call is unobservable without the detour (operator menu is v3).
