#!/bin/bash
# deploy_dll.sh -- copy the release-built hook DLL into one stopped instance.
# Precondition:  instance named explicitly and not running; ./build.sh done.
# Usage: deploy_dll.sh --instance X [--data-mods] [DLL_PATH]
#   --data-mods  also copy the repo's data_mods files that differ
# Common flags: README.md (--instance a|b|main, --port, --password, ...).
exec python3 "$(dirname "$0")/nav.py" deploy_dll "$@"
