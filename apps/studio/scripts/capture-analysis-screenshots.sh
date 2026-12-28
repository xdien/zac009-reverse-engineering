#!/usr/bin/env bash
# Reproducible offline Analysis screenshot capture for ZAC Studio (P4-04b).
#
# Prerequisites: debug binary built with embedded frontend
#   CARGO_TARGET_DIR=/tmp/zac-studio-target \
#     npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol
# plus Xvfb, xdotool, ImageMagick `import`, python3 + Pillow/numpy.
#
# Runs against isolated /tmp HOME/XDG/preset dirs; uses only the
# clearly-labelled SYNTHETIC demo CSV and SYNTHETIC impulse-pair inputs
# (not hardware captures / not measured). No hardware, HID, USB, UART,
# network, audio capture/playback or device write path is used.
#
# Usage:
#   ZAC_STUDIO_BIN=/tmp/zac-studio-target/debug/zac-studio \
#     scripts/capture-analysis-screenshots.sh /tmp/zac-studio-analysis-capture-out
set -euo pipefail

BIN="${ZAC_STUDIO_BIN:-/tmp/zac-studio-target/debug/zac-studio}"
OUT="${1:-/tmp/zac-studio-analysis-capture-out}"
DISPLAY_NUM="${ZAC_CAPTURE_DISPLAY:-:96}"

if [ ! -x "$BIN" ]; then
  echo "Missing debug binary: $BIN" >&2
  echo "Build with: CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol" >&2
  exit 1
fi
for tool in Xvfb xdotool import python3; do
  command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done
python3 - <<'PY' >/dev/null
import PIL, numpy  # noqa: F401
PY

mkdir -p "$OUT"
export DISPLAY="$DISPLAY_NUM"
XVFB_PID=""
APP_PID=""
WORK=""
cleanup() {
  local status=$?
  trap - EXIT
  if [ -n "$APP_PID" ]; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  if [ -n "$XVFB_PID" ]; then
    kill "$XVFB_PID" 2>/dev/null || true
  fi
  if [ -n "$WORK" ]; then
    rm -rf "$WORK" || true
  fi
  exit "$status"
}
trap cleanup EXIT

Xvfb "$DISPLAY_NUM" -screen 0 1400x30000x24 >/tmp/zac-analysis-xvfb.log 2>&1 &
XVFB_PID=$!
sleep 1

launch() {
  WORK="$(mktemp -d /tmp/zac-analysis-capture.XXXXXX)"
  mkdir -p "$WORK/home" "$WORK/data" "$WORK/config" "$WORK/cache" "$WORK/presets"
  (
    cd "$WORK"
    HOME="$WORK/home" \
    XDG_DATA_HOME="$WORK/data" \
    XDG_CONFIG_HOME="$WORK/config" \
    XDG_CACHE_HOME="$WORK/cache" \
    ZAC_STUDIO_PRESET_DIR="$WORK/presets" \
    WEBKIT_DISABLE_COMPOSITING_MODE=1 \
    LIBGL_ALWAYS_SOFTWARE=1 \
    exec "$BIN" >"$WORK/app.log" 2>&1
  ) &
  APP_PID=$!
  sleep 2
  WID="$(xdotool search --name "ZAC Studio" 2>/dev/null | head -1 || true)"
  sleep 4
  if [ -z "$WID" ]; then
    echo "App window did not appear; see $WORK/app.log" >&2
    cat "$WORK/app.log" >&2 || true
    exit 1
  fi
}

stop_app() {
  if [ -n "$APP_PID" ]; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
  fi
  APP_PID=""
  if [ -n "$WORK" ]; then
    rm -rf "$WORK" || true
  fi
  WORK=""
}

click_at() {
  xdotool mousemove "$1" "$2"
  sleep 0.25
  xdotool click 1
  sleep "${3:-0.6}"
}

tall() {
  xdotool windowsize "$WID" "$1" "$2"
  sleep 0.7
  xdotool mousemove $(( $1 / 2 )) 200
  xdotool click --repeat 20 --delay 2 4
  sleep 0.2
}

fullshot() {
  local width="$1" name="$2" init_h="$3" newh
  xdotool windowsize "$WID" "$width" "$init_h"
  sleep 0.9
  xdotool mousemove $(( width / 2 )) 200
  xdotool click --repeat 20 --delay 2 4
  sleep 0.2
  import -window "$WID" "$WORK/_scan-$name.png"
  newh="$(python3 - "$WORK/_scan-$name.png" "$width" <<'PY'
import sys
from PIL import Image
import numpy as np
im = np.array(Image.open(sys.argv[1]).convert("RGB"))
width = int(sys.argv[2])
main = im[:, 280:, :] if width >= 800 else im
bright = (main.max(axis=2) > 110).any(axis=1)
rows = np.where(bright)[0]
last = int(rows.max()) if len(rows) else 0
print(max(900, min(int(((last + 90 + 49) // 50) * 50), 29500)))
PY
)"
  xdotool windowsize "$WID" "$width" "$newh"
  sleep 0.8
  xdotool mousemove $(( width / 2 )) 200
  xdotool click --repeat 20 --delay 2 4
  sleep 0.2
  import -window "$WID" "$OUT/$name.png"
  rm -f "$WORK/_scan-$name.png"
  echo "$name: ${width}x${newh}"
}

# ---------------- Desktop Analysis (1280 px) ----------------
launch
tall 1280 4500
click_at 120 521 1.2
# Measurements tab: synthetic CSV (m1) then synthetic impulse pair (m2 REF, m3 SPK)
click_at 484 1367 0.8
click_at 391 1417 1.5
click_at 980 1272 2.0
fullshot 1280 desktop-analysis-measurements 4500
tall 1280 4500
click_at 352 2008 1.5
fullshot 1280 desktop-analysis-measurements-csv-preview 4500
tall 1280 4500
click_at 352 2291 1.5
fullshot 1280 desktop-analysis-measurements-wav-preview 4500

# Auto EQ proposal then refusal (clipping flag declared true)
tall 1280 4500
click_at 464 613 1.5
click_at 313 844 0.5
click_at 488 1690 2.5
fullshot 1280 desktop-analysis-auto-eq-proposal 5000
tall 1280 5000
click_at 313 1523 0.5
click_at 488 1690 2.5
fullshot 1280 desktop-analysis-auto-eq-refusal 5000

# Auto TA manual proposal (synthetic default 300 cm / 100 cm example inputs)
tall 1280 5000
click_at 555 618 1.5
click_at 500 1572 2.5
fullshot 1280 desktop-analysis-auto-ta-manual 4500

# Auto TA acoustic: default unvalidated refusal, then gated proposal
tall 1280 6000
click_at 524 682 1.5
click_at 338 1313 0.4
click_at 338 1623 0.4
click_at 760 1035 0.5
xdotool key Down; sleep 0.3; xdotool key Return; sleep 0.6
click_at 504 2318 2.5
fullshot 1280 desktop-analysis-auto-ta-acoustic-refusal 5000
tall 1280 7000
click_at 320 1833 0.4
click_at 320 1877 0.4
click_at 990 1916 0.4
xdotool type --delay 80 "0.1"; sleep 0.4
click_at 504 2318 2.5
fullshot 1280 desktop-analysis-auto-ta-acoustic-proposal 6500
stop_app

# ---------------- Mobile Analysis (390 px) ----------------
launch
tall 390 7000
click_at 60 360 1.2
# Synthetic impulse pair (m1 REF, m2 SPK) then synthetic CSV (m3)
click_at 195 2822 2.0
click_at 195 2224 0.8
click_at 116 2278 1.5
fullshot 390 mobile-analysis-measurements 7000
tall 390 7000
click_at 117 3950 1.5
fullshot 390 mobile-analysis-measurements-wav-preview 7000
tall 390 7000
click_at 117 4995 1.5
fullshot 390 mobile-analysis-measurements-csv-preview 7000

# Auto EQ proposal then refusal
tall 390 8000
click_at 212 1271 1.5
click_at 44 1695 0.5
click_at 195 2928 2.5
fullshot 390 mobile-analysis-auto-eq-proposal 9000
tall 390 8000
click_at 44 2701 0.5
click_at 195 2928 2.5
fullshot 390 mobile-analysis-auto-eq-refusal 8000

# Auto TA manual proposal
tall 390 8000
click_at 322 1271 1.5
click_at 195 2768 2.5
fullshot 390 mobile-analysis-auto-ta-manual 9000

# Auto TA acoustic: default unvalidated refusal, then gated proposal
tall 390 9000
click_at 280 1330 1.5
click_at 65 2490 0.4
click_at 65 2941 0.4
click_at 195 1898 0.5
xdotool key Down; sleep 0.3; xdotool key Return; sleep 0.6
click_at 195 4153 2.5
fullshot 390 mobile-analysis-auto-ta-acoustic-refusal 9000
tall 390 12000
click_at 44 3211 0.4
click_at 44 3262 0.4
click_at 195 3555 0.4
xdotool type --delay 80 "0.1"; sleep 0.4
click_at 195 4153 2.5
fullshot 390 mobile-analysis-auto-ta-acoustic-proposal 12000
stop_app

echo "Captured 16 Analysis screenshots into $OUT"
