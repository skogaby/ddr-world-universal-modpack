# Task: Step 7 Live Validation (Mac, debug synthetic source)

## Description
Deploy the Step 7 DLL to `$DDR_WORLD_INSTALL/` and verify with SpiceAPI + the debug input
file only (never real mouse/keyboard events, never focus the window): difficulty taps move /
ready P1; legend 6 opens the filter, 9 options, 3 sorts; folder taps highlight then open; a
confirmation-frame folder if present in this data; versus/doubles if reachable. Record
results in `progress.md`. Leave the Step 7 DLL deployed, restore `mod-config.json` from
`mod-config.json.bak-pre-touch`, remove `touch_debug_input.txt`, shut the game down.

## Acceptance Criteria
1. Deploy & test log entry with what was and was not covered; screenshots checked.

## Metadata
- **Complexity**: Medium
- **Labels**: live-test
- **Required Skills**: shell, SpiceAPI
