# Plan: debug-input-source

Status: Approved 2026-12-14 (maintainer change request; see context.md)

Tests: every command parses (incl. `touch` prefix, case, extra spaces); blanks/comments
skipped; 18 malformed forms rejected (arity, numbers, canvas range, durations, notches, touch on
wheel/rclick, unknown); tap = Down + Up after 60 ms; commands sequential with the gap and `wait`;
steps released over time; drag interpolation and end point; hold duration; touch ids fresh per
Down, mouse id 0; wheel deltas/spacing and rclick; no start in the past; pending budget;
`unmap` round trip in Linear / SdCrop / SdLetterbox / fullscreen within 1 px.
