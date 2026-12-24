#!/bin/bash
# to_mode_select.sh -- title/attract -> MODE SELECT (scene 20), card(s) in,
# before choosing a style or paying.
# Precondition:  title/attract (or still booting), nobody carded in, server up.
# Postcondition: MODE SELECT on screen and taking input.
# Usage: to_mode_select.sh [common flags] [--two [--card2 CARD] [--pin2 PIN]] [<CARD_ID> <PIN>]
#   --two   second card on reader 1 (player 2); DUO MODE is preselected
#   Default cards and PIN come from the instance.
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" to_mode_select "$@"
