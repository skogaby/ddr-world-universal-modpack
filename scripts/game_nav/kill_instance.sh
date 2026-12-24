#!/bin/bash
# kill_instance.sh -- hard-stop (SIGKILL) one hung instance, and only that one.
# Precondition:  the instance is named explicitly. Postcondition: it is gone.
# Usage: kill_instance.sh --instance a|b|main
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" kill "$@"
