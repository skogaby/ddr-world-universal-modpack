# Progress: ui-tree-service

- [x] Pure `walk.rs` (Tree trait, world_pos, rect, bounded walk, hit, collect_visible, Budget
      with node + slot bounds, off-screen slot skip), `classes.rs`, `clip_math.rs`; 20 new
      harness tests (124 total).
- [x] `component.rs` (NodeRef, Probe region cache over `memory::readable_region`, GameTree,
      class/Unknown-by-slot-5 identity), `afp_bounds.rs` (`clip_rect`), `mod.rs` API,
      `ui_tree::init` in `src/lib.rs` after overlay_draw.
- [x] Live: `UiTree: ready (38 classes, …)`; ALL MUSIC census 138 µs with ~1500 grid slots.

Deviations: off-screen, non-visible child slots are skipped without a node visit (design
skips only disabled / invisible subtrees, which on a 1500-song wheel ran out of budget before
the visible cards); children of an on-screen invisible node are still walked. `discover`
also has a `discover_components` variant (any Component) for diagnostics. `DerivedField` is
an empty enum (framework only).

Status: Complete (uncommitted — maintainer commits manually)
