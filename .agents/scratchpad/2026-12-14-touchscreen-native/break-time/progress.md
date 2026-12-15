# Progress: break-time

- [x] `controllers/break_time.rs` (router, after song select): accepts while the live sequence
      is a BreakTimeSequence; panel found with `ui_tree::discover`; closed: tap = START (≥ 500 ms
      per side), long press = START hold 700 ms; open: everything to `OptionsOverlay` — outside
      / right click / two-finger tap = pinpad 7 (key 0x10 closes the panel; sweep G-P1-1,
      F_coverage_sweep §4.4).

Status: Complete (uncommitted — maintainer commits manually)
