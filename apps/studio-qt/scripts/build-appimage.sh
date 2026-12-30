#!/usr/bin/env bash
# Build ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage (Q1-05 RC; Q0-03 name preserved
# via env override). Re-runnable, pinned tools, no signing, no publication,
# no downloads at packaging time beyond the already-cached pinned
# linuxdeploy tools (SHA-verified below).
#
# Usage: scripts/build-appimage.sh [output-dir]
#   output-dir default: <repo>/apps/studio-qt/dist
# Produces: $OUTPUT_DIR/$APPIMAGE_NAME (+ .sha256)
#   APPIMAGE_NAME default: ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage
#   (set APPIMAGE_NAME=ZAC-Studio-Qt-x86_64.AppImage to reproduce the Q0 name)
#
# Proven baseline (Q0-03 / Q1-05): Debian 12 bookworm container, Qt 6.4.2.
#   docker exec q0-bookworm bash -lc 'export HOME=/home/xdien \
#     CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm \
#     PATH=/usr/local/cargo/bin:$PATH; cd /src && \
#     bash apps/studio-qt/scripts/build-appimage.sh /src/apps/studio-qt/dist-q1'
# NOTE (Q1-05): Main.qml also imports QtQuick.Dialogs; the bookworm package
# qml6-module-qtquick-dialogs must be installed or the packaged app fails
# with 'module "QtQuick.Dialogs" is not installed'. Extend the apt line in
# docs/architecture/q0-03-appimage-package.md / q1-05-release-report.md.
#
# Tools (pinned, SHA-256 verified when present in cache):
#   linuxdeploy            07333c6  ~/.cache/tauri/linuxdeploy-07333c6-x86_64/
#   linuxdeploy-plugin-qt  9b9fca1  ~/.cache/q0-tools/
#   linuxdeploy-plugin-appimage (tauri cache)
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
QT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$QT_DIR/../.." && pwd)"
OUT_DIR="${1:-$QT_DIR/dist}"
APPDIR="${APPDIR:-/tmp/zac-qt-appdir}"
WORK="${WORK:-/tmp/zac-qt-package}"
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/q0-cargo-release}"
export CARGO_TARGET_DIR
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"
LINUXDEPLOY="${LINUXDEPLOY:-$HOME/.cache/tauri/linuxdeploy-07333c6-x86_64/linuxdeploy-07333c6-x86_64.AppImage}"
PLUGIN_QT="${PLUGIN_QT:-$HOME/.cache/q0-tools/linuxdeploy-plugin-qt-x86_64.AppImage}"
PLUGIN_APPIMAGE="${PLUGIN_APPIMAGE:-$HOME/.cache/tauri/linuxdeploy-plugin-appimage-x86_64/linuxdeploy-plugin-appimage.AppImage}"
export APPIMAGE_EXTRACT_AND_RUN=1
export ARCH=x86_64
APPIMAGE_NAME="${APPIMAGE_NAME:-ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage}"
export APPIMAGE_NAME

check_sha() { # file expected
  local f="$1" exp="$2"
  [ -f "$f" ] || { echo "MISSING pinned tool: $f" >&2; exit 1; }
  local got; got="$(sha256sum "$f" | awk '{print $1}')"
  [ "$got" = "$exp" ] || { echo "SHA mismatch for $f: got $got want $exp" >&2; exit 1; }
  echo "pinned OK: $f $got"
}
check_sha "$PLUGIN_QT" "cfc1055b2b9dbc08412b579f20990b7b41a17b61beaa5847dc9477c96c9e9617"
check_sha "$LINUXDEPLOY" "36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62"
check_sha "$PLUGIN_APPIMAGE" "31e9f25d8f6169cd27cf443facf36232f95a47dd890b007adcda375cacc1b098"

mkdir -p "$OUT_DIR" "$WORK"
echo "== pinned tool versions =="
"$LINUXDEPLOY" --version 2>&1 | head -2 || true
"$PLUGIN_QT" --plugin-version 2>&1 | head -2 || true
qmake6 -query QT_VERSION

echo "== Rust bridge (Release) =="
"$CARGO" build --manifest-path "$REPO_ROOT/Cargo.toml" -p zac009-qtbridge --release --offline
echo "== Qt app (Release) =="
BUILD_DIR="${BUILD_DIR:-$QT_DIR/build-release}"
cmake -S "$QT_DIR" -B "$BUILD_DIR" -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DZAC_Q0_BRIDGE_LIB="$CARGO_TARGET_DIR/release/libzac009_qtbridge.a"
cmake --build "$BUILD_DIR" --parallel

echo "== assemble AppDir =="
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/applications"
cp "$BUILD_DIR/ZAC-Studio-Qt" "$APPDIR/usr/bin/ZAC-Studio-Qt"
chmod +x "$APPDIR/usr/bin/ZAC-Studio-Qt"
cp "$QT_DIR/packaging/zac-studio.desktop" "$APPDIR/zac-studio.desktop"
cp "$QT_DIR/packaging/zac-studio.desktop" "$APPDIR/usr/share/applications/zac-studio.desktop"
cp "$QT_DIR/packaging/zac-studio.png" "$APPDIR/zac-studio.png"
cp "$QT_DIR/packaging/zac-studio.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/zac-studio.png"
mkdir -p "$APPDIR/usr/plugins/platforms"
# linuxdeploy-plugin-qt deploys only libqxcb.so (the platform it detects);
# offscreen/minimal are required for headless QA (QT_QPA_PLATFORM=offscreen).
# Copy them from the pinned build-host Qt (same version as the bundled libs);
# linuxdeploy leaves pre-existing files in place and fixes libs/RPATH below.
for plug in libqoffscreen.so libqminimal.so; do
  src="/usr/lib/x86_64-linux-gnu/qt6/plugins/platforms/$plug"
  [ -f "$src" ] && cp "$src" "$APPDIR/usr/plugins/platforms/$plug" || echo "WARN: $plug not present on build host"
done
cp "$QT_DIR/packaging/AppRun" "$APPDIR/AppRun"
# linuxdeploy-plugin-qt runs qmlimportscanner over on-disk .qml files in the
# AppDir. The app embeds Main.qml via qrc (qrc:/qml/Main.qml), so a build-time
# copy of the QML sources must be present or no QML modules get deployed
# (verified: without this, AppDir usr/qml is empty and the packaged app
# cannot load QtQuick.Controls). The copy is also retained in the bundle as
# inspectable source; the binary itself loads the embedded qrc resource.
mkdir -p "$APPDIR/usr/share/zac-studio/qml"
cp "$QT_DIR/qml/Main.qml" "$APPDIR/usr/share/zac-studio/qml/Main.qml"
chmod +x "$APPDIR/AppRun"
# Third-party notices (Qt LGPL-3.0; see docs/architecture/q0-03-appimage-package.md)
mkdir -p "$APPDIR/usr/share/licenses/zac-studio-qt"
cp /usr/share/common-licenses/LGPL-3 "$APPDIR/usr/share/licenses/zac-studio-qt/Qt-LGPL-3.0.txt" 2>/dev/null || true
cp /usr/share/common-licenses/GPL-3 "$APPDIR/usr/share/licenses/zac-studio-qt/Qt-GPL-3.0.txt" 2>/dev/null || true
for f in /usr/share/doc/libqt6core6t64/copyright /usr/share/doc/libqt6core6/copyright /usr/share/doc/libqt6gui6/copyright /usr/share/doc/libqt6qml6/copyright /usr/share/doc/libqt6quick6/copyright; do
  [ -f "$f" ] && cp "$f" "$APPDIR/usr/share/licenses/zac-studio-qt/$(basename "$(dirname "$f")")-copyright.txt" || true
done
QT_VER="$(qmake6 -query QT_VERSION 2>/dev/null || echo unknown)"
printf 'ZAC Studio (Qt/QML, Q1) bundles Qt %s libraries under the LGPL-3.0 (see Qt-LGPL-3.0.txt) with GPLv3 text also included. linuxdeploy/linuxdeploy-plugin-qt/linuxdeploy-plugin-appimage tooling is build-time only and is not redistributed in this AppImage. Owner legal review of project licensing is pending; no public license decision is made by this packaging.\n' "$QT_VER" > "$APPDIR/usr/share/licenses/zac-studio-qt/NOTICE.txt"

echo "== linuxdeploy + Qt plugin =="
export QMAKE=/usr/bin/qmake6
# linuxdeploy discovers plugins by name on PATH (linuxdeploy-plugin-<name>).
PLUGIN_BIN="$WORK/bin"; mkdir -p "$PLUGIN_BIN"
ln -sf "$PLUGIN_QT" "$PLUGIN_BIN/linuxdeploy-plugin-qt"
ln -sf "$PLUGIN_APPIMAGE" "$PLUGIN_BIN/linuxdeploy-plugin-appimage"
export PATH="$PLUGIN_BIN:$PATH"
# Exclude host GPU-driver stacks; GL/EGL system libs are host-provided.
EXCLUDES="libGL.so* libGLX.so* libEGL.so* libGLESv2.so* libGLESv1_CM.so* libdrm.so* libxcb.so* libX11.so* libXext.so* libXau.so* libXdmcp.so*"
EXCL_ARGS=""; for p in $EXCLUDES; do EXCL_ARGS="$EXCL_ARGS --exclude-library=$p"; done
# Deploy with Qt plugin: QML modules used are QtQuick/QtQuick.Controls/
# QtQuick.Layouts (+ transitive QtQml/models/workerscript/Templates/Window).
mkdir -p "$OUT_DIR"
(cd "$OUT_DIR" && ARCH=x86_64 "$LINUXDEPLOY" --appdir="$APPDIR" --executable="$APPDIR/usr/bin/ZAC-Studio-Qt" \
  --desktop-file="$APPDIR/zac-studio.desktop" \
  --plugin=qt $EXCL_ARGS --output=appimage) 2>&1 | tee "$WORK/linuxdeploy.log" || true

echo "== locate AppImage =="
# appimagetool names the output after the desktop Name= (spaces -> _):
# ZAC_Studio_Qt-x86_64.AppImage. Normalise to the required deliverable name.
APPIMG="$(find "$OUT_DIR" -maxdepth 1 -name '*.AppImage' -newermt '-30 minutes' 2>/dev/null | head -1)"
[ -n "$APPIMG" ] || APPIMG="$(find "$OUT_DIR" -maxdepth 1 -name '*.AppImage' -printf '%T@ %p\n' 2>/dev/null | sort -rn | head -1 | awk '{print $2}')"
[ -n "$APPIMG" ] || APPIMG="$(find "$PWD" -maxdepth 1 -name '*.AppImage' 2>/dev/null | head -1)"
echo "found: ${APPIMG:-none}"
if [ -n "$APPIMG" ]; then
  cp "$APPIMG" "$OUT_DIR/$APPIMAGE_NAME"
  rm -f "$APPIMG"
  (cd "$OUT_DIR" && sha256sum "$APPIMAGE_NAME" > "$APPIMAGE_NAME.sha256")
  ls -lh "$OUT_DIR/$APPIMAGE_NAME"
  sha256sum "$OUT_DIR/$APPIMAGE_NAME"
else
  echo "AppImage step did not produce output in this run; see $WORK/linuxdeploy.log" >&2
  echo "AppDir retained at $APPDIR for manual plugin-appimage invocation." >&2
  exit 1
fi
