#!/bin/bash
# to_song_select.sh -- title/attract (or MODE SELECT) -> paid -> SELECT MUSIC.
# Precondition:  title/attract with nobody carded in, or MODE SELECT as left by
#                to_mode_select.sh (pass the same --two).
# Postcondition: song wheel taking input (1st STAGE); reference screenshot saved.
# Usage: to_song_select.sh [common flags] [--two [--card2 CARD] [--pin2 PIN]]
#                          [--plan galaxy|premium|normal] [<CARD_ID> <PIN>]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" to_song_select "$@"
