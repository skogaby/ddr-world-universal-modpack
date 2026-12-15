# Plan: payment tap-again
Status: Approved 2026-12-15 (maintainer-directed Amendment 5)
Tests: `focus` (money commits only live-current + settled; fresh current buys; non-current never;
non-deliberate no), `select_taps` (queued focus masks current; too soon focus; late commit, no
behind), `payment_logic` (fast double tap focuses only; slow second tap buys once; button-placed
cursor buys on one tap; return keeps R44). Impl: money branch in `FocusTracker::on_tap`,
`plan_money` live mask; remove CONFIRM (logic ids/rect/tests, payment widget/tick/on_widget,
mode_select delegation).
