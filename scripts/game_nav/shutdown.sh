#!/bin/bash
# shutdown.sh -- stop one instance of DDR World (only its own processes).
# Precondition:  none (no-op if it is not running).
# Postcondition: that instance's processes gone; other instances untouched.
# Usage: shutdown.sh [common flags]
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" shutdown "$@"
