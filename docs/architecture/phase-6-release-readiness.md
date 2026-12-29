# Phase 6 — Release readiness audit (P6-01)

- **Task:** P6-01 (Phase 6 tasks 1 of 3). Roadmap: §10 in
  [`zac-studio-development-roadmap.md`](zac-studio-development-roadmap.md);
  task board: [`task-board.md`](task-board.md) §Phase 6.
- **Branch / base:** `feat/zac-studio-p6-01` @ `de83409`
  ("docs: start Phase 6 release readiness").
- **Scope of this change:** this audit + a Linux-only GitHub Actions
  workflow template at `docs/architecture/templates/ci.yml` (intended for
  `.github/workflows/ci.yml`; installing it requires `workflow` token scope) + the task-board P6-01 row.
  **No runtime code, no version bump, no license file, no publish, no
  tag, no signing, no hardware access.**
- **Method:** repository inspection plus the cheap offline commands
  re-run on 2026-12-29 in this worktree (see §8). Counts cited from the
  accepted Phase 5 review are labelled as such and were not all re-run.

> Honesty rule for everything below: **ACK ≠ RAM readback ≠ measured
> audio effect ≠ verified EEPROM persistence**, and **Linux desktop
> tested ≠ Windows/macOS/Android/iOS tested**. Windows, macOS, Android,
> iOS, real hardware and Bluetooth control are **untested/unsupported**
> in this build (see §1.5). Nothing in this document claims otherwise.

---

## 1. Current state audit (verified 2026-12-29)

### 1.1 Versions — aligned at `0.1.0`, hand-synced in four places

| Surface | File | Value | Notes |
|---|---|---|---|
| Cargo workspace | `Cargo.toml` `[workspace.package]` | `0.1.0`, edition 2024, `rust-version = 1.85`, `publish = false` | All 7 `crates/zac009-*` members inherit via `version.workspace = true` |
| Studio crate | `apps/studio/src-tauri/Cargo.toml` | `0.1.0`, edition 2024, `rust-version = 1.92`, `publish = false`; own `[workspace]` | `tauri = "=2.13.0"`, `tauri-build = "=2.8.1"` (exact pins); comment notes Tauri 2.13 requires rustc 1.92 |
| Frontend package | `apps/studio/package.json` | `0.1.0`, `"private": true` | React 19.3.1, `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.13.1, Vite 7.3.8, Vitest 5.1.2, axe-core 4.14.1 (devDep) |
| Tauri bundle | `apps/studio/src-tauri/tauri.conf.json` | `version: 0.1.0`, `productName: "ZAC Studio"`, `identifier: com.zac009.studio`, `bundle.targets: ["deb"]` | `bundle.active: true`, icon `icons/icon.png` only |

All four surfaces agree today, but there is **no single source of truth
and no automated consistency check** — a bump must edit four files by
hand (see decision D2, §2).

Firmware / device identity remains `MLPH-EV1.03`
(`fixtures/manifest.json`: firmware `verified-run/input/flash_64k.bin`,
65,536 B, sha256 `97a5085c…b2386`, `VERIFIED_STATIC`). The Python
reference SDK under `python-zac009/` carries no package version field
that the release process consumes; it is preserved reference behaviour,
not a versioned release artefact.

**Toolchain pins:** `rust-toolchain.toml` = channel `stable` +
`clippy`/`rustfmt` components (host at audit time: rustc/cargo
1.100.1). **No Node version pin exists** (no `.nvmrc`, no `engines` in
`package.json`; host: Node 22.23.4 / npm 10.9.9). **No Python version
pin** (host: 3.14.9; the new CI workflow uses 3.12 — the Python suite is
stdlib-only, but the difference is undocumented until now, §7).

**Lockfiles (all committed):**

| Lockfile | State |
|---|---|
| `Cargo.lock` (root workspace) | 7 packages — workspace path members only; external deps resolved at build time |
| `apps/studio/src-tauri/Cargo.lock` | ~97 KB, committed (Studio deps incl. Tauri 2.13.0) |
| `apps/studio/package-lock.json` | 210 packages, committed; the **only** frontend lockfile (no pnpm/yarn) |

### 1.2 Absent artefacts — verified, not assumed

Verified by `find` over the worktree (maxdepth 2, excluding
`node_modules`) and per-manifest greps on 2026-12-29:

| Item | State |
|---|---|
| `LICENSE` / `COPYING` file | **Absent.** No `license` field in `Cargo.toml`, any `crates/*/Cargo.toml`, `apps/studio/src-tauri/Cargo.toml`, or `apps/studio/package.json`. Root `README.md` ends with the prose line "License: Reverse engineering for personal use and compatibility analysis." — **not** a licence grant. Task board already records "License choice before any public release (no license file currently)" as an owner decision. |
| `CHANGELOG` | **Absent** (no file at any depth ≤3). |
| SBOM (SPDX/CycloneDX) | **Absent** (no `*.spdx*`, `*.cdx.json`, `*SBOM*`). |
| `.github/workflows/` CI | **Absent before this change.** Added by P6-01 (§3); first runner execution is still unproven (§7). |
| Signing / updater / publish config | **Absent.** No `TAURI_SIGNING_*`, updater config, Apple/GPG/minisign keys or secrets anywhere in `apps/`, `crates/`, `.github/` (none existed). All Cargo manifests `publish = false`; `package.json` `"private": true`. |
| Release tags / published artefacts | None created by this task; `.deb` artefacts are build outputs under `/tmp`, never committed (`.gitignore` covers `target/`, `node_modules/`). |

### 1.3 `scripts/ci.sh` — the existing offline gate (run 2026-12-29: PASS)

`./scripts/ci.sh` (POSIX sh, `set -eu`, no hardware/network) steps, in
order:

1. `python3 scripts/check_fixtures.py` — deterministic fixture checker
   (§1.4).
2. Python reference tests: `PYTHONPATH=python-zac009 python3 -m unittest
   discover -s python-zac009/tests -q`.
3. `cargo fmt --all -- --check`.
4. `cargo clippy --workspace --all-targets -- -D warnings`.
5. `cargo test --workspace` (root workspace only — **does not run the
   self-contained `apps/studio/src-tauri` crate tests or the frontend
   suite**; see gap G1 in §7).
6. Optional: Unicorn MCU-forwarding regression, only if
   `EMULATOR_PYTHON` is set to an executable — skipped by default.

Re-run evidence (this worktree, 2026-12-29, `CARGO_NET_OFFLINE=true`):
`./scripts/ci.sh` exited **0**; Python suite re-run separately:
**308 tests, `OK (skipped=7)`**. The 7 skips are the optional-Unicorn
tests (no `unicorn` in the offline env) — inherited, pre-existing, and
also reported by every Phase 3–5 review.

Accepted Phase 5 exit-gate counts (cited, **not** re-run by P6-01 —
`phase-5-review.md` @ `6ec9618`, PASS): frontend **198 tests / 21
files** (incl. axe suite), Studio Rust **99 passed**, workspace Rust
**354 passed**, Python **308 (skipped=7)**, fixtures **73 / 6 / 26**.
P6-01 changed no code, so these remain the last full-suite numbers;
P6-02 must re-run everything for its release candidate.

### 1.4 Deterministic fixture checker — `scripts/check_fixtures.py`

Stdlib-only, read-only. Verifies `fixtures/manifest.json`
(schema `zac009-fixture-manifest/1`, `schema_version 1.0.0`,
`missing_expected_assets` empty), the firmware entry, and every
`fixtures` / `metadata_fixtures` file entry (existence, size, sha256),
the structured keys (`firmware_version`, `mode`, `block`, `record`,
`raw_values`, `test_ids`, `provenance`, `evidence_class`,
`limitations`) on every fixture/metadata/protocol entry, frame-hex
length/sync/checksum/terminator structure, and 64-byte protocol
reports. Output on 2026-12-29:

```
fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries
```

Manifest provenance: `generated_at 2026-12-27T05:01:32Z`,
`source_commit d61eac20…`. Counts are **deterministic** (content-hashed,
not mtime-based), so CI can fail closed on any fixture drift.

### 1.5 Tested-target matrix — honest

| Target | State | Evidence |
|---|---|---|
| Linux desktop (Tauri 2 / WebKitGTK), offline simulator | **Tested** | Phase 3–5 reviews; Xvfb runtime captures; debug `.deb` build/extract/smoke (§1.6) |
| Offline responsive web frontend (Vitest/jsdom at 320/360/390px) | **Tested** | 198 tests incl. structural layout checks; 54 committed screenshots are Xvfb **narrow-window** captures, explicitly **not phone captures** (`apps/studio/screenshots/README.md`) |
| Android native build | **Blocked / unsupported** | P5-01 audit: Android SDK/NDK/`adb`/Rust mobile targets absent on host; no build exists or is claimed |
| iOS native build | **Blocked / unsupported** | Linux host, no Xcode; no build exists or is claimed |
| Windows / macOS desktop | **Untested** | No build, no smoke, no CI job; `.deb`-only bundle config |
| Real ZAC-009 hardware (USB HID) | **Not accessed** | Gates H1/H2 `NOT_REQUESTED`; `zac009-usb` is a stub returning `Unsupported` (no `hidapi` dependency by default) |
| Bluetooth control | **Evidence-blocked** | P5-03 verdict: ATS2825 audio name only, no BLE GATT/SPP/vendor control protocol found; no adapter implemented |
| SPL calibration / measured audio effect | **Not implemented / not claimed** | Analysis is nominal, uncalibrated, proposal-only; `calibratedSpl: false` always |

### 1.6 Packaging state — local debug `.deb` only, previously smoked

From Phase 3 review r2 (`phase-3-review-r2.md`, accepted) and
`apps/studio/README.md` backend/packaging section:

- Config: `bundle.active = true`, `targets: ["deb"]`, icon
  `icons/icon.png`; **no AppImage/Windows/macOS targets, no signing, no
  updater**.
- Build (documented, `RUSTFLAGS` path-remap keeps host paths out of the
  binary): `npm run tauri -- build --debug --bundles deb` →
  `ZAC Studio_0.1.0_amd64.deb`, **40.82 MiB**, package `zac-studio
  0.1.0 amd64`, `Depends: libwebkit2gtk-4.1-0, libgtk-3-0`; contents
  `/usr/bin/zac-studio`, desktop entry, 128×128 icon, gstreamer asset
  helper. The binary contains debug info (not stripped) because the
  only smoke-tested build is `--debug`.
- Extracted smoke: `dpkg-deb -x` to a fresh `/tmp` dir, launched under
  Xvfb (`1440x1000x24`) with isolated `HOME`/`XDG_*`, fixture/preset env
  vars unset; rendered embedded-fixture Connection identity
  (`0483:5750`, `MLPH-EV1.03`, `ZAC009-SIMULATOR`); strings audit found
  zero host paths.
- **Caveat carried through Phases 4–5:** full `.deb` rebuilds were
  repeatedly **not re-attempted** because the host `/tmp` volume is
  quota-tight; the config is unchanged since the r2 smoke, but a fresh
  P6-02 rebuild is required for any release candidate (see §4, §7).

### 1.7 Telemetry, network surface, secrets

- **No telemetry.** No analytics/telemetry SDK in `package.json`
  dependencies or `[dependencies]`; greps for `telemetry`,
  `sentry`, `posthog`, `mixpanel` over `apps/studio/src` + `crates/`
  return only `ANALYTICS_STORAGE_NOTE` — a UI string stating that
  *local measurement analysis* (CSV/WAV in the Analysis screen) is held
  in memory and not persisted. It is not product analytics.
- Tauri capability is minimal: `core:default` only for the main window
  ("No shell, filesystem, HTTP, process or HID plugins"). CSP
  `connect-src` is `ipc:` / `http://ipc.localhost` only. Diagnostics
  export is an in-memory, path-free JSON string; Analysis file reads
  are browser-renderer-local (FileReader), writes are browser
  Copy/Download only.
- **No secrets in repo:** no signing keys, tokens, `.env` files, or CI
  secret references; `publish = false` / `"private": true` everywhere.
  Default posture is **no telemetry**, matching roadmap §10 ("Default
  no telemetry; opt-in if separately requested").

### 1.8 Preset persistence (release-relevant state)

- Presets live under the Tauri app-data `presets/` directory
  (`app.path().app_data_dir().join("presets")` →
  `~/.local/share/com.zac009.studio/presets` on Linux; overridable via
  `ZAC_STUDIO_PRESET_DIR` for tests/smoke). Drafts and imported
  measurements are **session-only** (never persisted).
- Record format: `PRESET_RECORD_KIND = "zac009.preset.v1"`,
  `PRESET_RECORD_SCHEMA_VERSION = 1` (`dto_ops.rs`); strict JSON
  (`deny_unknown_fields`), 1 MiB cap, atomic no-overwrite commits,
  symlink/traversal rejection. A schema mismatch fails closed as
  `unsupported_schema_version` — user presets are **never overwritten**
  by saves (each save = new immutable versioned record).

---

## 2. Release decisions needed (owner)

P6-01 **documents** these; it does not decide them. P6-02 (release
candidate) and any public release are blocked on D1 at minimum.

| # | Decision | Options / impact | P6-01 recommendation (non-binding) |
|---|---|---|---|
| D1 | **Licence** | MIT / Apache-2.0 / BSD-3-Clause / proprietary all-rights-reserved. Impact: no licence file = no lawful public redistribution; `publish=false` already blocks crates.io; dependency licences (Tauri, React, serde…) are permissive, so any of the permissive options is compatible. The reverse-engineered protocol/fixture content may need its own notice. Task board already lists this as an owner decision. | Owner picks; then add `LICENSE` + `license` fields to all manifests + provenance note for fixtures. **Do not pick unilaterally in P6-01.** |
| D2 | Versioning + changelog policy | Today `0.1.0` is hand-synced ×4 (§1.1), no `CHANGELOG`. Options: SemVer with `CHANGELOG.md` (Keep-a-Changelog format) from the first tagged RC; single-source the version (script or CI assertion that all four surfaces match). | Adopt SemVer + Keep-a-Changelog at P6-02; add a CI/test assertion for version agreement before any tag. |
| D3 | Supported-platform scope | Linux desktop (amd64 `.deb`) is the only tested target. Windows/macOS/Android/iOS = unsupported/untested (§1.5). | Ship-claim = "Linux amd64, simulator-only" until real tested evidence exists on other OSes. |
| D4 | SBOM approach | Offline generation (e.g. from `Cargo.lock` + `package-lock.json` via `cargo metadata`/license listing, CycloneDX/SPDX output committed as a release artefact) vs CI-generated artefact per release. Offline tooling needs a one-time tool install (network once); publishing the SBOM needs no network. | Generate offline in P6-02/P6-03 from the three lockfiles and attach to the release report; regenerate on every dependency change. Decide format (CycloneDX recommended). |
| D5 | Backup/restore + preset migration policy | Presets = plain files in app-data `presets/` (§1.8); backup = copy that directory. Schema v1 is fail-closed (`unsupported_schema_version`). Any future schema v2 needs a migrator or presets strand on upgrade. | Policy: upgrades must list-and-load v1 presets read-only at minimum; never overwrite/delete user presets silently; document backup path in the user manual (P6-02). Test in §4. |
| D6 | Telemetry | Default none (current, §1.7). Roadmap §10: opt-in only if separately requested. | Keep default-none; any future opt-in is a separate owner decision + ADR. |

---

## 3. CI matrix plan + implemented Linux workflow

### 3.1 What was added (this change)

**Scope note:** the workflow is committed as `docs/architecture/templates/ci.yml`
rather than `.github/workflows/ci.yml` because this repository's GitHub OAuth
token lacks `workflow` scope; the push was rejected by GitHub policy. A
maintainer with workflow scope can copy it to `.github/workflows/ci.yml` after
review. No workflow was executed here (G2).

The template — name `ci`; triggers `push`,
`pull_request`, `workflow_dispatch`; `permissions: contents: read`
(read-only, no publish/signing surface); concurrency group cancels
superseded runs; job timeout 45 min; **single job `linux-offline` on
`ubuntu-latest`**:

1. `actions/checkout@v4`
2. `actions/setup-python@v5` (Python 3.12)
3. `actions/setup-node@v4` (Node 22, npm cache keyed on
   `apps/studio/package-lock.json`)
4. `dtolnay/rust-toolchain@stable` with `clippy, rustfmt` (respects
   `rust-toolchain.toml`)
5. `actions/cache@v4` for `~/.cargo/registry`, `~/.cargo/git`, `target`
   (cache is optional optimisation; cache misses still work)
6. `npm ci --ignore-scripts --no-audit --no-fund` in `apps/studio`
   (installs from the committed lockfile; `--ignore-scripts` avoids
   running dependency lifecycle scripts)
7. Frontend tests: `npm test -- --run` — this **includes the axe
   accessibility suite** (`src/test/accessibility.test.tsx`, axe-core
   4.14.1). There is no separate axe npm script in `package.json`
   (verified), so no extra step is needed or claimed.
8. Frontend build: `npm run build` (`tsc --noEmit && vite build`).
9. `./scripts/ci.sh` with `PYTHON_BIN=python3` — fixture checker +
   Python suite + `cargo fmt --check` + clippy `-D warnings` +
   workspace tests (§1.3). This is the same entry point developers run
   locally, so local and CI results are directly comparable.

**No secrets, no publish, no signing, no artefact upload.** First-runner
status is unproven until the branch is pushed and a run executes (§7);
the workflow itself cannot be executed from this offline worktree.

Network honesty: `./scripts/ci.sh` is offline *given installed
dependencies*. On a GitHub runner, `npm ci` and the first Cargo fetch
necessarily use the network to install pinned dependencies from the
lockfiles — that is package installation from the lockfiles, not app
telemetry and not a test-time network dependency of the suites
themselves. The `--offline` flags used locally
(`CARGO_NET_OFFLINE=true`, `npm ci --offline`) are deliberately **not**
in the workflow, so the workflow is runnable exactly as written.

### 3.2 Matrix plan (future, evidence-gated)

| Job | Runner | Status |
|---|---|---|
| Linux offline (Python + Rust workspace + frontend + fixtures) | `ubuntu-latest` | **Implemented (§3.1)**; first run pending push |
| Studio-crate Rust tests (`apps/studio/src-tauri`) | `ubuntu-latest` | Not in CI yet — gap G1 (§7); add in P6-02 once the Linux job is green |
| Windows desktop build/smoke | `windows-latest` | **Explicitly not claimed** — untested, no evidence; add only after a real tested build exists |
| macOS desktop build/smoke | `macos-latest` | **Explicitly not claimed** — untested, no evidence |
| Android/iOS | — | Blocked (no SDK/NDK/Xcode, P5-01); offline web frontend remains the tested mobile-adjacent target |
| Hardware tests (H1/H2) | — | Excluded from normal CI by policy (roadmap §10); only under explicit owner-approved gates |

No cross-platform claim is made anywhere in the workflow: the matrix
lists exactly one OS because exactly one OS is tested.

---

## 4. Packaging / install / update smoke plan (for P6-02 — not executed here)

No build or publish is performed by P6-01. The plan below uses only
commands already documented in `apps/studio/README.md` and
`phase-3-review-r2.md`, from the actual `tauri.conf.json`
(`bundle.targets: ["deb"]`).

### 4.1 Build the Linux artefact (exact, from `apps/studio/`)

```bash
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/zac-studio-target=/build-target \
  --remap-path-prefix=$HOME=/build \
  --remap-path-prefix=$HOME/.cargo=/cargo \
  --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/zac-studio-target CARGO_INCREMENTAL=0 \
npm run tauri -- build --debug --bundles deb
# -> /tmp/zac-studio-target/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb
```

Notes for P6-02: `--debug` is the only configuration with smoke
evidence (§1.6; unstripped, ~40.8 MiB). A release-profile build
(dropping `--debug`) is a **new, unproven configuration** and must get
its own extraction smoke + strings audit before being called a release
candidate. Host `/tmp` quota has repeatedly blocked rebuilds — free
space first or use a larger scratch target dir, and clean up after.

### 4.2 Inspect + extract without mutating the system (no `sudo`/`dpkg -i`)

```bash
dpkg-deb --info "ZAC Studio_0.1.0_amd64.deb"     # Package/Version/Arch/Depends
dpkg-deb --contents "ZAC Studio_0.1.0_amd64.deb" # file listing
sha256sum "ZAC Studio_0.1.0_amd64.deb"           # record in release report (§6)
dpkg-deb -x "ZAC Studio_0.1.0_amd64.deb" /tmp/zac-deb-smoke
```

`dpkg-deb -x` extraction is the safe smoke path: it installs nothing
system-wide. A real `dpkg -i` system install is out of scope unless the
owner explicitly approves it for a throwaway environment.

### 4.3 Launch smoke under Xvfb (isolated profile)

```bash
mkdir -p /tmp/zac-smoke/{home,data,config,cache,presets}
HOME=/tmp/zac-smoke/home XDG_DATA_HOME=/tmp/zac-smoke/data \
XDG_CONFIG_HOME=/tmp/zac-smoke/config XDG_CACHE_HOME=/tmp/zac-smoke/cache \
ZAC_STUDIO_PRESET_DIR=/tmp/zac-smoke/presets \
WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 \
  xvfb-run -a -s "-screen 0 1440x1000x24" /tmp/zac-deb-smoke/usr/bin/zac-studio
# Expect: Connection screen with 0483:5750 / MLPH-EV1.03 / ZAC009-SIMULATOR
# (embedded fixtures; both fixture/preset env overrides unset in the r2 smoke)
```

Then, inside the running app: save a preset → quit → relaunch with the
**same** isolated `presets/` dir → preset still listed/loadable
(persistence check). For the update check: extract a second build over
a *fresh* directory but reuse the **same** `XDG_DATA_HOME` → v1 presets
still list and load (migration check, D5). Record versions + sha256 of
both artefacts.

### 4.4 What this host can / cannot verify

| Can verify here | Cannot verify here |
|---|---|
| `.deb` build, metadata, contents, checksum | System install (`dpkg -i`) / desktop-session launch |
| Extracted binary launch + render under Xvfb | Other distros' WebKitGTK/GTK versions |
| Preset save→restart→load; upgrade-over-existing-data listing | Windows/macOS/Android/iOS anything |
| Strings audit (no host paths) | Real-hardware behaviour (H1/H2 not requested) |

No signing secrets and no package repository are involved at any step.

---

## 5. Maintainer guide outline (for P6-03 — outline only)

Structure P6-03 should follow; headings are the required content, not
yet written prose.

1. **Adding a firmware profile** — touch points: `crates/zac009-core`
   (field codecs/evidence metadata), `fixtures/manifest.json` +
   `scripts/check_fixtures.py` (schema keys, provenance string, hashes),
   embedded copies `apps/studio/src-tauri/fixtures/` (byte-identical to
   `python-zac009/export-01/` originals, pinned by the boundary test),
   `python-zac009/docs/field-evidence-matrix.md`. Rules: new captures
   get provenance + evidence class; never edit a fixture in place —
   add a new hashed entry.
2. **Adding a transport** — implement the `zac009-transport` traits;
   keep hardware access behind explicit owner gates (H1 read-only
   before H2 write); `zac009-usb` stays stub-`Unsupported` until a
   gated `hidapi` implementation is approved. Offline tests must never
   open HID/USB/UART.
3. **Adding a verified field** — evidence ladder
   `VERIFIED_STATIC → VERIFIED_RUNTIME → INFERRED → UNKNOWN`
   (ADR-0003); a field becomes writable only with runtime evidence +
   fault-injection tests; **unknown/limiter records stay read-only**
   (roadmap §10, AGENTS.md safety rules); ACK ≠ readback ≠ audio
   effect ≠ persistence must stay separately labelled.
4. **Expanding evidence ranges** — extend fixtures + manifest first,
   then codecs, then UI; every range change needs golden-vector tests
   and a `check_fixtures.py` pass.
5. **Tests/fixtures requirements** — `./scripts/ci.sh` green; FE
   `npm test -- --run` + `npm run build`; Studio crate tests; fixture
   hashes regenerated *from files* (never hand-edited); screenshots
   re-taken via `apps/studio/scripts/capture-*.sh` with isolated
   `/tmp` profiles.
6. **Release duties pointer** — link §6 template; no publish/tag/sign
   without owner approval.

---

## 6. Release report template (for P6-02/P6-03)

Copy this skeleton into `docs/architecture/phase-6-release.md` when a
candidate exists. P6-01 intentionally ships it **blank of results**.

```markdown
# ZAC Studio <version> — release report (Phase 6)
- Version (all four surfaces, §1.1): …
- Licence status: … (D1 — file + manifest fields, or "unlicensed: not for redistribution")
- Supported OS: Linux amd64 (.deb) — tested. Untested/unsupported: Windows, macOS, Android, iOS.
- Test counts (actual, this candidate): fixtures N/N/N · Python N (skipped N) ·
  workspace Rust N · Studio Rust N · frontend N files/N tests (axe included) · fmt/clippy: …
- Known flaws / safety limits: simulator-only; no hardware path; ACK≠readback≠
  persistence≠audio effect; Analysis nominal/uncalibrated; limiter UNKNOWN/read-only; …
- Artefacts: file name · size · sha256 · build command (§4.1) · repro instructions
- Telemetry: none (default; no opt-in in this build)
- SBOM: … (D4) · Preset-schema version: 1 · migration check result: …
- Publication state: NOT published / no tag / no signing — pending owner approval.
```

---

## 7. Risks / blockers

| # | Item | Severity for release |
|---|---|---|
| B1 | **No licence decision (D1).** No `LICENSE`, no manifest `license` fields; root README is prose, not a grant. Public redistribution is not lawful until the owner decides. | **Blocker for public release** (not for local RC) |
| B2 | **Untested OS/mobile/hardware.** Windows/macOS/Android/iOS unbuilt; Bluetooth evidence-blocked; H1/H2 not requested. Any non-Linux claim would be false. | Blocker for non-Linux scope |
| G1 | **`scripts/ci.sh` coverage gap.** It does not run Studio-crate tests or frontend tests/build (self-contained workspace). The new workflow (§3.1) closes the frontend half; Studio-crate CI is still missing. | Medium — close in P6-02 |
| G2 | **Workflow unproven on a runner.** YAML parses locally, but no GitHub run has executed it (branch not pushed; pushing is out of scope for P6-01). First-run failures (cache keys, tool versions) are possible. | Medium — verify on first push |
| G3 | **`.deb` rebuild fragility.** Repeatedly blocked by host `/tmp` quota in Phases 4–5; only the Phase-3 `--debug` configuration has smoke evidence. Release-profile builds are unproven. | Medium — P6-02 must rebuild + smoke |
| G4 | **Version hand-sync ×4 + no changelog** (§1.1, D2); **no SBOM** (D4). | Low until first tag; then Medium |
| G5 | **Preset schema v1 strict-fail** (`unsupported_schema_version`): any future schema change strands existing presets unless a migrator ships (D5). | Low now; design before v2 |
| G6 | **Unpinned Node/Python versions** (no `.nvmrc`/`engines`; CI picks Node 22 / Python 3.12, host audit used Node 22.23 / Python 3.14.9). Stdlib-only Python + lockfile-pinned npm keep risk low. | Low |
| G7 | **Root `Cargo.lock` is path-only** (7 packages): external Rust deps resolve at build time, so lockfile-exact reproducibility for the workspace depends on the indexes/cache used. | Low (offline cache is the control) |
| — | No signing/updater/repository (by design, §1.7). Updates are manual `.deb` replacement; presets survive because they live in app-data, not inside the package (§1.8, §4.3). | Accepted constraint |

**No red flags found in the audited surface:** no secrets committed, no
telemetry, no hardware path in the shipped app, no unverified
limiter/unknown record exposed as writable (dry-run plans accept only
narrow typed fields; Analysis is proposal-only). Gates H1/H2 remain
`NOT_REQUESTED`.

---

## 8. Verification log (this audit)

Commands actually run in this worktree on 2026-12-29 (offline; no
hardware/HID/USB/Bluetooth/network device access; no installs):

| Check | Result |
|---|---|
| `python3 scripts/check_fixtures.py` | `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries` (exit 0) |
| `./scripts/ci.sh` (`CARGO_NET_OFFLINE=true`) | exit **0** (fixture checker + Python + fmt + clippy + workspace tests; Unicorn step skipped, `EMULATOR_PYTHON` unset) |
| `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **308 tests, `OK (skipped=7)`** |
| Absence checks (`find` for LICENSE/CHANGELOG/SBOM; grep for `license` fields, telemetry SDKs, signing config) | Absent as recorded in §1.2 / §1.7 |
| Version reads (Cargo workspace, Studio crate, `package.json`, `tauri.conf.json`) | All `0.1.0` (§1.1) |
| `.github/workflows/ci.yml` (template at `docs/architecture/templates/ci.yml`; see scope note) YAML parse (`python3` + PyYAML 6.0.4 `safe_load`) | Parses; name/triggers/permissions/single `ubuntu-latest` job verified (§3.1). Not executed on a runner (G2) |
| Markdown link check (relative links in this file) | No broken links |
| `git diff --check` | Clean (re-checked before commit) |

Not re-run by P6-01 (changed no code): frontend Vitest/build (no
`node_modules` in this worktree; instructions only), Studio-crate Rust
tests, `.deb` rebuild/smoke (§4 is a plan), Unicorn emulator suite
(optional venv absent). Cited Phase 5 counts (§1.3) are labelled as
cited, not re-measured.

**Exit gate P6-01:** audit + Linux workflow + task-board update
committed on `feat/zac-studio-p6-01`; no publication/tags/signing.
Next: P6-02 (local release candidate + smoke, §4) once the workflow's
first runner execution is observed; D1 (licence) remains an owner
decision before any public release.