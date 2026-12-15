# Task: Song-Select Controller — difficulty window, ten-key legend, folder window

## Description
Wire tasks 01–03 into `controllers/song_select.rs`: difficulty taps (steps / ready, driven
in `tick` one re-evaluated action at a time), legend taps (`PinpadPulse{side, k}`), folder
card taps (select + switch sound / START, spot rule), and the folder confirmation frame
(swipe left/right = LEFT/RIGHT, tap = START; `shapes()` adds swipe while armed).

## Technical Requirements
1. `window_of` returns the panels; difficulty taps gated on `difficulty_panel_active`; legend
   in the music / folder / difficulty windows (never overlays); side = slot / key ownership via
   `attribution::attribute(…, Some(side), x)`.
2. Folder: hit `FolderCard` under the FolderPanel (inset rect), `GridSelect` +
   `FolderSwitchSound` (behind `Changed`), commit = START behind the selection; armed frame
   → modal (cards ignored).
3. Shapes: `{drag, long_press}` normally; `{swipe}` only while the folder frame is armed.
4. Traces under `log_input`, nothing at scene 19.

## Acceptance Criteria
1. `cargo check` 0 warnings, `cargo fmt`, `ONLY=dll ./build.sh` clean, harness green.

## Metadata
- **Complexity**: Medium
- **Labels**: touch, song-select
- **Required Skills**: Rust
