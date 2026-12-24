#!/bin/bash
# scene.sh -- print the current scene, e.g. "25 SONG_SELECT" (canonical ids).
# Usage: scene.sh [common flags]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" scene "$@"
