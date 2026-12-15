# Context: direct option tabs (Step 26 task 03, R82)
Approved lineage as task 01. RE (decomp gamemdx 20260915 `build_option_rows`,
`OptionTab::handleInput`, `move_cursor`): the tab row is `OptionElement<int>` items 1..6; headers
`<prefix>/tab_usr/tab<N>_usr/base_usr` on the form layer; START = +1 (SE only on the last slot,
no wrap); LEFT / RIGHT = `move_cursor(±step)` (wraps per `custom_options` filter_hook notes).
No game routine worth deriving: `move_cursor` writes the cursor but the tab change callback runs
from the element's own update — paced LEFT / RIGHT through the real input path instead.
Source of layer / prefix / live tab: `custom_options::filter_hook` (already per side, every tab
switch / form open) → new `tab_strip(side)` (leaf mutex, `try_lock` in the detour, cleared by
the OptionForm dtor hook). No signature change.
