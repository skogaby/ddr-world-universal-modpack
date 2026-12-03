#!/usr/bin/env bash
# Run the dependency-free scene-layout aligner's tests (src/core/scene_layout.rs)
# on the host, without retour.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
rustc --edition=2021 --test "$ROOT/src/core/scene_layout.rs" -o "$TMP/scene-layout-tests"
"$TMP/scene-layout-tests"
