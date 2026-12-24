#!/bin/bash
# screenshot.sh -- capture a JPEG of the running game.
# Precondition:  game running. Postcondition: path written and echoed
#                (default: timestamped in /tmp).
# Usage: screenshot.sh [common flags] [OUTPUT_PATH]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" screenshot "$@"
