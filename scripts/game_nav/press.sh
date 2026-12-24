#!/bin/bash
# press.sh -- press and release cabinet buttons, or type on a keypad.
# Precondition:  game running. Postcondition: the input was sent (what it did is
#                for wait_scene.sh / wait_log.sh / screenshot.sh to tell).
# Usage: press.sh [common flags] BUTTON [BUTTON...] [--hold S=0.1] [--times N] [--gap S=0.15]
#        press.sh [common flags] --keypad 0|1 DIGITS
#   Several buttons are pressed together. Names: "P1 Start", "P1 Menu Right", ... (README.md).
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" press "$@"
