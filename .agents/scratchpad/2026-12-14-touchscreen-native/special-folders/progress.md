# Step 23 — special folders and side items

Status: Complete (uncommitted — maintainer commits manually)

Tasks: `.agents/tasks/2026-12-14-touchscreen-native/step23/` (task-01 logic + classes,
task-02 controller).

## Evidence (decomp gamemdx 20260915 + AFP data)
- GalaxyBraveCard::handleInput: pressed (trial open) → key 1/2 step the icon GridPanel (+0x150,
  a child of the card, enabled only while pressed: `p00` → `component_set_flag`) and re-set
  song / brave values; key 0x10 closes; unpressed: START toggles the trial.
- GradePanel::handleInput: keys 3/4 (UP / DOWN) step the card grid + `refresh_dan_list`; START
  decides. The list is Flash: nine rows `danlist_usr/0N_dan_idle_usr` / `dan_hover_usr` around
  `cur_index` (offset −4..+4).
- GradePreparePanel::OnStart: GridPanel (+0xf8, child) with VirtualButtons challenge, back
  (enabled while time allows), option; visuals `dan_entrance_precomp_usr/button_*`. The View's
  difficulty-panel slot is replaced by the folder's factory (`view_select_folder`).
- FolderFrame::handleInput: key 1 → state 2 (yes), key 2 → state 1 (no), START closes with the
  state. Confirmation movies `confimation_danrank`, `brave_warning`: `button_usr/{yes,no}`.
- DifficultyPanel option row: `option%dp_usr/item%02d_usr`, names {"option","back"}.
- SidePanel items: `side_%dp_usr/{info_%dp,tenkey%dp,targetscore%dp,text%dp}_usr`.
- RTTI: GB classes on all 7 builds; Grade classes 20260721+.

## Validation
Harness 382/382; cargo check 0 warnings; fmt; `ONLY=dll ./build.sh` clean; sweep ALL GREEN ×7
(40 gaps, the 3 Grade names covered by `INTRODUCED_IN`).
