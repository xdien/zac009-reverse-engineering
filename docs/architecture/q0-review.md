# Q0-04 — Independent review of the Qt/QML Q0 slice (GATE-Q0-OFFLINE)

**Reviewer:** independent Q0-04 review (not the Q0 developer).
**Branch/base:** `feature/qt-qml-frontend` at `e44eb71`.
**Task:** `ZAC-Studio-Qt-QML-Migration-Task.md` §4 Q0-04 / §5 / §6 (cached copy
read; Q0 scope only, no Q1).
**Method:** source inspection of the hidraw backend, Rust bridge, C++ backend,
QML, tests and packaging; all gates re-run by the reviewer; packaged AppImage
re-verified from the delivered file under Xvfb with an isolated HOME/XDG.
No hardware/USB/HID device-node access was performed by this review
(`/dev/hidraw*` was never opened; a sysfs class listing only, used to describe
the test host, showed a single non-matching `0627:0001` QEMU tablet entry).
No code, tests, CMake, packaging or screenshot files were modified.

## Verdict

- **GATE-Q0-OFFLINE: PASS** — no Blocker, High or Medium findings. All §5
  criteria are met on the reviewer's own evidence (matrix below). The
  non-blocking Lows L1–L8 are listed with exact file/line and minimal fixes.
- **GATE-Q0-OWNER: PENDING_OWNER** — never PASS here. The owner must run the
  Gentoo acceptance checklist in `docs/q0-gentoo-acceptance.md` §3.
- **Real DSP H1: NOT supported by evidence yet.** Offline code/mock evidence
  exists, but there is no physical-device evidence in this slice: the hidraw
  report convention, interface number and OS permissions remain unverified
  until the owner-authorized H1 gate.
- **Hardware write H2: NOT_REQUESTED** (unchanged).
- **Artifact:** `/home/xdien/Downloads/zac-studio-0.1.0/ZAC-Studio-Qt-x86_64.AppImage`,
  33,761,784 bytes, SHA-256
  `83d25d657d916d6f195075727fe4cfa1deecf3c4f216edb2606338e3a7ebda5f`
  (recomputed by reviewer; matches the `.sha256` sidecar, `q0-03`, the Gentoo
  checklist and `apps/studio-qt/README.md`). Not committed, no tag, no
  signing, no publication.

### NOT_RUN (explicitly not claimed)

- Gentoo runtime/glibc/FUSE/desktop session — NOT_RUN (owner gate).
- Normal GPU/default rendering, Wayland — NOT_RUN (only the Xvfb software
  path was run, by developer and reviewer).
- Real USB HID discovery/connect/read on physical hardware — NOT_RUN
  (no device attached on the review host; no owner H1 authorization).
- AppImage rebuild in the bookworm container by the reviewer — NOT_RUN
  (reviewer verified the delivered artifact, its bundle, and the pinned
  tool hashes; see item 4). The host Qt 6.10.2 build *was* re-run.

## Safety regression verdict (task Q0-04 item 3)

**Zero mutating configuration requests — confirmed independently.**

- The bridge crate has no write/A1 API at all: only
  `zac_q0_init/free/list_devices/connect_json/disconnect/snapshot/diagnostics`
  (`crates/zac009-qtbridge/zac_q0_bridge.h`, `src/lib.rs`). Every session is
  created with `WritePolicy::ReadOnly` plus `.read_only()`
  (`lib.rs:838-840, 936-938, 1262-1264`), and the only session calls are
  `read_version` / `read_block` (A2 query frames).
- `crates/zac009-qtbridge/tests/bridge_offline.rs` wraps the simulator in a
  recording transport, reassembles outgoing frames and asserts every frame is
  `QUERY_KIND` (A2), never `WRITE_KIND` (A1), across connect, second
  snapshot, disconnect, reconnect, transport-switch-to-bad-firmware and
  recovery paths (`assert_all_queries`, lines 125–135, 214, 230). The
  reviewer re-ran the suite (below): all bridge tests pass.
- The C++ `Backend` exposes no write/apply/send slot: the invokables are
  `requestConnect`, `requestConnectJson` (test seam), `requestDisconnect`,
  `requestSnapshot`, `requestDiagnostics`, `requestListDevices`,
  `selectChannel`, `copyLogToClipboard` (`backend.h`). The Qt test scans the
  meta-object against this allow-list and fails on any write-like name; it
  passes. `Main.qml` contains no Slider/SpinBox/TextField/CheckBox/Switch/
  Dial (grep-verified by reviewer; enforced by the Qt test's source scan) and
  every parameter is display text: null renders as `unknown`, never `0`.
- Startup/reconnect/close/error paths send nothing mutating: default launch
  is disconnected (no auto-connect in `main.cpp` except the documented
  smoke-only `ZAC_QT_SMOKE_AUTOCONNECT` env, unset in normal use); connect,
  disconnect, mode-switch and every failure clear displayed state first
  (generation-guarded in C++, re-checked in the Rust bridge).

## Code/safety review notes (task item 1)

Verified by reading the actual sources (not test names):

- **hidraw backend** (`crates/zac009-usb/src/linux_hidraw.rs`):
  `#![forbid(unsafe_code)]` (also crate-level in `lib.rs`), no ioctl, no new
  dependencies. Enumeration is read-only sysfs/uevent inspection
  (`enumerate_hidraw_sysfs`) and opens nothing; opens use
  `O_RDWR|O_NONBLOCK|O_CLOEXEC|O_NOFOLLOW`; writes are exactly one 65-byte
  report (`0x00 || payload`) on a scoped worker with a deadline wait and a
  latched fault on failure (no retry); reads require exactly 64 payload
  bytes. The report-ID/interface convention is explicitly labelled
  "UNVERIFIED until H1" in the module docs — honest.
- **Firmware gate:** `Session::open` requires an exact `MLPH-EV1.03` version
  reply (`zac009-core` `session.rs`, `APP_VERSION` in `zac009-protocol`);
  the bridge re-checks `is_verified()` + exact string for real mode
  (`lib.rs:854-867`) and the version string for simulator
  (`lib.rs:949-965`). Wrong firmware closes the session and clears data;
  covered by the `WrongFirmwareTransport` mock test.
- **Simulator labelling:** `SIMULATOR — FIXTURE DATA, NOT HARDWARE` banner in
  QML whenever `backend.simulated`; bridge JSON carries `simulated:true`,
  a SIMULATOR warning, fixture hashes and `evidence` flags with
  ACK/DSP-effect/persistence all `false`. Switching transport disconnects
  and clears; a failed real connect never falls back to simulator (Qt test
  `realConnectNoHardwareStructured` asserts a structured
  `no_device`/`usb_detected`/`access_denied`/`error`, `simulated==false`).
- **Unknown fields:** disconnected/unknown channels are JSON `null` with
  `status:"unknown"`/`data_status:"unknown"` (`lib.rs:494-530`); limiter and
  r34..r36 records are `unsupported`, never controls
  (`lib.rs:702-715`). H9/H10 carry the owner-observed note.
- **Threading/lifecycle:** one worker `QThread`, queued results,
  monotonically increasing generation drops stale responses
  (`backend.cpp:280-283`); destructor invalidates generation and joins after
  `quit()`. Disconnect/switch clear GUI state immediately and the bridge
  clears session data first — stale channel data cannot be shown.
- **FFI:** `unsafe` is confined to the C boundary in the bridge
  (`zac_q0_free`, `CStr::from_ptr`, `#[unsafe(no_mangle)]` entries), every
  entry is `catch_unwind`-guarded, NULL/invalid input yields JSON errors,
  never a crash (C ABI smoke test passes).
- **No drift:** `git diff 492e9ac e44eb71 -- apps/studio/` is empty (Tauri
  preserved byte-for-byte) and `python-zac009/` is untouched. The onlydeletion
  in `zac009-usb` is the stale "no native backend" wording updated to point
  at the new hidraw backend; `NoNativeBackend` behaviour is preserved.
  New dependencies are limited to the bridge's own `serde_json` pin plus the
  new crate; `zac009-usb` gained no dependency. Embedded fixture copies are
  byte-identical to the Tauri fixtures (reviewer: SHA-256
  `52dbd436…` bank-03, `f11f8713…` bank-04 both sides).

## Evidence matrix (task Q0-04 items 1–8, reviewer-run)

| # | Item | Reviewer result |
|---|---|---|
| 1 | Rust/Python regression gates | **PASS.** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --offline -- -D warnings` exit 0; `cargo test --workspace --offline` **365 passed, 0 failed** (full re-run in a fresh `CARGO_TARGET_DIR=/tmp/q0-cargo-review`; note the Auto-TA suites take ~9 min). Python: `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests` → **308 tests OK (skipped=7)**. `git diff --check 492e9ac e44eb71` clean. No Studio-crate fmt drift observed in the root workspace check. |
| 2 | Qt/QML bridge/session tests | **PASS.** Reviewer rebuilt from source (`scripts/build.sh`, Qt 6.10.2 host) and ran `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software …/zac009-qt-tests`: **10 passed, 0 failed** (init, no-write-slot meta-scan, default-disconnected, simulator snapshot, switch-clears-stale, invalid-mode, real-no-hardware structured, diagnostics/list, QML banner/read-only, cleanup). CTest also passes. |
| 3 | Zero mutating requests (mock traces) | **PASS** — see safety verdict above. Recording-transport frames are all A2 across connect/snapshot/reconnect/disconnect/error paths. |
| 4 | AppImage build/SHA/extract/inspect/deps/launch | **PASS (artifact verified; rebuild NOT_RUN).** Size and SHA-256 recomputed and matching (§Verdict). `--appimage-extract` succeeds; bundle inventory matches `q0-03`: platform plugins `libqxcb/libqoffscreen/libqminimal`, QML `QtQuick/{Controls,Layouts,Window,Templates,Shapes}`, bundled Qt **6.4.2** (`strings` on `libQt6Core.so.6`: "Qt 6.4.2 … by GCC 12.2.0"), inspectable `Main.qml` identical to tracked source, license texts + `NOTICE.txt` present. Clean-env `ldd` (isolated HOME, AppDir-first `LD_LIBRARY_PATH`) resolves all Qt libs to `usr/lib`, **no missing libraries**; `readelf` max over all bundled binaries/libs is **GLIBC_2.35** as claimed. Pinned linuxdeploy tool files in the local cache hash to exactly the three SHAs in `q0-03`. `--software` AppRun flag and `--appimage-extract-and-run --software` both launch (reviewer Xvfb runs below). |
| 5 | Graphical smoke (software) + screenshots + resize | **PASS.** Reviewer ran the *packaged* AppImage under Xvfb with `env -i`, isolated HOME/XDG, `QT_QPA_PLATFORM=xcb`: (R1) `--software` disconnected — window renders, H1–H10 `unknown`, READ-ONLY badge, "Nothing connects automatically"; (R2) simulator smoke-env — banner `SIMULATOR — FIXTURE DATA, NOT HARDWARE`, H1–H10 strip with gains, calculated-response graph (log 20 Hz–20 kHz, −24…+24 dB, gold band markers, "NOT ACOUSTIC MEASUREMENT"), detail panel with decoded values + PEQ list; (R4) extracted `AppRun --software` simulator — renders identically; (R6) `--appimage-extract-and-run --software` — renders identically. Committed packaged screenshots A/B/C/D were visually inspected by the reviewer and are real renders (non-blank, correct geometry 1280×720; B shows banner/graph/detail, C shows diagnostics with `0483:5750`/`ZAC009-SIMULATOR`/sanitized log); B and D are byte-identical (same deterministic render via both launch paths). Developer captures 01–05 include a true 1440×900 render (inspected) and a resize-back capture byte-identical to the 1280×720 simulator capture. Reviewer's own `xdotool windowsize` attempt under a window-manager-less Xvfb reported the new geometry but the framebuffer capture did not repaint-resize, so reviewer resize evidence rests on the developer's 04/05 captures plus the verified 1440×900 layout — see Low L7. |
| 6 | Default/GPU rendering | **NOT_RUN.** No suitable GPU/Wayland environment in the review sandbox (Xvfb software path only). Docs state this honestly; no Gentoo claim is made anywhere in the Q0 docs (grep-verified). |
| 7 | Simulator workflow; no-device/denied behaviour; real USB scan | **PASS offline / NOT_RUN hardware.** Simulator connect/snapshot/disconnect/switch all pass (Rust + Qt suites). No-device behaviour: the live bridge on this host (only non-matching hidraw sysfs entry) returns structured states with no simulator fallback (Qt test). Access-denied mapping is unit-covered (`HidError::AccessDenied` → `access_denied` state). No real USB scan outcome is claimed by the developer docs, and the reviewer did not connect to any DSP. |
| 8 | Tauri preserved; no write capability; docs honest | **PASS with Lows.** Tauri diff vs `492e9ac` is empty; Python reference untouched; no write path exists (item 3). Docs (`q0-01/02/03`, Gentoo checklist, README) agree on artifact hash/size/glibc 2.35, simulator-vs-real distinction, H1-unverified/H2-NOT_REQUESTED policy and the NOT_RUN list. Residual inaccuracies are the Lows below (L1 NOTICE version, L2 default preselection wording, L3 task-board ledger gap, L4 host-test wording). |

## Findings — non-blocking Lows (minimal fixes; none blocks GATE-Q0-OFFLINE)

No Blocker/High/Medium findings.

- **L1 — Bundled `NOTICE.txt` states the wrong Qt version.**
  `apps/studio-qt/scripts/build-appimage.sh:90` hardcodes "bundles Qt 6.10.2
  libraries", and the extracted artifact's
  `usr/share/licenses/zac-studio-qt/NOTICE.txt` says the same — but the
  delivered bookworm bundle is Qt **6.4.2** (verified by `strings`).
  `q0-03` correctly documents 6.4.2, so only the in-artifact notice (and the
  script comment at line 67) is wrong. *Minimal fix:* derive the version in
  the script from the build host (`qmake6 -query QT_VERSION`) when writing
  `NOTICE.txt`, and correct the line-67 comment; repackage on next build.
  Private test artifact only; owner legal review is already pending.
- **L2 — Simulator is the pre-selected mode at startup.**
  `apps/studio-qt/src/backend.h:137` initializes `m_selectedMode` to
  `"simulator"`, so the toolbar combo shows Simulator selected before any
  user choice. Nothing auto-connects (Connect still requires an explicit
  click, and the banner/discon­nected state make the true state clear), so
  this is not a safety defect — but it sits awkwardly with the task wording
  "simulator must be explicitly selected, never auto-selected". *Minimal
  fix:* start with an unselected/none display state (or document the
  preselection explicitly in `q0-02`/README as "preselected but
  disconnected").
- **L3 — Task-board ledger has no Q0 rows.**
  `docs/architecture/task-board.md` ends at P6-05; the §7 handoff asks for
  the architecture ledger to record Q0 offline status and owner-gate state.
  The status is fully recorded in `q0-01`–`q0-03`, the Gentoo checklist and
  this review, so this is bookkeeping only. *Minimal fix:* append
  Q0-01…Q0-04 rows (DONE/PENDING_OWNER after owner acceptance) at closure.
- **L4 — `q0-03` test-count line blurs host vs artifact Qt.**
  `q0-03-appimage-package.md:79` ("365 Rust tests + 10 Qt tests pass on
  build") refers to the Ubuntu Qt 6.10.2 host build; the bookworm artifact
  (Qt 6.4.2) was smoke-tested but the QtTest suite was not run under 6.4.2.
  The distinction is made elsewhere in `q0-03`. *Minimal fix:* qualify the
  line ("host Qt 6.10.2 build; artifact verified by packaged smoke").
- **L5 — Toolbar timestamp clipped at 1280×720 (already documented).**
  Visible in reviewer R1/R2 captures (truncated "—"/partial time) and noted
  in `q0-02` §5 / `q0-03`. *Minimal fix (deferred polish):* allow the status
  label to elide first or drop the timestamp below a width threshold.
- **L6 — hidraw write deadline is best-effort, not a hard bound.**
  `linux_hidraw.rs:378-397`: on recv timeout the caller still waits for the
  scoped worker to join, so a kernel-blocked write can exceed the deadline
  (the code comment states this honestly; delivery-unknown is latched
  faulted, never retried). Acceptable for Q0 (no detached writers), but the
  "deadline-bounded" wording in `q0-01` §5 should keep this caveat. No fix
  required for Q0; revisit only if H1 shows long writes.
- **L7 — Resize evidence is developer-captured.**
  The committed script (`scripts/screenshot-smoke.sh:50,74,79`) uses
  ImageMagick `import -window`, which fails on ImageMagick 7 in the
  reviewer's environment (reviewer used `scrot` instead), and the
  reviewer's WM-less Xvfb `xdotool windowsize` did not repaint. The 1440×900
  and resize-back captures themselves are genuine (inspected; 05 is
  byte-identical to 02). *Minimal fix:* make the script fall back to
  `scrot` when `import -window` fails, and re-verify resize once under a
  real window manager at the owner gate.
- **L8 — Minor items.** (a) 1920×1080 was not separately captured
  (`q0-02` §6) — 1280×720 + 1440×900 cover the requirement. (b) In
  `backend.cpp` diagnostics handling, when no snapshot was previously
  applied the raw diagnostics JSON is stored as `snapshotJson`
  (`backend.cpp:315-316`); QML then finds no `channels` and shows unknowns —
  display-safe, but storing the nested `snapshot` object would be cleaner.
  (c) `bindgen`-free C ABI has two identical header copies
  (`crates/zac009-qtbridge/zac_q0_bridge.h` and `src/zac_q0_bridge.h`,
  verified identical by reviewer) — keep them in sync or generate one.

## Owner gate (task §6) — next and only step

GATE-Q0-OWNER remains **PENDING_OWNER**. The owner runs
`docs/q0-gentoo-acceptance.md` §3 on Gentoo: verify SHA-256, launch normal
and `--software` modes, confirm workstation/simulator labelling, then — with
the DSP stably powered and **no hardware write testing** — USB discovery
(`0483:5750`) and udev permissions; real read-only interrogation only if H1
is explicitly authorized, stopping after discovery otherwise. H1/H2 are
recorded independently; a successful UI launch closes neither. Q1 is not
authorized by this review.

*Reviewer environment: Ubuntu host, Qt 6.10.2 (host build only), rustc/cargo
1.100.1, Xvfb software rendering, isolated HOME/XDG for packaged-artifact
smokes. Reviewer temp artifacts were kept outside the repo (`/tmp/q0-*`)
and removed after use; the only tracked change is this file.*
