# Context: ark_test_menu service (Step 27 task 02, R85)
Lineage as task 01 (generated, plan + design approved). Files: `src/services/ark_test_menu.rs`,
`src/services/ark_test_menu_logic.rs` (pure, harness `scripts/validate_touch_controls.sh`),
`src/core/signatures.rs` (`derive_ark_draw_callbacks`), `src/services/input_manager.rs`
(`set_ark_frame_hook`), `scripts/sig_harness/ark_check.py` (mirror). Sweep:
`./scripts/validate_signatures.sh <dir>` over the module set + gamemdx / arkmdxbio2 20261124.
Shapes read in place (python + capstone): A1 / A2 / A4 unique on all five arks (20261124 too),
gamemdx name table unique on all seven gamemdx builds with `drawFontCenter` CALLing `drawFont`.
Decisions: the libavs property exports are accepted only when every address sits in the ark
image (its IAT) — the ark imports them by ordinal; the XCnbrep7 scheme also requires
`XCnbrep700013c` (the 2.16.[3-7] family). Writes are refused on any non-`check` node.
