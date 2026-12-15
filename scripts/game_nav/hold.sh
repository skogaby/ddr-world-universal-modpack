#!/bin/bash
# hold.sh — long press at a canvas point through the hook's debug synthetic
# contact source (no real mouse event, no window focus change).
# Precondition:  game running with `touch_controls.debug_input_file: true`.
# Postcondition: a Down at canvas (X, Y), released after MS (default 700) queued.
# Usage: hold.sh [--host HOST] [--port PORT] [--password PASS] X Y [MS] [--touch]
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

ARGS=()
PREFIX=""
for a in ${REST_ARGS[@]+"${REST_ARGS[@]}"}; do
  if [ "$a" = "--touch" ]; then PREFIX="touch "; else ARGS+=("$a"); fi
done
if [ "${#ARGS[@]}" -ne 2 ] && [ "${#ARGS[@]}" -ne 3 ]; then
  echo "usage: hold.sh X Y [MS] [--touch]   (canvas coordinates; MS default 700)" >&2
  exit 2
fi
canvas_args "${ARGS[@]}"
touch_cmd "${PREFIX}hold ${ARGS[0]} ${ARGS[1]} ${ARGS[2]:-700}"
