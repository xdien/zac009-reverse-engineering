# Q1-05 — ZAC Studio Qt Q1 RC AppImage package report

> **Q1-12 supersession (2026-12-30):** the artifact was rebuilt after the
> Q1-12 QML→Rust argument fixes (preset Rename `new_name`, `preset_compare`
> reserved `"snapshot"`/`"draft"` references, DEMO/Delete double-send;
> see `q1-12-ui-arg-fixes.md`). The CURRENT Q1 artifact is
> **34,748,920 bytes, SHA-256 `f72109cb0dbfe790d51424ed7fe3e6571f47c29ecdc108a798838dfe1fa81bf4`** (same filename; delivered copy
> replaced in `/home/xdien/Downloads/zac-studio-0.1.0/`). It supersedes the
> Q1-09 artifact (34,744,824 B, `4484f2a4e3264e2e3776046a2df304f8f75c31e19354d0790c8a05e735f10cd3`),
> which superseded the
> Q1-07 artifact (34,744,824 B, `d0c291289d981a14c8218b1ce29c7d0e53c59c41606f88b456a4a90aa9b5c8d9`).
> The historical Q1-05 numbers (34,740,728 B, `d9ce6f178fb742e170ceca89fb4b911d68ba3d9cbbb0c6cd025337983dd6be95`) are retained in the body for
> provenance and must not be used for verification. Build baseline:
> `q0-bookworm` container image `sha256:1dc2982f…b4bd2`
> (`rust:1.88-bookworm`), cargo/rustc 1.101.0, Qt 6.4.2, GLIBC max 2.35;
> reproducibility is behavioral, not byte-identical (Q1-07 L6;
> `rust-toolchain.toml` stays `channel = "stable"` by design — host cargo
> is 1.100.1). Screenshot coverage note (Q1-07 L7): the six workspaces are
> captured at both 1280×720 and 1920×1080, but disconnected / mock-real /
> tuning-h6 exist **only at 1280×720**. Wayland (Q1-07 L10): no Wayland
> platform plugin is bundled (xcb/offscreen/minimal only) — Wayland hosts
> run via XWayland. Independent re-review of Q1-09 is **pending**; no PASS
> is claimed here.

Baseline branch: `feature/qt-qml-frontend` from `aae278c` (Q0 accepted +
Q1-01..03d). Artifact: **`ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`** —
**34,740,728 bytes (33.13 MiB)**, SHA-256
`d9ce6f178fb742e170ceca89fb4b911d68ba3d9cbbb0c6cd025337983dd6be95`.
Delivered private test copy:
`/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`
(+ `.sha256`). Not committed, not published, no tag, no signing.
**Independent Q1 review is pending** — this report does not claim an
independent-review PASS. Q1-OFFLINE is for the reviewer/supervisor to
declare; Q1-OWNER is `PENDING_OWNER`.

## Preserved Q0 rollback artifact (verified untouched)

- Original: `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-x86_64.AppImage`
  — 33,761,784 B, SHA-256
  `83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`
  (re-verified unchanged at Q1 packaging time).
- Rollback-named copy made in the same directory (byte-identical):
  `ZAC-Studio-Qt-Q0.1.0-x86_64.AppImage` (+ `.sha256`), same SHA-256.
- The Q1 deliverable uses a **new filename** and never overwrites the Q0
  name. Rollback = launch the Q0 copy; no migration of user data is
  involved (preset stores are versioned directories, see below).

## Build baseline and ABI

Built in the existing Debian 12 bookworm container `q0-bookworm`
(`rust:1.88-bookworm` image) with **Qt 6.4.2** packages, rustup-installed
toolchain **cargo 1.101.0**, CMake 3.25.1 / Ninja 1.11.1 (Debian packages).
(Q1-07 L6: `rust-toolchain.toml` declares only `channel = "stable"` — this
container narrative is not a repo pin; image digest `sha256:1dc2982f…b4bd2`
above + the recorded commands are the reproducibility baseline, and
rebuilds reproduce behavior, not identical bytes.)
The host `apps/studio-qt/build-release` (Ubuntu/Qt 6.10.2) was moved aside
(`build-release-host-backup-pre-q1-05`, git-ignored) so the container used a
fresh `build-release` dir; container cargo target
`/tmp/q1-cargo-bookworm`.

- **Qt 6.4.2 compilation: clean on first attempt — no source compatibility
  fix was needed.** (Only packaging fixes below.)
- Measured on the extracted artifact:
  - Highest `GLIBC_*` symbol required by any bundled binary/library:
    **GLIBC_2.35** (same as Q0).
  - `ldd` on the extracted executable with AppDir-first `LD_LIBRARY_PATH`:
    zero missing libraries; all `libQt6*` resolve to bundled `usr/lib`
    (no host-Qt leak).
  - Host-provided (not bundled): glibc/loader, X11/Wayland session,
    GL/EGL/XCB/X11 libs, GPU drivers, D-Bus, fontconfig/system fonts,
    kernel FUSE. Qt6 libs/plugins/QML modules and Qt dependency libs are
    bundled under `usr/lib` / `usr/plugins` / `usr/qml`.
  - Not a claim of universal Gentoo compatibility; a musl host is not
    supported by this glibc AppImage. Owner must run the Gentoo acceptance
    (`docs/q1-gentoo-acceptance.md`).

### Packaging fixes made for Q1 (minimal, packaging-only)

No Rust business-logic or QML behaviour change. Three defects found while
packaging/smoking the first build:

1. **Missing `QtQuick.Dialogs` module (real defect, fixed):** `Main.qml`
   imports `QtQuick.Dialogs`, but the Q0 bookworm recipe never installed
   `qml6-module-qtquick-dialogs`, so the first Q1 AppImage failed at launch
   with `module "QtQuick.Dialogs" is not installed` (blank/no window under
   Xvfb). Fix: install that one package in the container and rebuild.
   Host builds were unaffected (module present on the dev host), which is
   why dev screenshots existed but the packaged app did not launch.
2. **Stale-artifact selection in `build-appimage.sh`:** when re-running into
   a non-empty output dir, `find … | head -1` could pick the previous
   `ZAC_Studio_Qt-x86_64.AppImage`. The script now prefers an AppImage
   produced in the last 30 minutes (falling back to newest mtime).
3. **Screenshot window picker:** `win_id()` could select a 1×1 Qt helper
   window (its title also mentions “ZAC Studio”); it now requires a
   plausible app-window size (≥640×360) before the area sort. A few
   remaining packaged captures were taken one-per-clean-Xvfb (see smoke
   notes) — same window, same app, individually verified non-blank.

Also updated (metadata only): CMake project version `0.1.0 → 1.0.0`;
desktop `GenericName`/`Comment` now “Q1 RC”; `build-appimage.sh` default
output name `ZAC-Studio-Qt-x86_64.AppImage` →
`ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` (override with
`APPIMAGE_NAME=ZAC-Studio-Qt-x86_64.AppImage` to reproduce the Q0 name);
bundle `NOTICE.txt` now reports the actual bundled Qt version (6.4.2)
instead of a hard-coded host version; `apps/studio-qt/dist-q1/` added to
`.gitignore`. `screenshot-smoke-q1.sh` gained the `APPIMAGE` /
`APPIMAGE_ARGS` overrides described below.

## Exact reproduce commands

```bash
# container (kept across Q0/Q1; recreate per q0-03 recipe if gone):
docker run -d --name q0-bookworm \
  -v /home/xdien/workspaces/zac-studio-worktrees/qt-qml:/src \
  -v /home/xdien/.cache:/home/xdien/.cache -w /src rust:1.88-bookworm sleep infinity
docker exec q0-bookworm bash -lc 'apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  qt6-base-dev qt6-declarative-dev qt6-declarative-dev-tools \
  qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts \
  qml6-module-qtquick-window qml6-module-qtquick-templates qml6-module-qtquick-shapes \
  qml6-module-qtqml-workerscript qml6-module-qtqml-models qt6-qpa-plugins libqt6svg6 \
  qml6-module-qtquick-dialogs \
  cmake ninja-build patchelf file libgl1-mesa-dev libxkbcommon-dev'
# NOTE: qml6-module-qtquick-dialogs is the Q1-05 addition (defect 1 above).

docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && cargo fetch'
docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && bash apps/studio-qt/scripts/build-appimage.sh /src/apps/studio-qt/dist-q1'
# -> apps/studio-qt/dist-q1/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage (+ .sha256)
```

Pinned linuxdeploy tools (SHA-256 verified by the script):
- linuxdeploy `1-alpha` git `07333c6`, SHA-256 `36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62`
- linuxdeploy-plugin-qt `1-alpha` git `9b9fca1`, SHA-256 `cfc1055b2b9dbc08412b579f20990b7b41a17b61beaa5847dc9477c96c9e9617`
- linuxdeploy-plugin-appimage, SHA-256 `31e9f25d8f6169cd27cf443facf36232f95a47dd890b007adcda375cacc1b098`

(appimagetool continuous `8c8c91f` downloads its type-2 runtime at package
time only; nothing is downloaded at app launch.)

## Bundle contents inspected (extracted AppImage)

- `AppRun` — normal launch and **`--software`** (sets
  `QT_QUICK_BACKEND=software` before Qt init); `--appimage-extract-and-run`
  supported by the runtime; AppDir-relative `LD_LIBRARY_PATH`,
  `QT_PLUGIN_PATH`, `QML2_IMPORT_PATH`/`QML_IMPORT_PATH`; no downloads.
- `usr/bin/ZAC-Studio-Qt` + `qt.conf`; Rust bridge is statically linked
  (`libzac009_qtbridge.a`, Q0+Q1 C ABI).
- `usr/plugins/platforms`: `libqxcb.so`, `libqoffscreen.so`, `libqminimal.so`
  (+ imageformats/networkinformation/platforminputcontexts/tls/xcbglintegrations
  deployed by linuxdeploy-plugin-qt).
- `usr/qml`: `QtQuick/{Controls,Layouts,Window,Templates,Shapes,Dialogs}`,
  `QtQml/{Models,WorkerScript}` — **Dialogs present in the final build**.
- `usr/lib`: bundled Qt 6.4.2 (`libQt6Quick`, `libQt6QuickControls2`,
  `libQt6Qml`, `libQt6Gui`, `libQt6Core`, …), GLib/GStreamer/Qt deps.
- `usr/share/zac-studio/qml/Main.qml` (inspectable QML source; the binary
  loads the embedded qrc resource).
- `usr/share/licenses/zac-studio-qt/`: `Qt-LGPL-3.0.txt`, `Qt-GPL-3.0.txt`,
  Qt package `*-copyright.txt` (core/gui/qml/quick), `NOTICE.txt`
  (“bundles Qt 6.4.2 … Owner legal review of project licensing is
  pending”). linuxdeploy tooling is build-time only, not redistributed.
- `zac-studio.desktop`: Name `ZAC Studio Qt`, Q1 RC generic name/comment.
- No GPU driver binaries bundled; host GL/EGL/X11 intentionally excluded.

## Packaged smoke (actual Q1 AppImage, Xvfb software rendering)

Environment: Xvfb `:98`/`:99`, screen 1920×1200×24, isolated
`HOME`/`XDG_*` per launch, `QT_QUICK_BACKEND=software`,
`QT_QPA_PLATFORM=xcb`; screenshot scenario hooks only
(`ZAC_QT_SMOKE_AUTOCONNECT/VIEW/SCENARIO/CHANNEL/SIZE/DEMO_LABEL`) — the
default app starts **disconnected** and never auto-connects.

Commands:
```bash
APPIMAGE=/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage \
APPIMAGE_ARGS="--appimage-extract-and-run --software" \
bash apps/studio-qt/scripts/screenshot-smoke-q1.sh apps/studio-qt/build apps/studio-qt/screenshots/q1-packaged
# (several late views re-captured one-per-clean-Xvfb with the same
#  AppImage/env hooks after the window-picker/stale-window issue, defect 3)
```

Results (all from the packaged binary; each screenshot visually inspected
for a rendered, non-blank window):
- Disconnected launch: OK (no auto-connect).
- Simulator Tuning H1 and H6 (distinct series): OK — `SIMULATOR — FIXTURE
  DATA, NOT HARDWARE` banner, nominal-model captions, HPF/LPF markers.
- Routing: OK. TA: OK (populated distances + Rust preview columns).
  Presets: OK (scenario saves two presets; list populated).
  Measurement: OK (DEMO loaded, Auto EQ proposal + estimated-after overlay,
  “predicted ≠ re-measured” labelling). Diagnostics: OK.
- Labelled REAL-MODE mock fixture (`ZAC_QT_SMOKE_DEMO_LABEL=1`): OK —
  visibly a fixture/mock label, **not** hardware evidence.
- `--software`: OK. `--appimage-extract-and-run`: OK (used for the full
  run). Normal FUSE mount launch was also exercised during debugging.
- No host Qt leak (`ldd` above); no implicit downloads (no network use in
  AppRun/app; only XDG/HOME writes under the isolated smoke home).

Screenshots (all six workspaces at 1280×720 and 1920×1080; H6 proof +
disconnected + mock-real at 1280×720 only — Q1-07 L7 correction): `apps/studio-qt/screenshots/q1-packaged/`
(15 PNGs, each 120–230 KB; dev-build equivalents remain in
`screenshots/q1/`). NOT_RUN here (not claimed): normal GPU/default
rendering, Wayland, Gentoo, real USB HID.

## Test gates re-run for Q1-05

- QtTest from the bookworm (Qt 6.4.2) build:
  `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software …/zac009-qt-tests`
  → **34 passed, 0 failed, 0 skipped**.
- Rust workspace (host): `cargo test --workspace --offline` → all suites
  pass (count in `q1-handoff-report.md` / supervisor log).
- `git diff --check` clean; docs relative-link check clean (see handoff).

## Branch / commits

Branch `feature/qt-qml-frontend`, Q1 base `aae278c`. Q1 series:
`f58287e` Q1-01 foundation, `b3485eb` Q1-01 response fix, `791ce79`
Q1-01 audit doc, `bc5e2f5` Q1-02 service/bridge, `0c56f0a` Q1-03 UI,
`56ef858` Q1-03b, `341dbd9` Q1-03c, `aae278c` Q1-03d, then this Q1-05
packaging/docs commit. No Tauri changes; no Rust business-logic change in
Q1-05 (packaging scripts/metadata/docs only).

## License status

Private test artifact only. Bundled Qt notices are included in the
AppImage; **owner legal review of project licensing is pending** and no
public license decision is made by this packaging. No signing, upload,
tag, or publication.

## Known limitations / NOT_RUN / PENDING

- **Normal GPU/default rendering, Wayland, Gentoo runtime/FUSE/udev,
  real USB HID: NOT_RUN** on this host; owner acceptance required
  (`docs/q1-gentoo-acceptance.md`, `PENDING_OWNER`).
- **H1 full 15-block real-device export: PENDING_OWNER** (tooling + schema
  ready offline; simulator export verified; real run needs owner
  authorization — `docs/q1-h1-export-guide.md`).
- **H2 physical writes: NOT_REQUESTED / blocked in Rust**
  (`E_H2_NOT_REQUESTED`, zero A1). APPLY is disabled everywhere.
- Live capture/playback: NOT_IMPLEMENTED. Limiter/Bluetooth/Android:
  out of scope (see `q1-04-parity.md`).
- Response curves are the Rust **nominal model** (assumed 48 kHz Fs,
  inferred bandwidth→octaves, crossover family/slope unsupported) —
  never measured acoustic response. TA raw encoding is INFERRED/provisional.
- Packaged-smoke caveat: repeated `--appimage-extract-and-run` launches in
  one Xvfb sometimes left a stale window registered, so individual
  captures used a fresh Xvfb each; every shipped screenshot is from the
  final AppImage and was inspected. This is a smoke-harness quirk, not an
  app defect (single launches are clean).
