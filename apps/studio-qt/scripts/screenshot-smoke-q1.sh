#!/usr/bin/env bash
# Q1 software-render screenshot smoke under Xvfb (no hardware touched).
# Captures every workspace at 1280x720 and 1920x1080 in the simulator,
# plus a labelled REAL MOCK FIXTURE state (smoke env only, never default).
#
# Usage: scripts/screenshot-smoke-q1.sh [build-dir] [out-dir]
# Requires: Xvfb, ImageMagick (import/convert/identify), xdotool, xwininfo.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
QT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_DIR="${1:-$QT_DIR/build}"
OUT_DIR="${2:-$QT_DIR/screenshots/q1}"
BIN="$BUILD_DIR/ZAC-Studio-Qt"
mkdir -p "$OUT_DIR"

if [ ! -x "$BIN" ]; then
  echo "binary not found: $BIN (run scripts/build.sh first)" >&2
  exit 1
fi
for tool in Xvfb import convert identify xdotool xwininfo; do
  command -v "$tool" >/dev/null || { echo "missing tool: $tool" >&2; exit 1; }
done

DISPLAY_NUM=98
export DISPLAY=":$DISPLAY_NUM"
Xvfb "$DISPLAY" -screen 0 1920x1200x24 >/dev/null 2>&1 &
XVFB_PID=$!
trap 'kill $XVFB_PID 2>/dev/null || true' EXIT
sleep 1

export QT_QUICK_BACKEND=software
export QT_QPA_PLATFORM=xcb
# Isolated HOME/XDG so preset state never touches the developer's real store.
SMOKE_HOME="$(mktemp -d /tmp/zac-q1-smoke-home.XXXXXX)"
export HOME="$SMOKE_HOME"
export XDG_DATA_HOME="$SMOKE_HOME/.local/share"
export XDG_CONFIG_HOME="$SMOKE_HOME/.config"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"

win_id() {
  # Largest window whose title mentions ZAC Studio (skip 1x1 helpers).
  xwininfo -root -tree 2>/dev/null | awk '/ZAC Studio/ {print $1}' | while read -r id; do
    xdotool getwindowgeometry "$id" 2>/dev/null | awk -v id="$id" '/Geometry:/ {split($2,a,"x"); print a[1]*a[2], id}'
  done | sort -rn | head -1 | awk '{print $2}'
}

shot() {
  local name="$1"; shift
  local size="$1"; shift
  echo "==> $name ($size)"
  env ZAC_QT_SMOKE_SIZE="$size" "$@" "$BIN" >/dev/null 2>&1 &
  local pid=$!
  sleep 7   # worker-thread connect + Q1 snapshot + first paint
  local wid; wid="$(win_id)"
  if [ -n "$wid" ]; then
    xdotool getwindowgeometry "$wid" || true
    xdotool windowactivate "$wid" 2>/dev/null || true
    sleep 1
    import -window "$wid" "$OUT_DIR/$name.png" || import -window root "$OUT_DIR/$name.png" || true
  else
    import -window root "$OUT_DIR/$name.png" || true
  fi
  kill $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  identify "$OUT_DIR/$name.png" || true
}

SIM="ZAC_QT_SMOKE_AUTOCONNECT=simulator"
for size in 1280x720 1920x1080; do
  tag="${size}x"
  shot "q1-tuning-${size}"    "$size" $SIM ZAC_QT_SMOKE_VIEW=tuning
  shot "q1-routing-${size}"   "$size" $SIM ZAC_QT_SMOKE_VIEW=routing
  shot "q1-ta-${size}"        "$size" $SIM ZAC_QT_SMOKE_VIEW=ta
  shot "q1-presets-${size}"   "$size" $SIM ZAC_QT_SMOKE_VIEW=presets
  shot "q1-measurement-${size}" "$size" $SIM ZAC_QT_SMOKE_VIEW=measurement
  shot "q1-diagnostics-${size}" "$size" $SIM ZAC_QT_SMOKE_VIEW=diagnostics
done
shot "q1-tuning-1280x720" 1280x720 $SIM ZAC_QT_SMOKE_VIEW=tuning
shot "q1-disconnected-1280x720" 1280x720
shot "q1-real-mock-tuning-1280x720" 1280x720 $SIM \
  ZAC_QT_SMOKE_VIEW=tuning \
  ZAC_QT_SMOKE_DEMO_LABEL="REAL MOCK FIXTURE — NOT HARDWARE"

rm -rf "$SMOKE_HOME"
echo "Q1 screenshots in $OUT_DIR:"
ls -l "$OUT_DIR"
