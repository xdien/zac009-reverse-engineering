#!/usr/bin/env bash
# Build the Rust bridge staticlib and the Qt app + tests.
# Usage: scripts/build.sh [build-dir]   (default: apps/studio-qt/build)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
QT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$QT_DIR/../.." && pwd)"
BUILD_DIR="${1:-$QT_DIR/build}"
# Keep cargo artifacts out of the repo checkout.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/q0-cargo}"
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"

echo "==> cargo build (qtbridge staticlib) in $REPO_ROOT"
"$CARGO" build --manifest-path "$REPO_ROOT/Cargo.toml" -p zac009-qtbridge

echo "==> cmake configure: $BUILD_DIR"
cmake -S "$QT_DIR" -B "$BUILD_DIR" -G Ninja \
  -DZAC_Q0_BRIDGE_LIB="$CARGO_TARGET_DIR/debug/libzac009_qtbridge.a"

echo "==> cmake build"
cmake --build "$BUILD_DIR" --parallel

echo "Built: $BUILD_DIR/ZAC-Studio-Qt"
echo "Tests: $BUILD_DIR/zac009-qt-tests"
