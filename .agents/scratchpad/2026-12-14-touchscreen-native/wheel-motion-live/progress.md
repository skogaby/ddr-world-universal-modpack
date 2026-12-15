# Progress: wheel-motion-live

Context: Mac CrossOver install (20260915-family gamemdx), windowed 16:9 Linear; test
mod-config `touch-controls` on + `touch_controls: {log_input, debug_input_file,
debug_tap_log}`; SpiceAPI + the debug synthetic source only. Two boots (the second adds
`t=` to the row-step trace). Full record in the feature `progress.md` Deploy & test log.

- [x] Row-stepped drag (mouse + touch), pitch logged once: 190.0 px (music cards).
- [x] Fling: steps decelerate (live gaps 72, 75, 99, 117, 150, 192, 241, 292 ms).
- [x] Mouse wheel both ways, sub-notch (4×30 = 1 row, 6×40 = 2 rows), off-wheel ignored.
- [x] Header rows and the ring: Filter (pitch 80), Back (81), Menu [1492] (39), last song row.
- [x] Long press → options overlay; overlay ignores wheel / right click / drags.
- [x] Right click: music window → jump to the folder header, again → folder window;
      difficulty window → back to the wheel.
- [x] Drag ending off the canvas (clamped at y 0, two rows, no runaway); drag / long press
      starting off the wheel ignored; a new contact stops a fling; a window change
      (difficulty / options) stops a fling.
- [~] Scene change mid-fling: the only scripted scene change from song select (Quick
      Logout's 9-9-9) opens the options overlay first, which stopped the fling before the
      scene changed; the scene reset path itself is the router's (Step 3) and calls `reset`.
- [x] mod-config restored; no command file left; game shut down; crash log only boot lines.

Status: Complete (uncommitted — maintainer commits manually)
