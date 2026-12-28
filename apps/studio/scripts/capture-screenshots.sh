#!/usr/bin/env bash
# Reproducible main-screen screenshot capture for ZAC Studio (simulator-only).
#
# Prerequisites: built debug binary, Xvfb, xdotool, ImageMagick `import`,
# python3 + Pillow. Runs entirely against isolated /tmp dirs; no hardware,
# HID, USB, UART, device-node or network access is used.
#
# Usage:
#   ZAC_STUDIO_BIN=/tmp/zac-studio-target/debug/zac-studio \
#     scripts/capture-screenshots.sh /tmp/zac-studio-capture-out
#
# Captures the 8 main screens at desktop (1280 px) and mobile (390 px) widths,
# plus desktop Diagnostics with trace/export/channel read. Offline Analysis
# screenshots (desktop + mobile) are captured by the companion
# scripts/capture-analysis-screenshots.sh. Dynamic interaction states (plan id
# confirmation, apply/verify/restore, persisted preset restart, error states)
# are operator-driven per screenshots/README.md.
set -euo pipefail

BIN="${ZAC_STUDIO_BIN:-/tmp/zac-studio-target/debug/zac-studio}"
OUT="${1:-/tmp/zac-studio-capture-out}"
DISPLAY_NUM="${ZAC_CAPTURE_DISPLAY:-:97}"
WID=""

if [ ! -x "$BIN" ]; then
  echo "Missing debug binary: $BIN" >&2
  echo "Build with: CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol" >&2
  exit 1
fi
for tool in Xvfb xdotool import python3; do
  command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done
python3 - <<'PY' >/dev/null
import PIL  # noqa: F401
PY

WORK="$(mktemp -d /tmp/zac-studio-capture.XXXXXX)"
mkdir -p "$OUT" "$WORK/home" "$WORK/data" "$WORK/config" "$WORK/cache" "$WORK/presets"
XVFB_PID=""
APP_PID=""
cleanup() {
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null || true
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null || true
  if [ "${KEEP_WORK:-0}" = "1" ]; then
    echo "Kept isolated work dir: $WORK"
  else
    rm -rf "$WORK"
  fi
}
trap cleanup EXIT

Xvfb "$DISPLAY_NUM" -screen 0 1400x30000x24 >"$WORK/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 1
export DISPLAY="$DISPLAY_NUM"
(
  cd "$WORK"
  HOME="$WORK/home" \
  XDG_DATA_HOME="$WORK/data" \
  XDG_CONFIG_HOME="$WORK/config" \
  XDG_CACHE_HOME="$WORK/cache" \
  ZAC_STUDIO_PRESET_DIR="$WORK/presets" \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 \
  LIBGL_ALWAYS_SOFTWARE=1 \
  "$BIN" >"$WORK/app.log" 2>&1
) &
APP_PID=$!

for _ in $(seq 1 50); do
  WID="$(xdotool search --name "ZAC Studio" 2>/dev/null | head -1 || true)"
  [ -n "$WID" ] && break
  sleep 0.2
done
if [ -z "$WID" ]; then
  echo "App window did not appear; see $WORK/app.log" >&2
  cat "$WORK/app.log" >&2 || true
  exit 1
fi
sleep 3

wheel_up() {
  xdotool mousemove 700 400 2>/dev/null || true
  for _ in $(seq 1 80); do xdotool click 4; done
  sleep 0.3
}

shot() {
  local width="$1" name="$2" init_h="$3"
  xdotool windowsize "$WID" "$width" "$init_h"
  sleep 1.0
  xdotool mousemove $((width / 2)) 300
  for _ in $(seq 1 100); do xdotool click 4; done
  sleep 0.4
  import -window "$WID" "$WORK/_scan-$name.png"
  local newh
  newh="$(python3 - "$WORK/_scan-$name.png" "$width" <<'PY'
import sys
from PIL import Image
import numpy as np
im = np.array(Image.open(sys.argv[1]).convert("RGB"))
width = int(sys.argv[2])
# Desktop captures have a sticky sidebar note at the window bottom; scan only
# the main content column so page height detection is not fooled by it.
main = im[:, 280:, :] if width >= 800 else im
bright = (main.max(axis=2) > 110).any(axis=1)
rows = np.where(bright)[0]
last = int(rows.max()) if len(rows) else 0
h = int(((last + 90 + 49) // 50) * 50)
print(max(900, min(h, 29500)))
PY
)"
  if [ "$newh" -ge "$((init_h - 10))" ]; then
    xdotool windowsize "$WID" "$width" 29500
    sleep 1.0
    xdotool mousemove $((width / 2)) 300
    for _ in $(seq 1 100); do xdotool click 4; done
    sleep 0.3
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
print(max(int(((last + 90 + 49) // 50) * 50), 900))
PY
)"
  fi
  xdotool windowsize "$WID" "$width" "$newh"
  sleep 0.8
  xdotool mousemove $((width / 2)) 300
  for _ in $(seq 1 40); do xdotool click 4; done
  sleep 0.3
  import -window "$WID" "$OUT/$name.png"
  rm -f "$WORK/_scan-$name.png"
  echo "$name: ${width}x${newh}"
}

click_at() {
  xdotool mousemove "$1" "$2"
  sleep 0.25
  xdotool click 1
}

# ---------- Desktop (1280 px) ----------
xdotool windowsize "$WID" 1280 840
sleep 0.6
shot 1280 desktop-connection 4000

click_at 120 184; sleep 2.5; shot 1280 desktop-overview 12000
click_at 120 230; sleep 3;   shot 1280 desktop-mixer 4000
click_at 120 276; sleep 3;   shot 1280 desktop-peq 5000
click_at 120 322; sleep 3;   shot 1280 desktop-crossover 3500
click_at 120 368; sleep 3;   shot 1280 desktop-time-alignment 5000

click_at 120 460; sleep 3.5
xdotool windowsize "$WID" 1280 8000
sleep 1.0
wheel_up
# Read channel H1, then generate sanitized export (verified against fresh layout).
click_at 497 3661; sleep 2.5
click_at 603 3376; sleep 2.5
shot 1280 desktop-diagnostics 8000

click_at 120 414; sleep 3; shot 1280 desktop-presets-library 4000

# ---------- Mobile (390 px) ----------
# Presets is active here, so the header wraps three rows and nav shifts +34 px.
xdotool windowsize "$WID" 390 844
sleep 0.8
wheel_up
click_at 92 194; sleep 1.2   # Connection (Presets-active nav layout)
wheel_up
shot 390 mobile-connection 6000

click_at 275 160; sleep 3; shot 390 mobile-overview 26000
click_at 52 211;  sleep 3; shot 390 mobile-mixer 6000
click_at 188 211; sleep 3; shot 390 mobile-peq 7500
click_at 65 261;  sleep 3; shot 390 mobile-crossover 5000
click_at 265 261; sleep 3; shot 390 mobile-time-alignment 9000
click_at 264 311; sleep 4; shot 390 mobile-diagnostics 10000
click_at 67 311;  sleep 3; shot 390 mobile-presets-library 6000

echo "Captured into $OUT"
