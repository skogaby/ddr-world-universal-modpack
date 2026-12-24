#!/bin/bash
# login.sh -- older name of to_song_select.sh (same flow, same arguments).
# Usage: login.sh [common flags] [<CARD_ID> <PIN>]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" to_song_select "$@"
