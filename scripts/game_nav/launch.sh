#!/bin/bash
# launch.sh -- start DDR World under CrossOver/Wine (idempotent).
# Precondition:  none. An instance already running is reported, exit 0.
# Postcondition: SpiceAPI responding AND the game at the title/attract screen.
# Usage: launch.sh [common flags] [--timeout S] [--no-wait] [extra spice64 flags...]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" launch "$@"
