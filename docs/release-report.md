# ZAC Studio 0.1.0 — release report (Phase 6, P6-02 local candidate)

- **Version (all four surfaces):** `0.1.0` — Cargo workspace, Studio crate,
  `apps/studio/package.json`, `tauri.conf.json` (hand-synced; see P6-01 §1.1).
- **Licence status:** **pending owner decision D1** — no `LICENSE` file, no
  manifest `license` fields. This candidate is a local build for review;
  it is not cleared for public redistribution.
- **Supported OS:** Linux amd64 (`.deb`) — tested. **Untested/unsupported:**
  Windows, macOS, Android, iOS. Bluetooth control: evidence-blocked.
  Real ZAC-009 hardware: not accessed (gates H1/H2 `NOT_REQUESTED`); this
  build has no hardware path.
- **Publication state:** **NOT published / no tag / no signing / no store
  submission.** No `dpkg -i`, no system-wide install, no secrets used.

## Artefacts (built 2026-12-29, this host only)

| Artefact | Profile | Size | SHA-256 |
|---|---|---|---|
| `ZAC Studio_0.1.0_amd64.deb` | **release** (candidate) | 4,146,818 B (3.95 MiB) | `0037d9d30f4c656df532e854220f49f8235ea810820be980a8840d86a9706bea` |
| `ZAC Studio_0.1.0_amd64.deb` | debug (second build, update check) | 44,951,490 B (42.87 MiB) | `988d1ab137d97814ef97af188a02958c41fd9b553b2070babfe327657992743b` |

Package metadata (both): `Package: zac-studio`, `Version: 0.1.0`,
`Architecture: amd64`, `Depends: libwebkit2gtk-4.1-0, libgtk-3-0`.
Contents: `/usr/bin/zac-studio` (release binary 14,389,672 B, ELF x86-64
pie, BuildID `8aff863656c2cc9ca638129bc99e57ffda193e2d`, not stripped),
desktop entry, 128×128 icon, gstreamer asset helper. The filename
contains a space — quote it in shell commands. Artefacts were built under
`/tmp` and are **not committed**; rebuild to reproduce (below).

**Profile choice:** the release-profile bundle (no `--debug`) was feasible
(disk/time sufficient) and is the candidate; it received its own
extraction + Xvfb smoke + strings audit in this task, so it is not
"release profile unproven". The debug bundle was also built and used as
the independent second binary for the update-over-data check. Note the
release binary is not stripped (no strip config in the project) — a
future packaging slice may strip it; do not confuse size with signing.

## Build commands (exact, from `apps/studio/`)

```bash
npm ci --offline --ignore-scripts --no-audit --no-fund
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/p6-02-cargo=/build-target \
  --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo \
  --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/p6-02-cargo CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true \
npm run tauri -- build --bundles deb
# release: /tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb
# debug fallback (second build): add --debug
#   -> /tmp/p6-02-cargo/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb
```

Host: Ubuntu 26.04.1 LTS, kernel 7.0.0-48-generic x86_64; Node v22.23.4 /
npm 10.9.9; rustc/cargo 1.100.1; Python 3.14.9. Frontend build inside the
Tauri build: `tsc --noEmit && vite build` OK (JS 583.42 kB / gzip
152.99 kB; accepted >500 kB chunk warning, unchanged).

## Smoke results (extracted package, no system install)

Commands: `dpkg-deb --info/--contents`, `sha256sum`,
`dpkg-deb -x <deb> /tmp/p6-02-deb-extract` (no `sudo`/`dpkg -i`),
`strings` audit, then launch under
`Xvfb :98 -screen 0 1440x1000x24` with isolated
`HOME`/`XDG_DATA_HOME`/`XDG_CONFIG_HOME`/`XDG_CACHE_HOME` under `/tmp`
(fixture/preset env overrides unset),
`WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1`.

- **Render:** PASS — Connection screen shows `0483:5750`,
  `MLPH-EV1.03`, `ZAC009-SIMULATOR`, `APP V0.1.0`, `TRANSPORT: SIMULATOR`,
  badges `SIMULATED DEVICE` / `READ-ONLY` (embedded fixtures; verified by
  screenshot inspection). First paint may be black under software GL;
  a resize/settle renders correctly (observed, then resolved).
- **Strings audit:** PASS — zero hits for host home path, username,
  worktree path, or cargo target path in the extracted binary; only
  remapped `/src/crates/…` source paths remain. No signing keys/tokens.
- **Preset persistence:** PASS (dynamic UI) — on the Presets screen saved
  `P6-02-SmokePreset` → file
  `$XDG_DATA_HOME/com.zac009.studio/presets/preset_1a2c1d56aa1_2.json`
  (68,326 B, sha256
  `9efd85e6620f22dea22d1b64c5c52a60e35bb4324f6beeaaa642bddbe6e95713`,
  `recordKind: zac009.preset.v1`, `schemaVersion: 1`,
  `protocolVersion: 1`, version 1). After quit + relaunch with the same
  binary and same XDG data, the library listed
  "1 local preset record listed" and read-only Inspect showed the detail
  panel. PASS.
- **Update-over-existing-data:** PASS with stated limit — the
  independently built debug binary, extracted separately and launched
  over the **same** XDG data directory, listed and inspected the same
  v1 preset; the preset file SHA-256 was byte-identical before/after.
  Limit: both builds are version 0.1.0 / schema v1 from the same source,
  so this proves cross-binary data survival, **not** a version-upgrade
  migration. A future schema v2 needs a migrator or presets fail closed
  as `unsupported_schema_version` (decision D5).

Not dynamically exercised in this task (covered by automated tests,
honestly not claimed as runtime smoke): plan/apply/verify/restore fault
states (partial/NACK/timeout/readback-mismatch), Analysis proposal
flows end-to-end in the extracted binary, system `dpkg -i` install,
desktop-session launch, other distros/WebKitGTK versions.

## Test counts (actual runs, 2026-12-29, offline)

| Gate | Command | Result |
|---|---|---|
| Fixtures | `python3 scripts/check_fixtures.py` | `73 fixtures, 6 metadata, 26 protocol entries` OK |
| Python reference | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 tests, OK (skipped=7)** (optional Unicorn absent) |
| Frontend | `npm test -- --run` (apps/studio) | **21 files, 198 passed** (incl. axe suite) |
| Frontend build | `npm run build` | OK (chunk-size warning accepted) |
| Studio Rust | `cargo test --offline` (src-tauri, `CARGO_TARGET_DIR=/tmp/p6-02-cargo`) | **99 passed** |
| Workspace Rust | `cargo test --workspace` (root, offline) | **354 passed** (54 suites; re-run to completion after the `ci.sh` background timeout below) |
| fmt / clippy | root `cargo fmt --check` + `clippy --workspace --all-targets -D warnings`; Studio clippy | root clean; Studio clippy clean. **Pre-existing:** Studio-crate `cargo fmt --check` reports drift in 6 files on this host's rustfmt (untouched by P6-02; no Studio source changed) — recorded as a known flaw, not fixed here. |
| `scripts/ci.sh` | `./scripts/ci.sh` | Fixtures + Python + fmt + clippy passed inside it; the workspace-test step was **killed at the harness background time limit** mid-run, then completed via the direct `cargo test --workspace` re-run above (354 passed). No failures were observed before the kill. |

P6-02 changed **no runtime code** — only docs (`docs/user-manual.md`,
this report, README/task-board pointers). Counts therefore match the
accepted Phase 5 exit gate (FE 198/21, Studio 99, workspace 354, Python
308 skipped=7) because the code is unchanged; they were freshly
re-measured here rather than cited.

## Known flaws / safety limits

- Simulator-only; no hardware, USB/HID/UART, Bluetooth, network, or
  telemetry path. ACK ≠ RAM readback ≠ measured audio effect ≠ verified
  EEPROM persistence (`persistedVerified`/`dspAudioEffectVerified`/
  `hardwareValidated` always `false`).
- Analysis is nominal/uncalibrated and proposal-only; SPL calibration
  validation is not implemented.
- Limiter/unknown records r34..r36 are opaque `UNKNOWN`, read-only;
  crossover type/slope and TA encoding remain partially
  `UNKNOWN`/`INFERRED`.
- Unsigned `.deb`; no updater/repository; manual package replacement is
  the update path (presets survive in app-data).
- Release binary not stripped; version hand-synced in 4 files; no SBOM
  yet (decision D4); licence undecided (D1, blocker for public release).
- Pre-existing Studio-crate fmt drift (above); first GitHub Actions
  runner execution still unproven (workflow is a template under
  `docs/architecture/templates/ci.yml`).

## Unsupported list

Windows · macOS · Android · iOS · real hardware (USB HID) · Bluetooth
control · AppImage/other bundle formats · signed/store distribution ·
SPL-calibrated measurement claims.

## Reproduction

```bash
# build (above), then inspect + extract + smoke:
dpkg-deb --info "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb"
sha256sum "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb"
mkdir -p /tmp/zac-deb-smoke && dpkg-deb -x "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb" /tmp/zac-deb-smoke
mkdir -p /tmp/zac-smoke/{home,data,config,cache}
HOME=/tmp/zac-smoke/home XDG_DATA_HOME=/tmp/zac-smoke/data \
XDG_CONFIG_HOME=/tmp/zac-smoke/config XDG_CACHE_HOME=/tmp/zac-smoke/cache \
WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 \
  xvfb-run -a -s "-screen 0 1440x1000x24" /tmp/zac-deb-smoke/usr/bin/zac-studio
# gates: ./scripts/ci.sh · (cd apps/studio && npm test -- --run && npm run build)
#        (cd apps/studio/src-tauri && cargo test --offline)
```

User manual (install/extract/launch, simulator demo, preset
backup/restore, troubleshooting, glossary):
[`user-manual.md`](user-manual.md). Maintainer process (repo map,
firmware profiles/transports, evidence/safety invariants, release
checklist): [`maintainer-guide.md`](maintainer-guide.md).

## Telemetry / secrets / publication

Telemetry: none (no SDK, `ipc:`-only CSP). Secrets: none present or
used. Publication: **none** — no push, tag, signing, upload, or store
action in P6-02. Next steps requiring owner decisions: D1 licence, then
any version/changelog/tag decision (D2); P6-03 maintainer guide + Phase 6
review.
