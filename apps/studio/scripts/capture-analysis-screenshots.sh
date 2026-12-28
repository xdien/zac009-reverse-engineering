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
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
  [ -n "$APP_PID" ] && wait "$APP_PID" 2>/dev/null || true
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
  [ -n "$WORK" ] && rm -rf "$WORK"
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
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
  [ -n "$APP_PID" ] && wait "$APP_PID" 2>/dev/null || true
  APP_PID=""
  rm -rf "$WORK"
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
click_at 120 505 1.2
# Measurements tab: synthetic CSV (m1) then synthetic impulse pair (m2 REF, m3 SPK)
click_at 486 1206 0.8
click_at 391 1257 1.5
click_at 1000 1125 2.0
fullshot 1280 desktop-analysis-measurements 4500
tall 1280 4500
click_at 348 1830 1.5
fullshot 1280 desktop-analysis-measurements-csv-preview 4500
tall 1280 4500
click_at 348 2102 1.5
fullshot 1280 desktop-analysis-measurements-wav-preview 4500

# Auto EQ proposal then refusal (clipping flag declared true)
tall 1280 4500
click_at 467 503 1.5
click_at 318 718 0.5
click_at 490 1628 2.5
fullshot 1280 desktop-analysis-auto-eq-proposal 5000
tall 1280 5000
click_at 318 1401 0.5
click_at 490 1628 2.5
fullshot 1280 desktop-analysis-auto-eq-refusal 5000

# Auto TA manual proposal (synthetic default 300 cm / 100 cm example inputs)
tall 1280 5000
click_at 560 503 1.5
click_at 497 1423 2.5
fullshot 1280 desktop-analysis-auto-ta-manual 4500

# Auto TA acoustic: default unvalidated refusal, then gated proposal
tall 1280 6000
click_at 511 568 1.5
click_at 339 1148 0.4
click_at 339 1443 0.4
click_at 760 910 0.5
xdotool key Down; sleep 0.3; xdotool key Return; sleep 0.6
click_at 500 2124 2.5
fullshot 1280 desktop-analysis-auto-ta-acoustic-refusal 5000
tall 1280 7000
click_at 318 1640 0.4
click_at 318 1684 0.4
click_at 990 1730 0.4
xdotool type --delay 80 "0.1"; sleep 0.4
click_at 500 2124 2.5
fullshot 1280 desktop-analysis-auto-ta-acoustic-proposal 6500
stop_app

# ---------------- Mobile Analysis (390 px) ----------------
launch
tall 390 7000
click_at 60 358 1.2
# Synthetic impulse pair (m1 REF, m2 SPK) then synthetic CSV (m3)
click_at 188 2613 2.0
click_at 195 2002 0.8
click_at 116 2063 1.5
fullshot 390 mobile-analysis-measurements 7000
tall 390 7000
click_at 117 3718 1.5
fullshot 390 mobile-analysis-measurements-wav-preview 7000
tall 390 7000
click_at 117 4761 1.5
fullshot 390 mobile-analysis-measurements-csv-preview 7000

# Auto EQ proposal then refusal
tall 390 8000
click_at 212 1067 1.5
click_at 44 1498 0.5
click_at 195 2805 2.5
fullshot 390 mobile-analysis-auto-eq-proposal 9000
tall 390 8000
click_at 44 2484 0.5
click_at 195 2805 2.5
fullshot 390 mobile-analysis-auto-eq-refusal 8000

# Auto TA manual proposal
tall 390 8000
click_at 319 1067 1.5
click_at 195 2533 2.5
fullshot 390 mobile-analysis-auto-ta-manual 9000

# Auto TA acoustic: default unvalidated refusal, then gated proposal
tall 390 9000
click_at 286 1133 1.5
click_at 65 2142 0.4
click_at 65 2590 0.4
click_at 195 1684 0.5
xdotool key Down; sleep 0.3; xdotool key Return; sleep 0.6
click_at 195 3775 2.5
fullshot 390 mobile-analysis-auto-ta-acoustic-refusal 9000
tall 390 12000
click_at 44 2838 0.4
click_at 44 2884 0.4
click_at 195 3193 0.4
xdotool type --delay 80 "0.1"; sleep 0.4
click_at 195 3775 2.5
fullshot 390 mobile-analysis-auto-ta-acoustic-proposal 12000
stop_app

echo "Captured 16 Analysis screenshots into $OUT"
