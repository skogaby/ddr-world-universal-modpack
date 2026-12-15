#!/bin/bash
# click.sh — tap the game at a canvas point through the hook's debug synthetic
# contact source (no real mouse event, no window focus change).
# Precondition:  game running with touch_input's debug source on
#                (`touch_controls.debug_input_file: true` in mod-config.json).
# Postcondition: one Down/Up at canvas (X, Y) on the 1280x720 logical canvas
#                queued (the hook reads it within ~100 ms; consumers see a tap).
# Usage: click.sh [--host HOST] [--port PORT] [--password PASS] X Y [--hold MS] [--touch]
#   --hold MS  keep it down MS milliseconds (a long press from ~500)
#   --touch    source Touch (touch lift grace / slop) instead of Mouse
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

ARGS=()
HOLD=""
PREFIX=""
set -- ${REST_ARGS[@]+"${REST_ARGS[@]}"}
while [[ $# -gt 0 ]]; do
  case "$1" in
    --hold) HOLD="$2"; shift 2;;
    --touch) PREFIX="touch "; shift;;
    *) ARGS+=("$1"); shift;;
  esac
done
if [ "${#ARGS[@]}" -ne 2 ]; then
  echo "usage: click.sh X Y [--hold MS] [--touch]   (canvas coordinates, 0..1279 x 0..719)" >&2
  exit 2
fi
canvas_args "${ARGS[@]}" ${HOLD:+"$HOLD"}
if [ -n "$HOLD" ]; then
  touch_cmd "${PREFIX}hold ${ARGS[0]} ${ARGS[1]} $HOLD"
else
  touch_cmd "${PREFIX}tap ${ARGS[0]} ${ARGS[1]}"
fi
