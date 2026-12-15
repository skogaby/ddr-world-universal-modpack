#!/bin/bash
# scroll.sh — mouse-wheel notches over the game through the hook's debug
# synthetic contact source (no real scroll event, no window focus change).
# Precondition:  game running with `touch_controls.debug_input_file: true`.
# Postcondition: |NOTCHES| wheel notches at canvas (X, Y) queued, 40 ms apart;
#                positive = wheel up (away from you). With `--delta D`
#                (1..120), NOTCHES events of D each instead (a trackpad's
#                sub-notch scroll: 120 / D events make one notch). With
#                `--horizontal`, the horizontal wheel (WM_MOUSEHWHEEL;
#                positive = right).
# Usage: scroll.sh [--host HOST] [--port PORT] [--password PASS] X Y NOTCHES [--delta D] [--horizontal]
set -e
source "$(dirname "$0")/lib.sh"
parse_common_flags "$@"

ARGS=()
DELTA=""
CMD="wheel"
while [ "${#REST_ARGS[@]}" -gt 0 ]; do
  if [ "${REST_ARGS[0]}" = "--horizontal" ]; then
    CMD="hwheel"
    REST_ARGS=("${REST_ARGS[@]:1}")
  elif [ "${REST_ARGS[0]}" = "--delta" ]; then
    DELTA="${REST_ARGS[1]:-}"
    REST_ARGS=("${REST_ARGS[@]:2}")
  else
    ARGS+=("${REST_ARGS[0]}")
    REST_ARGS=("${REST_ARGS[@]:1}")
  fi
done
if [ "${#ARGS[@]}" -ne 3 ]; then
  echo "usage: scroll.sh X Y NOTCHES [--delta D] [--horizontal]   (canvas coordinates; NOTCHES integer, + = up / right)" >&2
  exit 2
fi
canvas_args "${ARGS[0]}" "${ARGS[1]}" "${ARGS[2]#-}" ${DELTA:+"$DELTA"}
touch_cmd "$CMD ${ARGS[0]} ${ARGS[1]} ${ARGS[2]}${DELTA:+ $DELTA}"
