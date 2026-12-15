# Task: Entry Controller Wiring for Name and Region

## Description
`ActuationCmd::{NameKey, RegionFocus}` (semantic `type_name_key`: cursor write + relabel via
libafp; `ui_tree::region_focus`: the game's routine, old off / new on); `entry.rs` hit tests
on the body clips, typing queue paced behind START's release, walk fallbacks, page swipes;
R41 traces.

## Acceptance Criteria
1. `cargo check` no new warnings, `ONLY=dll ./build.sh` clean; live behaviour is a playtest
   item (delivery mode: no game sessions).

Status: Complete (uncommitted — maintainer commits manually)
