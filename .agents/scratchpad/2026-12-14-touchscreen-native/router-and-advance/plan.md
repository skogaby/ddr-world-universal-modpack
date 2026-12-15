# Plan: router-and-advance

Status: Approved 2026-12-14 (verified upstream approval — see ../menu-button-producer/context.md)

Tests (pure, `gates.rs`): gate order (disabled > menu open > unknown scene > scene); allowlist
table over 36 scenes × 6 side states (nobody, P1, P2, versus, P1 vs bot, bot only) incl. 30/54
one-human rule and 19/20/42 never; list disjointness. Impure paths validated live (no harness):
title / language / entry / mode select / song select / gameplay / results detail / final
results / scene-orphaned tap / SMX coexistence.
Implementation: as in the task file; router per §4.3 with router-local orphaning.
