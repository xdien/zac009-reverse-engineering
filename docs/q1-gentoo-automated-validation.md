# Q1 — Automated Gentoo packaged-app validation (Q1-17)

Date: **2026-12-31** (Gentoo host local time +07) · Branch:
`test/q1-gentoo-automation` · Base `5a52fa6` · LOCAL commit only, NOT pushed
Scope: every feasible Q1 post-acceptance check executed by the agent on the
owner's Gentoo host via the **packaged** AppImage, plus a time-boxed native
QtTest build. **No hardware was touched**: `0483:5750` was absent from
`lsusb` for the entire run, `/dev/hidraw*` was never opened, and the only
REAL-mode launch was the scripted no-device error path guarded by an
immediate pre-check. No system packages installed, no `/etc`/udev changes,
owner's real HOME untouched (all runs used isolated temp `HOME`/`XDG_*`).

Reproducible driver: `apps/studio-qt/scripts/gentoo-q1-validation.sh`
(prints one `RESULT <id> PASS|FAIL|BLOCKED|NOT_TESTED …` line per check).

## Host and artifact facts (observed)

```
hostname: xdien
kernel: Linux 7.3.0-gentoo-xdien x86_64 (Intel i7-5960X)
glibc: ldd (Gentoo 2.44-r4)  — artifact needs ≤ GLIBC_2.35, satisfied
tools present: Xvfb, ImageMagick import/convert/identify, timeout, strace,
  dbus-run-session, fusermount + fusermount3, /dev/fuse (crw-rw-rw-),
  cmake 4.3.6, ninja 1.13.2, qmake6 (Qt 6.11.3), cargo/rustc 1.99.0,
  python3 3.14.10, sha256sum, ldd
tools absent: xdotool, xwininfo (script uses root-window crop instead)
session: Plasma Wayland active (/run/user/1000/wayland-1 exists,
  DISPLAY=:0 Xwayland) but the SSH shell has no DISPLAY/WAYLAND_DISPLAY
  (XDG_SESSION_TYPE=tty in the non-interactive shell)
usb: NO 0483:5750 at any probe (run 3: 14:30, 14:32, 14:34 +07)
```

## Runs

Three scripted runs of the packaged AppImage were made; the committed
evidence is from **run 3** (the final, corrected judge):

| Run | Window (+07) | Command | Outcome |
|---|---|---|---|
| 1 (no `--native`) | 2026-12-31T14:12:57 → 14:16:10 | `bash gentoo-q1-validation.sh --out …/out` | 21 PASS, Wayland FAIL (OpenGL initially PASS, then mistakenly downgraded — see below) |
| 2 (with `--native`) | 2026-12-31T14:17:34 → 14:22:01 | `bash … --out …/native-out --repo /tmp/zac-q1-gentoo-repo --native` | same checks; OpenGL judge wrongly required clean stderr, so recorded FAIL |
| 3 (with `--native`, final) | 2026-12-31T14:30:28 → 14:34:53 | `bash … --out /tmp/zac-q1-gentoo-run/out3 --repo /tmp/zac-q1-gentoo-repo --native` | **23 PASS, 1 FAIL (Wayland native plugin), 2 NOT_TESTED, 0 BLOCKED**; OpenGL judge corrected and evidence captured |

**OpenGL judge correction (honest audit trail):** Under Xvfb the legacy Qt
scene-graph probe prints `Could not create scene graph context for backend
'opengl'` and then Qt Quick falls through to its QRhi OpenGL backend. With
`QT_LOGGING_RULES=qt.rhi.general=true;qt.scenegraph.general=true` the same
run logs `qt.rhi.general: Created OpenGL context …` and `OpenGL VENDOR:
Mesa RENDERER: llvmpipe (LLVM 21.1.8, 256 bits) VERSION: 4.6 (Compatibility
Profile) Mesa 26.3.1`. Run 2's judge treated the legacy warning as fatal;
run 3's judge requires the actual RHI context-creation lines and records
PASS for **OpenGL under Xvfb/llvmpipe**, still explicitly NOT a real-GPU
claim. Log: `docs/evidence/q1-gentoo/opengl-xvfb-run3.log` (SHA-256
`027d5c59…60198`). Real-GPU rendering remains `NOT_TESTED` (row 23).

## Result matrix

| # | Item | Command / method | Result | Evidence | Notes (honest scope) |
|---|---|---|---|---|---|
| 1 | Artifact integrity (bytes + SHA-256) | `stat` + `sha256sum` on `~/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage` | **PASS** | 34,748,920 B; `f72109cb…1bf4` (matches expected exactly) | Re-verified after all tests (row 20) |
| 2 | Q0 rollback untouched | same on `ZAC-Studio-Qt-x86_64.AppImage` | **PASS** | 33,761,784 B; `83d25d65…da5f` | Read-only checks only; neither file modified |
| 3 | Hardware absent (safety precondition) | `lsusb -d 0483:5750` before/after | **PASS** | No device at 14:30/14:32/14:34 +07 | Script refuses REAL autoconnect if a device appears |
| 4 | Software launch (extract-and-run + `--software`) | `APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software … --software` under Xvfb :97, isolated HOME | **PASS** | Alive ≥ wait window, empty stderr, non-blank crops (rows 5–12) | Fallback path; FUSE path is row 17 |
| 5 | Simulator Tuning H1 (1280×720) | smoke: `AUTOCONNECT=simulator VIEW=tuning` | **PASS** | `q1-tuning-1280x720.png` (149,871 B, `345cc6e7…`) | Visibly: `SIMULATOR — FIXTURE DATA, NOT HARDWARE` banner, H1 selected, nominal-model captions, PEQ table #0–#5 visible |
| 6 | Simulator Tuning H6 distinct channel | smoke: `SCENARIO=tuning-h6 CHANNEL=5` | **PASS** | `q1-tuning-h6-1280x720.png` (150,334 B, `156189c7…`) | Visibly: H6 selected/highlighted, `Frequency response — H6`, HPF 1000 Hz vs H1's 20 Hz, different curve — distinct-channel proof holds |
| 7 | Routing | smoke: `VIEW=routing` | **PASS** | `q1-routing-1280x720.png` (132,952 B, `cfd23098…`) | Matrix renders; INFERRED-parity caption visible |
| 8 | TA scenario | smoke: `VIEW=ta SCENARIO=ta` (10 distances, `auto_ta_manual`) | **PASS** | `q1-ta-1280x720.png` (141,754 B, `d382f2cc…`) | Visibly: vehicle schematic, distances 85–260 cm filled, `≈ delay (ms)` preview column (2.48–7.58 ms) |
| 9 | Presets scenario (save + list) | smoke: `VIEW=presets SCENARIO=presets` (`preset_save` ×2 → `preset_list`) | **PASS** | `q1-presets-1280x720.png` (120,993 B, `08834cdf…`) | Visibly: two rows `DEMO draft preset` / `DEMO snapshot preset` (schema v1, FW MLPH-EV1.03), Load/Rename/Compare/Export/Delete buttons, `preset_list succeeded` |
| 10 | DEMO measurement + Auto EQ proposal | smoke: `VIEW=measurement SCENARIO=measurement` (`measurement_demo` → preview → `auto_eq_propose`) | **PASS** | `q1-measurement-1280x720.png` (146,834 B, `b221f250…`) | Visibly: DEMO entry `m1 · csv_frequency_response · DEMO synthetic… 13 pts`; solid `MEASURED (import) — not modeled` vs dashed `estimated after (modelled, NOT re-measured)`; proposal table 4 bands, RMS 1.98→0.18 dB (est.), `predicted ≠ re-measured` labelling present; `Live capture NOT_IMPLEMENTED` |
| 11 | Diagnostics | smoke: `VIEW=diagnostics` | **PASS** | `q1-diagnostics-1280x720.png` (134,933 B, `381db01b…`) | Connection state `ready`, simulator transport, gen 2, `no A1 write frames… ever sent` capability line visible |
| 12 | Disconnected default | launch with no smoke env | **PASS** | `q1-disconnected-1280x720.png` (121,950 B, `9da516bf…`) | Visibly: `Source: DISCONNECTED`, `Nothing connects automatically`, `PEQ data unavailable… never shown as zeros` |
| 13 | Tuning at 1920×1080 | smoke: `SIZE=1920x1080 VIEW=tuning` | **PASS** | `q1-tuning-1920x1080.png` (223,135 B, `936ac0e9…`) | Full layout incl. draft editor (Gain/Delay raw, Revert/Reset/Copy) renders at 1920×1080 |
| 14 | REAL connect, no device (USB error path) | smoke: `AUTOCONNECT=real VIEW=tuning`, no `0483:5750` present | **PASS** | `q1-real-absent-1280x720.png` (123,787 B, `2f9ae921…`) | Visibly (read directly from the PNG): top bar `Source: DISCONNECTED · FW unknown`; banner line `Not connected — no_device: no matching ZAC-009 USB HID device found (VID 0483:5750, interface 0) (no fallback to simulator)`; status bar `Connection failed: no_device`; **no SIMULATOR banner, no fixture data shown**; app stayed alive, stderr empty. This is the no-device error path only — no device existed to open |
| 15 | FUSE mount | `timeout 8 … --appimage-mount`; check new `/tmp/.mount_ZAC-*` readable | **PASS** | Mounted `/tmp/.mount_ZAC-StbpIlpM` (run 3), `AppRun` + `usr/` readable; unmounted cleanly (row 16) | Gentoo has `fusermount3` + `/dev/fuse`; mount type `fuse.ZAC-Studio-Qt-Q1…` |
| 16 | FUSE cleanup | re-check `mount` after terminating the mount holder | **PASS** | No stale mount from this run; no leftover `/tmp/.mount_ZAC-*` | A pre-existing owner mount from an earlier session was already gone; none was killed by this work |
| 17 | FUSE launch (no extract-and-run) | packaged app without `APPIMAGE_EXTRACT_AND_RUN`, Xvfb, simulator tuning | **PASS** | `q1-fuse-launch-1280x720.png` (149,779 B, `3fe2b34d…`), alive, empty stderr | Same simulator Tuning content via the FUSE mount |
| 18 | GPU / OpenGL renderer | `QT_QUICK_BACKEND=opengl` + `LIBGL_ALWAYS_SOFTWARE=1` + `QT_LOGGING_RULES=qt.rhi.general=true;qt.scenegraph.general=true` under Xvfb (llvmpipe software GL) | **PASS** (OpenGL RHI context, llvmpipe) | `q1-opengl-xvfb-1280x720.png` (203,600 B, `5bf4d0aa…`); `opengl-xvfb-run3.log`: `Created OpenGL context …` + `OpenGL VENDOR: Mesa RENDERER: llvmpipe (LLVM 21.1.8, 256 bits) VERSION: 4.6 (Compatibility Profile) Mesa 26.3.1` | Initial legacy line `Could not create scene graph context for backend 'opengl'` is followed by successful QRhi OpenGL context; Qt renders OpenGL via llvmpipe. **Not** a real-GPU test; real-GPU rendering remains `NOT_TESTED` (row 23) |
| 19 | Wayland platform | `QT_QPA_PLATFORM=wayland WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=/run/user/1000`, `timeout 10`, isolated HOME | **FAIL** (expected artifact limitation) | `wayland-run3.log` (exit 127): `qt.qpa.plugin: Could not find the Qt platform plugin "wayland" in ""` / `Available platform plugins are: xcb, offscreen, minimal.` | The shipped AppImage bundles **no Wayland platform plugin** (Q1-05 L10); Wayland hosts run via XWayland (xcb). The 10 s probe left no window/process. Native Wayland is FAIL-for-this-artifact, not an environment failure — socket existed and was reachable |
| 20 | Artifact unchanged after all tests | re-run `stat` + `sha256sum` | **PASS** | 34,748,920 B, `f72109cb…1bf4` at 14:34 +07 | Q0 likewise untouched (row 2) |
| 21 | Offscreen platform sanity | `QT_QPA_PLATFORM=offscreen`, `timeout 8` | **PASS** | Stayed up until timeout (exit 124) | Plugin sanity only — **not** Wayland/GPU evidence |
| 22 | Native QtTest on Gentoo (import/export legs) | isolated copy of `5a52fa6` → `cargo build -p zac009-qtbridge` → cmake/Ninja (system Qt 6.11.3) → `ctest` (offscreen, software) | **PASS** | `100% tests passed, 0 tests failed out of 2` (run 3; incremental build+test) | Covers offline flows the packaged smoke cannot drive: fresh-launch (true Rust gen-0) DEMO measurement load, measurement CSV import, preset save/list/load/**rename**/**delete**, preset compare incl. reserved `snapshot` ref, Auto EQ propose/preview-to-draft, TA preview. **Not** covered anywhere: GUI file-picker import/export clicks (preset export/import JSON, measurement CSV/WAV file dialogs), WAV import, H1 JSON export *to file* via the packaged UI (smoke never clicks those buttons; H1 export *document generation* is covered in-simulator by Rust/QtTest, file saving is not) — those specific GUI legs remain `NOT_TESTED` (row 24) |
| 23 | Real GPU / interactive Wayland desktop | — | **NOT_TESTED** | — | Row 18 is Xvfb/llvmpipe only; row 19 shows the artifact has no Wayland plugin. A live-session launch was deliberately not attempted (would need xcb-under-XWayland with a real window on the owner's desktop). Owner-reported Q1 acceptance (2026-12-30) already covers "ran on Gentoo" interactively; this automation adds no real-GPU claim |
| 24 | Preset/measurement file import-export GUI clicks; H1 export to file | — | **NOT_TESTED** | Presets screenshot (row 9) shows `Export JSON` / `Import JSON file…` / `Export H1 backup JSON…` controls exist, but no headless-safe way exists to drive native file dialogs without xdotool (not installed) or a WM | Not faked. Service-level equivalents are covered by row 22 (QtTest drives the same Rust commands with real buttons where applicable). No shipped-AppImage rebuild was made for this |
| 25 | Real device read (owner-reported) | `docs/q1-owner-acceptance.md` (2026-12-30) | **PASS (owner-reported only)** | App connected, read parameters, no write — owner's words | **Not re-tested here**: device absent all run; nothing was connected, enumerated beyond `lsusb`, or opened |
| 26 | No-write confirmation | script design + observations | **PASS** | All runs simulator/disconnected/no-device; every screenshot shows `APPLY blocked — H2 policy`; diagnostics: `no A1 write frames… ever sent`; zero REAL connects to a present device, zero `/dev/hidraw*` opens | ACK ≠ RAM readback ≠ measured effect ≠ EEPROM persistence remains enforced; nothing here claims any of them |
| 27 | H1 formal 15-block export / H2 | — | **AUTHORIZED (read-only) · 0/15 pending device** / **NOT_REQUESTED** | Owner directive 2026-12-31 authorizes the formal H1 read-only export; device absent all run; H2 `E_H2_NOT_REQUESTED` | No real interrogation performed; H1 capture tooling/evidence is a separate workstream |

Summary: **23 PASS · 1 FAIL · 2 NOT_TESTED · 0 BLOCKED** across the
expanded Q1 post-acceptance matrix; the single FAIL is the known lack of
a bundled native Wayland platform plugin (XWayland path remains the
supported Wayland-session path; interactive real-GPU/XWayland is not
claimed here).

## Screenshot inventory (committed, run 3)

Location: `docs/evidence/q1-gentoo/` (12 PNGs ≈ 1.8 MB total, all visually
inspected by the agent for the described content; two logs for rows 18–19).
Remote run directories: `/tmp/zac-q1-gentoo-run/out3/`.

| File | Bytes | SHA-256 |
|---|---|---|
| q1-tuning-1280x720.png | 149871 | `345cc6e7540fba21aafe91be89d2600aeed17ead52a6c7d2dd7e8cbdfd1804c7` |
| q1-tuning-h6-1280x720.png | 150334 | `156189c74f1d77257593ca64796204f6954de25ac17bc506118b22c4fedfd24e` |
| q1-routing-1280x720.png | 132952 | `cfd23098ae42aea2ab8e3ee6e7a77450876099ad148dcd9e7e9ac1b63fd09c4f` |
| q1-ta-1280x720.png | 141754 | `d382f2cc61f6a48f62353c8b8ce9bbe8feb2125859bfa4995f427407bf6021f3` |
| q1-presets-1280x720.png | 120993 | `08834cdf8f2f463735b13dfdca6ef3053deda1cb1e49dde6470c9b8de9dfac88` |
| q1-measurement-1280x720.png | 146834 | `b221f2504ac9b79251f51611425b5cbe3c7f0a9eb12047d3d383eef96f4227e5` |
| q1-diagnostics-1280x720.png | 134933 | `381db01b25182cf4f1b56b6ee75a09fb9b21b757f351526ed24debe4844186b2` |
| q1-disconnected-1280x720.png | 121950 | `9da516bf7cab21e9fc8e3cd71a2df6daf226815e0da79093a46094a83b63e38a` |
| q1-real-absent-1280x720.png | 123787 | `2f9ae921479a18ed2ba2e0e54ee0ee47dd207d3da4e79d0e3871ed06fcf1e592` |
| q1-fuse-launch-1280x720.png | 149779 | `3fe2b34d8838fd05fbd01b624281729e225f34abeb4d7cb7b0ec4c725d198a7b` |
| q1-opengl-xvfb-1280x720.png | 203600 | `5bf4d0aa435727215451116f40bcff7072f76d70105b9402690bcf3b9f13bab5` |
| q1-tuning-1920x1080.png | 223135 | `936ac0e9f92114dbd25dd175fee502a0ce5403cf650b01f95121d6d0bc830eb4` |

Logs: `opengl-xvfb-run3.log` (1,339 B, SHA-256
`027d5c5972c9d2cc448618c2859dfd92f2d994401f407712e530dddaeeb60198`);
`wayland-run3.log` (264 B, SHA-256
`b3013545687cac4718a81457b2dd3f57cf4d53e0cf7cf54252e3861af506eb73`).

## Exact commands

```bash
# on the Gentoo host (xdien@100.113.212.132), script copied to
# /tmp/zac-q1-gentoo-run/gentoo-q1-validation.sh
bash gentoo-q1-validation.sh --out /tmp/zac-q1-gentoo-run/out
# final run 3 (adds native QtTest; repo snapshot = git archive of 5a52fa6):
bash gentoo-q1-validation.sh --out /tmp/zac-q1-gentoo-run/out3 \
     --repo /tmp/zac-q1-gentoo-repo --native
# salient inner launches (script wraps all of these):
APPIMAGE_EXTRACT_AND_RUN=1 QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software \
  ZAC_QT_SMOKE_AUTOCONNECT=simulator ZAC_QT_SMOKE_VIEW=tuning \
  ZAC_QT_SMOKE_SIZE=1280x720 \
  ~/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage --software
timeout 8 …AppImage --appimage-mount
QT_QPA_PLATFORM=wayland WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=/run/user/1000 \
  timeout -k 2 10 …AppImage --software   # exit 127, no wayland plugin bundled
# OpenGL probe (row 18):
LIBGL_ALWAYS_SOFTWARE=1 QT_LOGGING_RULES="qt.rhi.general=true;qt.scenegraph.general=true" \
  QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=opengl …AppImage  # RHI OpenGL context via llvmpipe
# native phase: cargo build -p zac009-qtbridge && cmake -G Ninja … &&
#   cmake --build --target zac009-qt-tests && ctest --output-on-failure
```

## Honest notes / incidents

- **Process-group cleanup matters**: the AppImage's squashfs child does not
  die if only the wrapper is killed (the Q1-07 stale-window lesson). The
  script `setsid`s every launch and kills the whole group; after each run
  `ps` showed no `ZAC-Studio-Qt` process, `mount` showed no ZAC mount, and
  the temp workdirs/HOMEs were removed.
- **Window-less Xvfb**: with no WM, the app window sits at +0+0; screenshots
  are root-window captures cropped to the requested size. No window was
  ever shown on the owner's desktop (live Wayland probe failed at plugin
  load before any window existed).
- **OpenGL judge history**: run 1 initially passed on "alive + rendered";
  run 2 tightened to reject the legacy scene-graph warning and therefore
  recorded FAIL; inspection of the RHI log lines (`Created OpenGL context`,
  `OpenGL VENDOR: … llvmpipe …`) showed OpenGL was actually active, so
  run 3 judges on those lines and records PASS (llvmpipe only). The
  correction and old result are kept in this history rather than hidden.
- **Wayland FAIL is an artifact property**, already documented at packaging
  (Q1-05 L10: no Wayland plugin bundled). It is recorded FAIL (not BLOCKED)
  because the environment was ready and the plugin absence is exact.
- Nothing in this report upgrades GATE-Q1-OWNER, H1, or H2. Owner-reported
  real-device read stays owner-reported; H1 remains 0/15 (authorized
  read-only, device not attached).
