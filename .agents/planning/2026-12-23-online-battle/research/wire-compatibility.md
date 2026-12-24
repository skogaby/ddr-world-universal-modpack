# Network messages across game builds

Date: 2026-12-23. Method: in each of eight `gamemdx.dll` builds (20250805, 20260224, 20260721,
20260825, 20260915, 20261027, 20261124, 20261222), take every function that references a
`CNetworkManager::`, `LibComm::`, `CTCPFunctionManager::`, `CUDPFunctionManager::` or `AM_PACKET::` log
string, disassemble it, and compare instructions with addresses masked. Constants, struct offsets and
packet sizes are included in the comparison.

| Result | Functions |
|---|---|
| Identical in all eight builds | 97 of 103 |
| Differ only in one jump-table address | 5 |
| Differs in instruction layout | 1: `wait_local_matching_search` |

`wait_local_matching_search` shows no difference in packet sizes or struct offsets. One real constant
changes: the flow-state number the guest requires of its partner (46 on 20260721-20261027, 45 on
the other four), because Konami renumbers scenes.

## What this means

- One relay protocol works for every build. The packets can stay opaque.
- The virtual partner should copy this cabinet's own beacon block with the side flipped, as the doc
  suggests. The flow-state number is then right on every build.
- Different game versions could technically play each other later. D5 (same datecode only) still
  stands for v1, because their song lists and charts differ.

Static comparison only. No two builds have been connected.
