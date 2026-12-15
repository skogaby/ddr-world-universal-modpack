# Progress: Touch Controls

Updated: 2026-12-15
Status: Step 30 of 30 done (uncommitted); all plan steps ticked
NEXT ACTION: maintainer — the SMX cabinet check below ("Step 30 SMX cabinet check"), then
commit (Step 30's renames / deletions are already staged by `git mv` / `git rm`; the rest is
unstaged) and regenerate `.agents/summary/` (it still describes the SMX overlay).
Resume protocol: read this file, then `implementation/plan.md` (checklist +
step), `design/detailed-design.md` (approved incl. Amendments 1–7) and
`idea-honing.md` (D1–D54, E1–E13). Background research:
`docs/touchscreen_native_research.md`.

## Done

- Research deep dive (`docs/touchscreen_native_research.md`, working notes in
  `.agents/scratchpad/2026-12-14-touchscreen-research/`).
- Delivery probe built (smx_hardware), folded into `touch_input` in Step 2.
- PDD: register, design (approved), plan (approved), all 2026-12-14.
- Step 1 (uncommitted): pure input core — `src/services/touch_input/{coords,
  contacts,gesture}.rs`, `src/mods/touch_controls/{attribution,focus}.rs`,
  `scripts/validate_touch_controls.sh`. Tasks `.agents/tasks/…/step01/`.
- Step 2 (uncommitted): `touch_input` service — `src/services/touch_input/{mod,
  capture,probe,queue}.rs`; SMX overlay is the priority-0 consumer
  (`src/mods/smx_hardware/touch.rs`), `touch_probe.rs` deleted;
  `custom_resolution::present_mode()`; `Cargo.toml` + `Win32_UI_Input_KeyboardAndMouse`.
  Harness 69/69; `cargo check` 0 warnings; `ONLY=dll ./build.sh` and
  `ONLY=dll ./build_win7.sh` clean (Win7 DLL imports no Win8+ pointer API). Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step02/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{raw-queue-and-contact-ends,
  present-mode-publish,touch-input-service,smx-overlay-consumer}/`.

- Step 3 (uncommitted): `input_manager` producer API (`request_menu_injection`,
  `request_menu_pulse` / `_hold` / `_steps`, `clear_menu_requests`, `menu_requests_idle`,
  `menu_injection_state`) with the pure pacer `src/services/menu_pacing.rs`; the
  `touch-controls` mod (`src/mods/touch_controls/{mod,router,actuation,gates,settings}.rs`,
  `controllers/{mod,advance}.rs`), `DEFAULT_OFF_MODS`, registered after smx_hardware in
  `src/lib.rs`; `ConfigFile.touch_controls` (raw JSON); smx-hardware param ownership hooks;
  `touch_input::env_log_input`; the debug synthetic contact source
  (`src/services/touch_input/{debug_script,debug_input}.rs`, `CanvasMap::unmap`,
  `touch_controls.debug_input_file`) driven by `scripts/game_nav/{click,hold,drag,scroll,
  rclick}.sh` + `lib.sh` `touch_cmd` + README. Harness 104/104; `cargo check` 0 warnings; `ONLY=dll
  ./build.sh` clean. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step03/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{menu-button-producer,
  touch-controls-settings,router-and-advance,mac-click-scripts,debug-input-source}/`.

- Step 4 (uncommitted): `find_vtable_by_rtti` → primary (offset-0) COL, batched
  `find_primary_vtables_by_rtti`; Component AOBs + `derive_ui_tree` (layout offsets, 38
  `ui_vt_*` primary vtables, `component_name_offset`, `grid_on_update`,
  `grid_find_nearest_valid`, `grid_cur_index_offset`; `ComponentLayout` /
  `UI_CLASS_VTABLES` / accessors in `src/core/signatures.rs`); `memory::readable_region`;
  `src/services/ui_tree/{mod,walk,classes,clip_math,component,afp_bounds}.rs`;
  `overlay_draw::add_topmost_emitter` / `remove_topmost_emitter` (SMX at 100);
  `src/mods/touch_controls/diagnostics.rs` (`debug_outlines`, `debug_tap_log`) with the
  router hook; scene 34 in R20. Harness 124/124; `cargo check` 0 warnings; `ONLY=dll
  ./build.sh` clean; sweep ALL GREEN ×7 (only `option_tab_vtable` changed vs the pre-step
  logs); shape_diff clean for every match+N read. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step04/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{rtti-primary-vtable,component-anchors,
  ui-tree-service,topmost-emitter-list,ui-diagnostics}/`.

- Step 5 (uncommitted): `derive_music_panel_input` (MusicPanel slot 4:
  `music_panel_input_ready_offset` 0x129, `music_panel_grid_offset` 0xC0, the move-sound
  routine `music_move_sound_{manager,lock_item,lookup,free,play}`, `MusicMoveSoundSites`);
  `ui_tree::{parent, music_panel_grid, music_panel_input_ready, select_grid_child}`;
  `src/mods/touch_controls/semantic.rs` (wheel move sound); actuation `CmdId` / outcome ring /
  `GridSelect` / `MoveSound` / `After{id, when, then}`; `controllers/song_select.rs` + pure
  `controllers/song_select_logic.rs` (window detection, `WheelTaps`, spot rule). Harness
  140/140; `cargo check` 0 warnings; `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7.
  Tasks `.agents/tasks/2026-12-14-touchscreen-native/step05/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{music-panel-anchors,
  grid-select-actuation,song-select-controller,scheduling-spike-live}/`.

- Step 6 (uncommitted): pure `controllers/wheel_math.rs` (`plan_step` row step / pitch,
  `Fling` 60 ms ×1.25 decay, `WheelMotion` drag → wheel → fling pacing);
  `song_select_logic::{on_wheel, Presses, WheelTaps::forget_focus}`; `song_select.rs` drag /
  fling / mouse wheel / long press (`MenuHold Start 700`) / right-click (`PinpadPulse 7`),
  shapes drag + long press; `ui_tree::grid_items_around`; `touch_controls::right_click_back()`;
  debug language `wheel X Y COUNT DELTA` + off-canvas drag ends (`scroll.sh --delta`,
  `drag.sh` signed end). Harness 164/164; `cargo check` 0 warnings; `ONLY=dll ./build.sh`
  clean; no signature change (no sweep). Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step06/`, records in `.agents/scratchpad/2026-12-14-touchscreen-native/{wheel-math,
  song-select-motion,wheel-motion-live}/`.

- Step 7 (uncommitted): pure `controllers/song_select_panels.rs` (clip name tables,
  `DifficultyTargets` with the spot rule, legend / slot `area_hit`, folder-card inset,
  `frame_action`); `WheelTaps::plan_in`; `controllers/song_select_clips.rs` (BM2D-pool layer
  discovery by child clips, cached + re-validated; slots / current slot / legend keys);
  `ui_tree::{clip_visible, clip_draw_rect, difficulty_panel_active, folder_panel_ready,
  folder_frame_armed}` (+ ancestor visibility in `clip_rect`, folder busy in
  `select_grid_child`); `bm2d_api::{find_layer_by_children, layer_has_children}`;
  `derive_select_panels` (`difficulty_panel_active_offset`, `folder_panel_input_ready_offset`,
  `folder_frame_confirm_offset`, `folder_switch_sound_{play,name}`);
  `semantic::play_folder_switch_sound` / `ActuationCmd::FolderSwitchSound`; song-select
  difficulty / legend / folder / frame handling; green clip outlines in `debug_outlines`.
  Harness 181/181; `cargo check` 0 warnings; `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7,
  shape_diff clean. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step07/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{panels-logic,panel-anchors,clip-targets,
  panels-controller,panels-live}/`.

- Step 7b two-finger tap (Amendment 2, uncommitted): `ShapeSet.two_finger_tap`,
  `TouchEvent::Secondary { at, by: SecondaryBy::{RightClick, TwoFingerTap} }`, candidate / pair /
  held-tap recognition in `src/services/touch_input/gesture.rs` (R11a: 150 ms / 400 px pairing,
  slop, 500 ms lift deadline; both fingers close with a Cancel, then the Secondary at the
  midpoint); song select requests it in both shape sets and backs out (pinpad 7) on it whatever
  `right_click_back` says; debug language `touch2 X1 Y1 X2 Y2 [MS [STAGGER]]` + labelled
  `touch:N down|move|up X Y`, `scripts/game_nav/tap2.sh`. Harness 202/202; `cargo check` 0
  warnings; `ONLY=dll ./build.sh` clean. Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step07b/`, records in `.agents/scratchpad/2026-12-14-touchscreen-native/
  {two-finger-tap-recognition,multi-contact-debug-input}/`. **Step 9 (mod menu) must request
  `two_finger_tap` in its controller's shapes and close the menu on
  `Secondary { by: TwoFingerTap }`** (D31).


- Step 14 pixel-follow drag (Amendment 3 + D34, uncommitted): pure
  `controllers/pixel_drag_math.rs` (axis transpose → `neighbours`, half-pitch `crossing` /
  `rebase`, end `resist`, `fling_distance` = Step 6's row count, `Momentum` exponential coast
  snapped onto an item, `Follow` state machine); game-facing `controllers/pixel_drag.rs`
  (process-wide held rate, `release_all`, `PixelDrag` with Drop guard, coast stop by a touch);
  `derive_grid_follow` (`grid_follow_{flag,target,rate,axis,scroll}_offset`,
  `GridFollowLayout`, `grid_follow_layout()`); `ui_tree::{grid_scroll, grid_set_rate,
  grid_add_offset, grid_follow_available, GridScroll}` + `GameTree::write_f64` +
  `memory::is_writable`; horizontal wheel (`WM_MOUSEHWHEEL` → `RawKind::Wheel{horizontal}` →
  `TouchEvent::HWheel{at, cols}`, debug `hwheel`, `scroll.sh --horizontal`); song select:
  `Surface` / `surface_at` (wheel, carousel, difficulty list per side), pixel drag on the wheel
  (y) and the folder carousel (x), column-stepped carousel motion (wheels; drag/fling fallback),
  D34 difficulty-list drag / flick / wheel (`slot_step`, `side_list_area`,
  `DifficultyTargets::{move_to, target_slot}`); router: scene-change / deactivate
  `release_all`, controller callbacks panic-contained (`contain`); outline diagnostic skips
  `GridPanel` (the magenta band). Harness 217/217; `cargo check` 0 warnings; `ONLY=dll
  ./build.sh` clean; sweep ALL GREEN ×7 (the 5 new values identical on all builds), shape_diff
  clean. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step14/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{pixel-drag-math,grid-follow-anchors,
  horizontal-wheel,pixel-drag-controller,difficulty-motion,pixel-drag-live}/`.

- Step 8 gameplay gestures (uncommitted): pure `controllers/gameplay_logic.rs` (accept rule,
  shapes per enabled mod, dispatch table swipe L/R → pinpad 1/3, double-tap right/left → 9/7,
  R32 sides via `attribution`, this-scene tap guard, 300 ms per-key interval);
  `controllers/gameplay.rs` (first in the router's list); `quick_restart_or_fail::is_enabled()`,
  `training_mode::is_enabled()`, `touch_controls::gameplay_gestures()`. A1 verified (decomp).
  Harness 224/224; `cargo check` 0 warnings; `ONLY=dll ./build.sh` clean; no signature change.
  Tasks `.agents/tasks/2026-12-14-touchscreen-native/step08/`, records in
  `.agents/scratchpad/2026-12-14-touchscreen-native/{gameplay-gesture-logic,
  gameplay-controller}/`.

- Step 9 mod menu by touch and mouse (uncommitted): pure `src/mods/mod_menu/layout.rs` (the
  geometry, now shared with `render.rs`) and `touch_map.rs` (`hit` → tab / side selector / row
  label / value low / value high / scrollbar / modal / outside, `scroll_for_track_y`,
  `DragRows`); `Navigator::{scroll_to, scroll_by}` (cursor kept on a selectable row in the
  window) and `clamp_after_rebuild` no longer re-scrolls a cursor that stayed inside the window;
  `mod_menu/touch.rs` (`SHAPES` drag + two-finger tap, `toggle_from_touch`, `on_touch`,
  `reset`; mod-menu `ENABLED` gate); pure `touch_controls/corner.rs` (`CornerHold`, 64×64,
  1000 ms); router: corner on every event in every scene, menu-open routing (no per-half
  admission, shapes = the menu's), a menu toggle (any cause) orphans every contact + resets
  controllers / queue / held grid / queued presses, menu calls made outside the router lock.
  Harnesses: mod menu 50/50, touch 228/228; `cargo check` 0 warnings; `ONLY=dll ./build.sh`
  clean; no signature change. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step09/`,
  record `.agents/scratchpad/2026-12-14-touchscreen-native/mod-menu-touch/`.

- Step 10 feedback visuals and software cursor (uncommitted): pure
  `src/mods/touch_controls/feedback_logic.rs` (ripple pool ≤ 8 / 250 ms / ease-out radius 48 /
  alpha (1−t)², highlight hold ≥ 150 ms, cursor alpha 3 s idle + 250 ms fade, scene gate);
  `feedback.rs` (topmost emitter order 50, atlas load with file check, untextured fallback);
  `scripts/gen_touch_feedback_atlas.py` → `data_mods/touch_controls/touch_feedback_atlas.png` +
  generated `feedback_atlas.rs`; `Controller::highlight()` (song select: wheel item, folder card,
  difficulty slot, legend key of a human side), `mod_menu::touch::highlight()` + pure
  `touch_map::element_rect`; router: ripple at every admitted Tap / two-finger tap (menu too),
  highlight after every delivered event and every frame; debug source drives `cursor_state`
  (`capture::note_synthetic`: Mouse steps move it, touch steps hide it); Touch Feedback / Mouse
  Cursor rows act live. Release scripts already ship `data_mods/` wholesale (rsync /
  copytree; the PNG is not git-ignored) — unchanged. Harness 236/236; `cargo check` 0
  warnings; `ONLY=dll ./build.sh` clean; no signature change. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step10/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/feedback-visuals/`.
- **Step 9 fix (playtest 2026-12-15, uncommitted):** mod-menu taps did not cycle — the
  OFF/ON rows contributed by mods are 2-value *enum* rows (`register_enum_row`), whose
  right-half tap went "next" and clamped at ON; enums clamped at both ends. Now pure
  `RowKind::touch_edit(up, coarse)` (model.rs): boolean toggles on either half, enum steps
  next (right half) / previous (left half) and **wraps** (so OFF/ON enums toggle), scalar
  steps and clamps (START held = coarse, as before). Glue `input::activate_selected_touch(up)`
  shares `activate_selected`'s per-source paths (`apply_to_selected`: registry toggle +
  `save_mod_states`, contributed `on_change` + store, mirrored `custom_options::set_value`,
  THEME persist), so owning mods' `on_change` and persistence run exactly as for buttons; the
  button path is unchanged (still clamps). `validate_mod_menu.sh` 54/54 (bool toggle both
  ways, enum wrap both ways incl. a 2-value OFF/ON enum, scalar clamp).
- Step 11 v1 release integration (uncommitted): **defaults kept as designed and provisional** —
  `mouse_is_touchscreen` = on when smx-hardware is enabled, `lift_grace_ms` 150,
  `mouse_lift_grace_ms` 0 — until the SMX cabinet probe reports (README says so and documents
  the probe path `log_input` / `DDR_TOUCH_PROBE=1`). README "Touch Controls" section + mods-table
  and config-table rows; `//!` headers of `services/touch_input`, `services/ui_tree`,
  `mods/touch_controls` (ownership, threads, degradation); `docs/smx_hardware_research.md` §4
  subclass-owner note (AGENTS.md needed no change); `scripts/game_nav/README.md` password text
  (verified). Sweep ALL GREEN ×7; harnesses touch 236, mod menu 54, custom_resolution 24,
  fps_unlock 16, overlay_draw 29, training_mode 27, frame_pump 8, frame_consumers 9; `cargo check`
  0 warnings; `ONLY=dll ./build.sh` + `ONLY=dll ./build_win7.sh` clean. Release scripts already
  ship `data_mods/touch_controls/` (Step 10). Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step11/`, records `.agents/scratchpad/2026-12-14-touchscreen-native/{release-docs,
  release-verification}/`.

- Step 12 component keys + options overlay + break time (uncommitted): `send_key_event_body`
  signature, `derive_component_keys` (`send_key_event`, `dispatcher_{enabled,player_enabled}_
  offset` 0xC0 / 0xE8), RTTI OptionForm / OptionTab / FilterCategoryButton / FilterButton /
  BreakTimeSequence; pure `src/services/ui_tree/key_gate.rs`; `ui_tree::{component_key_gate,
  grid_children}`; `semantic::send_component_key`; `ActuationCmd::{ComponentKey, OptionsRowSelected}`,
  `KeyRequire`, `AfterCond::Landed` (After now carries its dependent's landing); pure
  `controllers/options_logic.rs`, `controllers/options.rs` (`OptionsOverlay`),
  `controllers/break_time.rs` (router, after song select); `options_scroll::after_touch_select`;
  song-select overlay delegation. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step12/`,
  records `.agents/scratchpad/2026-12-14-touchscreen-native/{component-keys,options-logic,
  options-controller,break-time}/`.
- Step 13 filter / sort / stage skip (uncommitted): `derive_filter_panel` (0x110 / 0x230),
  `derive_sort_card` (0xC0), `bm2d_api::pool_entry_layer_id`, `ui_tree::{filter_panel_ready,
  filter_panel_category_focus, sort_bar_layer, clip_box}`, `afp_bounds::clip_box`;
  `ActuationCmd::FilterToCategories` + `semantic::filter_to_categories`; clip kinds Filter /
  StageSkip; pure `controllers/overlay_logic.rs`; `controllers/{filter,stage_skip}.rs`; Sort bar
  → pinpad 3 in song select. Harness 255/255; `cargo check` 0 warnings; fmt; `ONLY=dll
  ./build.sh` clean; sweep ALL GREEN ×7 (all 12 new names resolve on every build with identical
  values; gaps identical to the pre-step sweep); shape_diff identical. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step13/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{overlay-logic,filter-controller,sort-and-stage-skip}/`.

- Step 15 touch widgets + results detail (+ sweep G-P1-11, G-P2-4; uncommitted): pure
  `widgets_logic.rs` (`WidgetSpec`/`WidgetList` hit test, `PressFlash` ≥ 150 ms,
  `WidgetContacts`, layout helpers), `widgets.rs` (topmost order 40, atlas + flat fallback),
  `scripts/gen_touch_widget_atlas.py` → `data_mods/touch_controls/touch_widget_atlas.png` +
  generated `widget_atlas.rs`; router: widgets published per frame (empty while the menu is
  open), hit-tested on Down before the controller, Tap → `on_widget`;
  `touch_input::set_widget_privacy` (R41). `derive_result_screen` (+ AOBs
  `result_window_actor_move_index`, `result_windows_pad_input`, RTTI `ui_vt_graph_tab`,
  `ResultScreenLayout`), `ui_tree::results` (`result_screen`, `result_tabs`, `result_move_tab`),
  `ActuationCmd::ResultTab`, pure `controllers/results_logic.rs`, `controllers/results.rs`
  (router: after Advance); gates: 30/54 left tap-to-advance (`results_accepts`). README results
  row. Harness 267/267; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` clean; sweep ALL
  GREEN ×7 (all new names on every build; gaps identical to the pre-step sweep); shape_diff: only
  `result_window_move_side` +0x22 differs (the derived window_actors disp32). Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step15/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{touch-widgets,results-controller}/`.

- Step 16 mode select + language select (uncommitted): signatures `lang_select_switch`,
  `language_window_step_switch`, `player_side_entry_decide`, `select_style_step_head`;
  `derive_entry_select` (language: state stack 0x58 / cur 0x2a / choosing 3 / items 0xa0 / index
  0xc0, `language_names` checked = lang1..3_usr; mode: stack 0x78 / cur 0x2a / input state 1 /
  side_entry 0x248 / started +0xC); `LanguageWindowLayout`, `ModeSelectLayout`; RTTI
  `ui_vt_pre_entry_sequence`, `ui_vt_language_window_actor` (+ `UiClass`); `ui_tree::entry`
  (`mode_screen`, `language_actor`, `language_window`, `language_jump`);
  `ActuationCmd::LanguageStep{target}`; pure `controllers/{select_taps,mode_select_logic,
  language_logic}.rs`; `controllers/{mode_select,language}.rs` (router: after Results);
  `gates::{mode_select_accepts, language_accepts}` (20 / 42 never reach tap-to-advance).
  Harness 289/289; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` clean; sweep ALL GREEN
  ×7 (12 new values identical on every build; gaps unchanged at 34); shape_diff: the 4 new
  signatures identical through 0x180. Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step16/`, record `.agents/scratchpad/2026-12-14-touchscreen-native/entry-select/`.

- Step 17 libafp inspector + v2 release integration (uncommitted): pure
  `src/services/ui_tree/afp_inspector_logic.rs` (walker / export-shape / display-filter /
  path-builder AOBs, `derive` over an image slice, top-down layer order, report lines incl. the
  R41 redacted form) + game-facing `afp_inspector.rs` (resolve once, one INFO line; `inspect`
  saves/restores libafp's current-layer global, bounded, probed, reentrancy-guarded);
  `module_resolver::resolve_libafp_module`; operator key `touch_controls.afp_inspector`;
  `diagnostics::inspect_tap` on admitted Taps. Host check `scripts/sig_harness/
  afp_inspector_check.sh` (RESOLVED on every original libafp copy, ABSENT on other DLLs).
  README Touch Controls updated for all of v2 + the inspector + the v3 pending list; `//!` docs
  of `ui_tree`, `touch_controls`, `diagnostics`. Harnesses touch 298, mod menu 54,
  custom_resolution 24, fps_unlock 16, overlay_draw 29, training_mode 27, frame_pump 8,
  frame_consumers 9, scene_layout 8; sweep ALL GREEN ×7 (34 gaps, unchanged; no signature
  change). Tasks `.agents/tasks/2026-12-14-touchscreen-native/step17/`, records
  `.agents/scratchpad/2026-12-14-touchscreen-native/{afp-inspector,v2-release-integration}/`.
  Found: the installed `modules/libafp-win64.dll` is now the ORIGINAL (sha1 = `backup_20260915`),
  so the inspector will be live on the Mac install; no replacement-runtime binary is on this
  machine (inertness shown by fail-closed tests + non-libafp DLLs).

- Step 18 e-amusement entry framework (uncommitted): pure `src/core/entry_steps.rs` (the
  68-slot `EntryStep` table `EAmEntryWindowActor::onUpdate` builds on its stack, parsed from the
  builder's strict instruction forms + the prologue's RBP−RSP; fingerprint = the ark-id
  partition: filler / clip / modeselect / terminate / error / PASELI groups + 17 distinct single
  steps; ids 4/5 filler on 20250805); signature `eam_entry_step_head`; RTTI
  `ui_vt_eam_entry_{root_sequence,window_actor}`; `derive_eam_entry` (scene stack 0x5c, step stack
  0x88, cur 0x2a, player 0x110, body layer 0xc8, live mask ×3 chunks — identical ×7) +
  `eam_login_options_state` (case of eapass_wait's jump table holding `se_common_move_02` = 1,
  20260224+) / `eam_login_legacy` (20250805) + `eam_signup_choice_offset` (0x1bc, 20260224+);
  `EamEntryLayout`; `ui_tree::eam_entry` (`eam_windows`, `agreement_focus`, `eam_family`);
  pure `controllers/entry_logic.rs` + `controllers/entry.rs` (router: before mode select);
  `gates::{entry_accepts, per_half_contacts}` (scene 19: one contact per half). Harness 316/316;
  `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7 (37 gaps, the
  3 new covered by the `eam_login_*` ALT groups); shape_diff clean through 0x200. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step18/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/eam-entry/`.

- Step 19 touch pad overlay (Amendment 4 R70 / R71 + sweep G-P2-5, G-P0-2 / G-P2-11, §4.3,
  §4.7; uncommitted): `MenuRequest::Combo` + `PlayerPacer::frame_mask` (pure `menu_pacing`),
  `input_manager::request_menu_combo` (dispatcher ORs the held mask); `corner.rs` → four
  corners (`Corner`, `Zones { visible_x, pads }`, one pending per corner, SD-crop columns);
  pure `pad_logic.rs` (ids, key → action, layout + shuffle + arrows, show / hide state,
  privacy tail 1 s, `ActionPacer` 200 ms / card 3 s); `pad.rs` (router-owned: PIN reads on
  scene 19, private widgets, actions); `gates::pads_allowed` (not 28 / 52);
  `ActuationCmd::{MenuCombo, CardScan}`; `WidgetList::flashed` (whole-pad flash);
  `widgets::publish(list, private_tail)`; `MAX_WIDGETS` 48; atlas START label; settings
  operator keys `p1card`, `p2card`, `pin_pad_shuffle`, `pad_arrows` + `card_ids`;
  `smx_hardware::{pinpad_visible, card_ids}`; entry: PIN step card-number tap = START
  (`Target::CardNumber`, clip box `cardnumber_info_usr/cardnumber_usr`). Harness 336/336, mod
  menu 54/54; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` clean; no signature change
  (no sweep). README updated. Tasks `.agents/tasks/2026-12-14-touchscreen-native/step19/`,
  record `.agents/scratchpad/2026-12-14-touchscreen-native/touch-pad/`.

- Step 20 dancer name + region (Amendment 4 R72 / R73 + sweep G-P1-4, §4.1, §4.2;
  uncommitted): `entry_steps` ids 63 / 64 + `NAME_KEY_CHARS` / `NAME_KEY_WORDS`;
  `derive_eam_name` (cursor, keyboard / confirm sub-states, view + active, table check) and
  `derive_eam_region` (`update_keyboard_view` → index / row / page / codes;
  `region_set_visible` verified) → `EamEntryLayout.{name, region}`; `ui_tree::eam_entry::
  {NameState, RegionCursor, name_write_cursor, region_focus}`; `GameTree::write_i32`;
  `bm2d_api::mc_load_bitmap_quiet`; `ActuationCmd::{NameKey, RegionFocus}` +
  `semantic::type_name_key` (the game's relabel); pure `controllers/{keyboard_walk,
  region_walk}.rs`; `entry_logic::{StepKind::{Name, Region}, plan_name}`; `entry.rs` hit tests,
  typing queue, walks, swipes. Harness 352/352; `cargo check` 0 new warnings; fmt;
  `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7 (37 gaps, unchanged; the new values match
  Ghidra on 20250805 / 20260915 / 20261124); shape_diff: only 20250805's codes displacement in
  `region_set_visible` differs (derived). Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step20/`, record `.agents/scratchpad/2026-12-14-touchscreen-native/name-region-entry/`.

- Step 21 payment window + CONFIRM (R67 / R74 + sweep G-P2-1; uncommitted): signature
  `payment_window_move_cursor`; RTTI `ui_vt_payment_window_actor` (+ `UiClass`);
  `derive_payment_window` (all from onUpdate = slot 6: state stack 0x58 / cur 0x2a / 14 states,
  select 3 = the `payment_slots_refresh` call's state test, receipt 7 = the other case opening
  with the same idle read, player 0xa0, layer 0x90, types 0xa8, cursor 0xc8, slot flag 0xe6 /
  stride 8; move_cursor cross-checked → `payment_move_cursor_checked`, else walk fallback) →
  `PaymentWindowLayout`; `ui_tree::payment` (`payment_windows`, `payment_jump(actor, target,
  plan)`); `ActuationCmd::PaymentCursor{window, target}`; pure `controllers/payment_logic.rs`
  (game step model, `plan_cursor`, decision table, `confirm_rect` / ids side×0x10+item,
  receipt side) + `SelectTaps::plan_money`; `controllers/payment.rs` (mode select delegates
  events / widgets / highlight while a window is open). `validate_signatures.sh` now refuses a
  stale harness binary (learnings). Harness 367/367; `cargo check` 0 warnings; fmt;
  `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7 (37 gaps, unchanged; the 12 new values
  identical on every build); shape_diff: move_cursor identical through 0x200. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step21/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/payment-window-derivations/`.

- Step 22 operator menu + v3 release integration (R68 / E11 + sweep G-P1-9; uncommitted):
  `services::cabinet::{ark_mode, test_menu_active, ARK_MODE_TEST}` (`arkGetCurrentMode` by
  name; **test menu = mode 4**, not 6 — see deviations); `CanvasMap::{at_screen_percent,
  visible_columns}` + `touch_input::canvas_map()`; pure `controllers/operator_logic.rs` (native
  percentages, cluster layout shifted into the visible canvas with non-overlapping cells ≤ 72 px,
  ids 0x3000.., Enter pacing 500 ms / P1 idle) + `controllers/operator.rs`; `Gate::Operator`
  (enabled → menu → operator → scene); router: operator state per frame (start / end orphan
  contacts), operator widgets only, corners reset, pads hidden; `custom_resolution`: an SD
  policy without the present detour reports the letterbox while the test menu runs;
  `ark_check.py` checks the cabinet exports. README Touch Controls (operator row, v3 summary),
  `//!` docs (`touch_controls`, `controllers`, `router`, `gates`, `cabinet`, `letterbox`).
  Harnesses touch 375, mod menu 54, custom_resolution 24, fps_unlock 16, overlay_draw 29,
  training_mode 27, frame_pump 8, frame_consumers 9, scene_layout 8; `cargo check` 0 warnings;
  fmt; `ONLY=dll ./build.sh` + `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN ×7 (37 gaps,
  unchanged; no signature change), ark leg OK ×4. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step22/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/operator-menu/`.

- Step 23 special folders + side items (sweep G-P1-6/7/8/12, G-P2-2/3; uncommitted): RTTI
  `ui_vt_galaxy_brave_{card,icon}` (all 7 builds), `ui_vt_grade_{panel,card,prepare_panel}`
  (20260721+; `report.py` `INTRODUCED_IN` marks the older-build misses as by design);
  `UiClass` + `GalaxyBraveCard` in `is_wheel_item`; `PanelKind/Window::DanEntrance`
  (GradePreparePanel takes the difficulty panel's View slot); pure
  `controllers/special_folders_logic.rs` (Δ `step_plan`, dan rows, entrance buttons, yes / no,
  option row 9 / 7, side items 1 / 0, BACK widget gating + rect); clip kinds `DanList`,
  `DanEntrance`, `FolderConfirm` + `option_items` / `side_items` / `dan_rows`;
  `controllers/song_select_special.rs` (targets, press rects, BACK widget id 0x4000, outlines).
  Clip names from the decomp + the `select_music_{folder,side,danrank}_v3` AFPs (bemaniutils).
  Harness 382/382; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` clean; sweep ALL GREEN
  ×7 (40 gaps: the 3 Grade names, covered); no match+N reads (shape_diff n/a). Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step23/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/special-folders/`.

- Step 24 gameplay extras (sweep G-P1-10, G-P2-6; uncommitted): pure `training_pad_logic.rs`
  (A / RESET / B = pinpad 4 / 5 / 6, ids 0x5000, a 72×44 column above each lower corner on the
  visible edge, presser = only human side else the corner's, never the bot; forgotten outside
  GAMEPLAY 28 + training) and `training_pad.rs` (router-owned, `pad_logic::ActionPacer`); the
  router arms the lower corners in gameplay while `training_mode::is_enabled()` and toggles it
  (contact swallowed), routes its taps, drops a double-tap / two-finger tap on its keys.
  `gameplay_logic`: `GameplayGates.lane`, `Action` (pinpad | `CoverMove` = MenuHold UP / DOWN
  400 ms | `CoverToggle` = START pulse), two-finger-tap shape, per-action interval. New DLL key /
  row `gameplay_lane_gestures` ("Lane Cover Gestures", default OFF). Atlas labels A / B / RESET
  (regenerated). Hi-speed **not done** (LEFT / RIGHT would need horizontal swipes, taken by
  Quick Restart / Fail). Harness 392/392; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh`
  clean; no signature change (no sweep). Tasks `.agents/tasks/2026-12-14-touchscreen-native/
  step24/`, record `.agents/scratchpad/2026-12-14-touchscreen-native/gameplay-extras/`.

- Step 25 operator and session utilities (sweep G-P0-1, G-P2-7; G-P1-9 was Step 22;
  uncommitted): mod-menu ACTION row kind (`model::RowKind::Action`, `ACTION_FIRE`; RIGHT or a
  value-area tap fires once, LEFT / holds / the repeat thread never; `rows::register_action_row`
  + `ActionRowSpec` with a `visible_if` predicate → `ContributedSnap.available`, unavailable rows
  and emptied groups omitted; `mod_menu::close_menu()`); `input_manager` operator pulses
  (`OperatorInput::{Coin, Service, Test}`, `request_operator_injection` /
  `request_operator_pulse` / `operator_injection_state`) written after the IO dispatcher's update
  (edge bytes; a coin also +1 on the coin counter), fields derived per boot from the export
  wrappers + live MdxHWIO getters (pure `services/ark_operator_logic.rs`, mirrored in
  `ark_check.py`); pure `touch_controls/utility_rows.rs` (4 rows, gates); operator key
  `operator_actions`; `quick_logout::{request_end_session, end_session_ready, session_fired,
  session_entered}` (next-frame trigger via a frame callback). README rows. Harness touch 402,
  mod menu 57, custom_options 75; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` +
  `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN ×7 (40 gaps, unchanged), ark leg: operator
  fields OK ×3 (2026 arks: coin +0x60A, service +0x609, TEST +0x608, counter +0x90C), 20250805
  n/a (no dispatcher seam). Tasks `.agents/tasks/2026-12-14-touchscreen-native/step25/`, record
  `.agents/scratchpad/2026-12-14-touchscreen-native/operator-utilities/`.

- Step 26 playtest fixes (Amendment 5, R80–R84; uncommitted): **R80** the touch pad is the SMX
  overlay's pinpad — `touch_controls::smx_layout` re-exports `smx_hardware::overlay_model`
  (harness mounts the file; smx_hardware unchanged but for `overlay::is_enabled()`), `pad_logic::
  layout` / `smx_button_rect` over `build_buttons` at the SMX scale (live while the overlay runs,
  else the `smx_hardware` section's), keys 0–9 / 00 / blank (pinpad 11) + INSERT CARD at the SMX
  rects, no PIN move, CLEAR / CANCEL card-sized below the pinpad (stack gap), `pad_arrows` on the
  SMX menu-nav centres; `widgets_logic::Body::Smx(SmxCell)` (+ `diamond_corners`) drawn from
  `smx_overlay_atlas.png` by a second `AtlasSlot` in `widgets.rs` at the SMX opacity, fallback the
  touch atlas (one WARN). **R81** no CONFIRM: `focus::MONEY_SETTLE_MS` 300 — a money tap commits
  only live-current + settled, never behind a queued focus (`select_taps::plan_money`).
  **R82** `custom_options::filter_hook::tab_strip(side)` (layer, prefix, live tab; cleared by the
  dtor hook) → `options_logic::OptionTap::TabJump` (header rects `<prefix>/tab_usr/tab<N>_usr/
  base_usr`, `plausible_header`, LEFT / RIGHT straight across), START fallback without a strip.
  **R83** mod menu: `layout::{ARROW_L_X 760, ARROW_R_X 1172, VALUE_CX 966}`, `touch_map::{Zone,
  RowClass, RowTap, row_tap}`, values centred, `<` `>` on the selected scalar / enum row (ASCII:
  `‹›` missing from `2d_font_ui` / `2d_font_ark_system`). **R84** `operator_logic` = both SMX
  menu clusters (44 px diamond cells drawn at 50 px, START square), crop shift per cluster, ids
  `0x3000 + side × 0x10`; from either cluster UP / DOWN / START press P1 and LEFT / RIGHT press
  **P2** (`OperatorKey::press_side`): per the binary-verified ark map in
  `.agents/scratchpad/2026-12-14-touchscreen-research/G_operator_menu_rows.md` — ENTER = P1 / P2
  START (or SERVICE), cursor −1 = P1 UP / P1 LEFT / P2 UP, cursor +1 = P1 DOWN / P1 RIGHT / P2 DOWN
  (or TEST), value change = **P2 LEFT / RIGHT only** (R68's P1 LEFT / RIGHT could never change a
  value). The ark reads the raw IO, and `input_manager`'s menu producer / the actuation executor
  do not gate on side entry (checked: `push_menu_request` / `producer_menu_frame` per player,
  `execute_other` passes the side through), so P2 presses work with P2 not entered. ENTER pacing
  waits on the pressed side (P1). Harness touch 404, mod menu 59; `cargo check` 0
  warnings; fmt; `ONLY=dll ./build.sh` clean; no signature change (no sweep). Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step26/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{smx-style-touch-pad,payment-tap-again,direct-option-tabs,
  mod-menu-value-affordances}/`.

- Step 27 tappable operator-menu rows (Amendment 5, R85; uncommitted): new
  `services::ark_test_menu` — the sole `drawFont` detour (gamemdx draw-callback table,
  `signatures::derive_ark_draw_callbacks`: `ark_draw_font` / `ark_draw_font_center` /
  `ark_get_draw_font_size`) capturing each TEST-menu text (top-left + `getDrawFontSize` size in
  screen percent, colour) per ark frame; on the ark thread (`input_manager::set_ark_frame_hook`,
  pre-original in the IO-dispatcher detour) the `ArkTestModeInstance` (global − 0x30, RTTI vtable,
  readability, mode 4), its current node (`+0x1e8`; 20250805 `+0x1c8`) type / name, items and
  `itemCursor` through the libavs property exports the ark imports (IAT-checked), cursor writes on
  `check` nodes only. Pure `services/ark_test_menu_logic.rs` (anchors A1 / A2 / A4, mirrored in
  `ark_check.py`) and `controllers/operator_rows_logic.rs` (classification by node name: `mainMenu`
  / `ioCheck` = paced P1 UP / DOWN Δ-steps with a skipped-row abort, option pages / lamp check /
  clock = direct write, factory / bookkeeping = YES / NO only; item ↔ draw join, grey = not a stop
  but keeps its band; column-wide bands; settle 300 ms before a focused tap is ENTER; `value` rows
  no ENTER). Router: non-widget Downs in the operator gate go to the rows (clusters first), the
  pressed row is the highlight. README row. Harness touch 426; `cargo check` 0 warnings; fmt;
  `ONLY=dll ./build.sh` + `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN ×7 (40 gaps,
  unchanged; the three new names on every gamemdx incl. 20261124), ark leg test-menu anchors OK ×5.
  Tasks `.agents/tasks/2026-12-14-touchscreen-native/step27/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{operator-rows-logic,ark-test-menu-service,operator-row-taps}/`.
  Open: the 4:3 / SD letterbox percent base (rows map through `CanvasMap::at_screen_percent`);
  the clock's EXIT while unset, ecomode's own cursor rules (writes assumed harmless).

- Step 28 operator instant select + exit hints, SMX-complete pad (Amendment 6, R90–R92;
  uncommitted): **R90** `operator_rows_logic::{Row::write, static_action, move_how, WriteWatch}` —
  an Instance-menu row is written directly only when drawn white with its own label and a static
  action (never `event_mode` / `game_mode` / `<EX SCORE>`, never the red cursor row or the tree
  fallback); `ark_test_menu::request_menu_cursor` re-checks the item from the tree + the latest
  capture on the ark thread (`ark_test_menu_logic::instance_write_safe`), else drops; the
  controller steps when the cursor did not arrive within 4 ark frames. **R91** new pure
  `controllers/operator_hints_logic.rs` (gamemdx `TOUCH …` rewrite table, token parser, bands /
  hit); the capture keeps `y ≥ 85 %` lines as `Snapshot::hints`; `input_manager`
  `OperatorInput::TestHeld` (TEST level `+0x617` from `arkMDXGetTestButton`'s hold slot,
  `ark_operator_logic::test_level_ok`, mirrored in `ark_check.py`), `request_operator_pulses`
  (one atomic mask = one IO frame), `request_menu_chord` (`menu_pacing::Chord`, both players'
  buttons on one frame); hints tap after rows, 500 ms apart. **R92** `PadKey::Hide`, column HIDE /
  [CARD] / pinpad (up into the card slot without a card) / [CLEAR, CANCEL] with SMX stack gaps;
  `SmxCell::{Hide, Clear, Cancel}`; `gen_smx_overlay_atlas.py` places `util_clear` /
  `util_cancel` in free atlas space (size + earlier cells / UVs unchanged), touch atlas
  `LABEL_HIDE` (fallback). README rows. Harness touch 441; `cargo check` 0 warnings; fmt; `ONLY=dll
  ./build.sh` + `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN (40 gaps, unchanged; no
  `signatures.rs` change), ark leg TEST level +0x617 ×5 (20250805 n/a). Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step28/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{operator-instant-select,tappable-exit-hints,
  smx-complete-touch-pad}/`. Not live: the P1 + P2 START CLEAR chord (would clear the real panel
  counters), PIN-step CLEAR / CANCEL.

- Step 29 direct tab jump + lane cover drag (Amendment 6, R93 / R94; uncommitted): **R93**
  AOBs `option_tab_update` (= `ui_vt_option_tab` slot 7) and `option_cursor_move`;
  `derive_option_tab_cursor` (state disp32 0x1f8, `settle_cursor` = CALL at +16, its `MOV
  EDX,1` CALL = move_cursor, 7 cursor-field accesses in order) → `option_tab_cursor_layout()`;
  new `ui_tree::option_tab::option_tab_jump` (re-validated OptionTab, probed cursor, refuses
  locked / no enabled target slot, one panic-contained `move_cursor(steps)`, value confirmed);
  pure `options_logic::cursor_jump_steps` (enabled slots straight across);
  `ActuationCmd::OptionTabJump { tab, side, target, walk }` behind the tab-row selection (After
  Landed, same frame), refused → the R82 LEFT / RIGHT walk; `OptionTap::TabJump` carries the
  tab. **R94** AOB `cover_actor_update`; `derive_lane_cover` (RTTI vtable slot 6 = it; owner /
  active / `node_send_message` from its bytes, kind / visible / the kind-1 negate from slot 8,
  the layer vectors from slot 5) → `lane_cover_layout()`; new `services::lane_cover` (sole
  `CoverActor::onUpdate` detour, installed by touch controls' enable; after the original:
  per-player kind / active / shown + timestamp, a pending finger y → `lane_cover_logic::
  target_percent` with the live layer height → two `0x1041` messages (clamp to 0, then the
  value; kind 1 mirrored) only when the value changes); pure `services/lane_cover_logic.rs`;
  `gameplay_logic`: drags requested with the lane gestures, `LaneDrags` (vertical slop exit +
  shown cover = cover drag; its Swipe swallowed), vertical swipes map to nothing (Step 24's
  CoverMove / `COVER_MOVE_HOLD_MS` removed); router: the Swipe right after its own DragEnd is
  delivered (`drag_ended`). Menu row help + README rows. Harness touch 455; `cargo check` 0
  warnings; fmt; `ONLY=dll ./build.sh` + `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN ×7
  (40 gaps, unchanged; the 13 new names on all 7 builds incl. 20261124), shape_diff: only
  `option_tab_update` diverges, at +0xC7 on 20250805 / 20260224 (past the function; reads at
  +12 / +16). Tasks `.agents/tasks/2026-12-14-touchscreen-native/step29/`, records
  `.agents/scratchpad/2026-12-14-touchscreen-native/{direct-tab-jump,lane-cover-drag}/`.

- Step 30 retire the SMX touch overlay; SMX forces touch-controls on (Amendment 7, R100 / R101;
  uncommitted): pure `src/mods/mod_toggles.rs` (`DEFAULT_OFF_MODS`, `FORCED_DEPENDENCIES` +
  `("smx-hardware", "touch-controls")`, `boot_intent`; mounted in `validate_mod_menu.sh`); a
  forced boot enable keeps the mod's own intent (`requested`), so a menu toggle no longer
  persists a forced ON. `smx_hardware/{overlay,touch}.rs` deleted; `overlay_model.rs` →
  `touch_controls/pad_model.rs`, `overlay_atlas.rs` → `touch_controls/pad_atlas.rs`,
  `gen_smx_overlay_atlas.py` → `gen_touch_pad_atlas.py`, PNG →
  `data_mods/touch_controls/touch_pad_atlas.png` (byte-identical, sha1 f0568524…). Settings: DLL
  keys + `pad_scale` / `pad_opacity` / `pad_arrows` (rows Pad Scale / Pad Opacity / Pad Arrows,
  live through `pad::set_look`), `SmxLegacy` / `load_migrating` (absent → old `overlay_scale` /
  `overlay_opacity` / `touch_debounce_ms`), `migrates` → one section write at enable.
  `smx_hardware`: rows Pad Lights / Cabinet Lights / Pad Style, writer without overlay keys,
  panel-only provider, a never-claiming `touch_input` consumer (keeps the subclass + close path).
  `input_manager::inject_slot` = 4 panel slots (menu / pinpad provider reads removed). Shipped
  `mod-config.json` lost the overlay keys. README, `docs/smx_hardware_research.md`, `AGENTS.md`
  (mod_toggles pointer), module docs. Harnesses touch 458, mod menu 65, custom_resolution 24,
  fps_unlock 16, overlay_draw 29, training_mode 27, frame_pump 8, frame_consumers 9,
  scene_layout 8, custom_options 75; `cargo check` 0 warnings; fmt; `ONLY=dll ./build.sh` +
  `ONLY=dll ./build_win7.sh` clean; sweep ALL GREEN ×7 (40 gaps, unchanged; no signature
  change). Updater: `plan.rs` prunes the old `data_mods/smx_hardware/smx_overlay_atlas.png`
  (previous manifest, unchanged on disk) and its emptied folder. Tasks
  `.agents/tasks/2026-12-14-touchscreen-native/step30/`, records `.agents/scratchpad/
  2026-12-14-touchscreen-native/{forced-touch-dependency,touch-pad-ownership,retire-smx-overlay}/`.

## Step 30 SMX cabinet check (this evening)

- **Forced enable:** with `smx-hardware` ON and `touch-controls` OFF / absent, `log.txt` shows
  "Mod 'touch-controls' is off in config but required by 'smx-hardware' -- enabling it"; the
  MODS tab shows Touch Controls ON; after any mod-menu toggle `mods.touch-controls` keeps its
  old value in `mod-config.json`.
- **No overlay:** no SMX buttons drawn anywhere at boot; touches go straight to the game.
- **Pad via the lower corners:** hold bottom-left / bottom-right 1 s → that player's pad
  (HIDE OVERLAY / INSERT CARD / pinpad) in the old overlay's art and place; HIDE OVERLAY hides it.
- **Scale / opacity carried over:** log "pad scale / opacity / lift grace taken from the old SMX
  overlay settings" once, `touch_controls.pad_scale` / `pad_opacity` written; the pad matches
  the old overlay size and opacity; Pad Scale / Pad Opacity rows act live.
- **Card insert:** INSERT CARD logs in (ids from `smx_hardware.p1card` / `p2card` unless
  `touch_controls` has its own).
- **Debounce carried over:** `touch_controls.lift_grace_ms` absent → the old
  `touch_debounce_ms` (if it already exists it wins — check its value; the IR flutter must not
  double-press pad keys). Consider `mouse_is_touchscreen` (default ON with smx unless the section
  has it).
- **Stage pads / lights unaffected:** panels play, pad + cabinet lights, LAMP CHECK, the SMX
  HARDWARE rows (Pad Lights / Cabinet Lights / Pad Style) persist; the X button still closes the
  game (close path).
- Pad Arrows ON → the U / D / L / R / START cluster in the bottom corners.

## Step 29 playtest checklist (not covered live)

- Versus: both halves dragging their own covers at once; P1 vs bot (the bot's cover never
  moves). Doubles (one actor, P1's option; drag anywhere). HIDDEN+ (kind 0, top cover),
  HIDDEN+SUDDEN+ (the nearer edge; both meet at the centre), reverse scroll (kind swaps).
- The dragged value persists to the next stage (the `0x1043` restore) and, after the session
  saves, to the next credit. A real touchscreen: does the slop-exit direction pick cover drags
  vs Quick Restart / Fail swipes reliably (tune: `gameplay_logic::is_vertical`)?
- Options tab jump in versus (each form its own cursor), and on dan break time.

## Step 26 → notes for Step 27 (R85, tappable operator-menu rows)

- Live 2026-12-15 (16:9, 1280-canvas): MAIN MENU rows are plain ark text at x ≈ 553–714, first
  row I/O CHECK at y ≈ 94, ~14.5 canvas px pitch (17 rows to GAME MODE at y ≈ 347, a gap before
  EVENT MODE); the current item is drawn red; footer "PLAYER1 LEFT/RIGHT = SELECT ITEM, START =
  EXECUTE, TEST = SELECT ITEM, SERVICE = EXECUTE" — so the ark menu moves its cursor on P1
  LEFT/RIGHT (UP/DOWN also moved it in the Step 99 run) and reads P1 only.
- Rows are tiny (≈15 px); taps need generous row bands and probably the whole text column width.
- `touch_input::CanvasMap::at_screen_percent` stays (the ark draws in screen percent / pixels;
  the TEST menu letterboxes on SD outputs — map row geometry through it).
- Button map (binary-verified, `G_operator_menu_rows.md`): ENTER = P1 / P2 START or SERVICE,
  cursor ∓1 = P1 UP / LEFT, P2 UP (TEST = +1), value = P2 LEFT / RIGHT only — the clusters follow
  it (`OperatorKey::press_side`); row taps should move the cursor with P1 UP / DOWN.
- The operator gate (`Gate::Operator`) routes only widget hits today; rows would need the router
  to hand non-widget taps to `controllers::operator` (keep the clusters first in the hit order).
- `operator_logic::OperatorTaps` paces ENTER (500 ms, P1 idle); a row tap = cursor move then tap
  again = ENTER should reuse it.

## In flight

- Nothing (all uncommitted; maintainer commits).

## Deploy & test log

- 2026-12-15 Step 30 live check (Mac CrossOver, no other game running, ~6 min, temporary config:
  `smx-hardware` ON, `touch-controls` OFF, `debug_input_file` / `log_input`; the install's
  `smx_hardware` has scale 90 / opacity 0.75 / debounce 0 and `touch_controls.lift_grace_ms`
  100): forced enable logged; migration logged and written (pad_scale 90, pad_opacity 75,
  pad_arrows false; lift grace kept 100); "TouchControls: enabled (… pad scale=90% opacity=75%
  arrows=false …)"; no SMX overlay drawn (no MODS-tab toggle was made live, so the persisted-
  intent rule is harness-tested only);
  lower-left hold → P1 pad at 90 % (touch pad atlas resolved); INSERT CARD (smx p1card fallback)
  → LANGUAGE_SELECT; GLOBAL SETTINGS → TOUCH CONTROLS lists Pad Scale +90 / Pad Opacity +75 /
  Pad Arrows; Pad Arrows ON by tap → arrows drawn at once, persisted. No new WARN / panic / crash
  entry. New DLL + `data_mods/touch_controls/` left deployed (the install's stale
  `data_mods/smx_hardware/` is harmless); mod-config restored byte-for-byte (sha1 02e42b61…).

- 2026-12-15 Step 29 live check (Mac CrossOver, 16:9, no other game running, ~8 min, temporary
  `debug_input_file` / `log_input`; `gameplay_lane_gestures` was already on): boot logs every new
  derivation (`option_tab_state_offset` 0x1F8, `option_tab_move_cursor`, the `lane_cover_*`
  set) and `LaneCover: … detour installed`; UiTree `tab jump=true`. Options: header taps 1→3,
  3→6 (focus on LANE COVER: `GridSelect [0]` then the jump), 6→1 → `OptionTabJump … -> Changed`,
  the target tab drawn with no intermediate tab. LANE COVER set to SUDDEN+ by touch; in the song
  `cover actor P1 kind Bottom, layer height Some(720)`; a vertical drag → value 18…58 frame by
  frame, the cover's edge drawn under the finger (value 58 → edge ≈ canvas 303, finger 306); a
  two-finger tap hid / showed the cover; a drag while hidden did nothing; a sideways drag = Quick
  Restart (`Swipe Left -> pinpad 1`, in-place reset — the router's DragEnd → Swipe hand-off).
  No WARN / panic. Restored the test card's LANE COVER to OFF (its cover value is left at 31).
  New DLL left deployed; mod-config restored byte-for-byte (sha1 2c3a5ca0…).

- 2026-12-15 Step 28 live check (Mac CrossOver, 16:9, the maintainer's game had exited, ~8 min,
  temporary `debug_input_file` / `log_input` / `operator_actions`, then `smx_hardware.p1card`
  blanked for one boot): boot logs TEST level +0x617; MAIN MENU "18 (17 stops, 15 direct), 3
  tappable hints"; GAME OPTIONS / I/O CHECK / ioCheck rows written directly ("selected
  directly"), GAME MODE stepped then left the menu; "TEST BUTTON = SELECT ITEM" → cursor +1;
  INPUT CHECK and FOOT PANEL CHECK exited by tapping "TEST + SERVICE BUTTON = EXIT"; pad with a
  card = HIDE OVERLAY / INSERT CARD / pinpad in SMX art, HIDE → hidden; without a card the pinpad
  sits right below HIDE OVERLAY. No panic / new WARN. New DLL + `data_mods/touch_controls/` +
  `data_mods/smx_hardware/smx_overlay_atlas.png` left deployed; mod-config restored byte-for-byte
  (sha1 2c3a5ca0…).

- 2026-12-15 Step 27 live check (Mac CrossOver, 16:9, no other game running, ~10 min, temporary
  `debug_input_file` / `operator_actions` / `log_input`): boot logs the three draw callbacks, the
  capture detour and the ark anchors; draws and the ark-frame hook run on the same thread. TEST
  menu (Open Test Menu row): tap GAME OPTIONS → 6 paced DOWN steps → tap again → GAME OPTIONS;
  MAX STAGE tap → cursor written (red + hints follow), again → nothing (value row); EXIT ×2 → MAIN
  MENU; GAME MODE (up-path wrap) ×2 → left the menu. Found + fixed: grey EVENT MODE's band was
  split between its neighbours; now disabled rows keep their band (tap → nothing, re-checked on a
  second boot). No panic / new WARN. mod-config restored byte-for-byte (sha1 118b3403…); the new
  DLL left deployed.
- 2026-12-15 Step 26 live check (Mac CrossOver, no other game running, ~10 min, temporary
  `debug_input_file` / `log_input` / `operator_actions`; maintainer SMX config scale 90 % /
  opacity 75 %): pad = SMX pinpad + INSERT CARD art at the top-left SMX position (both atlases
  resolved); mod menu values centred, `<` `>` on the selected scalar / enum, scalar `>` +5, enum
  text next, `<` reverted both; TEST menu: both SMX clusters drawn, P1 RIGHT and the P2 cluster's
  LEFT move the cursor (that build pressed P1 LEFT / RIGHT = cursor ±1; the P2 LEFT / RIGHT
  remap came after and is not live-tested — the redeployed DLL carries it), UP wraps to GAME
  MODE, the START square exits; options: header taps 1→4
  (Right x3), 4→2 (Left x2), 2→6 Mods (Right x4) land on the tapped tab. No WARN / panic. New DLL
  + `data_mods/touch_controls/` left deployed; mod-config restored byte-for-byte (sha1 118b3403…).
  Not live: payment tap-again, PIN-step CLEAR / CANCEL, bool-row tap.

- 2026-12-14 Mac (CrossOver, local install, gamemdx 20260915-family build, windowed,
  `smx-hardware` on with debounce 150 via a temporary mod-config, `DDR_TOUCH_PROBE=1`):
  - Boot clean, no new crash-log entries. `TouchInput: game window subclassed (hwnd=…,
    class="_", client area 1931520 px; touch via WM_POINTER)` — Wine exports
    `GetPointerType`, so the WM_TOUCH registration is skipped. Probe caps:
    `wine=true, SM_DIGITIZER=0x0, SM_MAXIMUMTOUCHES=0`, dpi per-monitor 96, 1 raw mouse.
  - `geometry -- client 1800x1006 at (0,67), window (-4,37)-(1804,1077), monitor
    (0,0)-(1800,1169); windowed (client-rect) mapping, present mode Linear`. macOS points =
    Wine screen px here; canvas = (x·1280/1800, (y−67)·720/1006).
  - Clicks off the overlay: `Down c=1 at (640,350) src=Mouse -> unclaimed`, `Tap … ->
    unclaimed` ~150 ms after the up (grace applies to the mouse via `mouse_is_touchscreen`).
  - Overlay: HIDE OVERLAY ×2 → `P1 overlay hidden` / `shown`, once each (`-> consumer #1`);
    INSERT CARD → `card scan requested` → LANGUAGE_SELECT; START → EAM_ENTRY; pinpad 1-3-3-7 →
    PIN accepted (profile); START ×3 incl. a 1 s hold → payment; menu Down/Up move the payment
    cursor. A held click holds the button for its duration (Down→Tap 1152 ms).
  - Redaction: every trace line in scene 19 reads `client=redacted canvas=redacted` /
    `Down c=7 at redacted`; coordinates return at MODE_SELECT.
  - Wheel → `Wheel at (996,350) rows=±1`; right click → `Secondary at (996,350)`; a drag with
    tap-only shapes → `Cancel c=21` (the new closing rule).
  - Window close (mac title-bar close button) → `TouchInput: close requested (msg=0x112)` →
    `SMX transport: shut down` → spice2x shut down normally (process gone < 4 s).
  - Not exercised: activation-click swallowing (other windows covered the game window — no
    safe way to click an unfocused game window), WM_POINTER/WM_TOUCH (no touch device), SD
    present modes. One batch of four rapid scripted clicks right after a SpiceAPI screenshot
    never reached the window (no WM_* logged); repeated singly they worked — a harness/macOS
    focus artefact, not the hook.
  - mod-config restored from `mod-config.json.bak-pre-touch`; the Step 2 DLL stays deployed
    (backup `ddr_world_hook.dll.bak-pre-touch`).
- 2026-12-14 Mac, Step 3 DLL (touch-controls on, `log_input` via the config key; client now
  1920×1006 at (4,67), Linear):
  - Boot clean, no crash-log entries beyond the per-boot handler line. `InputManager:
    IO-dispatcher injection detour installed` + `digest override words resolved` with
    smx-hardware OFF (the producer's `request_menu_injection` drives the lazy install);
    `TouchInput: consumer #1 registered (priority 100)`; `TouchControls: enabled
    (mouse_is_touchscreen=false, lift_grace=150 ms, …)`; `controller -> advance` at TITLE.
  - `click.sh 640 360` → `Down c=1 at (640,359) src=Mouse -> consumer #1`, `Tap` 54 ms later
    (mouse grace 0), `actuation MenuPulse { side: 1, button: Start } -> queued`, `first
    producer menu press (player=1, Start)`.
  - Title: this install shows "Insert coin(s)" / "Scan your e-amusement pass" with CREDIT 0 —
    a cabinet START (SpiceAPI) does nothing there and neither does the click (identical).
    "Starts entry like START" therefore shown on the advance screens instead:
  - RESULTS_DETAIL (30), P1 only (quick-failed song): click at x=900 (P2 half) → START for P1
    (only human side) → `30 -> 32`. FINAL_RESULTS (32): click → START → `32 -> 33 -> 34`.
  - Ignored as designed (Down/Tap logged, no actuation, screen unchanged): LANGUAGE_SELECT (42),
    EAM_ENTRY (19, trace `at redacted`), MODE_SELECT/payment (20, screenshot unchanged),
    SONG_SELECT (25, no controller yet), GAMEPLAY (28).
  - EAM_EXIT (34, "Your game is over — Enter", waits for START) is not in R20 → click ignored;
    THANK_YOU (35) auto-advanced after ~5 s before a click landed, so the 35 path is
    untested live (open question below).
  - Scene orphaning: a 1.8 s hold Down in TITLE, Tap after `14 -> 16` → no actuation.
  - With smx-hardware also on: `consumer #1 (priority 0)` SMX, `#2 (priority 100)` touch;
    `mouse_is_touchscreen=true` by default (Tap 200 ms after Down = grace). Overlay INSERT
    CARD (canvas 67,67) → card scan → LANGUAGE_SELECT (consumer #1); off-overlay click →
    consumer #2, ignored in 42; overlay START (235,627) → `42 -> 18 -> 19` — its Tap arrived
    after the scene change and released normally (SMX contacts are not cancelled by scene
    changes).
  - `drag.sh` → Down then Cancel (drag not requested); `scroll.sh 640 360 2` / `-1` →
    `Wheel rows=1` ×2 / `rows=-1`. (One drag run also logged stray wheel events at the cursor —
    a concurrent real trackpad scroll; a repeat was clean.)
  - mod-config restored from `mod-config.json.bak-pre-touch`; Step 3 DLL left deployed
    (touch-controls is default OFF); game shut down.
- 2026-12-14 Mac, Step 3 DLL + debug synthetic source (`touch_controls: {log_input,
  debug_input_file}`; SpiceAPI presses and screenshots only — no real mouse events, no focus):
  - `TouchInput: debug input source ON (commands from touch_debug_input.txt …)` at boot.
  - `click.sh 640 360` → `debug input Tap {…640,360}` → `Down c=1 at (640,360) src=Mouse` →
    `Tap` 59 ms later → `MenuPulse { side: 1, Start }`. `tap 2000 1` / `bogus` → one WARN each.
    Edge points (100,50) / (1200,700), `scroll.sh 640 360 2` → `Wheel rows=1` ×2, `rclick.sh` →
    `Secondary at (700,100)`: all exact after the map fix below.
  - `click.sh … --touch` in EAM_ENTRY: `debug input command redacted`, `Down … at redacted
    src=Touch`, Tap 214 ms after Down (60 ms hold + 150 ms touch grace) — no actuation.
  - Ignored again: LANGUAGE_SELECT, MODE_SELECT/payment (screenshot unchanged), SONG_SELECT,
    GAMEPLAY (a touch drag → Cancel; a mouse hold 100 ms after its Up, still inside the touch
    grace → `Down (second contact) ignored` — the one-contact rule).
  - RESULTS_DETAIL (P1 only): touch tap at x=900 → START P1 → 32; FINAL_RESULTS: tap → 33 → 34.
    THANK_YOU (35): the tap's Down landed on the 35→36 edge and its Tap was orphaned (correct);
    a second full run desynced in the payment window (SpiceAPI timing), so 35 remains untested
    live. Payment untouched (PASELI unchanged).
  - Found live: one synthetic tap mapped to x=683 for 640 — the source unmapped with the
    separate map cache while the drain re-mapped with the engine's refreshed map after a
    geometry change. Fixed: unmapping now uses the engine's map (same 200 ms refresh).
  - mod-config restored from the backup; no command file left behind; game shut down.
- 2026-12-14 Mac, Step 4 DLL (installed gamemdx = 20260915-family, non-stock hash; test
  mod-config `touch_controls: {log_input, debug_input_file, debug_outlines, debug_tap_log}`;
  SpiceAPI presses / screenshots + the debug synthetic source only; windowed 16:9 Linear):
  - Boot: every new anchor resolved (`component_*_offset` 0x60/0x68/0x88/0xA0/0xB8/0xB9,
    name 0x38, `grid_cur_index_offset` 0x168, `grid_find_nearest_valid` @ +0x49020 on this
    build), `UiTree: ready (38 classes, cur_index, names, song-select view link, clip
    bounds)`. The one `[-]` (`step_data_global_table`, Fast Bootup skipped) is pre-existing
    on this non-stock gamemdx (the pre-step harness misses it too).
  - Song select (ALL MUSIC, ~1500 songs): first DLL drew only the MusicPanel — the grid's
    child vector exceeded the 1024-slot sanity cap and the walk budget. Fixed (cap 65536,
    off-screen slots skipped without a node visit). Census: View root, 21/21 MusicCards
    visible, 138 µs, 1518 slots skipped. Outlines frame every wheel card (134×190, jacket +
    title band, the "Enter" highlight inside its frame), the Back / Menu / Filter header rows
    and the folder-window cards (FolderCard 322×242 selected, 244×242 side). Fidelity: cards
    and headers sit exactly on their art; folder cards extend ≈ 40 canvas px below the
    drawn card (rect 225..467, art ≈ 227..427) — Step 7 should inset or take clip bounds.
  - Tap log: `MusicCard rect=(439,280)-(573,470) parent=GridPanel[604] cur=604`, the
    neighbour `[605]`, `FolderHeaderCard "Back" [0]`, `FunctionMenuCard "Menu" [1492]` (the
    wheel wraps), `FilterCard "Filter" [2]`, `FolderCard [7]/[8]/[9] cur=8`, side area →
    `MusicInfoPanel (container)`. A full-width `ScrollBar` (1280×720 logical rect at x 439)
    shadowed every card in the first hit test — ScrollBar is now a panel, not a target.
  - Mode select (20): roots = dispatcher + root/row GridPanels; outlines frame SOLO / DUO
    exactly; taps → `StylePanel rect=(415,163)-(635,517) [0]` / `[1]` (no name string).
  - Results detail (30, quick-failed song): roots via `result::WindowActor` → tab
    GridPanel; outlines frame the tab headers (`TabHeader rect=(319,434)-(445,470) [1]
    cur=1`); headers clipped by the tab-strip mask still report visible (Component flags
    ignore AFP masks — Step 15). The result windows themselves are actors (no Component).
  - FINAL_RESULTS (32) / EAM_EXIT (34): no Component trees (`0 root(s)`). 34: tap →
    `MenuPulse Start` → "Saved play data" → "Game ended" panel (scene 34 now advances).
  - Scene 19: `tap-log Down/Tap c=N redacted`, no outlines, no census.
  - Quad colours are `0xAABBGGRR` on this path (cards first drew yellow) — fixed and noted
    in learnings.
  - Not covered: SD present modes (A3 at SD — needs a custom-resolution SD config; Step 7 or
    11), the SMX overlay alongside the new emitter list (smx-hardware off), language select
    (42) census.
  - mod-config restored from `mod-config.json.bak-pre-touch`; Step 4 DLL left deployed
    (touch-controls default OFF); game shut down.
- 2026-12-14 Mac, Step 5 DLL (20260915-family gamemdx; test mod-config `touch_controls:
  {log_input, debug_input_file, debug_tap_log}`, fps-unlock and custom-resolution on as in the
  stock config; debug synthetic source + SpiceAPI only), two boots:
  - Boot: every Step 5 anchor resolved (`music_panel_handle_input` +0x160C50, ready 0x129,
    grid 0xC0, the five move-sound sites), `UiTree: ready (… grid select=true, music panel
    ready/grid=true/true)`, `TouchControls: wheel move sound via MusicPanel's routine`.
  - ALL MUSIC: click a far card (AFRONOVA, lower right) → `GridSelect [21] -> Changed`,
    `MoveSound -> Done`; same frame the highlight jumps, the wheel eases one row, the info
    panel / jacket / difficulty list switch (screenshot). Click it again → `commit P1 START` →
    difficulty window. Taps on the difficulty window → `tap ignored (Window(Difficulty))`.
  - Double-click (two `tap`s 100 ms apart) on ÆTHER: first DLL selected ÆTHER, then — the
    wheel had already scrolled — the card now under the pointer (two rows travelled, no
    commit). Fixed with the spot rule (Deviations); second DLL: `select [20]` then `commit P1
    START` on the second click → ÆTHER's difficulty window. Touch double-tap (`touch tap`,
    `wait 120`, `touch tap`; 150 ms grace) → select + START → AFRONOVA PRIMEVAL difficulty
    window. (Two touch taps < grace apart re-attach into one contact, as designed.)
  - Header / function rows: tap "Open menu" (FunctionMenuCard [1492], the wheel wrapped
    from index 0) → select; tap it at its new row → START → "Close menu" + Random / Change
    stage cards; tap Random ([1493]) → select; again → START → random song (迷宮のロンド) in the
    difficulty window. "ALL MUSIC FOLDER / Change folder" (FolderHeaderCard [0]) → select,
    again → folder window.
  - Busy window: folder window → real P1 Start (relayout) → click 0.5 s later →
    `GridSelect dropped (Busy)`; the next click ~0.4 s later selected the card (not a commit —
    the dropped focus was forgotten); a click 2 s later selected normally.
  - Overlay: keypad 9 (options open) → clicks on the overlay and on the dimmed wheel area →
    `tap ignored (Window(Overlay))`, overlay unchanged.
  - Move sound audible check not possible (no audio capture); the call path ran every time
    (`MoveSound -> Done`) with no fault.
  - R16 spike: see Deviations — frame-pump drain kept.
  - mod-config restored from `mod-config.json.bak-pre-touch`; Step 5 DLL left deployed
    (touch-controls default OFF); no command file left; game shut down. Crash log: only the
    per-boot handler lines.
- 2026-12-14 Mac, Step 6 DLL (20260915-family gamemdx; test mod-config `touch_controls:
  {log_input, debug_input_file, debug_tap_log}`; debug synthetic source + SpiceAPI only), two
  boots (the second adds `t=` to the row-step trace):
  - **Row pitch (live): `wheel row pitch 190.0 canvas px (music card height 190.0)`** — music
    rows have no spacing. Header rows: music → Filter 80, Filter → Back 81 (the 7-px space
    and the zero-height Sort row are skipped), Back → Menu [1492] 39 (ring wrap), Menu → last
    song row 204; the last row's BLANK card is never targeted (middle column chosen).
  - Drag (mouse, 1.5 s, 538 px of travel after the slop) → two later rows, same column
    (16 → 19 → 22), screenshots match. Touch drag + flick (`--touch`, 100 ms) → 2 drag rows,
    DragEnd 150 ms after the lift (grace), then 9 fling steps for 5481 px/s with gaps 72, 75,
    99, 117, 150, 192, 241, 292 ms (schedule 60, 75, 94, 117, 146, 183, 229, 286 + frame
    rounding). Mouse flick 2564 px/s → 6 fling steps; 5910 → 9.
  - Mouse wheel: +2 notches → 2 earlier rows, −3 → 3 later, `--delta 30` ×4 → 1 row,
    `--delta 40` ×6 → 2 rows; at x 200 → `wheel ignored (not over the wheel)`; 20 notches up
    from row 15 → walked the headers and wrapped to the list end, one row per frame.
  - Drag ending off the canvas (to y −200) → moves clamp at y 0, DragEnd at (640,0), two
    rows, nothing after. Drag / long press starting at x 200 → `ignored (began off the
    wheel)`.
  - Long press (900 ms hold on a card) → `MenuHold { Start, 700 }` → P1 options overlay
    (screenshot). With it open: wheel, right click and drags ignored (`Overlay`); keypad 9
    closed it.
  - Right click on the wheel → `PinpadPulse 7` → the cursor jumps to the "ALL MUSIC / Change
    folder" header; again → the folder window. In the difficulty window → back to the wheel.
  - A new contact during a fling → `motion stopped (new contact)`, no step after it. SpiceAPI
    START during a fling → difficulty window → `motion stopped (None)` (the panel
    transition) — no step lands in the difficulty window.
  - Scene change mid-fling: Quick Logout (keypad 9-9-9) is the only scripted scene change
    from song select; its first 9 opens the options overlay, which stopped the fling
    (`motion stopped (Overlay)`) before `25 -> 29`; no step after. The scene path itself is
    the router reset (Step 3 orphaning) → `SongSelect::reset` → motion cancelled.
  - Taps unchanged with drag / long press requested (mouse and touch select). No new WARN, no
    `panic contained`, crash log only the per-boot handler lines.
  - mod-config restored from `mod-config.json.bak-pre-touch`; Step 6 DLL left deployed
    (touch-controls default OFF); no command file left; game shut down.
- 2026-12-14 Mac, Step 7 DLL (20260915-family gamemdx, installed libafp 2.13.7t1; test
  mod-config `touch_controls: {log_input, debug_input_file, debug_tap_log, debug_outlines}`;
  debug synthetic source + SpiceAPI only), three boots:
  - Boot: `difficulty_panel_active_offset` 0x2E0, `folder_panel_input_ready_offset` 0xD0,
    `folder_frame_confirm_offset` 0x1E8, `folder_switch_sound_play` +0x1A7950 (= the wheel's
    play routine); `UiTree: ready (… difficulty active=true, folder ready/frame=true/true)`.
    The installed libafp's `afp_layer_mc_refer` / `afp_mc_get_param` 0x1007 / 0x100F / 0x1025 /
    0x102E all work.
  - Ten-key legend: shown only as the side panel's "Numpad operation information" item
    (keypad 1 cycles target score → hint → legend; after a reboot it starts on target score).
    Hidden → no targets (clip vis false). First DLL's 0x1025 boxes overlapped and ran off the
    panel; final DLL (0x102E) outlines sit exactly on every key (screenshot). Taps: key 6 →
    filter overlay, key 9 → P1 options overlay (both DLLs), key 3 → sort changed DEFAULT →
    LEVEL (wheel re-sorted).
  - Difficulty window (P1, 5 charts, current Challenge): final DLL outlines frame each slot's
    card (`base_usr`); tap Expert → `slot 3 (current Some(4)) -> Move`, `Up x1`, `at slot
    Some(3)` (screenshot: Expert current). SpiceAPI Menu Left (P1 on the OPTION row) → tap
    Challenge → `current None` → `Right x1` → `Down x1` → Challenge current (screenshots).
    Double-tap on Expert (two taps 150 ms apart; the list scrolls between them): first DLL
    stepped on to Difficult (fixed with the spot rule); final DLL → `Up x1`, then `slot 3
    (current Some(3)) -> Ready` → START → stage starts ("1st Stage").
  - Folder window (no legend there): tap DAN RANK → `GridSelect [9] -> Changed` +
    `FolderSwitchSound -> Done`, carousel moves; tap it again → START → `folder confirmation
    armed` (Challenge! / Cancel dialog); swipe right (`drag.sh` 500 px / 250 ms) → `frame
    SwipeRight -> P1 Right` → Cancel highlighted; tap → START → dialog closed, back in the
    folder window. Tap 26 px below DAN RANK's art (inside its Component rect) → `NoItem`.
    Tap ALL MUSIC → select, again → START → music window.
  - Not covered: versus (P2 slots / P2 legend — no scripted P2 entry), doubles (legend 8 not
    tried; DOUBLE hides beginner), the "Challenge!" side of the dan dialog (would start a dan
    course), Galaxy Brave folder (not offered), audibility of the switch sound (no audio
    capture), SD present modes.
  - No WARN from the new code, no `panic contained`; crash log only the per-boot handler
    lines. mod-config restored from `mod-config.json.bak-pre-touch`; Step 7 DLL left deployed
    (touch-controls default OFF); no command file left; game shut down.
- 2026-12-14 Mac, Step 7b — two-finger tap (20260915-family gamemdx; test mod-config = the
  install's current config + `touch-controls` on + `touch_controls: {log_input,
  debug_input_file, debug_tap_log}`; debug synthetic source + SpiceAPI only), one boot:
  - Song select (ALL MUSIC): `tap2.sh 560 350 720 350` (30 ms stagger, 100 ms holds) → `Down
    c=1` (claimed), `Down (second contact) ignored` for c=2, `Cancel c=1`, `Cancel c=2`,
    `two-finger tap: P1 back`, `Secondary (TwoFingerTap) at (640,350)`, `PinpadPulse 7` → the
    cursor jumped to the "ALL MUSIC / Change folder" header (screenshot), exactly like a right
    click. No card was selected.
  - One-finger `click.sh … --touch` → `select [5]` (Tap 220 ms after Down, unchanged).
  - Not a two-finger tap (both fingers tap normally, the claimed first one selects): 550 px
    apart → `select [7]`; stagger 200 ms → `select [10]`. Late lift (`--hold 600`) → two
    Cancels, nothing else.
  - Labelled traces: `touch:1/2 down`, `touch:2 move` 40 px, ups → two Cancels, no Secondary;
    the same without the move (downs 100 ms apart, ups at +300 / +400) → Secondary → back.
  - `rclick.sh` → `Secondary (RightClick)` → back → folder window (`right_click_back` on);
    two-finger tap in the folder window → `PinpadPulse 7` (the game does nothing visible there,
    as for a right click). `right_click_back = false` not exercised live (needs a reboot; the
    split is one `if` on `SecondaryBy`).
  - No WARN, no `panic contained`; crash log only the per-boot handler lines.
  - The install's `mod-config.json` had been changed since the last backup (touch-controls and
    fast-bootup on, mod-menu cursor — written 22:31, presumably the maintainer's playtest); it
    was restored to exactly that as-found file, NOT to `mod-config.json.bak-pre-touch`. Step 7b
    DLL left deployed; no command file left; game shut down.
- 2026-12-14 Mac, Step 14 DLL (20260915-family gamemdx; fps-unlock 120 and custom-resolution
  on; test mod-config = the maintainer's playtest config + `touch_controls: {debug_outlines,
  debug_input_file, debug_tap_log, log_input}`; debug synthetic source + SpiceAPI only), two
  boots:
  - Boot: `grid_follow_*` = 0x100 / 0xE8 / 0x120 / 0x140 / 0x150, `UiTree: ready (… grid
    follow=true)`.
  - Wheel, mid-drag screenshot (mouse down + moves 150 px up, no up): content displaced by the
    finger travel minus the 8-px mouse slop (Adularia row top canvas 471 → 331); the selection
    already moved to Adularia (crossed at half a pitch; `step later -> [19]`), drawn 51 px below
    its rest — continuous, no jump at the crossing or at the drag start. Up → `rate restored
    (settled)`, Adularia eased to y 283.
  - Flick 300 px / 100 ms (≈3000 px/s): 1 drag row + 7 coast rows (row-stepped would give 1 +
    6), mid-coast screenshot mid-row, settled on a row ~1.5 s after the release (second DLL;
    the first DLL's exponential tail crept ~3 s — fixed, see Deviations). Cards entering view
    mid-coast show their blank frame until the game's delayed clip load (same as fast buttons).
  - Wrap: drag 260 px down from Filter [2] → Back [0] → Menu [1492] → last song row [1487];
    mid-drag screenshot continuous across the ring (Filter header moved exactly the finger's
    250 px). Release settled on [1487].
  - Touch during a coast → `coast stopped by a touch`, its Tap → `tap stopped the scroll`
    (swallowed, no select), then `rate restored (touch lifted)`.
  - Overlay mid-drag (keypad 9 while the finger is down) → `window Music -> Overlay`, `rate
    restored (window change)`; later moves / up ignored.
  - Magenta outline on the folder window = the carousel's **GridPanel**: tap-log `GridPanel
    (container) rect=(0,0)-(1280,270) parent=FolderPanel[1]` — a grid's own rect is its layout
    box (FolderPanel::build sizes it 1280×270 at the origin) while its cards are laid out at y
    225–467 by the follow target. It never intercepted taps (hit tests accept only FolderCards;
    a tap at (800,250), inside both the band and DAN's card → `FolderCard … [9]` → select).
    Fixed in the diagnostic: GridPanels are no longer outlined (second boot: band gone, cards
    still outlined).
  - Folder carousel: drag left on the last folder (DAN) → edge resistance (moved 70 px for
    192 px of travel), release settled; drag right 300 px → `step earlier -> [8]` (pitch 322),
    mid-drag screenshot ALL MUSIC current and displaced −30 px; flick right 5000 px/s → coast
    through [7]…[0], stopped at the first folder (end); vertical wheel −2 → 2 columns right,
    `hwheel 2` → 2 right, two 60-delta `hwheel -1` → 1 left; wheel below the band ignored.
    Armed DAN frame not re-checked live (the tap aimed at it missed — `NoItem`); its paths are
    unchanged (FRAME_SHAPES has no drag; `surface_at` returns None while armed).
  - Difficulty window (D34, P1, song "A", 5 charts, current Challenge): slow drag down 300 px
    on P1's list → `step up -> slot 3`, `Up x1`, `step up -> slot 2`, `Up x1` → Difficult
    (screenshot: the game's slide, Basic / Difficult / Expert / Challenge drawn in order). Flick
    up 2500 px/s → slot 3, 4 and stopped at the end; wheel +1 → slot 3; hwheel ignored.
  - Not covered live: scene change mid-drag (every scripted route changes the window first —
    covered by the window path; the scene callback's `release_all` is code-only), mod disable
    mid-drag (no scripted mod-menu toggle), the busy-window retry, versus / P2 lists, SD.
  - Harness note: the SpiceAPI `keypads write 0 1337` dropped digits twice at the PIN screen
    (one boot timed out to the title); a per-digit write with a screenshot check of the PIN
    boxes worked. `screenshot.sh` returns before the JPEG exists — wait ~1 s before reading.
  - No WARN from the new code, no `panic contained`; crash log only the per-boot handler lines.
    The maintainer's `mod-config.json` restored byte-identical (sha1 checked); Step 14 DLL left
    deployed; no command file left; game shut down.
- 2026-12-15 Mac, Step 8 DLL (20260915-family gamemdx; test mod-config = the maintainer's
  current config + `touch_controls: {debug_input_file, log_input}`, `debug_outlines` off;
  debug synthetic source + SpiceAPI only), three boots:
  - Boot 1 (both mods on). `controller -> gameplay` at scene 28. Mouse double-tap right half
    (two `tap`s ~100 ms apart) → `DoubleTap {x: 900} -> P1 pinpad 9` → `TrainingMode: scrub FF
    5634 -> 10632 ms`, ▶▶ indicator (screenshot); left half → pinpad 7 → `scrub RW 13543 -> 8541`,
    ◀◀ indicator. Touch double-tap (`touch tap`, `wait 150`, `touch tap`; 150 ms grace) → FF too.
    Swipe left (`drag 900→400`, 250 ms) → `Swipe Left -> P1 pinpad 1` → `quick-restart (in-place
    reset)`: 0:33 / 314320 → 0000000 with "START!!" (screenshots). Swipe right (touch, 300→900)
    → pinpad 3 → `quick-fail (show results)` → STAGE_RESULT → results (the test profile's SKIP
    RESULTS ON FAST EXIT is OFF — the mod's policy).
  - Ignored as designed, song unaffected: hold 900 ms then swipe → Cancel; slow swipe (900 ms)
    → Cancel; swipe up → `Swipe Up ignored`; double-tap 200 px apart → two Taps, no DoubleTap;
    plain taps → nothing.
  - Boot 2 (`quick-restart-or-fail` off): swipes left / right → Cancel (swipe not requested),
    song continues; double-tap right → FF (5000 ms). Boot 3 (`training-mode` off): double-taps
    → Taps only (no DoubleTap), nothing; swipe left → restart.
  - Harness notes: this install's SpiceAPI has no password (`--password lolhax` makes the CLI
    fail with "connection closed" / EAGAIN — run the scripts without the flags); unassisted
    Challenge / Beginner fails in ~20 s, so the long run used AUTOPLAY + PREMIUM FREE set in the
    option overlay (test session only: cached in the test mod-config, the server keeps no mod
    options — the next boots loaded them OFF).
  - Not covered: versus (no scripted P2 entry), `gameplay_gestures = false` live (same accept
    gate as "both mods off"; pure-tested), the bot side, quick fail's skip-results fast path.
  - No WARN, no `panic contained`; crash log only the per-boot handler lines. Maintainer's
    `mod-config.json` restored byte-identical (sha1 checked); Step 8 DLL left deployed; no
    command file left; game shut down.
- 2026-12-15 Mac, Step 9 DLL (20260915-family gamemdx; test mod-config = the maintainer's
  current config + `touch_controls: {debug_input_file, log_input}`, `debug_outlines` off;
  debug synthetic source + SpiceAPI only), two boots:
  - Corner hold `hold.sh 32 32 1100` (mouse and `--touch`) → `corner hold -> mod menu toggle
    (side 1)` → menu open, restored to its last tab; again → closed. Seen on the title /
    attract (14, 16), song select (25: song select's own long press at 500 ms → `ignored (began
    off the wheel)`, then the toggle at 1 s, the contact's Cancel orphaned), gameplay (28) and
    e-amusement entry (19: every trace `at redacted` / `command redacted`, the menu traces carry
    no coordinates; open, tab tap, close).
  - Tabs: taps at each label centre switch (`touch tab -> mods / global_settings /
    player_settings`). Scroll on TOGGLE MODS (45 rows): mouse drag 200 px up → 5 rows (1/45 →
    6/45, cursor pulled to the window's first row); wheel −3 → 3 later rows; scrollbar tap at
    y 540 → the last page (34/45). Screenshots show the thumb moving.
  - Edits: 2-Player BPL Mode value tap → ON (`Mod enabled`, `saved mod states`), the window did
    not jump after the rebuild; S-Marvelous Window +12 → +13 → +12 (high / low half); Judgement
    Color at its last value → no change (clamp), low half → ALL PURPLE; PLAYER tab (P1 only,
    selector Locked): selector tap → focus ("Switch which player's settings…"), Announcer Mute
    OFF → ON → OFF and Current Song Offset ±0 → +1 ms → ±0 (mirrored rows, P1). Free side
    switch not exercised (no scripted P2 entry).
  - Closing: right click, two-finger tap (`tap2.sh 600 400 700 400` → `Secondary (TwoFingerTap)`),
    tap outside (1250,700), corner hold — each `ModMenu: closed` and `contacts orphaned`, the
    controller re-selected.
  - Exclusive: in song select a list drag, a footer tap and a wheel over the cards moved only the
    menu (wheel unchanged, screenshot); after closing a card tap → `GridSelect [19] -> Changed`.
    In gameplay a swipe left with the menu open → no quick restart.
  - Found live (first DLL): the attract loop's scene change between a menu tap's Down and Tap
    orphaned it (tap lost). Fixed: a scene change behind the open menu keeps the menu's contacts
    (second DLL: a Down before 16 → 37 → 17 → 6 → 14 and its Up after → `touch tab -> mods`).
  - No WARN from the new code, no `panic contained`; crash log only the per-boot handler lines.
    Maintainer's `mod-config.json` restored byte-identical (sha1 checked); Step 9 DLL left
    deployed; no command file left; game shut down.
- 2026-12-15 Mac, Step 10 DLL (20260915-family gamemdx; test mod-config = the maintainer's
  config + `touch_controls: {debug_input_file, log_input, debug_outlines: false,
  mouse_is_touchscreen: false}`; DLL + `data_mods/touch_controls/` deployed; debug synthetic
  source + SpiceAPI only), three boots:
  - Boot 1: `feedback atlas resolved`. Attract / title: `move 640 360` → arrow with its tip on
    the point; `move`, 3.6 s idle → hidden; `move` again → shown; `touch tap` → hidden. `tap` →
    ring growing and fading over ~250 ms (burst of screenshots), drawn over the game art.
  - Song select: a 450 ms hold on ÆTHER → its card tinted + outlined while held, above the
    wheel (then the Tap selected it). Difficulty window: hold on the P1 Expert slot →
    the slot outlined; its Tap readied the stage. Mod menu (corner hold): a held TOGGLE MODS
    row → the row's selection bar outlined over the menu; ripples draw over the menu too.
  - Step 9 fix: "Scene Outlines" (OFF/ON enum) right half ×2 → OFF, ON; left half ×2 → OFF,
    ON. "Timer Freeze" (registry boolean) right half → OFF (`Mod disabled: Timer Freeze`) →
    ON (`Mod enabled`). "Lighting Style" (≈ 22 values) right half walked to RANDOM (EVERY
    BAR) → STOCK (UNLIT) (wrap); left half on STOCK (UNLIT) → RANDOM (EVERY BAR) (wrap); set
    back to CEL SHADING. (Judgement Color / Receptor Flash Color have 2 values here: they
    toggle.) The song-select timer ran out while Timer Freeze was off (game's own START).
  - Gameplay (scene 28, `controller -> gameplay` polled in the log): `move` + `tap` → no
    cursor, no ripple.
  - Boot 2 (+ smx-hardware): a tap between pinpad keys 4/5/1/2 → the ring passes *behind* the
    SMX keys (and the cursor arrow under key 2) — order 50 below 100. E-amusement PIN screen
    (19): `move` + `tap` → nothing drawn, traces `redacted`.
  - Boot 3 (atlas renamed away): one WARN `feedback atlas missing … untextured feedback`;
    a tap → square outline growing / fading and a crosshair cursor. Renamed back.
  - No `panic contained`, no new crash-log entries (per-boot handler lines only). Maintainer's
    `mod-config.json` restored byte-identical (sha1 checked); Step 10 DLL (rebuilt once after
    the live run for a trace-wording change only) and `data_mods/touch_controls/` left
    deployed; no command file left; game shut down.
- Pending: SMX cabinet probe run (device class, delivery paths, DPI) — now needs
  `DDR_TOUCH_PROBE=1` (log_input is opt-in). Feeds Step 11's `mouse_is_touchscreen` / grace
  defaults.
- 2026-12-15 Mac, Step 11 release regression (20260915-family gamemdx; the release DLL; SpiceAPI
  with no password + the debug synthetic source only), two boots:
  - Boot A (maintainer's config with `touch-controls` OFF): title → card-in / PIN / payment by
    `to_song_select.sh` → ÆTHER Expert by `start_song.sh` → FAILED → results → P1 START → song
    select 2nd stage; mod menu 0-0-0 open / close by keypad. No `TouchInput` line at all (no
    consumer registered, no subclass); only the pre-existing `_vN` / custom-content WARNs.
  - Boot B (`touch-controls` + `smx-hardware` on, `touch_controls: {log_input, debug_input_file,
    debug_tap_log}`; no SMX devices): `mouse_is_touchscreen=true` by default with smx (mouse Tap
    218 ms after Down = the 150 ms grace). SMX overlay #1 (priority 0), router #2 (100). Attract
    tap → START (consumer #2). Overlay INSERT CARD → card scan → language select (#1); a tap
    there → ignored (#2); overlay START → PIN screen; overlay pinpad 1-3-3-7 → profile (traces
    `redacted`); payment by SpiceAPI. Song select: tap AFRONOVA → `GridSelect [21] -> Changed`;
    slow drag → pixel drag, 1 step; flick → coast 9 rows; wheel +2 → 2 earlier rows; long press →
    `MenuHold Start 700` → options overlay (a tap there ignored, keypad 9 closed it); right click
    → back to the header; two-finger tap → back → folder window; carousel drag right → [7] +
    folder switch sound, `hwheel 1` → [8]; tap ALL MUSIC (current) → START → music window;
    keypad 1 ×2 → legend; legend key 6 → `PinpadPulse 6` → filter overlay (keypad 6 closed it);
    tap current song → difficulty window; tap Difficult → `Up x1`; wheel −1 → `Down x1`; drag
    down 350 px → two `Up` steps (Basic); tap current → Ready → gameplay. Gameplay: mouse
    double-tap right → FF 5000 ms, left → RW; swipe left → in-place restart; corner hold (8,8)
    1.2 s → mod menu over the song; a swipe while it is open → menu drag only (no restart);
    two-finger tap → menu closed; corner again → tab tap → PLAYER SETTINGS, tap outside →
    closed. The song then failed on its own → results detail (P1 only): tap → START → song
    select 2nd stage; tap ×2 on the current song → difficulty (the second tap landed in the
    panel's opening → `tap ignored (panel not taking input)`, correct); tap current → song;
    swipe right → `quick-fail (show results)`; results tap → START.
  - **Coexistence finding (docs only):** the SMX overlay's P1 HIDE OVERLAY button sits inside
    the 64×64 mod-menu corner (canvas ~13..122 × 19..42); a hold at (32,32) is claimed by the
    overlay (it hid the P1 overlay, by design — the overlay sees contacts first, R36), so with
    the overlay shown the corner hold must start in its uncovered part (e.g. (8,8)). A cabinet
    item: decide whether to move the corner zone / the button or leave it.
  - No `panic contained`, no WARN from touch code (one self-inflicted malformed debug line);
    crash log only the per-boot handler lines.
  - Hygiene: the maintainer's `mod-config.json` restored byte-identical (sha1 checked) right
    after my shutdown; **the maintainer launched their own game seconds later (02:06, with
    `-apipass lolhax`)** — its log shows it read the restored config (touch-controls on,
    smx-hardware off, `log_input=false`), and its later write of the `touch_controls` section
    (Mouse Cursor OFF) is the maintainer's own edit. Left that game alone. Step 11 DLL deployed
    (same sha1 as the build), `data_mods/touch_controls/` deployed, no command file; `.bak-pre-touch`
    files untouched.

- **Step 99 final playtest (2026-12-15, Mac CrossOver, 20260915-family gamemdx, 16:9 windowed,
  smx-hardware OFF, debug input file + `log_input` / `debug_tap_log`, `p1card`,
  `operator_actions`; 3 boots).** One session by touch only (no SpiceAPI button presses; one
  `card insert` workaround in boot 1 before the card fix).
  - **Passed:** title tap (START; nothing without credit, starts a credit session with one);
    lower-left corner hold → P1 pad shows / hides, the lift never STARTs; INSERT CARD (after fix
    1); language tap focus, 2-step jump (JA→KO), commit, double-tap; PIN step pad appears by
    itself with CLEAR / CANCEL, avoids the PIN boxes / card number, PIN typed (300 ms spacing),
    CLEAR, card-number tap = START, **CANCEL = "Login is cancelled"** (sweep §4.3 confirmed), logs
    redacted throughout scene 19 (no PIN / key / position); profile advance by own-half tap;
    login options (credit session): Touch Login focus + decide, reader prompt two-finger tap =
    cancel; mode select DUO / SOLO focus + commit + double-tap; payment: tap GALAXY = cursor jump
    + CONFIRM left of the window (not over items), double-tap / tap-again never buy, CONFIRM
    buys, receipt tap closes; caution tap; song select: tap select / commit, pixel drag, flick
    coast, wheel, legend 7 / 6 / 9, folder header → carousel, carousel drag, folder select /
    commit, dan folder confirmation Cancel (Right + START), filter (category, item toggle on /
    off, category walk, Back), options (long press, legend 9, row select, value L / R, tab strip
    ×6, wheel / drag rows on the long Modpack tab, modpack rows incl. AUTOPLAY ON (after fix 2),
    tap outside / two-finger tap close), sort strip = pin 3, difficulty window tap / drag /
    commit; gameplay double-tap FF / RW (Training scrub ±5 s), swipe left = quick restart,
    training pad (corner hold, A → LOOP SONG hint), results: swipe ≥ 320 px = next tab, tab
    header jump, Play Graph body tap = pin 5 (DETAIL → GAUGE, after fix 3), tap elsewhere =
    START; mod menu: upper-right corner hold opens, tab taps, an OFF/ON enum row toggled both
    ways, tap outside closes, wheel scrolls; utility rows Insert Coin / Service Credit / Open Test
    Menu / End Session visible, **Insert Coin = exactly +1 credit**, End Session → total results →
    thank you → title (QuickLogout); Open Test Menu → operator buttons drawn top right, DOWN / UP
    (wrap) / ENTER drive the menu (ENTER on GAME MODE exits); right click and two-finger tap =
    back on song select. No `panic contained`, no touch WARN, crash log only install lines.
  - **Fix 1 — INSERT CARD did nothing without smx-hardware** (`card scan requested`, never
    `injecting`): `input_manager::io_dispatch_detour` drained card episodes only while the SMX
    injection was active. Now `overlay_inject_post_dispatch` runs every frame (no-op without an
    episode). `src/services/input_manager.rs`.
  - **Fix 2 — options taps on the Modpack tab hit nothing** ("tap on the form, no target"):
    custom_options' mod rows carry a synthesized vtable outside gamemdx's image, so
    `GameTree::classify_vtable` rejected them and the grid lost them. Out-of-image vtables now
    classify as `Unknown` when readable and slot 5 = the shared update fn
    (`src/services/ui_tree/component.rs`). Also rows masked by `options_scroll` (enable byte
    +0xB8 = 0, visible +0xB9 stale) no longer count as visible: `GridItem.enabled`
    (`ui_tree/{mod,results,entry}.rs`), options rows = visible && enabled
    (`controllers/options.rs`; the "no target" trace now lists the rows).
  - **Fix 3 — Play Graph body tap closed the results** (START): the GraphTab's own rect is 0×0 and
    the `window_%dp_usr` fallback is a SkillUnlockWindow clip, not in the result root layer. The
    body now falls back to `tab_%dp_usr/tab_frame_usr`, then `…/dummy_tab_usr` (the clip
    WindowActor makes the current tab follow), then `window_%dp_usr`; live body
    (136,472)–(632,620). `log_input` line `results P1 START: current tab …, graph target …` on a
    tab-phase tap that falls to START (`controllers/results.rs`).
  - **Observations (not changed):** (a) touch source + 150 ms lift grace: two taps < ~250 ms apart
    on the same spot merge into one contact (double-taps by the debug channel had to use the mouse
    source); on scene 19 a second contact on the same half is dropped by design — fast PIN typing
    on a real panel needs checking. (b) The moved PIN pad covers the PLAYER1 header and the
    instruction art (not the PIN boxes / card number). (c) A payment-item tap ~3 s after mode
    START was `payment tap ignored (no item)` (window still sliding in?); a later tap worked.
    (d) Results swipes need 320 px (`SWIPE_MIN_PX`) — ~65 % of a result window's width.
    (e) The `TouchInput: t=…` probe trace stops after its 300-line budget (by design).
  - **Not reached:** versus / P2 / bot sides, Galaxy Brave and dan folders' inner screens (dan
    entered only to its confirmation), stage skip, break time, dancer name / region entry (the
    standard card has a profile), sign-up / agreement, results pop-up windows and e-amusement send
    (autoplay taints saves), lane cover gestures, Service Credit press, SD crop / letterbox,
    `pin_pad_shuffle` / `pad_arrows`, libafp inspector, real touch hardware.
  - Gate: touch harness 402/402, mod menu 57/57, `cargo check` 0 warnings, fmt clean,
    `ONLY=dll ./build.sh` clean; no signature change (no sweep). Final DLL +
    `data_mods/touch_controls/` deployed; maintainer mod-config restored byte-for-byte
    (sha1 704bcfbe…), no `touch_debug_input.txt` left.

## Pending for the maintainer (v1)

- **SMX cabinet probe:** boot once with `DDR_TOUCH_PROBE=1` (or `touch_controls.log_input:
  true`); send the `TouchInput:` probe lines (device class, `SM_DIGITIZER`, max touches, DPI,
  which message path the frame uses). They confirm or change the provisional defaults
  (`mouse_is_touchscreen` with smx, grace 150 / 0).
- **SMX cabinet pass:** IR flutter (taps, drags, flicks, long press with the 150 ms grace),
  SMX overlay coexistence on real hardware (incl. the corner / HIDE OVERLAY overlap above), the
  close path, fullscreen mapping.
- **Windows touch monitor pass (Win8+ and if possible Win7):** WM_POINTER / WM_TOUCH paths, no
  promoted mouse duplicates, system feedback off, two-finger tap, versus halves, the edge-swipe
  policy note, DPI scaling; a real mouse's activation-click swallowing.
- **SD present modes:** 4:3 crop and letterbox (custom-resolution SD config) — tap mapping, bars
  rejected, Component rect fidelity at SD.
- Not covered on the Mac either: versus / doubles / bot sides by touch (no scripted P2 entry).

## Maintainer direction (2026-12-15)

- Corner overlap (SMX P1 HIDE OVERLAY inside the mod-menu corner zone): **option A, leave as is** (documented in the README).
- Future direction (beyond v1–v3, not planned yet): the maintainer hopes to **retire the SMX touch overlay** once the generic touch mod is complete, possibly replacing it with generic insert-card and show/hide-pinpad buttons or hot corners for every touchscreen user.
- **v2 delivery mode:** implement Steps 12–17 back to back with **no agent-run live game sessions** (they were slow); each step ends at the offline gate (harnesses, cargo check, fmt, build, 7-build signature sweep). One deploy at the end; the maintainer playtests v2 manually.

## v2 playtest checklist (Steps 12–17; nothing was run live)

Deploy the DLL **and** `data_mods/touch_controls/` (widget + feedback atlases). Test config:
`touch_controls: {log_input, debug_tap_log, afp_inspector}` on top of the normal settings.
Every item: highlights on the new targets, no `panic contained`, no new WARN, cabinet buttons
still behave identically afterwards.

**Entry screens (Step 16)**
- Language select: tap ENGLISH from JAPANESE lights at once (listen: one voice or two? —
  open item A6), tap again → entry; double-tap = select + START; 2-step jump on a 3-language
  region; a tap before the "loop" label / after decide does nothing.
- Mode select: tap SOLO / DUO focuses with its voice, tap again starts; double-tap; one side
  entered: a tap on the other half decides for the entered side (no new entry); nobody
  entered: the tapped half begins; both entered in DUO: either half starts; after decide
  (payment windows) taps do nothing; with pairing: tap "change to battle" → battle page,
  battle panels focus / start, "change to normal" back; mid-slide tap on the other page's panel.

**Song select (Steps 12–14)**
- Pixel-follow drag regression (Step 14, last live-checked before v2): wheel and folder carousel
  follow the finger, flick coasts and settles on an item, difficulty-list drag / flick / wheel.
- **Options overlay** (long press a card, or keypad 9): tap rows on P1's form (selection
  moves, Mods tab too — the tab strip highlight follows); tap a row's value right / left
  third (value steps; the value area starts at 40 % of the row width — tune
  `options_logic::VALUE_AREA_START` if the label or arrows sit elsewhere); a value third on a
  non-current row (selects then steps); the middle / label (select only); tab row (next tab;
  exit tab closes); vertical drag and wheel (row steps, `options_scroll` window follows on a
  long Mods tab, masked rows never hit); tap outside / right click / two-finger tap (closes);
  modpack rows (custom options, scalar and enum); versus: each player on their own form.
- **Filter** (keypad 6 / legend 6): tap a category (its items get focus), tap items (toggle),
  tap another category while on items (focus walks back with the panel's own LEFT — listen for
  one move sound), "return" (closes), "deselect all", the group Reset/cancel button; then use
  the **physical buttons**: focus, pressed category and cursor must behave exactly as if the
  buttons had been used. Tapping an item while the category cursor is on return / deselect all
  is ignored (by design).
- **Sort bar:** tap the label strip under the wheel (y ≈ 650) in ALL MUSIC → sort steps
  (pinpad 3); the tap area matches the strip and does not steal taps meant for the card
  drawn behind it.
- **Stage skip** ("Skip" function card): stepper left / right halves, skip (go), cancel (back),
  skip while unavailable (nothing), outside (closes).

**Dan break time (Step 12):** tap = continue (one START); long press = options open; with
options open rows as above and outside / two-finger tap closes the panel (not continue).

**Results detail (Step 15)**
- Single player: tap = skips the score count-up, then each pop-up window (rank-up, unlock, …),
  then on the tabs: tap a tab title = jump (the game's switch sound), the arrows = previous /
  next, **swipe left = next / right = previous** (content-following), swipe up / down = scroll a
  long tab; tap elsewhere = START (closes). Header hit areas match the drawn titles; masked
  (scrolled-out) titles are not hit; log line `results phase -> Tabs`.
- e-amusement send (`eamu_%dp_usr`, when shown): tap = pinpad 1 (send sound, "saved"). Graph
  tab (platinum): tap the graph = pinpad 5 (type cycles); if the GraphTab body rect is wrong
  (falls back to `window_%dp_usr`), note what a tap on the graph does.
- Versus: each half acts for its side only (count-up skip, window fast-forward, talent
  measurement result, tab jumps / swipes); a tap on empty space in the tab phase does nothing;
  the **CONTINUE** button (bottom centre, orange, label baked in the atlas) = START = both close;
  pressed flash visible; hidden while the mod menu is open; it must not cover game art that
  matters (move `CONTINUE_MARGIN` / size in `controllers/results.rs` if so).
- 20250805 / 20260224 builds (tab state 19, window_actors 0x470) if one is at hand.
- Fallback: with the derivation missing (log `result screen=false` in the UiTree ready line)
  single player = tap anywhere START (v1), versus = nothing. A DLL-only deploy without
  `touch_widget_atlas.png` → flat CONTINUE with no label (one WARN).

**libafp inspector (Step 17)**
- Boot with `afp_inspector: true`: one line `UiTree: libafp inspector ready (walker +0x1BF10,
  hit-test +0xF06C0, …)` on the original libafp; on any other AFP runtime `… unavailable (walker
  AOB matched 0 time(s)) — inert` and nothing else.
- Taps on song select (ten-key legend, difficulty slots, sort strip), results tabs, mode /
  language select: `afp-inspector Tap … #1/N layer 0x… "<name>" prio P group G -> /…/x_usr
  (usr x_usr)`; the first hit is the drawn-on-top clip (across BM2D groups the order is
  approximate — that is why up to four are listed). Compare with the clip tables in
  `song_select_panels` / `results_logic` / `language_logic`.
- No visible stutter on a tap (layers tested ≤ 64, siblings ≤ 1024 each); no crash-log entry.
- Scene 19 (e-amusement entry): only `afp-inspector Tap c=N redacted`, no paths, no coordinates.

## v3 playtest checklist (Steps 18–22; the one v3 list — nothing was run live)

Test config as v2 (`log_input`). Scene 19 is redacted: expect only lines like
`entry P1 Agreement: press` / `START` / `tap ignored (…)` — **no coordinates, rects, card or
option names, keys** (R41); `UiTree: ready (… e-amusement entry=true)` at boot.

**e-amusement entry (Step 18)**
- NOENTRY: on the waiting window of a side that has not entered, a tap on that half = START
  (joins by button); the other half's window is unaffected.
- Login options (20260224+): tap a card = it lights at once (no move sound — the game plays it
  only for pad presses); tap it again = decide (guest → profile flow; reader → "touch your
  e-pass" prompt; cardless only when enabled — a disabled cardless card ignores taps); quick
  double-tap = select + decide. **Check the card rects match the drawn cards** (P1 and P2
  windows) and that `GridSelect` is not rejected (`GridSelect dropped (Hidden)` would mean the
  standalone panel is not "on screen" — then a LEFT/RIGHT walk fallback is needed).
- Reader prompt / 2D code: a tap does nothing; two-finger tap (or right-click) = DOWN = cancel
  (error window "entry cancelled"), back to the login options.
- 20250805 (if at hand): the login prompt: own-half tap = START = play as guest.
- Sign-up vs transfer: tap SIGN UP / TRANSFER lights it (LEFT / RIGHT), tap the lit one = decide
  (START only after the game's 1 s). Clip rects are `button_signup` / `button_transfer`.
- Agreement: **the YES / NO hit areas are the two halves of `btn_yes_no_usr` (YES left) — verify
  against the art**; tap YES = YES lights; tap YES again = agree; tap NO = NO lights, tap NO again
  = decline; with YES lit a tap on NO only moves the focus; a tap outside does nothing.
- Advance steps (transfer info, entry guide, credit ready, PASELI, league / e-amusement popups,
  save result, terminate guides, connection errors, takeover): own-half tap = START; rapid taps
  = at most one START per 500 ms and none while a press is in flight (network waits do not
  queue STARTs).
- Dancer name / region: see Step 20 below.
- Two players entering at once: each half acts on its own window simultaneously.

**Dancer name + region (Step 20)** — boot log: `eam_name_*`, `eam_view_*`, `eam_name_tables`,
`eam_region_*` and `eam_region_set_visible` derived (none missing).
- Name confirm window (after the 5 s caution): an own-half tap = START; during the caution taps
  do nothing.
- Keyboard: tap a key = the highlight jumps there at once (no walk, no move sound) and the
  letter is typed; the old key's highlight goes off (no double highlight — the R72 relabel);
  **rapid taps type every key in order** (one per START release, ~150 ms); `_back` erases,
  `_decision` decides; empty cells do nothing; at 8 letters the cursor jumps to decide (game).
  Check the key hit areas match the art (`keyboard_usr/keyNN_usr`, `key_back_usr`,
  `key_decision_usr`) on P1 and P2.
- Region: tap a region = it lights at once (old one off, no sound); tap it again = decide; a
  quick double tap = focus + decide. Swipe left = next page, right = previous (a short walk:
  DOWN… to the arrow, START, UP — the arrow briefly lights); tapping `page_l_usr` /
  `page_r_usr` does the same. Last (partial) page: only its regions take taps. After paging
  with the pad (arrow lit) a region tap walks (UP first).
- `log_input`: only `entry P1 Name: key` / `walk` / `START` / `Region: focus` lines — never
  a key, region, index or position (R41).

**Touch pad + hot corners (Step 19)** — deploy `data_mods/touch_controls/` too (atlas gained
START). Test keys: `p1card` (or `smx_hardware.p1card`), then `pin_pad_shuffle`, `pad_arrows`.
- Hold the bottom-left / bottom-right corner 1 s (16:9 and SD crop: the zone moves to x
  160 / 1120) on title, song select, results → that side's pad shows / hides; the hold's lift
  never presses START (title / results); song select / break time: no options panel from the
  hold. Gameplay (28) and matching gameplay (52): no pad, the corner does nothing.
- Both upper corners toggle the mod menu (the upper-right one too; SMX P2 HIDE OVERLAY covers
  most of it when the overlay is on).
- Pad keys: digits = pinpad keys (song select 9 = options, 0-0-0 = mod menu); INSERT CARD only
  with a card id, works on title / entry waits; a press flashes the **whole pad**; with
  `log_input` no line names a key or a position while a pad is up and for ~1 s after; no
  ripples meanwhile.
- PIN step: the pad appears by itself for that side (P1 and P2 at once), with CLEAR and CANCEL;
  check it does not cover the PIN boxes / card number (else it should have moved up — the
  avoid rects are `pincode_usr` and `cardnumber_info_usr/cardnumber_usr`); type a PIN (fast
  repeated digits must all land — 200 ms pacing); CLEAR clears (existing pass); **CANCEL
  cancels** (START + RIGHT on one poll — the one thing to confirm, sweep §4.3); tap the card
  number = full number shown; corner hold hides the pad for that PIN entry only; leaving the
  step hides it; `pin_pad_shuffle` reshuffles per PIN entry.
- SMX overlay on: our pad never shows for a side whose overlay is shown (HIDE OVERLAY → ours
  can show).
- `pad_arrows`: U / D / L / R / START per side work on screens without touch (dancer name,
  payment, operator menu); check the small START label is readable.

**Payment window (Step 21)** — boot log: `UiTree: ready (… payment=true/true …)` and the 12
`payment_*` values; `log_input` lines `mode select -> payment window open`, `payment P1 focus
Slot(n) (queued)`, `actuation PaymentCursor …`, `payment START (P1)`.
- Tap an item = the cursor jumps there at once (one move sound per step: listen whether a
  multi-step jump sounds as one — A6), over unaffordable items too; a tap on an unaffordable
  (grey) item does nothing; the old item unlights (no double highlight).
- **Money: tap, double-tap and tap-again on an item never buy.** CONFIRM appears beside the
  focused item (P1 left of its window, P2 right; else the inner side) and never over an item;
  tap CONFIRM = buys / starts (coin credit, PASELI, a free mode — all take CONFIRM). Check the
  CONFIRM does not cover the timer / header / the other window, and the item hit areas
  (`itemNN_usr/base_usr`, fallback `itemNN_usr`) match the art.
- Return: tap = focus, tap again (or double tap) = back out (cancel sound, mode select again).
- Both players at once: each window acts for its own player; CONFIRM per side.
- A physical button move while CONFIRM is pressed: the lift is dropped (the widget id carries
  its item). A tap on an item right after CONFIRM (START still in flight) is ignored.
- PASELI receipt (balance window): own-half tap = closes it (START); other half unaffected.
- Fallback (shown as `payment=true/false`): taps walk with UP / DOWN presses; CONFIRM appears
  once the cursor arrives.

**Operator (TEST) menu (Step 22)** — log `operator menu active -> contacts orphaned` when the
menu opens (any scene), `closed` when it ends.
- Five buttons over the menu's own touch-button art (top right: UP, DOWN, LEFT, RIGHT, ENTER);
  each press = P1 UP / DOWN / LEFT / RIGHT / START: move through items, change a value, enter a
  page, back out; ENTER at most once per 500 ms. **Check the buttons are drawn at all** (our
  topmost layer in the ark-drawn screen — first live check) and sit on the native art.
- Every other touch does nothing; no ripples; corner holds do nothing; touch pads hidden (back
  afterwards); the mod menu, opened by the pinpad, still owns touch while open.
- SD output (custom-resolution SD, crop or letterbox policy): the menu is letterboxed — the
  cluster is shifted down out of the top bar, keeping its arrangement; taps still land.
- 20250805 ark: menu presses unavailable (field map unverified) — buttons draw but do nothing.

## Step 23 playtest checklist (special folders and side items — nothing was run live)

Traces with `log_input` carry `song-select …`.
- Galaxy Brave folder: tap a card = select, again = START (trial opens). In the trial: tap an
  icon = `trial icon: P1 Left/Right xN` (**check L = earlier icon**, song / brave values follow);
  tap the current icon or the card = START (decide). BACK widget / two-finger tap = pin 7 closes.
- BACK widget (top of the wheel column) only in the GB / Grade (/ Extra Savior?) folders, never
  in a folder with a Back card; **check it does not cover the timer / header art**.
- Dan folder (20260721+): tap a list row = `dan row: Up/Down xN` (**check UP = the row above**,
  list animates), tap the hover row = START → dan entrance. Entrance: CHALLENGE / BACK / OPTION
  = select + START when it landed (**check `GridSelect` is not dropped as Hidden** — the
  VirtualButton grid; the current button always STARTs directly); a disabled BACK never starts.
- Folder confirmation (dan / Galaxy Brave warning): tap YES / NO = Left / Right + START.
- Difficulty window: "options" item = pin 9, "back" = pin 7, for that side only.
- Side panel: tap the record block (top) or the empty item = pin 1 (cycle to the legend); the
  rival item = pin 0. **Check the record block is what the sweep meant by "header"** (no header
  clip exists; see deviations).
- 20250805 / 20260224: no dan folder; GB taps as above.

## Step 24 playtest checklist (gameplay extras — nothing was run live)

Deploy DLL + `data_mods/touch_controls/` (new atlas labels). Traces with `log_input`.
- Training on, LOOP SONG on: mid-song hold a bottom corner 1 s = `training pad N on`; tap A / B
  = `pinpad 4 / 6` → markers set, loop A–B; RESET = pin 5 → "Cleared markers". LOOP SONG off →
  one hint toast. Hold again = off; next song / results = hidden. **Check** the column sits
  clear of the lanes (16:9 and the SD crop), no ripple, the hold never restarts / scrubs, quick
  double taps on the keys never rewind / fast-forward. Training off: corners inert in gameplay.
- Lane Cover Gestures ON, a lane cover (SUDDEN+ / HIDDEN+) set: swipe up / down =
  `CoverMove` (**tune `COVER_MOVE_HOLD_MS` 400**: how far one swipe moves); two-finger tap /
  right click = `CoverToggle` (cover shows / hides). No cover option → nothing happens. Swipe
  left / right still restart / fail. Row OFF (default) → vertical swipes ignored.

## Step 25 playtest checklist (operator and session utilities — nothing was run live)

Log: `InputManager: operator fields derived (coin edge +0x60a, …)` at the lazy install.
- Song select with a session (Quick Logout on): GLOBAL SETTINGS → TOUCH CONTROLS shows **End
  Session**; tap END → menu closes, `QuickLogout: triggered by the mod menu` → total results →
  logout → thank you. Not shown on other screens / without a session / with Quick Logout off.
- `"operator_actions": true` in `touch_controls` (by hand), coin mode: **Insert Coin** → one
  coin (SYS_COIN sound, credit count +1 — **check exactly one credit**, not two); **Service
  Credit** → one service credit; **Open Test Menu** → menu closes, the test menu opens (Step 22's
  buttons appear). In the test menu the three rows are hidden. Key absent → rows hidden.
- 20250805 ark: the operator rows never show (layout WARN mentions operator injection).

## Deviations & open questions

- Step 29 (recorded):
  - **R93 sound.** The direct move plays no tab sound (stock LEFT / RIGHT play
    `se_common_move_01`; no cheap existing SE route — `MoveSound` is the wheel's). Research A5.
  - **R94 two messages, no read.** The cover value is never read: the first `0x1041` clamps it
    to 0, the second sets the target (research's "zero-getter alternative"; avoids the Option
    pointer anchors). Sent only when the target value changes; both land before the frame draws.
  - **R94 disambiguation.** A drag is a cover drag when its slop exit is more vertical than
    horizontal (`|dy| > |dx|`) and the side's cover is shown; a horizontal or diagonal start
    stays a swipe (Quick Restart / Fail), and a hidden / absent cover leaves every drag to the
    swipes. Side = the swipe rule (only human side anywhere, versus = the half the drag began
    in, never the bot) — "your own lane half" in versus, anywhere when alone.
  - **R94 absolute.** The edge jumps under the finger at the drag start (absolute, per D52), then
    follows it; both covers (HIDDEN+SUDDEN+) take the nearer edge (`min(y, h − y)`).
  - **Router.** With drag and swipe both requested the recognizer ends a swipe as DragEnd then
    Swipe; the router used to close the contact at the DragEnd and drop the Swipe. It now hands
    the Swipe that immediately follows its own DragEnd to the controller.

- Step 25 (recorded):
  - **Coin = edge byte + counter.** Credits come from the counter-delta slot (+0xD0), not the
    coin edge (+0x178, only gamemdx's SYS_COIN sound + `arkGetIOCoinTrigger`); a pulse writes
    both, after stepUpdate (which copies cur → prev first), so one pulse = one count. An injected
    coin bypasses the coin blocker (operator-only).
  - END SESSION is owned by touch-controls (its GLOBAL group) and runs quick-logout's own trigger
    on the next frame (frame callback), not inside the menu's input stack; visible only while
    quick-logout is enabled (its enable gates passed).
  - Operator rows are hidden in the test menu (SERVICE / TEST act as test-menu buttons there).

- Step 24 (recorded):
  - Training pad gated on `training-mode` only (not `gameplay_gestures`): a 1 s corner hold is
    deliberate. A tap on it needs the one admitted contact (single-player: no other finger down).
  - `CoverActor` (decomp `0x682a0`): trg 23 toggles (0.2 s debounce), rep 24 / 25 move ∓1 per
    repeat, range 0..100 (0..50 for one kind), only while the cover option is active; the
    repeat timings set on the pads (10 / 11 / 1) — units not pinned, hence a tunable hold.
  - START in gameplay: stock readers are `CoverActor` only (ControlSpeedActor reads 21 / 22);
    modpack: the mod menu (open only) and `ddr_selection`'s pre-lane cut-in skip (the same as a
    cabinet START). Lane side rule = swipe rule (only human side, else the half).

- Step 23 (recorded):
  - **Side-panel "header"** has no clip of its own in `select_music_side_v3` (children of
    `side_Np_usr`: `info_Np_usr`, `tenkeyNp_usr`, `targetscoreNp_usr`, `textNp_usr`). The record
    block `info_Np_usr` and the closed item `textNp_usr` press pin 1; the rival item pin 0; the
    legend keeps its keys. Revisit after the playtest.
  - **Folder confirmation buttons** are `button_usr/yes` / `button_usr/no` (the `btn_yes_no`
    movie in `confimation_danrank` / `brave_warning`); key 1 (LEFT) = yes, key 2 (RIGHT) = no.
  - Dan list targets are the Flash rows (`danlist_usr/01..08_dan_idle_usr`, `dan_hover_usr`):
    the GradeCards have no drawn geometry. A list press waits until the side's menu requests are
    idle (no Δ from a list that has not caught up).
  - The sweep's report gained `INTRODUCED_IN` (names a build introduced; misses on older builds
    are by design) for the Grade classes.

- Step 22 (recorded):
  - **Test menu = `arkGetCurrentMode` 4, not 6.** `MainMode`'s maker switch (`0x66d0` on
    20260915, decomp `MainMode.cpp` + Ghidra) builds `ArkTestModeInstance` for state 4
    (entered from the game mode 3 on the TEST button, IO slot +0x160) and `ArkQcMode` for 6
    (the QC screen; gamemdx's "no entries / mute SE" checks test 6). The export body is
    identical on all four arks. G-P1-9's "6" was an inference.
  - **Positions = the defaults** (`fn_f7e0`); the `common/testButton/*` override node is in
    no shipped `arkdata` file and the ark's property tree is not exported, so it is not read.
  - **All five buttons always**, whatever the page's own letter tag (`"UDE"`, `"LRE"`, …): a
    page ignores the buttons it does not read.
  - **Mod menu before operator** in the gate (it is drawn on top when opened by the pinpad);
    the corner holds cannot open it during the operator menu.
  - **Cells shrink to stay apart** (53.6 px at 720 lines, where the native 72 px sprites
    overlap by 14 px); in the letterbox the whole cluster moves into the canvas (the top row
    lies in the bar, outside anything we can draw or touch).
  - **SD crop policy:** no present detour is installed, so the TEST menu's letterbox (its
    entry calls mode 0) is inferred from the ark mode for the canvas mapping.

- Step 21 (recorded):
  - **Every item takes CONFIRM**, free modes included (the type list is the game's; no item is
    assumed free). Return is the only tap-again commit.
  - **Receipt gate = the derived receipt state** (state 7, PASELI only); START elsewhere outside
    the list state reads no pad, so nothing else is tapped.
  - CONFIRM ids carry side and item (`0x2000 + side·0x10 + item`): a CONFIRM that moved between
    press and lift is a different widget, so the router drops the tap; the tap re-reads the
    window (list state, cursor still the item) and refuses while a focus of that side is queued.
  - Item taps are ignored while that side has a menu press in flight (a START or walk could be
    retargeted). CONFIRM is not drawn when no clear spot exists (one trace; cabinet START works).
  - Item hit areas `itemNN_usr/base_usr` (drawn bounds) — unverified against the art (playtest).

- Step 20 (recorded):
  - **Name confirm window = any own-half tap** (G-P1-4 said "outside the keyboard"): the
    window covers the keyboard and the keyboard takes no input in that sub-state, so excluding
    it would make the dialog itself untappable.
  - **Typing is serialized per side**: the next cursor write waits until the previous START
    is released (else it would retarget that START); ≤ 8 keys queue, cleared when the window
    leaves the keyboard. Keyboard STARTs bypass the R66 limiter (typing speed); the confirm
    window and the region decide use it.
  - **No move sound** on instant key / region focus (the game plays it only for pad moves),
    as for the login cards.
  - **Swipe left = next page** (content follows the finger; results' tab swipes do the same).
    Paging is always a walk (sweep §4.2) ending with UP back on the regions.
  - The relabel replicates the game's null word for the back / decide keys
    (`sceawi_name_key_word_(null)`); bitmap loads use a log-free libafp wrapper (R41).
  - Fallbacks: key tables differ → keyboard walk + START; `region_set_visible` unverified
    (or an arrow lit) → region walks. Core name / region derivations missing → that step
    ignores touch (the pad arrows remain).

- Step 19 (recorded):
  - **Hot corners follow the visible columns** (SD crop: x 160..1120) — the Step 9 top-left
    corner was unreachable at the 4:3 crop.
  - **Swallow:** with TAP_ONLY shapes a long still press ends in a Tap (gesture.rs), so a pad
    corner fire removes the contact from the router and hands the controller a Cancel; a
    pending corner contact's LongPress is withheld from controllers (all four corners).
  - **Pad placement** is static (x 232..454 / 826..1048, bottom 708; arrows on the inner side),
    moved to y 76 on a PIN step when the bottom placement intersects the PIN body clips. No
    live geometry — playtest item.
  - **Redaction is global while a pad is visible** (+ 1 s tail): no ripples / highlights /
    outlines anywhere then, not just on the pad.
  - Digits are paced 200 ms apart per side (one pinpad pulse is 120 ms; two quick taps of one
    digit would merge); INSERT CARD ≤ 1 per 3 s; queued keys drop on scene change / hide.
  - Manual pad toggles persist across scenes (hidden in gameplay, back afterwards); reset on
    mod disable.
  - INSERT CARD hidden on PIN steps (CLEAR / CANCEL take the action row).

- Step 18 (recorded):
  - **Two-choice steps take no R44 double-tap**: a tap focuses with a LEFT / RIGHT press and
    START needs the game's own focus (choice field / `btn_yes_no_usr` frame) to show it, so a
    quick double-tap is focus only (R66: a START is never queued behind a press in flight).
    The login cards keep R44 (instant `GridSelect`, START queued behind it, `AfterCond::Landed`).
  - Login card taps play no move sound (the game plays `se_common_move_02` only for pad L/R).
  - Agreement hit areas = the halves of `btn_yes_no_usr` (YES left, its LEFT press) until the
    inspector names the button clips; sign-up uses `button_signup` / `button_transfer`.
  - Reader prompt / 2D code: DOWN is sent for a secondary gesture in every non-options
    sub-state of the login step (the other sub-states ignore DOWN), so no cancel-state
    derivation is needed. The 20250805 login step = START in every sub-state (only its prompt
    state reads START).
  - Scene 19 admits one contact per screen half (two players enter at once).

- Step 15 (conservative, recorded):
  - **No TextWidget label pool** (design §4.3 / R42 text): a TextWidget draws in the game's
    widget layer, *below* the topmost records the widget bodies use, so a label would sit under
    its own button (and the pool would spend 16 finite widget nodes). Labels are a fixed
    vocabulary baked into the generated atlas (`Label` enum: CONTINUE, CONFIRM, BACK, CANCEL,
    CLEAR, ENTER, INSERT CARD, 0–9, 00, arrows) — every planned widget's label. A free-form
    label would need a new atlas cell (or a mid-walk anchor emitter + TextWidgets).
    `WidgetSpec.label: Option<&str>` → `art: WidgetArt { body, label }`, plus `private` (R41).
  - Widgets have their own emitter (order 40) so they show whatever the Touch Feedback row says.
  - **Swipe direction** follows the content (swipe left = next tab, like the folder carousel and
    the research's "∓1"), not R57's literal "left = previous". Up = scroll on (DOWN).
  - **Tab jump = the game's `result_window_move_side(&seq, side, Δ)`** (move_index + its own
    switch / error sound, panned), one call with the whole delta; not a bare move_index.
  - State numbers are build-dependent (tab phase 20; 19 on 20250805 / 20260224): the tab state
    is the jump-table case holding `result_windows_pad_input`'s only call; nothing else of the
    state map is derived — every non-tab state is "own-half START" (G-P1-11: count-up 13, extra
    stars 14, talent 16, queue 18 and closing 29 read only the pressing pad or a shared
    animation; START in the other states is ignored by the game).
  - Extra targets beyond R57 (R75 coverage): the tab bar's arrow clips (LEFT / RIGHT); header
    taps on the tab already shown do nothing (never close). Header hits require the header's
    centre inside the header GridPanel's own rect (the strip window; built at `tab_%dp_usr`
    minus 25 px each side) — the Step 4 "masked headers still report visible" finding.
  - Results accepts any human side (bot side never acts; P1 vs bot = single player).

- Steps 12–13 (conservative, recorded):
  - **Sweep correction G-P1-1** (`.agents/scratchpad/2026-12-14-touchscreen-research/
    F_coverage_sweep.md` §4.4): in break time with the option panel **open**, a tap outside the
    forms is back (pinpad 7 = key 0x10, the panel's own close), not R58's START; START only
    applies while the panel is closed. Implemented that way. Other sweep items for these
    screens (difficulty option/back items, dan entrance, Grade folder) belong to Step 23.
  - `ProbeKey` not added: no consumer in Steps 12–13; the overlays gate on derived ready /
    focus bytes and the dispatcher gates instead.
  - Options value / tab / row steps use paced **menu buttons** through the real route (design
    §4.7), not ComponentKey; only the filter uses ComponentKey (synchronous, at the panel).
  - **Filter focus decision (no live spike):** keys are sent to the FilterPanel itself, never to
    a button — see `controllers/overlay_logic.rs`'s module doc; the R51 "LEFT/RIGHT fallback"
    is the normal path back to the categories. Inert (one WARN) if `send_key_event` / the
    bytes miss (they resolve on all 7 builds).
  - VirtualButtons are told apart by child order (decomp: return, then deselect all; one group
    Reset per item grid; stage skip: cancel, then skip), not by their ITag hashes.
  - Sort bar area = the bar layer's hidden `text_usr` box joined with the SortCard's 402-px
    column, ≥ 40 px tall; the bar wins over wheel cards behind it.

- Plan builds the touch-widget layer in Step 15 (first use), not v1 (design
  R42); approved by the maintainer.
- Step 1 interface choices (conservative, within the design): `CanvasMap::new`
  returns `Option` (empty area); `client` rect is in screen coordinates;
  `RawEvent` has an `activation` flag; `contacts::classify(Delivery,
  pointer_api)` is the pure R6 policy; `Recognizer` owns the tracker and
  `feed`s one frame's batch; every end (Tap/DragEnd/Swipe/DoubleTap) emits at
  grace expiry (fling starts one grace after lift); swipes are symmetric
  (Up/Down too); double-tap interval = first lift → second down;
  `FocusTracker::on_tap(ItemTap{item,is_current,money,down_ms}, now)` (the
  router supplies the Down time to enforce "second tap after the grace");
  attribution returns `Option` (None = bot side).
- Step 2 (conservative, recorded):
  - **Design gap closed without a new variant:** §4.5 needs "up/cancel → release" for a
    claimed contact, but §5.1 had no end event for a contact that long-pressed or moved
    without a requested drag/swipe. Those ends now emit `TouchEvent::Cancel`; every contact
    that produced a Down closes with exactly one Tap / DragEnd (a Swipe may follow) / Swipe /
    Cancel. Consumers treat those four as "contact over".
  - Raw queue: full with no Move → new Move/Wheel/Secondary dropped; Down/Up/Cancel displace
    the oldest Wheel/Secondary, else grow by ≤ 64, else are dropped (dead drain only).
  - `custom_resolution::present_mode()`: observed mode when the SD-letterbox detour is
    installed; Stock/off → Linear; SD policy without the detour → SdCrop (not Linear — the
    engine then crops). TEST-menu mode 0 is unobservable without the detour.
  - `log_input` opt-in via `DDR_TOUCH_PROBE=1` until Step 3 calls `set_log_input`; the probe
    sits in `touch_input/probe.rs` (design put it in capture.rs).
  - The SMX overlay sets `mouse_is_touchscreen = true` and `grace_touch_ms = debounce` on
    enable (R3 default with smx-hardware on) — Step 3's `touch_controls` config must take these
    over and keep the debounce row writing `set_lift_grace_ms`.
  - R8 "foreground" = foreground window owned by this process (+ 250 ms after
    WM_ACTIVATE/WM_SETFOCUS); also applied to the right button.
  - touch_input does not cancel on scene changes itself; the router calls `cancel_all`
    (Step 3) — decide then whether the SMX overlay's held buttons should survive it (today a
    cancel releases them).
    → Step 3: the router does not call `cancel_all`; it orphans its own contacts.
- Step 3 (conservative, recorded):
  - **Scene changes (Step 2 handover 1):** router-local orphaning — epoch bump, controller /
    contact / queue reset and `input_manager::clear_menu_requests`; `touch_input::cancel_all`
    is not used, so SMX-claimed contacts survive (verified live).
  - **GestureParams ownership (handover 2):** touch-controls' section owns them while enabled
    (applied at its enable whatever the enable order; smx `activate` skips its own while
    owned; `smx_hardware::touch::reapply_params` on touch-controls disable). The SMX "Touch
    Debounce" row still sets the shared grace and also writes `touch_controls.lift_grace_ms`
    while owned (survives reboot); the touch-controls "Lift Grace" row does not write the SMX
    section. "smx-hardware enabled" for the `mouse_is_touchscreen` default = its config toggle.
  - **log_input (handover 3):** `set_log_input(key || DDR_TOUCH_PROBE)`; `env_log_input()` added.
  - Pacing: ≥ 3 frames AND ≥ 50 ms per press; pulses release before 450 ms; ≥ 3 released
    frames + 50 ms before a re-press; ≥ 100 ms press-to-press per player; a press waits while
    another producer holds it or its opposite. Extra API beyond the design: `_steps`,
    `menu_requests_idle`, `clear_menu_requests`, `menu_injection_state`.
  - Advance: one START per side in flight, ≥ 500 ms apart.
  - `ConfigFile.touch_controls` is raw `serde_json::Value` (carry-through of unknown keys);
    clamps beyond the design's grace range (slops 1..=200, long press 100..=5000, fling
    50..=20000, rows 1..=10).
  - Rows for later features (feedback, cursor, right-click back, gameplay gestures) are
    registered and persisted now; they act from their steps.
  - `Controller::highlight` deferred until a canvas rect type exists (Step 4/10);
    `WidgetList` / `WidgetId` are Step 15 placeholders.
  - **Approved deviation — maintainer constraint 2026-12-14: no real mouse/focus takeover.**
    R39's real macOS mouse events (task-04's `mouse.swift`, CGEvent + System Events focus) are
    replaced by the design's D18 fallback: an operator-only debug synthetic contact source in
    `touch_input` (`touch_controls.debug_input_file` / `DDR_TOUCH_DEBUG_INPUT=1`; commands in
    `touch_debug_input.txt`, polled ≤ every 100 ms, claimed by rename). `mouse.swift` and its
    cached binary are deleted. The source injects before mapping (`CanvasMap::unmap` with the
    engine's own map), so only the window-message policy (MI_WP filter, foreground /
    activation rule, capture) is not exercised by scripted tests; it does not drive
    `cursor_state` (Step 10's cursor tests need a real mouse or an extension). Launching the
    game (`launch.sh`) still creates its window.
  - ~~Open for the maintainer: EAM_EXIT (34)~~ → resolved 2026-12-14 (orchestrator): minor
    change to R20 — canonical 34 (EAM_EXIT, "Your game is over — Enter", after the save) is
    on the tap-to-advance allowlist (Step 4; gate test + live check).
- Step 4 (conservative, recorded):
  - R19: primary = COL offset 0; no offset-0 COL → `None`. Batched resolver; the single-name
    form wraps it (all existing callers byte-identical except `option_tab_vtable`).
  - `grid_find_nearest_valid` found by its call shape in `GridPanel::onUpdate` (CALL
    is_child_selectable; TEST AL; JNZ; MOV EDX,[RBX+cur]; MOV RCX,RBX; CALL), not by counting
    raw `E8` bytes; `grid_cur_index_offset` must equal its entry store.
  - Extra derivation beyond §4.6: `component_name_offset` (from the Component dtor) for the
    tap log; class table covers 38 classes (v1 list + StylePanel, TabHeader, TabComponent,
    result WindowActor, buttons, virtual nodes, panels, 4 sequence classes).
  - Walk: invisible-but-enabled nodes' children are walked (grid children can sit outside a
    parent rect) EXCEPT off-screen slots (rect outside the canvas ±20%), skipped without a
    node visit (separate 65536-slot bound) — the 1500-song wheel otherwise exhausts 4096.
    Child vectors > 65536 refused. Hit test skips `Virtual` classes; ScrollBar counts as a
    panel (its logical rect spans the screen).
  - `ui_tree` reads the TS active child at `+0x58` like quick_logout / quick_restart /
    song_reset / the preview (shared constant convention, not derived); `NodeRef` handles
    re-validate (probe + same vtable) on every public call.
  - `overlay_draw::set_topmost_emitter` removed (SMX migrated in the same change, no
    wrapper kept); diagnostics at order 90.
  - Diagnostics roots: the View on song select, else Components referenced from the live
    sequence's first 0x600 bytes (direct or one hop) plus those under discovered
    `result::WindowActor`s; per-scene census line ~2 s after a scene change.
  - `MoveSound` path (§5.4 "resolved in plan step 4") not investigated — left to Step 5,
    which first plays it.
- Step 5 (conservative, recorded):
  - **R16 spike verdict — frame-pump drain kept (design assumption confirmed).** ~30
    `GridSelect`s from `Executor::drain` in the frame pump (it runs before the layer
    dispatcher's original, i.e. after the game's update and before recording): highlight,
    preview, info / difficulty panels correct on the same frame, wraps (0 ↔ 1492), header and
    function rows fine; no render glitch, no AFP assert or new warning class, no crash. No
    `InputEventDispatcher::onUpdate` detour.
  - **MoveSound** = MusicPanel's own routine, derived per build from its `handleInput`
    (folder "move" override via `FolderProperty::lookup_string`, fallback
    `se_select_music_move`, `play_voice_by_name(2, name, 2, 2)`); silent if any piece misses.
    Played only when the selection moved (`After{…, Changed, MoveSound}`). Audibility not
    verifiable on the Mac harness (no audio capture).
  - `After` gained a condition (`AfterCond::{Succeeded, Changed}`); `ActuationCmd` is `Clone`
    (boxed `then`), no longer `Copy`. Outcomes: 16-slot ring per queue, cleared on scene change.
  - **Spot rule (beyond R44's text):** selecting a card in another row scrolls the wheel at
    once, so a double-tap's second tap lands on another card. A tap inside the pending item's
    tap-time rectangle within the 400 ms pending window counts as a tap on that item.
  - Commit lockout: song-select STARTs ≥ 1 s apart per side (a triple tap must not ready the
    difficulty window). A dropped selection (busy / stale) forgets the focus, so the next tap
    selects rather than commits. A tap on the "current" item while another selection is still
    queued selects it instead of committing.
  - `GridSelect` is refused during MusicPanel's 1 s relayout busy window
    (`music_panel_input_ready_offset`); the game's own guard would swallow the START anyway.
  - Window detection classes: OptionPanel / FilterPanel / StageSkipPanel = overlay;
    SortPanel = not a window. Folder / difficulty windows are ignored until Step 7.
- Step 6 (conservative, recorded):
  - Sub-notch wheel accumulation stays in `touch_input::gesture` (already per-120 with
    `wheel_rows_per_notch`); `wheel_math` paces the resulting rows (pending bounded ±20, a
    reversal replaces them).
  - "On the wheel" = music window + inside the MusicPanel rect, decided at the contact's
    Down (`Presses`) for its drag and long press — the spot-rule lesson. Wheel events use the
    band at the event.
  - Row step = nearest row (by top edge) holding a selectable item (wheel-item class,
    visible, height ≥ 1) in the direction; nearest centre x, ties → lower index; pitch =
    |Δtop| ≥ 16 px. Geometry read: `ui_tree::grid_items_around(grid, cur, 8)` (mod count).
  - Fling: first step at the DragEnd (already one grace after the lift), then 60 ms ×1.25,
    speed /1.25 per step until < `fling_min_px_s` (≤ 32 steps); waits for whole drag pitches
    still pending; sub-pitch remainder dropped at drag end.
  - Motion stops on: new contact, window change (incl. the two-panel transition), dropped
    step (busy window — no burst afterwards), end of a non-wrapping list, router reset.
  - Right click acts on the music, folder and difficulty windows (the game's pinpad 7 = back:
    wheel → folder header → folder window; difficulty → wheel); ignored in overlays.
  - Every row step / long press / right click forgets the tap focus (`forget_focus`; commit
    lockout kept).
- Step 7 (conservative, recorded):
  - **Difficulty current slot = the drawn marker, not a derived field.** The prompt preferred
    deriving DifficultyPanel's per-player index (`i1b0`); its only readers are inside
    std::function lambdas, and the index alone would miss the option row (`i1a8`). The
    panel's refresh shows `<slot>/current_ef1_usr` exactly when `i1b0 == slot && i1a8 == 0`,
    so one clip read gives both; no marker = the option row → LEFT/RIGHT back to the list
    first. Each action is re-planned from the drawing (swallowed presses, coupled sides).
    `is_active` is derived (signature) and gates taps.
  - **Clip rects:** 0x102E drawn bounds (0x1025 unusable live) and the slot's `base_usr` card;
    `clip_rect` / `clip_visible` check every clip on the path.
  - **Layers found by content** (BM2D pool slot whose layer resolves the kind's child clips),
    not the panels' `+0xc0` / TenkeyPanel `+0x118` fields — no offsets.
  - Folder cards: rect cut to its top 200/242 (choice: inset, not clip bounds — FolderCard
    layers would need a per-build field). Switch sound = FolderPanel's own call
    (`se_select_music_folder_switch`, mode 1), derived and played behind `Changed`.
  - FolderFrame is always a FolderPanel child (design said "effectively enabled"); "armed" =
    its confirm callback set (derived `folder_frame_confirm_offset`). While armed it is modal:
    any tap in the folder window = START (the dialog shows the choice), horizontal swipe =
    LEFT (Challenge!) / RIGHT (Cancel); no per-button hit (its buttons have no geometry
    source); shapes = swipe only.
  - Legend in the music / folder / difficulty windows (never overlays, R29); the owning side
    must be a human side. Difficulty taps likewise; the spot rule applies to the difficulty
    list (it scrolls as the player steps).
- Step 7b (two-finger tap, conservative, recorded):
  - Pairing also needs the first finger still down, or lifted ≤ 50 ms before the second Down
    (`TWO_FINGER_GAP_MS`, IR flutter), beyond R11a's 150 ms / 400 px — otherwise a fast
    one-finger double tap 100 px apart (select + commit) would become back. The grace-0 hold
    therefore lasts until min(first Down + 150, lift + 50); with the default 150 ms grace no tap
    is ever held, and with the shape unrequested nothing changes.
  - Mouse contacts never pair or get held. A third Down, a slop exit, a raw cancel or a lift
    after first Down + 500 ms kills the pair: both close with Cancel, no Tap, no Secondary. A
    finger that already left its tap phase (drag) before the second landed does not pair.
  - `TouchEvent::Secondary` gained `by: SecondaryBy` (design §5.1 shows `{ at }`) so song select
    gives the two-finger tap its own path: it backs out regardless of `right_click_back` (a
    mouse-button setting; the two-finger tap is touch's back — maintainer direction via the
    orchestrator). Requested in FRAME_SHAPES too (right click acts there as well).
  - Open: a first finger claimed by the SMX overlay (priority 0) still pairs (the overlay sees
    its Down and Cancel; the router gets the Secondary). Rare; left as is.
- Step 14 (conservative, recorded):
  - **Slop kept** (mouse 8 px, touch 20 px): taps need it (and the SMX IR jitter); tracking
    starts at the slop exit from the content's live position — no catch-up jump, the usual
    scroll-view behaviour. The 20-px touch slop is the thing to revisit if it feels sticky.
  - **Offset model:** with the rate at 0 the offset is the content position, so the drag adds
    the finger's travel to `offset[axis]` (`grid_add_offset`) and reads the current item's
    displacement live (`cur.pos − target`) each frame; no model of the offset is kept, and the
    ring wrap is the game's own `update_selection` compensation. Writes happen in the frame
    pump and are consumed by the next `onUpdate` (one frame of latency).
  - **Momentum:** exponential coast starting at the release speed, distance = Step 6's row
    count (1 + log₁.₂₅(v / fling_min), continuous) × the pitch, snapped onto an item; it hands
    over to the game's easing once slower than 30 px/s (first DLL ran the exponential to < 2 px
    and crept ~3 s on the carousel). Coasts stop at a non-wrapping end. Edge resistance: half
    rate, ≤ 120 px.
  - **A touch during a coast stops it in place** (rate held until that contact ends or drags
    again, ≤ 3 s) and its tap / long press are swallowed — not in R54's text, but what a mobile
    scroll view does (the maintainer's reference). A wheel event over a list ends any pixel
    drag (wheels stay stepped).
  - The touch lift grace (150 ms) still delays the coast start after a touch lift (DragEnd is
    emitted at grace expiry); with the mouse (grace 0) it starts at once. Playtest item.
  - Selection follows the content one item per frame at most; a dropped select (busy window)
    is retried after 150 ms; an index change we did not ask for ends the drag (relayout).
  - Rate restore writes only when the grid still validates and the rate still reads 0;
    `hold` refuses a grid that is not following or whose rate is outside (0, 1].
  - **Difficulty lists (D34):** `WheelMotion` per side over the drawn slot geometry
    (`slot_step`), each step re-aims the side's `DifficultyTargets` target (`move_to`: never
    readies, drops the tap focus); presses keep Step 7's step-and-verify pacing. Side = the list
    under the Down (`side_list_area`); human sides only. Finger down = earlier slots (the list
    slides like the wheel). Tap on the current slot still readies (R25).
  - Carousel band = full canvas width at the visible FolderCards' drawn height (decided at the
    Down); not while the DAN frame is armed.
  - Router callbacks (`on_event`, `tick`) are now panic-contained inside the state lock (an
    unwind would have poisoned it); a contained panic releases the held rate and resets the
    controller.
- Step 8 (conservative, recorded):
  - Shapes are requested per enabled mod (swipe ⇐ Quick Restart/Fail, double-tap ⇐ Training)
    — a subset of the design's "swipe + double-tap"; the unrequested shape's contacts close with
    Cancel / plain Taps.
  - Beyond R30's text: a double-tap acts only when both its taps were contacts of this scene
    (the recognizer's previous-tap record survives scene changes), and each pinpad key is pressed
    at most every 300 ms (> the 120 ms pulse, so one gesture = one press). The mods' own guards
    (restart in flight / READY window, one scrub in flight, run_in_song) still apply.
  - `training_mode::is_enabled()` = enabled AND its pinpad gesture surface live.
  - A1 (decomp 20260915): ten-key bits are read only by `result::WindowActor`, the results
    graph tab and the `InputEventDispatcher`s (song select, mode select, break time); the Dance
    sequences read only bits 21–25 (hi-speed / lane cover).
- Step 9 (conservative, recorded):
  - Boolean rows toggle on a tap anywhere in their value area (the value text is right-aligned:
    a literal "left half = OFF" would sit on empty space); scalar / enum rows step down / up by
    the value area's halves (split at x 922). A tap on a label only selects. Edits go through the
    menu's own `activate_selected` (START held = coarse still applies to scalars).
  - Side selector tap = focus + switch to the other side when both are editable (Free).
  - Scrollbar zone x ≥ 1192 (the bar is 6 px wide) only while the list overflows; tap = jump
    with the thumb centre under the finger, a drag starting on it follows the finger; a list
    drag scrolls whole rows (34 px each, finger up = later rows); wheel + = earlier rows.
  - Touch scrolling may leave the cursor where no selectable row is in the window → no
    highlight (render guard); `clamp_after_rebuild` keeps a window whose cursor is in it and did
    not move (the header pull of `follow_scroll` made an edit tap jump the list).
  - Corner hold: observes every event the router sees (not SMX-claimed contacts), before any
    gate except the mod being enabled; one pending corner contact; fires once at ≥ 1000 ms since
    the Down was delivered; motion (DragStart / Drag / Swipe / Cancel) or an end cancels it,
    LongPress does not. A touch lifted < one lift grace before 1 s still fires (consumers see a
    lift only as the Tap one grace later). Attributed side = `attribution::attribute(sides,
    None, x)` (≈ P1 unless only P2 is human). Refused while mod-menu is disabled; `open()`'s
    renderer gate still applies.
  - A menu open / close by any means (corner, pinpad 0-0-0, outside tap…) orphans every router
    contact, resets controllers / queue, releases a held grid and clears queued menu presses
    (router-local, as Step 3; `touch_input::cancel_all` unused). **A scene change while the menu
    is open does not orphan the menu's contacts** (R13 applies to the controllers).
  - While open, contacts are not limited per half (two-finger taps need both).
- Step 10 (conservative, recorded):
  - **Open question settled: ripples and highlights draw over the open mod menu** (order 50 is
    after the widget layer the menu draws in); the menu's pressed element (tab cell, selector
    or row bar, scrollbar track) is highlighted.
  - "Held ≥ 150 ms" = a minimum on-screen time (a quick tap still flashes), the SMX pressed
    flash's rule; the rect is taken at the Down (motion stops then) and cleared by the Tap,
    drag start, long press, cancel or a window change. A Down that stops a pixel coast shows no
    highlight (it selects nothing).
  - Ripples on admitted Taps and two-finger taps only (no wheel / right click); none for SMX-
    claimed contacts. The touch lift grace delays a touch ripple by 150 ms (it is a Tap).
  - The "none in gameplay / scene 19" gate covers all three visuals, the cursor included, menu
    open or not. The cursor needs `mouse_is_touchscreen` off — with smx-hardware enabled that
    default is on, so no cursor there unless the row is changed. The cursor draws below the SMX
    overlay like the rest of the feedback.
  - Untextured quads are emitted before the texture bind in the same block (no untextured
    draw follows our bind inside the emitter).
- Step 16 (conservative, recorded):
  - **Payment gate = the sequence state.** The two `PaymentWindowActor`s exist for the whole
    scene (created in `onInitialize`); they open only after a decide (state 1 → 2). So touch acts
    only while `SelectStyleSequence` reads its derived input state — no payment-window read.
  - **START side** (`decide_side`): exactly one side begun → that side (any START would decide
    for it; in DUO the game itself begins the other side — the mode's meaning, not attribution);
    both / neither begun → the touching half; bot sides never press. With both begun and a
    non-DUO mode the game ignores START (we still pulse it; harmless).
  - **Other-page panels:** root grid first, then the panel (`After Landed`), the game's paged
    order, so the panel's callback (mode + voice) runs with its row selected. Off-screen panels
    are never targets (`visible` = shown && in view). **Page switch by touch = tap the shown
    `change_battle_usr` / `change_normal_usr` hint** (root `GridSelect` only; the row keeps its
    index) — an addition beyond R55's text: with paged rows the battle page is otherwise
    unreachable by touch. Battle only while its row's enable flag is set.
  - **LanguageStep carries the target, not {dir, count}** (design §5.2): Δ is taken from the
    live index when it runs, so a stale plan cannot overshoot; clamped by the game anyway.
  - **A6 (open, playtest):** a 2-step jump calls `lang_select_switch` twice in one frame →
    two `vo_select_lang_*` voices (mode 1) + two `se_select_language` in one frame. Whether
    that sounds as one is unverified (no live sessions).
  - Language names: constants `lang1_usr`…`lang3_usr` in `language_logic`, and the derivation
    fails closed unless the game's `language_names` table reads exactly those (all 7 builds do).
  - Fallback (window derivation missing): selection from the `langN_usr/ef` clip, count from
    item-clip visibility, `MenuSteps` walk; a START tap is refused while that walk is in flight.
- Open (resolved by plan steps): Component rect fidelity at SD (Step 7/11; 16:9 checked in
  Step 4), filter focus flag after component keys (Step 13: decided offline, playtest
  item), single audible voice for instant language
  jumps (Step 16), entry step ids per build family (Step 18).

## Key facts for a cold resume

- Game has no pointer input; all touch is ours. Logical UI canvas is always
  1280×720; client→canvas depends on present mode (16:9 / SD crop / SD
  letterbox).
- `touch_input` API (Step 3 uses): `register_consumer(priority, fn(&TouchEvent) -> Claim)
  -> id`, `remove_consumer`, `params()` / `set_params` / `set_lift_grace_ms`, `set_shapes`,
  `cursor_state() -> Option<CursorState{at, moved_ms, latest_is_mouse}>`,
  `cancel_all(CancelReason)`, `installed()`, `set_log_input` / `log_input`, `redacted()`,
  `now_ms()`. Re-exports `CanvasPt, Claim, GestureParams, ShapeSet, TouchEvent`; `Source`,
  `Direction`, `PresentMode` via `touch_input::{contacts,gesture,coords}`.
- Mac CrossOver window: macOS points = Wine screen px; client origin (0,67), 1800×1006.
  Bring the game window to the front before clicking (other windows cover it) and wait
  > 250 ms after activating (activation-click rule).
- Component rect = `world_pos` (+0x88/+0x90 up the +0x60 parent chain) +
  size (+0xA0/+0xA8); +0xB9 = visible last frame — all derived (`component_layout()`), live
  fidelity checked on song select / mode select / results at 16:9.
- "Select child i" = `find_nearest_valid(grid, i)` = 5th `E8` in
  `GridPanel::onUpdate` (all 7 builds; reads only +0x168).
- `find_vtable_by_rtti` returns the PRIMARY vtable since Step 4 (was a secondary base for
  MI classes).
- Actuation default = synthesized menu buttons via the ark override (new
  producer API in `input_manager`), pinpad pulses for shortcuts and gameplay
  gestures.
- `ui_tree` API (Step 5+; game thread): `available()`, `song_select_view() ->
  Option<NodeRef>`, `hit(root, x, y, &mut Budget::frame(), |c: UiClass| …) -> Option<Hit
  {node, class, rect, parent, parent_class, index}>`, `visible_nodes(root, budget, cap,
  accept)`, `children(n)`, `rect(n)`, `visible(n)`, `class_of(n)`, `grid_cur_index(grid)`,
  `name_of(n)`, `current_sequence()`, `discover(obj, UiClass)`, `discover_components`,
  `is_class`, `clip_rect(layer, path)`, `census`. `UiClass::is_wheel_item()` = the R21
  classes. `NodeRef` re-validates (probe + vtable) on every call; keep handles one frame or
  re-check. For `GridSelect`: `SignatureStore::get_address("grid_find_nearest_valid")`
  (`fn(grid, i32)`, game thread) + `grid_cur_index_offset()`; wheel = the `GridPanel` parent
  of a hit `MusicCard`, index = `Hit::index`.
- Router API for later steps (`src/mods/touch_controls/`): add a controller =
  `impl Controller` (`accepts`, `on_event`, optional `tick` / `shapes` / `reset`) +
  push it in `RouterState::new` (first accepting wins); push `ActuationCmd`s into the
  `&mut ActuationQueue` — drained once per frame after the touch_input drain. Events of
  contacts from an earlier scene never arrive; `FrameContext { scene, sides, now_ms }`.
  Mac tests: `scripts/game_nav/click.sh X Y [--hold MS] [--touch]`, `hold.sh`, `drag.sh`,
  `scroll.sh`, `rclick.sh` (canvas px) write commands for the debug synthetic source — needs
  `"debug_input_file": true` in the test mod-config; verify with `screenshot.sh` + log.txt.
  Never post real mouse events or focus the game window (maintainer constraint).
- Step 5 API for Step 6+: `ActuationQueue::push_tracked(cmd) -> Option<CmdId>`,
  `state(id) -> CmdState{Queued, Ran(Outcome), Unknown}`; `ActuationCmd::GridSelect{target:
  GridTarget{grid, index, child}}` (re-validated, busy-gated), `MoveSound`, `After{id, when:
  AfterCond::{Succeeded, Changed}, then: Box<…>}`. `ui_tree::music_panel_grid(panel)` gives
  the wheel grid without a hit; `ui_tree::select_grid_child` returns `cur_index` before/after.
  `song_select.rs`: `window_of(view) -> (Window, Option<MusicPanel>)`, `wheel_hit(panel, x,
  y)`; `WheelTaps` (pure) holds the focus. Wheel geometry live: cards 134×190, the
  current card's top at y 280, header rows 402 wide (Back 74 high, Menu 32, function cards
  134×32); ALL MUSIC indices 0 (Back) … 1492 (Menu) wrap.
- Step 6 API for Step 7+: song-select shapes = `{drag, long_press}` (Step 7 adds `swipe`
  only while the folder frame is armed — build `shapes()` from controller state); Down facts
  in `song_select_logic::Presses` (`on_wheel`); `wheel_math::{plan_step, WheelMotion}`;
  `ui_tree::grid_items_around(grid, center, radius) -> Option<Vec<GridItem{index, node,
  class, rect, visible}>>`; `touch_controls::right_click_back()`. Folder / difficulty taps
  still return `Ignore(Window(..))` from `WheelTaps::plan` (Step 7 adds their planners).
  Debug channel: `wheel X Y COUNT DELTA`, off-canvas drag ends. Music-card pitch 190 px.
- Step 7 API for later steps: `ui_tree::{clip_rect, clip_draw_rect, clip_visible}` (whole
  path visible); `controllers::song_select_clips::{with_cache, ClipCache::{layer, slots,
  current_slot, tenkeys}, Kind}`; `bm2d_api::find_layer_by_children`; pure
  `song_select_panels` (name tables, `DifficultyTargets`, `area_hit`, `frame_action`);
  `WheelTaps::plan_in(Window::Folder, …)`; `ui_tree::{difficulty_panel_active,
  folder_panel_ready, folder_frame_armed}`. Legend visible only as the side item after
  keypad 1 ×2 (Mac data).
- Mac SpiceAPI: the scripts need `--password` only when the running game was started with
  `-apipass` (`launch.sh` without `--password` starts it with none; the maintainer's own launches
  use `-apipass lolhax`). Check `pgrep -fl spice64.exe` for the flag.
- Step 7b API: `ShapeSet.two_finger_tap` (request it in a controller's `shapes()`);
  `TouchEvent::Secondary { at, by }` with `touch_input::gesture::SecondaryBy::{RightClick,
  TwoFingerTap}` — match both fields. Multi-contact scripts: `tap2.sh X1 Y1 X2 Y2 [--hold MS]
  [--stagger MS]`, or `touch_cmd` with `touch:N down|move|up X Y` lines (100 ms apart).
- Step 8 API: `quick_restart_or_fail::is_enabled()`, `training_mode::is_enabled()`,
  `touch_controls::gameplay_gestures()`; the router's controller order is Gameplay, Advance,
  SongSelect. Mid-song test recipe: autoplay on (Mods tab, last row) or ~15 s windows.
- Step 14 API: `controllers::pixel_drag::{PixelDrag, GridKind, Tick, release_all}` (one held
  grid process-wide; call `release_all(why)` on any new exit path), pure
  `pixel_drag_math::{Axis, along, neighbours, crossing, resist, Momentum, Follow}`;
  `ui_tree::{grid_scroll -> GridScroll{axis_y, rate, follow, target, offset, cur_index,
  cur_pos}, grid_set_rate, grid_add_offset, grid_follow_available}`; `TouchEvent::HWheel{at,
  cols}` (+ = right); `song_select_logic::{Surface, surface_at}`; `song_select_panels::
  {slot_step, side_list_area}`, `DifficultyTargets::{move_to, target_slot}`. Debug: `hwheel X Y
  N [D]`, `scroll.sh --horizontal`. Folder carousel pitch 244 (322 next to the wide current card).
- Step 12–13 API: `ActuationCmd::ComponentKey{target, within, key, side, require}` (gated by
  `ui_tree::component_key_gate`), `AfterCond::Landed`, `semantic::component_keys_available`;
  `ui_tree::grid_children`, `clip_box`; `controllers::options::OptionsOverlay` (shared by any
  controller showing a selectmusic OptionPanel), `song_select_clips::ClipCache::targets(kind,
  paths, now)`; song select's `delegate()` routes overlay events; break time is the 4th
  controller.
- Step 19 API: `input_manager::request_menu_combo(side, a, b)` / `ActuationCmd::MenuCombo`
  (same-poll press), `ActuationCmd::CardScan{side, uid}`; the touch pad is router-owned
  (`pad::Pad`, widget ids ≥ `pad_logic::PAD_ID_BASE` 0x1000 — controllers keep small ids;
  pad widgets are appended last and win the hit test; ≤ 48 widgets per frame);
  `corner::{Corner, Zones}`; `gates::pads_allowed`; `smx_hardware::pinpad_visible(side)`.
  The pad's arrow cluster (`pad_arrows`) is the fallback for screens without touch (Step 20–22
  until done).
- Step 21 API: `ui_tree::{payment_windows -> Vec<PaymentWindow{actor, side, open, select,
  receipt, cursor, selectable, layer}>, payment_jump(actor, target, plan), payment_jump_available}`;
  `ActuationCmd::PaymentCursor{window, target}`; pure `controllers::payment_logic::{step,
  plan_cursor, classify, confirm_rect, confirm_id, …}`; `SelectTaps::plan_money`;
  `SignatureStore::payment_window_layout()`; mode select's `Payment` sub-controller
  (`claims`, `tick`, `widgets`, `on_widget`).
- Step 18 API (for Steps 19–20): `ui_tree::eam_windows() -> Vec<EamWindow{actor, side, step,
  sub, live, body_layer: Option<u32>, in_login_options, login: Option<LoginRow{grid, cur,
  cards}>, choice}>` (step = ark entry-flow scene: 6 / 10 PIN, 63 dancer name, 64 region; sub =
  the step's own sub-state), `ui_tree::{eam_available, eam_family, agreement_focus}`,
  `SignatureStore::eam_entry_layout()` (`EamEntryLayout`; the step functions of a live build
  come from `core::entry_steps::{parse_table, check_layout}` → `StepLayout` — add a sub-state /
  field derivation for the PIN / name / region steps the same way `derive_eam_login` reads
  eapass_wait's jump table); pure `controllers::entry_logic::{step_kind, StepKind::{Pin,
  Profile}, plan_tap, plan_secondary, StartLimiter, PressMemory, window_side}`; the controller
  ignores `Pin` / `Profile` steps today — Step 19's pad and Step 20's walks plug in at
  `Entry::on_tap` / `widgets`.
- Step 16 API: `ui_tree::{mode_screen -> ModeScreen{seq, input, started, root, root_cur,
  rows: [ModeRow{grid, cur, enabled, panels}]}, language_actor, language_window ->
  LanguageWindow{actor, choosing, sel, count}, language_jump(target)}`;
  `ActuationCmd::LanguageStep{target}`; pure `controllers::select_taps::{SelectTaps, Plan,
  TapInfo, Dep, Rect, inside}` (a reusable R44 planner for one-selection screens — payment
  (Step 21) needs `money: true`, which it does not expose yet); `SignatureStore::
  {mode_select_layout, language_window_layout}`.
- Step 15 API (widgets, for Steps 19 touch pad / 21 CONFIRM / 22 operator pad / 23 BACK): in
  `Controller::widgets(&self, ctx, out: &mut WidgetList)` push `WidgetSpec::new(id, rect,
  Body::{Primary|Secondary|Key}, Label::{Continue|Confirm|Back|Cancel|Clear|Enter|InsertCard|
  Digit(n)|DoubleZero|Up|Down|Left|Right|None})` (+ `.for_side(s)`, `.private()` for the PIN pad
  → `touch_input::redacted()` while shown); handle `on_widget(id, ctx, out)`. Called every
  frame after `tick`; ≤ 32 widgets; last declared wins the hit; 6-px slop. Layout:
  `widgets_logic::{bottom_centre, bottom_at, half_centre_x, grid_cell(area, cols, rows, gap, i),
  CANVAS_W/H}`. New label art → add to `LABELS` in `scripts/gen_touch_widget_atlas.py`, add a
  `Label` variant + `widgets::label_cell` arm, regenerate. Results: `ui_tree::{result_screen,
  result_tabs, result_move_tab, result_available}`, `ActuationCmd::ResultTab{side, index}`,
  `SignatureStore::result_screen_layout()`.
- Step 10 API: `Controller::highlight() -> Option<(x0, y0, x1, y1)>` (the element under a
  still-pressing contact; return `None` once it lifted / dragged); `feedback::{activate,
  configure, shutdown, on_event(ev, scene), set_highlight(rect), frame()}`; pure
  `feedback_logic`; `mod_menu::touch::highlight()`, `touch_map::element_rect(view, hit)`;
  `RowKind::touch_edit(up, coarse)` + `input::activate_selected_touch(up)` (touch edits cycle).
  Regenerate the atlas with `python3 scripts/gen_touch_feedback_atlas.py` (both outputs).
- Step 9 API: `mod_menu::touch::{SHAPES, toggle_from_touch(side), on_touch(&TouchEvent),
  reset}`; pure `mod_menu::{layout, touch_map}` (`hit(&View, x, y) -> Hit`); `Navigator::
  {scroll_to, scroll_by}`; `touch_controls::corner::{CornerHold, CORNER_PX, HOLD_MS}`. The
  router never calls into the menu while holding its own lock (a menu edit can disable
  touch-controls). Debug `hold` is capped at 10 s — use `down X Y` … `up X Y` for longer holds.

- 2026-12-15 (orchestrator): after Step 21 fixed `validate_signatures.sh`'s stale-binary false green, re-ran the full 7-build sweep with the fixed script: RESULT ALL GREEN (37 gaps, all covered by alternates); all 166 touch-related resolved names (`eam_*`, `payment_*`, `grid_*`, `component_*`, `ui_vt_*`, `music_panel_*`, `send_key*`, `lang*`, …) resolve on all 7 builds except the intended per-family alternates (`eam_login_legacy` 20250805 only; `eam_login_options_state` / `eam_signup_choice_offset` 20260224+). Earlier steps' sweep results stand.
- Step 25 API: `mod_menu::register_action_row(ActionRowSpec { key, label, hint,
  parent_row_key, text, visible_if, on_activate })` (predicate evaluated under the menu lock at
  every rebuild — atomics / cheap queries only); `mod_menu::close_menu()`;
  `input_manager::request_operator_pulse(OperatorInput)` (+ `operator_injection_state`).
- Step 22 API: `services::cabinet::{ark_mode, test_menu_active}` (any thread, fail-open);
  `touch_input::canvas_map()` + `CanvasMap::{at_screen_percent, visible_columns}` (place
  widgets the game draws in screen percentages); `Gate::Operator` precedes scenes — a new
  any-scene mode belongs in the gate, not the controller list.

- 2026-12-15 maintainer playtest after Steps 28–29: "everything looks to work really well in-game". Remaining (maintainer): SMX cabinet probe run (`DDR_TOUCH_PROBE=1`) to confirm defaults, real-touch / versus / SD hand tests from the checklists, regenerate `.agents/summary/` (codebase-summary; `lane_cover` + other new hook owners), commit.
