# Task: Pure Keyboard and Region Planners

## Description
`controllers/keyboard_walk.rs` (key table, `key_name`, clip / word paths, the game's move with
the skip rule, BFS walk, the relabel plan, the per-side type queue) and
`controllers/region_walk.rs` (the game's region cursor model, page turn, focus / page walks,
tap / swipe plans); `entry_logic::{StepKind::{Name, Region}, plan_name}`.

## Acceptance Criteria
1. Host tests: key names, skip rule and wrap, every walk lands within bounds, relabel order,
   type queue order; region moves / START mirror the game incl. partial last page and arrow
   rows; page walks end on the regions row of the new page; confirm window tap = START.

Status: Complete (uncommitted — maintainer commits manually)
