#!/bin/bash
# wait_scene.sh -- block until a scene is current (or is logged after this started).
# Usage: wait_scene.sh [common flags] SCENE[,SCENE...] [TIMEOUT_S=60]
#   SCENE: a number or a name (SONG_SELECT, GAMEPLAY, ...). Prints the one hit.
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" wait_scene "$@"
