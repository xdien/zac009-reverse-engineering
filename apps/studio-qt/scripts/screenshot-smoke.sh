#!/usr/bin/env bash
# Software-render screenshot smoke under Xvfb (no hardware touched).
# Captures: default disconnected, simulator workstation, diagnostics,
# at 1280x720 and 1440x900, plus a resize check.
#
# Usage: scripts/screenshot-smoke.sh [build-dir] [out-dir]
# Requires: Xvfb, ImageMagick (import/convert). DISPLAY is managed here.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
QT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_DIR="${1:-$QT_DIR/build}"
OUT_DIR="${2:-$QT_DIR/screenshots}"
BIN="$BUILD_DIR/ZAC-Studio-Qt"
mkdir -p "$OUT_DIR"

if [ ! -x "$BIN" ]; then
  echo "binary not found: $BIN (run scripts/build.sh first)" >&2
  exit 1
fi
for tool in Xvfb import convert identify; do
  command -v "$tool" >/dev/null || { echo "missing tool: $tool" >&2; exit 1; }
done

DISPLAY_NUM=99
export DISPLAY=":$DISPLAY_NUM"
Xvfb "$DISPLAY" -screen 0 1920x1200x24 >/dev/null 2>&1 &
XVFB_PID=$!
trap 'kill $XVFB_PID 2>/dev/null || true' EXIT
sleep 1

export QT_QUICK_BACKEND=software
export QT_QPA_PLATFORM=xcb

win_id() {
  # The app title contains an em dash; match on the stable prefix.
  xwininfo -root -tree 2>/dev/null | awk '/ZAC Studio — Q0/{print $1; exit}'
}

shot() {
  local name="$1"; shift
  local envs=("$@")
  echo "==> $name"
  env "${envs[@]}" "$BIN" >/dev/null 2>&1 &
  local pid=$!
  sleep 6   # worker-thread connect + first paint
  local wid; wid="$(win_id)"
  if [ -n "$wid" ]; then
    xdotool getwindowgeometry "$wid" || true
    import -window "$wid" "$OUT_DIR/$name.png" || import -window root "$OUT_DIR/$name.png" || true
  else
    import -window root "$OUT_DIR/$name.png" || true
  fi
  kill $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  identify "$OUT_DIR/$name.png" || true
}

shot "01-disconnected-1280x720"

shot "02-simulator-workstation-1280x720" ZAC_QT_SMOKE_AUTOCONNECT=simulator

shot "03-diagnostics-1280x720" ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_VIEW=diagnostics

# --- 1440x900 (smoke size env) + resize back to 1280x720 ---------------------
echo "==> 04-simulator-1440x900 + resize to 1280x720"
env ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_SIZE=1440x900 \
  QT_QUICK_BACKEND=software QT_QPA_PLATFORM=xcb "$BIN" >/dev/null 2>&1 &
APP_PID=$!
sleep 6
WID="$(win_id)"
if [ -n "$WID" ]; then
  xdotool getwindowgeometry "$WID" || true
  import -window "$WID" "$OUT_DIR/04-simulator-1440x900.png" || true
  identify "$OUT_DIR/04-simulator-1440x900.png" || true
  xdotool windowsize "$WID" 1280 720 || true
  sleep 2
  xdotool getwindowgeometry "$WID" || true
  import -window "$WID" "$OUT_DIR/05-resized-back-1280x720.png" || true
  identify "$OUT_DIR/05-resized-back-1280x720.png" || true
fi
kill $APP_PID 2>/dev/null || true
wait $APP_PID 2>/dev/null || true

echo "Screenshots in $OUT_DIR:"
ls -l "$OUT_DIR"
