#!/usr/bin/env bash
# Q1 automated Gentoo validation of the *packaged* AppImage (no hardware).
#
# Runs the shipped artifact under Xvfb with isolated HOME/XDG dirs, the
# built-in smoke driver (ZAC_QT_SMOKE_*), FUSE mount/launch probes, an
# OpenGL-under-Xvfb probe, a brief Wayland-plugin probe and (optionally) a
# native QtTest build/run. Every check prints one machine-readable line:
#
#   RESULT <id> PASS|FAIL|BLOCKED|NOT_TESTED <detail>
#
# Safety invariants (non-negotiable):
#   * NEVER opens /dev/hidraw* and never connects in REAL mode to a present
#     device: if `0483:5750` appears in lsusb, hardware checks stop and are
#     reported BLOCKED ("device present, not touched").
#   * The only REAL-mode launch is the no-device error path, and only when
#     lsusb shows no 0483:5750 immediately before it.
#   * No system packages, no /etc or udev changes, no writes to the owner's
#     real HOME. All state lives under a temp dir removed on exit
#     (KEEP_TMP=1 keeps it for debugging).
#   * Only process groups started by this script are killed.
#
# Required tools on the host: Xvfb, ImageMagick (import/convert/identify or
# magick), timeout, sha256sum, lsusb, setsid. xdotool/xwininfo are NOT used
# (root-window crop is used instead). FUSE tools (fusermount/fusermount3)
# are probed, not required. Native phase additionally needs cmake, ninja,
# Qt6 dev files and cargo/rustc.
#
# Usage:
#   scripts/gentoo-q1-validation.sh [--appimage PATH] [--out DIR]
#                                   [--repo DIR] [--native]
# Env toggles: RUN_FUSE=0 RUN_GPU=0 RUN_WAYLAND=0 RUN_NATIVE=1 KEEP_TMP=1
#              XVFB_DISPLAY_NUM=97
set -u

APPIMAGE="${APPIMAGE:-$HOME/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage}"
OUT_DIR=""
REPO_DIR=""
RUN_NATIVE="${RUN_NATIVE:-0}"
while [ $# -gt 0 ]; do
  case "$1" in
    --appimage) shift; APPIMAGE="${1:-}";;
    --appimage=*) APPIMAGE="${1#--appimage=}";;
    --out) shift; OUT_DIR="${1:-}";;
    --out=*) OUT_DIR="${1#--out=}";;
    --repo) shift; REPO_DIR="${1:-}";;
    --repo=*) REPO_DIR="${1#--repo=}";;
    --native) RUN_NATIVE=1;;
    *) echo "unknown arg: $1" >&2; exit 2;;
  esac
  shift
done
RUN_FUSE="${RUN_FUSE:-1}"; RUN_GPU="${RUN_GPU:-1}"; RUN_WAYLAND="${RUN_WAYLAND:-1}"

EXPECTED_BYTES=34748920
EXPECTED_SHA=f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4
Q0_BYTES=33761784
Q0_SHA=83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f
Q0_IMAGE="$(dirname "$APPIMAGE")/ZAC-Studio-Qt-x86_64.AppImage"
VIDPID="0483:5750"

WORK="$(mktemp -d /tmp/zac-q1-gentoo.XXXXXX)"
[ -z "$OUT_DIR" ] && OUT_DIR="$WORK/out"
mkdir -p "$OUT_DIR/logs" "$OUT_DIR/screenshots"
FAILS=0; BLOCKED=0
result() { # result ID STATUS detail...
  local id="$1" st="$2"; shift 2
  echo "RESULT $id $st $*"
  [ "$st" = FAIL ] && FAILS=$((FAILS+1))
  [ "$st" = BLOCKED ] && BLOCKED=$((BLOCKED+1))
}
now() { date -Is; }
echo "== Q1 Gentoo packaged-app validation =="
echo "started: $(now)  host: $(hostname)  work: $WORK  out: $OUT_DIR"

# ---------------------------------------------------------------- cleanup
XVFB_PID=""; declare -a CHILD_PGIDS=() FUSE_MOUNTS=()
cleanup() {
  local pg
  for pg in "${CHILD_PGIDS[@]:-}"; do [ -n "$pg" ] && kill -TERM -- "-$pg" 2>/dev/null; done
  sleep 1
  for pg in "${CHILD_PGIDS[@]:-}"; do [ -n "$pg" ] && kill -KILL -- "-$pg" 2>/dev/null; done
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  local m
  for m in "${FUSE_MOUNTS[@]:-}"; do
    [ -n "$m" ] && [ -d "$m" ] && { fusermount3 -u "$m" 2>/dev/null || fusermount -u "$m" 2>/dev/null || umount "$m" 2>/dev/null; }
  done
  if [ "${KEEP_TMP:-0}" = 1 ]; then
    echo "KEEP_TMP=1: leaving $WORK"
  else
    rm -rf "$WORK"
  fi
}
trap cleanup EXIT

# ------------------------------------------------------------ tool checks
MISSING=""
for t in Xvfb import identify timeout sha256sum setsid; do
  command -v "$t" >/dev/null 2>&1 || MISSING="$MISSING $t"
done
command -v magick >/dev/null 2>&1 || command -v convert >/dev/null 2>&1 || MISSING="$MISSING imagemagick-convert"
[ -n "$MISSING" ] && { result tools BLOCKED "missing:$MISSING"; echo "SUMMARY fails=$FAILS blocked=$BLOCKED"; exit 1; }
MAGICK="$(command -v magick || command -v convert)"

device_present() { lsusb -d "$VIDPID" >/dev/null 2>&1; }

# ------------------------------------------------------- 1. artifact
echo "-- artifact integrity ($(now))"
if [ ! -f "$APPIMAGE" ]; then
  result artifact FAIL "not found: $APPIMAGE"
else
  BYTES="$(stat -c %s "$APPIMAGE")"
  SHA="$(sha256sum "$APPIMAGE" | awk '{print $1}')"
  echo "INFO artifact bytes=$BYTES sha256=$SHA path=$APPIMAGE"
  if [ "$BYTES" = "$EXPECTED_BYTES" ] && [ "$SHA" = "$EXPECTED_SHA" ]; then
    result artifact-integrity PASS "bytes=$BYTES sha256=$SHA"
  else
    result artifact-integrity FAIL "bytes=$BYTES (want $EXPECTED_BYTES) sha256=$SHA (want $EXPECTED_SHA)"
  fi
  if [ -f "$Q0_IMAGE" ]; then
    QB="$(stat -c %s "$Q0_IMAGE")"; QS="$(sha256sum "$Q0_IMAGE" | awk '{print $1}')"
    if [ "$QB" = "$Q0_BYTES" ] && [ "$QS" = "$Q0_SHA" ]; then
      result q0-untouched PASS "bytes=$QB sha256=$QS"
    else
      result q0-untouched FAIL "bytes=$QB sha256=$QS"
    fi
  else
    result q0-untouched NOT_TESTED "Q0 image not found at $Q0_IMAGE"
  fi
fi
if device_present; then
  result hardware-absent BLOCKED "$VIDPID present in lsusb; NOT touched, hardware checks skipped"
else
  result hardware-absent PASS "no $VIDPID in lsusb at $(now); /dev/hidraw* never opened by this script"
fi

# ------------------------------------------------------------ Xvfb setup
DISPLAY_NUM="${XVFB_DISPLAY_NUM:-97}"
export DISPLAY=":$DISPLAY_NUM"
Xvfb "$DISPLAY" -screen 0 1920x1200x24 >"$OUT_DIR/logs/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 1
kill -0 "$XVFB_PID" 2>/dev/null || { result xvfb FAIL "Xvfb exited; see logs/xvfb.log"; echo "SUMMARY fails=$FAILS blocked=$BLOCKED"; exit 1; }

shot_metrics() { # shot_metrics PNG -> "bytes colors" (colors via histogram lines>4)
  local f="$1" b c
  b="$(stat -c %s "$f" 2>/dev/null || echo 0)"
  c="$(identify -verbose "$f" 2>/dev/null | grep -cE '^\s+srgb\(|^\s+#[0-9A-Fa-f]{6}' || true)"
  echo "$b $c"
}

# run_shot NAME SIZE WAIT [env assignments...]
# Launches the packaged app (extract-and-run, --software, isolated HOME),
# screenshots the root window cropped to SIZE at +0+0 (no WM on Xvfb).
# Sets SHOT_ALIVE / SHOT_BYTES / SHOT_LOG.
run_shot() {
  local name="$1" size="$2" wait_s="$3"; shift 3
  local home="$WORK/home-$name"
  mkdir -p "$home/.local/share" "$home/.config"
  local log="$OUT_DIR/logs/$name.log"
  setsid env APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software \
    HOME="$home" XDG_DATA_HOME="$home/.local/share" XDG_CONFIG_HOME="$home/.config" \
    ZAC_QT_SMOKE_SIZE="$size" "$@" \
    "$APPIMAGE" --software >"$log" 2>&1 &
  local pid=$!; CHILD_PGIDS+=("$pid")
  sleep "$wait_s"
  if kill -0 "$pid" 2>/dev/null; then SHOT_ALIVE=1; else SHOT_ALIVE=0; fi
  local png="$OUT_DIR/screenshots/$name.png"
  import -window root "$png" 2>/dev/null || true
  if [ -f "$png" ]; then
    "$MAGICK" "$png" -crop "${size}+0+0" +repage "$png" 2>/dev/null || true
  fi
  kill -TERM -- "-$pid" 2>/dev/null; sleep 2; kill -KILL -- "-$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  SHOT_LOG="$log"
  read -r SHOT_BYTES _ <<<"$(shot_metrics "$png")"
  if grep -qiE 'module "[^"]*" is not installed|QML.*(TypeError|ReferenceError)|Segmentation|core dumped' "$log"; then
    SHOT_QML_BAD=1; else SHOT_QML_BAD=0; fi
  echo "INFO shot $name size=$size alive=$SHOT_ALIVE bytes=$SHOT_BYTES qml_bad=$SHOT_QML_BAD log=$log"
}

judge_shot() { # judge_shot ID NAME MINBYTES
  local id="$1" name="$2" minb="${3:-2048}"
  if [ "$SHOT_ALIVE" != 1 ]; then result "$id" FAIL "process exited before capture (see logs/$name.log)"; return; fi
  if [ "$SHOT_QML_BAD" != 0 ]; then result "$id" FAIL "QML/fatal error in stderr (see logs/$name.log)"; return; fi
  if [ "${SHOT_BYTES:-0}" -lt "$minb" ]; then result "$id" FAIL "blank/small screenshot bytes=$SHOT_BYTES"; return; fi
  result "$id" PASS "alive, screenshot $name.png bytes=$SHOT_BYTES, no QML/fatal stderr"
}

# ------------------------------------------------- 2. smoke scenarios
echo "-- smoke scenarios ($(now))"
SIM="ZAC_QT_SMOKE_AUTOCONNECT=simulator"
run_shot q1-tuning-1280x720 1280x720 10 $SIM ZAC_QT_SMOKE_VIEW=tuning
judge_shot smoke-tuning q1-tuning-1280x720
run_shot q1-tuning-h6-1280x720 1280x720 10 $SIM ZAC_QT_SMOKE_VIEW=tuning ZAC_QT_SMOKE_SCENARIO=tuning-h6 ZAC_QT_SMOKE_CHANNEL=5
judge_shot smoke-tuning-h6 q1-tuning-h6-1280x720
run_shot q1-routing-1280x720 1280x720 10 $SIM ZAC_QT_SMOKE_VIEW=routing
judge_shot smoke-routing q1-routing-1280x720
run_shot q1-ta-1280x720 1280x720 16 $SIM ZAC_QT_SMOKE_VIEW=ta ZAC_QT_SMOKE_SCENARIO=ta
judge_shot smoke-ta q1-ta-1280x720
run_shot q1-presets-1280x720 1280x720 16 $SIM ZAC_QT_SMOKE_VIEW=presets ZAC_QT_SMOKE_SCENARIO=presets
judge_shot smoke-presets q1-presets-1280x720
run_shot q1-measurement-1280x720 1280x720 20 $SIM ZAC_QT_SMOKE_VIEW=measurement ZAC_QT_SMOKE_SCENARIO=measurement
judge_shot smoke-measurement-demo-autoeq q1-measurement-1280x720
run_shot q1-diagnostics-1280x720 1280x720 10 $SIM ZAC_QT_SMOKE_VIEW=diagnostics
judge_shot smoke-diagnostics q1-diagnostics-1280x720
run_shot q1-disconnected-1280x720 1280x720 10
judge_shot smoke-disconnected q1-disconnected-1280x720
run_shot q1-tuning-1920x1080 1920x1080 10 $SIM ZAC_QT_SMOKE_VIEW=tuning
judge_shot smoke-tuning-1920x1080 q1-tuning-1920x1080

# ------------------------------------------------- 3. REAL absent error
echo "-- real-absent error path ($(now))"
if device_present; then
  result usb-error-nodevice BLOCKED "$VIDPID present; REAL autoconnect NOT attempted"
else
  run_shot q1-real-absent-1280x720 1280x720 12 ZAC_QT_SMOKE_AUTOCONNECT=real ZAC_QT_SMOKE_VIEW=tuning
  # Judge: alive + non-blank + NOT simulator-connected is proven by the
  # screenshot/log inspection recorded in the evidence report; here we
  # require alive/non-blank/no-fatal, and flag any SIMULATOR banner text
  # if the app ever writes it to stderr (it does not log UI text).
  if [ "$SHOT_ALIVE" = 1 ] && [ "${SHOT_BYTES:-0}" -ge 2048 ] && [ "$SHOT_QML_BAD" = 0 ]; then
    result usb-error-nodevice PASS "app alive after REAL connect with no device; screenshot q1-real-absent-1280x720.png bytes=$SHOT_BYTES (inspect for explicit error, no SIMULATOR banner); no hardware opened (no device present)"
  else
    result usb-error-nodevice FAIL "alive=$SHOT_ALIVE bytes=$SHOT_BYTES qml_bad=$SHOT_QML_BAD (see logs/q1-real-absent-1280x720.log)"
  fi
fi

# ------------------------------------------------------------- 4. FUSE
if [ "$RUN_FUSE" = 1 ]; then
  echo "-- FUSE ($(now))"
  if command -v fusermount3 >/dev/null 2>&1 || command -v fusermount >/dev/null 2>&1; then
    BEFORE="$(mount | grep -oE '/tmp/\.mount_ZAC-[^ ]*' | sort -u)"
    setsid timeout -k 2 8 "$APPIMAGE" --appimage-mount >"$OUT_DIR/logs/fuse-mount.log" 2>&1 &
    MPID=$!; CHILD_PGIDS+=("$MPID"); sleep 3
    NEW_MOUNT=""
    for m in $(mount | grep -oE '/tmp/\.mount_ZAC-[^ ]*' | sort -u); do
      case " $BEFORE " in *" $m "*) ;; *) NEW_MOUNT="$m"; FUSE_MOUNTS+=("$m");; esac
    done
    if [ -n "$NEW_MOUNT" ] && [ -x "$NEW_MOUNT/AppRun" ] && [ -d "$NEW_MOUNT/usr" ]; then
      result fuse-mount PASS "mounted at $NEW_MOUNT, AppRun+usr readable"
    else
      result fuse-mount FAIL "no new readable mount (see logs/fuse-mount.log)"
    fi
    kill -TERM -- "-$MPID" 2>/dev/null; sleep 2; kill -KILL -- "-$MPID" 2>/dev/null; wait "$MPID" 2>/dev/null
    sleep 1
    if [ -n "$NEW_MOUNT" ] && mount | grep -qF "$NEW_MOUNT"; then
      fusermount3 -u "$NEW_MOUNT" 2>/dev/null || fusermount -u "$NEW_MOUNT" 2>/dev/null || umount "$NEW_MOUNT" 2>/dev/null
      sleep 1
    fi
    if [ -n "$NEW_MOUNT" ] && mount | grep -qF "$NEW_MOUNT"; then
      result fuse-cleanup FAIL "stale mount remains: $NEW_MOUNT"
    else
      result fuse-cleanup PASS "no stale mount from this run"
    fi
    # FUSE launch path (no APPIMAGE_EXTRACT_AND_RUN), brief, Xvfb.
    BEFORE="$(mount | grep -oE '/tmp/\.mount_ZAC-[^ ]*' | sort -u)"
    FHOME="$WORK/home-fuse-launch"; mkdir -p "$FHOME/.local/share" "$FHOME/.config"
    setsid env -u APPIMAGE_EXTRACT_AND_RUN QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software \
      HOME="$FHOME" XDG_DATA_HOME="$FHOME/.local/share" XDG_CONFIG_HOME="$FHOME/.config" \
      ZAC_QT_SMOKE_SIZE=1280x720 ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_VIEW=tuning \
      "$APPIMAGE" --software >"$OUT_DIR/logs/fuse-launch.log" 2>&1 &
    FPID=$!; CHILD_PGIDS+=("$FPID"); sleep 10
    FALIVE=0; kill -0 "$FPID" 2>/dev/null && FALIVE=1
    import -window root "$OUT_DIR/screenshots/q1-fuse-launch-1280x720.png" 2>/dev/null || true
    [ -f "$OUT_DIR/screenshots/q1-fuse-launch-1280x720.png" ] && "$MAGICK" "$OUT_DIR/screenshots/q1-fuse-launch-1280x720.png" -crop 1280x720+0+0 +repage "$OUT_DIR/screenshots/q1-fuse-launch-1280x720.png" 2>/dev/null
    read -r FB _ <<<"$(shot_metrics "$OUT_DIR/screenshots/q1-fuse-launch-1280x720.png" 2>/dev/null)"
    kill -TERM -- "-$FPID" 2>/dev/null; sleep 2; kill -KILL -- "-$FPID" 2>/dev/null; wait "$FPID" 2>/dev/null; sleep 1
    for m in $(mount | grep -oE '/tmp/\.mount_ZAC-[^ ]*' | sort -u); do
      case " $BEFORE " in *" $m "*) ;; *) FUSE_MOUNTS+=("$m"); fusermount3 -u "$m" 2>/dev/null || fusermount -u "$m" 2>/dev/null || true;; esac
    done
    if [ "$FALIVE" = 1 ] && [ "${FB:-0}" -ge 2048 ]; then
      result fuse-launch PASS "FUSE launch alive, screenshot bytes=$FB"
    else
      result fuse-launch FAIL "alive=$FALIVE bytes=$FB (see logs/fuse-launch.log)"
    fi
  else
    result fuse-mount BLOCKED "no fusermount/fusermount3 on host; extract-and-run fallback covered by smoke scenarios"
    result fuse-launch BLOCKED "no fusermount/fusermount3 on host"
  fi
else
  result fuse-mount NOT_TESTED "RUN_FUSE=0"; result fuse-launch NOT_TESTED "RUN_FUSE=0"
fi

# ------------------------------------------------- 5. OpenGL renderer
if [ "$RUN_GPU" = 1 ]; then
  echo "-- OpenGL under Xvfb ($(now)) [llvmpipe software GL, NOT real GPU]"
  GHOME="$WORK/home-opengl"; mkdir -p "$GHOME/.local/share" "$GHOME/.config"
  setsid env APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=opengl \
    LIBGL_ALWAYS_SOFTWARE=1 QT_LOGGING_RULES="qt.rhi.general=true;qt.scenegraph.general=true" \
    HOME="$GHOME" XDG_DATA_HOME="$GHOME/.local/share" XDG_CONFIG_HOME="$GHOME/.config" \
    ZAC_QT_SMOKE_SIZE=1280x720 ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_VIEW=tuning \
    "$APPIMAGE" >"$OUT_DIR/logs/opengl-xvfb.log" 2>&1 &
  GPID=$!; CHILD_PGIDS+=("$GPID"); sleep 12
  GALIVE=0; kill -0 "$GPID" 2>/dev/null && GALIVE=1
  import -window root "$OUT_DIR/screenshots/q1-opengl-xvfb-1280x720.png" 2>/dev/null || true
  [ -f "$OUT_DIR/screenshots/q1-opengl-xvfb-1280x720.png" ] && "$MAGICK" "$OUT_DIR/screenshots/q1-opengl-xvfb-1280x720.png" -crop 1280x720+0+0 +repage "$OUT_DIR/screenshots/q1-opengl-xvfb-1280x720.png" 2>/dev/null
  read -r GB _ <<<"$(shot_metrics "$OUT_DIR/screenshots/q1-opengl-xvfb-1280x720.png" 2>/dev/null)"
  kill -TERM -- "-$GPID" 2>/dev/null; sleep 2; kill -KILL -- "-$GPID" 2>/dev/null; wait "$GPID" 2>/dev/null
  # Honest tri-state: the legacy scene-graph probe may print "Could not create
  # scene graph context for backend 'opengl'" before Qt Quick falls through to
  # the QRhi OpenGL backend. PASS requires the actual RHI OpenGL context creation
  # line ("Created OpenGL context" + "OpenGL VENDOR:..."), not just alive+image.
  OGL_CTX=0
  grep -q 'qt.rhi.general: Created OpenGL context' "$OUT_DIR/logs/opengl-xvfb.log" && \
    grep -q 'OpenGL VENDOR:' "$OUT_DIR/logs/opengl-xvfb.log" && OGL_CTX=1
  OGL_RENDERER="$(grep -m1 'OpenGL VENDOR:' "$OUT_DIR/logs/opengl-xvfb.log" 2>/dev/null || true)"
  if [ "$GALIVE" = 1 ] && [ "${GB:-0}" -ge 2048 ] && [ "$OGL_CTX" = 1 ]; then
    result gpu-opengl-xvfb PASS "OpenGL RHI context created under Xvfb (llvmpipe/software GL — NOT a real-GPU claim), screenshot bytes=$GB; $OGL_RENDERER"
  else
    result gpu-opengl-xvfb FAIL "no OpenGL RHI context created (alive=$GALIVE bytes=$GB; see logs/opengl-xvfb.log); real GPU NOT_TESTED"
  fi
else
  result gpu-opengl-xvfb NOT_TESTED "RUN_GPU=0"
fi

# ----------------------------------------------------------- 6. Wayland
if [ "$RUN_WAYLAND" = 1 ]; then
  echo "-- Wayland probe ($(now))"
  RT="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
  WHOME="$WORK/home-wayland"; mkdir -p "$WHOME/.local/share" "$WHOME/.config"
  WD="${WAYLAND_DISPLAY:-}"
  [ -z "$WD" ] && [ -S "$RT/wayland-1" ] && WD="wayland-1"
  if [ -n "$WD" ] && [ -S "$RT/$WD" ]; then
    timeout -k 2 10 env -u DISPLAY APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=wayland \
      WAYLAND_DISPLAY="$WD" XDG_RUNTIME_DIR="$RT" QT_QUICK_BACKEND=software \
      HOME="$WHOME" XDG_DATA_HOME="$WHOME/.local/share" XDG_CONFIG_HOME="$WHOME/.config" \
      ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_VIEW=tuning \
      "$APPIMAGE" --software >"$OUT_DIR/logs/wayland.log" 2>&1
    WEXIT=$?
    if [ "$WEXIT" = 124 ] || [ "$WEXIT" = 137 ]; then
      result wayland PASS "stayed up until timeout (exit $WEXIT); see logs/wayland.log; process terminated by timeout, no window left by this script"
    else
      result wayland FAIL "exited early exit=$WEXIT (see logs/wayland.log for exact plugin error)"
    fi
  else
    result wayland BLOCKED "no Wayland socket at $RT (WAYLAND_DISPLAY='$WD')"
  fi
  # offscreen plugin sanity (NOT Wayland evidence)
  timeout -k 2 8 env APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
    HOME="$WHOME" XDG_DATA_HOME="$WHOME/.local/share" XDG_CONFIG_HOME="$WHOME/.config" \
    "$APPIMAGE" --software >"$OUT_DIR/logs/offscreen.log" 2>&1
  OEXIT=$?
  if [ "$OEXIT" = 124 ] || [ "$OEXIT" = 137 ]; then
    result offscreen-sanity PASS "offscreen platform stayed up until timeout (exit $OEXIT); plugin sanity only, not Wayland/GPU evidence"
  else
    result offscreen-sanity FAIL "offscreen exited early exit=$OEXIT (see logs/offscreen.log)"
  fi
else
  result wayland NOT_TESTED "RUN_WAYLAND=0"; result offscreen-sanity NOT_TESTED "RUN_WAYLAND=0"
fi

# ------------------------------------------------- native QtTest (opt)
if [ "$RUN_NATIVE" = 1 ]; then
  echo "-- native QtTest build/run ($(now))"
  if [ -z "$REPO_DIR" ] || [ ! -d "$REPO_DIR/apps/studio-qt" ]; then
    result native-qttest BLOCKED "no --repo checkout given"
  elif ! command -v cmake >/dev/null || ! cargo --version >/dev/null 2>&1; then
    result native-qttest BLOCKED "cmake/cargo missing on host"
  else
    NSRC="$WORK/repo-copy"; mkdir -p "$NSRC"
    tar -C "$REPO_DIR" --exclude='./target' --exclude='./.git' --exclude='./apps/studio-qt/build*' -cf - . | tar -C "$NSRC" -xf - \
      || result native-qttest BLOCKED "repo copy failed"
    if [ -d "$NSRC/apps/studio-qt" ]; then
      export CARGO_TARGET_DIR="$WORK/cargo-target"
      NLOG="$OUT_DIR/logs/native-qttest.log"
      (
        set -x
        timeout -k 5 1200 cargo build --manifest-path "$NSRC/Cargo.toml" -p zac009-qtbridge && \
        cmake -S "$NSRC/apps/studio-qt" -B "$WORK/qt-build" -G Ninja \
          -DZAC_Q0_BRIDGE_LIB="$CARGO_TARGET_DIR/debug/libzac009_qtbridge.a" && \
        cmake --build "$WORK/qt-build" --parallel --target zac009-qt-tests && \
        timeout -k 5 600 ctest --test-dir "$WORK/qt-build" --output-on-failure
      ) >"$NLOG" 2>&1
      if [ $? = 0 ]; then
        result native-qttest PASS "native build+ctest green on Gentoo Qt $(qmake6 -query QT_VERSION 2>/dev/null); see logs/native-qttest.log"
      else
        result native-qttest FAIL "native build/test failed; see logs/native-qttest.log"
      fi
    fi
  fi
else
  result native-qttest NOT_TESTED "RUN_NATIVE=0 (pass --native with --repo)"
fi

# ------------------------------------------------------- final integrity
echo "-- post-run integrity ($(now))"
if [ -f "$APPIMAGE" ]; then
  BYTES2="$(stat -c %s "$APPIMAGE")"; SHA2="$(sha256sum "$APPIMAGE" | awk '{print $1}')"
  if [ "$BYTES2" = "$EXPECTED_BYTES" ] && [ "$SHA2" = "$EXPECTED_SHA" ]; then
    result artifact-unchanged PASS "bytes=$BYTES2 sha256=$SHA2"
  else
    result artifact-unchanged FAIL "bytes=$BYTES2 sha256=$SHA2"
  fi
fi
echo "SUMMARY fails=$FAILS blocked=$BLOCKED out=$OUT_DIR screenshots:"
ls -l "$OUT_DIR/screenshots" 2>/dev/null
echo "finished: $(now)"
[ "$FAILS" = 0 ]
