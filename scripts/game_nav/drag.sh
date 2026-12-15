#!/bin/bash
# drag.sh — drag across the game through the hook's debug synthetic contact
# source (no real mouse event, no window focus change).
# Precondition:  game running with `touch_controls.debug_input_file: true`.
# Postcondition: a Down at canvas (X1, Y1), moves along the line every 16 ms,
#                an Up at (X2, Y2) after MS milliseconds (default 300) queued.
# Usage: drag.sh [--host HOST] [--port PORT] [--password PASS] X1 Y1 X2 Y2 [MS] [--touch]
#   short MS + long distance = a flick; X2 / Y2 may be negative or past the
#   canvas (up to one canvas off screen) for a drag that leaves the window
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

ARGS=()
PREFIX=""
for a in ${REST_ARGS[@]+"${REST_ARGS[@]}"}; do
  if [ "$a" = "--touch" ]; then PREFIX="touch "; else ARGS+=("$a"); fi
done
if [ "${#ARGS[@]}" -ne 4 ] && [ "${#ARGS[@]}" -ne 5 ]; then
  echo "usage: drag.sh X1 Y1 X2 Y2 [MS] [--touch]   (canvas coordinates, 0..1279 x 0..719)" >&2
  exit 2
fi
canvas_args "${ARGS[0]}" "${ARGS[1]}" ${ARGS[4]+"${ARGS[4]}"}
for v in "${ARGS[2]}" "${ARGS[3]}"; do
  [[ "$v" =~ ^-?[0-9]+(\.[0-9]+)?$ ]] || { echo "ERROR: '$v' is not a canvas coordinate" >&2; exit 2; }
done
touch_cmd "${PREFIX}drag ${ARGS[0]} ${ARGS[1]} ${ARGS[2]} ${ARGS[3]} ${ARGS[4]:-300}"
