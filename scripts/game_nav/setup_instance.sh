#!/bin/bash
# setup_instance.sh -- create a test clone of $DDR_WORLD_INSTALL (APFS
# copy-on-write) as C:\ddr_battle_NAME in the same bottle; print its settings.
# Idempotent: an existing clone is left alone.
# Usage: setup_instance.sh NAME [--port P --pcbid ID [--card C] [--card2 C] [--url U]]
#   a, b and c have built-in settings; any other NAME needs --port, --pcbid, --card, --card2.
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" setup "$@"
