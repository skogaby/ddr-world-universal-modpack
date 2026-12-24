#!/bin/bash
# set_config.sh -- edit one instance's mod-config.json (read by the hook at boot).
# Precondition:  instance named explicitly and stopped (or --force).
# Usage: set_config.sh --instance X key.path=value ...   (values: JSON, else text)
#        set_config.sh --instance X key.path             (print it)
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" set_config "$@"
