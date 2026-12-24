#!/bin/bash
# start_song.sh -- start the highlighted song.
# Precondition:  at SELECT MUSIC, options overlay CLOSED.
# Postcondition: GAMEPLAY (scene 28), intro splash still up -- or, with
#                --playing, the song actually running. Screenshot saved.
# Usage: start_song.sh [common flags] [--two] [--playing]   (--two: both players confirm)
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" start_song "$@"
