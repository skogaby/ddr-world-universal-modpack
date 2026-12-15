#!/bin/bash
# tap2.sh — two-finger tap on the game through the hook's debug synthetic
# contact source (two concurrent Touch contacts; no real mouse event, no
# window focus change). Where the active controller requests the two-finger
# tap (song select), it acts as back, like a right click.
# Precondition:  game running with `touch_controls.debug_input_file: true`.
# Postcondition: one `touch2` command queued: finger A down at canvas
#                (X1, Y1), finger B down STAGGER ms later at (X2, Y2), each
#                lifting HOLD ms after its own Down.
# Usage: tap2.sh [--host HOST] [--port PORT] [--password PASS] X1 Y1 X2 Y2 [--hold MS] [--stagger MS]
#   --hold MS     each finger's Down -> Up (default 100; a two-finger tap
#                 needs both lifted within 500 ms of the first Down)
#   --stagger MS  first Down -> second Down (default 30; pairs within 150)
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

ARGS=()
HOLD=""
STAGGER=""
set -- ${REST_ARGS[@]+"${REST_ARGS[@]}"}
while [[ $# -gt 0 ]]; do
  case "$1" in
    --hold) HOLD="$2"; shift 2;;
    --stagger) STAGGER="$2"; shift 2;;
    *) ARGS+=("$1"); shift;;
  esac
done
if [ "${#ARGS[@]}" -ne 4 ]; then
  echo "usage: tap2.sh X1 Y1 X2 Y2 [--hold MS] [--stagger MS]   (canvas coordinates, 0..1279 x 0..719)" >&2
  exit 2
fi
canvas_args "${ARGS[@]}" ${HOLD:+"$HOLD"} ${STAGGER:+"$STAGGER"}
CMD="touch2 ${ARGS[*]}"
if [ -n "$HOLD" ] || [ -n "$STAGGER" ]; then
  CMD="$CMD ${HOLD:-100}"
fi
if [ -n "$STAGGER" ]; then
  CMD="$CMD $STAGGER"
fi
touch_cmd "$CMD"
