# Plan: direct option tabs
Status: Approved 2026-12-15 (maintainer-directed Amendment 5)
Tests (`options_logic`): header tap → TabJump (select when the tab row is not current, steps =
target − live, both directions), live tab → select / nothing, tab-row tap with headers known →
select only, value rows unaffected, `tab_steps`, `plausible_header`. Impl: `Form.tabs /
active_tab`, `header_at` before rows, `options.rs::tab_headers` (strip whose six headers fit the
form), `tab_jump` (refused while that side has a press in flight; GridSelect → After Landed →
MenuSteps / MenuPulse).
