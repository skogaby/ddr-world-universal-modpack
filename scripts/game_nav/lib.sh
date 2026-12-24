# shellcheck shell=bash
# lib.sh — shared helpers for DDR World game navigation scripts.
# Source this from the sibling scripts; do not execute directly.
#
# The navigation scripts are thin wrappers around nav.py and don't use this file;
# it serves the touch / mouse scripts (click.sh, drag.sh, ...) and ad-hoc shell use.
#
# Provides:
#   parse_common_flags "$@"   -> applies the common flags (--instance, --port, --dir, ...);
#                                sets INSTANCE HOST PORT PASSWORD DDR_DIR CARD CARD2
#                                SHOT_PREFIX, leaves the rest in REST_ARGS
#   nav <command> [args...]   -> nav.py for the same instance
#   cli <args...>             -> spice2x-cli with host/port/password applied
#   press <button> [hold]     -> press+release a button (default hold 0.1s)
#   screenshot <path>         -> capture a JPEG to <path>
#   game_running              -> exit 0 if this instance's process is running
#   touch_cmd <command...>    -> queue a debug synthetic touch/mouse command (canvas coords)

GAME_NAV_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SPICE_CLI="$GAME_NAV_DIR/../../spice2x-cli/spice2x-cli"

parse_common_flags() {
  local settings
  settings="$(python3 "$GAME_NAV_DIR/nav.py" env "$@")" || return 1
  eval "$settings"
  TOUCH_CMD_FILE="$DDR_DIR/touch_debug_input.txt"
}

nav() {
  local cmd="$1"; shift
  python3 "$GAME_NAV_DIR/nav.py" "$cmd" --instance "$INSTANCE" --dir "$DDR_DIR" \
    --host "$HOST" --port "$PORT" --password "$PASSWORD" "$@"
}

cli() {
  "$SPICE_CLI" --host "$HOST" --port "$PORT" --password "$PASSWORD" "$@"
}

# touch_cmd <command...> -- queue one command for the hook's debug synthetic
# contact source (touch_input; needs `"debug_input_file": true` in the
# `touch_controls` section of mod-config.json, or DDR_TOUCH_DEBUG_INPUT=1).
# Commands use CANVAS coordinates (1280x720): tap X Y | hold X Y MS |
# drag X1 Y1 X2 Y2 MS | down/move/up X Y | wheel X Y NOTCHES | rclick X Y |
# touch2 X1 Y1 X2 Y2 [MS [STAGGER]] | touch:N down/move/up X Y | wait MS,
# with an optional `touch` prefix (source Touch instead of Mouse).
# No real mouse events and no window focus: the maintainer keeps using the
# Mac while tests run. The file is created atomically (temp file + hard link,
# which fails while the previous command file is still unread); the hook
# claims it within ~100 ms, so a busy file is waited for up to 3 s.
touch_cmd() {
  local tmp="$DDR_DIR/.touch_debug_input.$$.$RANDOM.tmp" i
  printf '%s\n' "$*" > "$tmp" || return 1
  for i in $(seq 1 60); do
    if ln "$tmp" "$TOUCH_CMD_FILE" 2>/dev/null; then
      rm -f "$tmp"
      return 0
    fi
    sleep 0.05
  done
  rm -f "$tmp"
  echo "ERROR: previous command file not consumed within 3 s -- is the game running with touch_controls.debug_input_file on?" >&2
  return 1
}

# canvas_args <values...> -> exit 0 if every value is a non-negative number
canvas_args() {
  local v
  for v in "$@"; do
    [[ "$v" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { echo "ERROR: '$v' is not a canvas coordinate / duration" >&2; return 1; }
  done
}

# press <button name> [hold seconds]
press() {
  local btn="$1" hold="${2:-0.1}"
  cli buttons write "$btn=1.0" >/dev/null
  sleep "$hold"
  cli buttons write-reset "$btn" >/dev/null
}

# screenshot <output path>
screenshot() {
  cli capture get-jpg --output-path "$1" >/dev/null
}

game_running() {
  nav running
}

parse_common_flags
