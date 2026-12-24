#!/bin/bash
# open_options.sh -- toggle the player OPTIONS overlay at song select (keypad 9).
# Precondition:  at SELECT MUSIC. Postcondition: overlay toggled (run again to
#                close); screenshot saved. With two players it is one shared overlay.
# Usage: open_options.sh [common flags] [PLAYER]   (0 = P1 keypad, default; 1 = P2)
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" open_options "$@"
