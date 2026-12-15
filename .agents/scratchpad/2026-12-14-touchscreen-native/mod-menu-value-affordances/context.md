# Context: mod-menu value affordances (Step 26 task 04, R83)
Approved lineage as task 01. Files `src/mods/mod_menu/{layout,touch_map,touch,render,mod}.rs`;
tests `./scripts/validate_mod_menu.sh`. Font check (KBF tables from the install's
`data/arc/2d_font_*.arc`): `‹` `›` (U+2039/203A) present in `2d_font_system` / songtitle /
player / rival, MISSING in `2d_font_ui` and `2d_font_ark_system`; the TextWidget font is a captured
pointer of unknown identity → ASCII `<` `>` (present everywhere; the PLAYER selector uses them).
Decisions: arrows only on the selected scalar / enum row (the game's own options convention; 2
widgets instead of 24 from the permanently-consumed node pool); every value centred at
`VALUE_CX` 966 between fixed arrow columns 760 / 1172 (text width is not measurable); arrow zones
act on any row (select + step) since their columns are fixed.
