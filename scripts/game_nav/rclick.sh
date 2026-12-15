#!/bin/bash
# rclick.sh — right-click (secondary click) the game through the hook's debug
# synthetic contact source (no real mouse event, no window focus change).
# Precondition:  game running with `touch_controls.debug_input_file: true`.
# Postcondition: one secondary click at canvas (X, Y) queued.
# Usage: rclick.sh [--host HOST] [--port PORT] [--password PASS] X Y
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

if [ "${#REST_ARGS[@]}" -ne 2 ]; then
  echo "usage: rclick.sh X Y   (canvas coordinates, 0..1279 x 0..719)" >&2
  exit 2
fi
canvas_args "${REST_ARGS[@]}"
touch_cmd "rclick ${REST_ARGS[0]} ${REST_ARGS[1]}"
