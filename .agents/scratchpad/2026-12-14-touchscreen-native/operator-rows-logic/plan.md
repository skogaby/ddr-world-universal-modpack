# Plan: operator rows logic
Status: Approved 2026-12-15 (maintainer-directed Amendment 5, R85)
Tests: classify table (Step / Write / Dialog / None by type + name); rows from draws — left
join, centred join, value texts merged up to the next row on the line, empty-label row = its
value draw, grey = disabled, `<EX SCORE>` never a target, `value` rows no ENTER; tree fallback
for Step screens only; YES / NO choices (red = chosen) replace rows; bands — main-menu column
split half-way, edges reach further, hit picks the nearest rect, misses outside; tap plan
(Move / Enter only when settled / Nothing on value / Choose); stepper — direction by the
shorter wrap, Done, overshoot abort (skipped disabled row), stall abort, timeout, wrap.
Impl: plain functions + `Stepper`; percent space for rows, canvas for bands (the caller maps).
