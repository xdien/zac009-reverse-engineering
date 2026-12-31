#!/usr/bin/env bash
# Q1 software-render screenshot smoke under Xvfb (no hardware touched).
# Captures every workspace at 1280x720 and 1920x1080 in the simulator with
# populated DEMO workflows (isolated HOME; preset/measurement stores start
# empty and are filled by the smoke scenario driver via real Rust commands):
#   tuning (H1), tuning-h6 (distinct channel proof), routing (H10 reachable),
#   ta (nonzero distances + Rust delay preview), presets (2 saved presets),
#   measurement (DEMO loaded+previewed, Auto EQ proposal + overlay),
#   diagnostics, plus disconnected and labelled REAL MODE fixture states.
#
# Usage: scripts/screenshot-smoke-q1.sh [build-dir] [out-dir]
#   APPIMAGE=<path>  run the packaged AppImage instead of $BUILD_DIR binary
#   APPIMAGE_ARGS="--software" (default) / "--appimage-extract-and-run" /
#                   "--appimage-extract-and-run --software"
# Requires: Xvfb, ImageMagick (import/convert/identify), xdotool, xwininfo.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
QT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_DIR="${1:-$QT_DIR/build}"
OUT_DIR="${2:-$QT_DIR/screenshots/q1}"
if [ -n "${APPIMAGE:-}" ]; then
  BIN="$APPIMAGE"
  RUN_PREFIX=(env APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGE" ${APPIMAGE_ARGS:---software})
else
  BIN="$BUILD_DIR/ZAC-Studio-Qt"
  RUN_PREFIX=("$BIN")
fi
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
  # Window whose title mentions ZAC Studio with the largest area; require a
  # plausible app-window width so 1x1 Qt helper windows are never picked
  # (their geometry string can defeat the area sort in some locales).
  xwininfo -root -tree 2>/dev/null | awk '/ZAC Studio/ {print $1}' | while read -r id; do
    xdotool getwindowgeometry "$id" 2>/dev/null | awk -v id="$id" \
      '/Geometry:/ {split($2,a,"x"); if (a[1]+0 >= 640 && a[2]+0 >= 360) print a[1]*a[2], id}'
  done | sort -rn | head -1 | awk '{print $2}'
}

shot() {
  local name="$1"; shift
  local size="$1"; shift
  local wait_s="${SHOT_WAIT:-10}"
  echo "==> $name ($size) wait=${wait_s}s"
  # setsid so the AppImage squashfs child shares the new process group;
  # killing only the `env` wrapper left the app alive (Q1-07: stale
  # windows then shadowed every later capture with blank frames).
  setsid env ZAC_QT_SMOKE_SIZE="$size" "$@" "${RUN_PREFIX[@]}" >/dev/null 2>&1 &
  local pid=$!
  sleep "$wait_s"   # connect + snapshot + scenario commands + paint
  local wid; wid="$(win_id)"
  if [ -n "$wid" ]; then
    xdotool getwindowgeometry "$wid" || true
    xdotool windowactivate "$wid" 2>/dev/null || true
    # Move the pointer to a neutral corner so no hover tooltip covers content.
    xdotool mousemove 8 8 2>/dev/null || true
    sleep 1
    import -window "$wid" "$OUT_DIR/$name.png" || import -window root "$OUT_DIR/$name.png" || true
  else
    import -window root "$OUT_DIR/$name.png" || true
  fi
  kill -TERM -$pid 2>/dev/null || kill $pid 2>/dev/null || true
  wait $pid 2>/dev/null || true
  sleep 2
  # Fail loudly on a blank capture instead of silently committing it.
  local bytes; bytes="$(stat -c %s "$OUT_DIR/$name.png" 2>/dev/null || echo 0)"
  if [ "$bytes" -lt 2048 ]; then
    echo "BLANK CAPTURE: $OUT_DIR/$name.png ($bytes bytes)" >&2
    return 1
  fi
  identify "$OUT_DIR/$name.png" || true
}

SIM="ZAC_QT_SMOKE_AUTOCONNECT=simulator"
for size in 1280x720 1920x1080; do
  shot "q1-tuning-${size}"    "$size" $SIM ZAC_QT_SMOKE_VIEW=tuning
  shot "q1-routing-${size}"   "$size" $SIM ZAC_QT_SMOKE_VIEW=routing
  SHOT_WAIT=16 shot "q1-ta-${size}"        "$size" $SIM ZAC_QT_SMOKE_VIEW=ta       ZAC_QT_SMOKE_SCENARIO=ta
  SHOT_WAIT=16 shot "q1-presets-${size}"   "$size" $SIM ZAC_QT_SMOKE_VIEW=presets  ZAC_QT_SMOKE_SCENARIO=presets
  SHOT_WAIT=20 shot "q1-measurement-${size}" "$size" $SIM ZAC_QT_SMOKE_VIEW=measurement ZAC_QT_SMOKE_SCENARIO=measurement
  shot "q1-diagnostics-${size}" "$size" $SIM ZAC_QT_SMOKE_VIEW=diagnostics
done
# Distinct-channel proof (H6 vs H1 tuning captures) at laptop size.
shot "q1-tuning-h6-1280x720" 1280x720 $SIM ZAC_QT_SMOKE_VIEW=tuning \
  ZAC_QT_SMOKE_SCENARIO=tuning-h6 ZAC_QT_SMOKE_CHANNEL=5
shot "q1-disconnected-1280x720" 1280x720
shot "q1-real-mock-tuning-1280x720" 1280x720 $SIM \
  ZAC_QT_SMOKE_VIEW=tuning \
  ZAC_QT_SMOKE_DEMO_LABEL=1

rm -rf "$SMOKE_HOME"
echo "Q1 screenshots in $OUT_DIR:"
ls -l "$OUT_DIR"
