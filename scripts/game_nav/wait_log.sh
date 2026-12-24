#!/bin/bash
# wait_log.sh -- block until a new line of the game log matches a regex; print it.
# Usage: wait_log.sh [common flags] REGEX [TIMEOUT_S=60] [--since-start]
#   --since-start  also search what this run of the game has logged already
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" wait_log "$@"
