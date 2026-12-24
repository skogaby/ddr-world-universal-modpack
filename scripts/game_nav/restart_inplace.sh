#!/bin/bash
# restart_inplace.sh -- soft-restart the game via the operator Test menu (GAME MODE).
# Precondition:  game running, in any state (an in-progress session is lost).
# Postcondition: back at the title screen. Does NOT reload the hook DLL.
# Usage: restart_inplace.sh [common flags]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" restart_inplace "$@"
