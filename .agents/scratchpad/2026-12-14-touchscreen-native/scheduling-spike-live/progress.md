# Progress: scheduling-spike-live

- [x] Mac runs (two boots), recorded in the feature `progress.md` Deploy & test log.
- [x] R16 verdict: the frame-pump drain is safe for grid selection — ~30 GridSelects incl.
      wraps (index 0 ↔ 1492), function cards and header rows; highlight, preview, info and
      difficulty panels follow on the same frame; no render glitch, no new AFP warning class
      (only the pre-existing `musi_dif_level_00_*` bitmap misses that real button moves log
      too), no crash-log entry. No `InputEventDispatcher::onUpdate` detour.

Status: Complete (uncommitted — maintainer commits manually)
