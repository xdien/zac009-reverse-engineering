# ZAC Studio — Maintainer Guide

- **Audience:** anyone maintaining or extending this repository (ZAC Studio
  for ZULEX ALFINE / CARDA ZAC-009, firmware `MLPH-EV1.03`).
- **Authority:** owner roadmap
  [`architecture/zac-studio-development-roadmap.md`](architecture/zac-studio-development-roadmap.md)
  (§2 layer boundaries, §2.3 safety semantics, §10 Phase 6) and the current
  task in [`architecture/task-board.md`](architecture/task-board.md).
  ADRs: [`ADR-0001`](architecture/ADR-0001-workspace-and-layering.md) …
  [`ADR-0006`](architecture/ADR-0006-worktrees-and-integration.md).
- **Status at writing (2026-12-29):** Phase 6. Local simulator-only Linux
  release candidate `0.1.0`; see [`release-report.md`](release-report.md)
  (artefact hashes, build/smoke) and [`user-manual.md`](user-manual.md)
  (end-user install/use). This guide is the maintainer counterpart.

> **Non-negotiable (from `AGENTS.md` / roadmap §2.3):** default read-only;
> no hardware writes, reset/power-cycle, debug attach, UART injection,
> flashing, EEPROM mutation, blind probing or automatic validation without
> explicit owner approval for the exact scope. ACK ≠ RAM readback ≠
> measured audio effect ≠ verified EEPROM persistence — never collapse
> these states. Unknown/limiter records stay read-only. Preserve
> `python-zac009/` reference behaviour and all existing evidence.

---

## 1. Repo map

### 1.1 Rust workspace (`crates/`, root `Cargo.toml`)

Seven members, edition 2024, workspace `rust-version = 1.85`,
`publish = false`, `unsafe_code = "forbid"` for the whole workspace; the
root workspace is path-only/std-only (no external crates — `Cargo.lock`
holds just the 7 members). Add a dependency only with explicit need plus
licence/reproducibility review (ADR-0001).

| Crate | Owns | Boundary rule |
|---|---|---|
| `zac009-protocol` (`crates/zac009-protocol/src/`) | Pure binary codecs: `77 77 77 EE` sync, 64-byte reports (`HID_REPORT_SIZE`), checksums, typed requests/responses, ACK parsing. `APP_VERSION = b"MLPH-EV1.03"` lives here. | No HID, filesystem, UI or async runtime. Never panic on untrusted input. |
| `zac009-transport` (`src/lib.rs`) | The `Transport` trait (`identity`/`state`/`send`/`receive`/`close`), bounded messages (`MAX_MESSAGE_BYTES = 4096`), `DeviceIdentity`, `ConnectionState`, typed `TransportError`. | Adapters own framing (report IDs, fragmentation); the trait must not assume HID. |
| `zac009-core` (`src/`) | Session lifecycle over `Transport` (`session.rs`), typed field codecs + evidence metadata (`fields/`, `evidence.rs`), mutation safety (`safety.rs`), dry-run/write plans (`plan.rs`), snapshots (`snapshot.rs`). | One session per device; transactions serialized; no hardware/filesystem access of its own. |
| `zac009-usb` (`src/`) | Offline USB-HID adapter boundary: `HidBackend`/`HidIo` traits, expected config (VID `0x0483`, PID `0x5750`, iface 0, 64 B, no report-ID byte), mock backend for tests. Production backend is `NoNativeBackend` → structured `Unsupported`; the `hidapi` feature is a placeholder stub only. | `IS_SIMULATED = false`: never claims to be a simulator; OPEN must never write/probe/reset. |
| `zac009-simulator` (`src/`) | Pure in-memory stateful mock device + fault injection + nominal PEQ model; implements the same `Transport` contract. | Distinct from the Python Unicorn emulator; simulated response is labelled nominal, never a measurement. |
| `zac009-analysis` (`src/`) | Offline measurement math: FFT/windowing, transfer response, WAV/CSV validation, deterministic Auto EQ and Auto TA proposals (`auto_eq.rs`, `auto_ta/`). | Independent of hardware/UI; proposal-only output (see §4). |
| `zac009-cli` (`src/`) | Headless `zac009` binary: JSON commands (devices/info/read/snapshot/diff/validate/plan/simulator/diagnostics) over the simulator. | Zero A1 frames unless explicit `--confirm <plan_id>`; see `crates/zac009-cli/README.md`. |

Dependency direction (no cycles): `cli → core/protocol/simulator/transport`,
`core → protocol/transport`, `simulator → protocol/transport/analysis`
(core only as dev-dependency), `usb → protocol/transport`. The app must
stay usable **easily** without the UI: keep the public APIs usable
separately from Tauri (ADR-0001).

### 1.2 Studio app (`apps/studio/`)

- **Frontend** (`apps/studio/src/`): React 19 + TypeScript + Vite. Drafts
  are session-memory only (`studioDraftStore.tsx`, `draftHistory.ts`);
  screens are typed DTO consumers via `src/api/client.ts` + `types.ts` —
  **no raw protocol generation in the frontend** (roadmap §2.2).
- **Tauri shell** (`apps/studio/src-tauri/`, separate self-contained
  workspace, `rust-version = 1.92` because Tauri 2.13 requires it;
  `tauri = "=2.13.0"`, `tauri-build = "=2.8.1"` exact pins): all frontend
  access goes through the narrow typed commands in `src/commands.rs`
  (27 `studio_*` commands: connection/diagnostics/read/overview,
  presets, plan/apply/verify/restore, lifecycle invalidation,
  measurement import/list/preview/delete, Auto EQ / Auto TA proposals).
  The dedicated I/O-worker pattern of ADR-0002 applies: blocking device
  work never runs on the UI thread.
- **Capability boundary** (`src-tauri/capabilities/default.json`):
  `core:default` for the main window only — *"No shell, filesystem, HTTP,
  process or HID plugins"*. CSP allows only `ipc:` connect sources
  (`src-tauri/tauri.conf.json`). Widening this is a security review, not
  a convenience change.
- **Persistence:** local presets are files under Tauri app-data
  `presets/` (`recordKind: zac009.preset.v1`, `schemaVersion: 1`, 1 MiB
  cap, no-overwrite). Drafts and imported measurements are session-only.
- **Contracts:** `apps/studio/contracts/*.json` goldens pin the
  command/DTO boundary, exercised by `src-tauri/tests/contracts.rs` /
  `boundary.rs` and the Vitest contract suites. Change a DTO → change
  the golden in the same commit, and say why.
- Two read sessions over one simulator handle in the shipped app: a
  permanent `WritePolicy::ReadOnly` session for reads, plus a separate
  write-enabled simulator session used only by explicit confirmed
  apply/restore (see [`../apps/studio/README.md`](../apps/studio/README.md)).

### 1.3 Python reference, fixtures, tests, docs ledger

- `python-zac009/` — preserved reference SDK (`zac009/` facade + CLI,
  `zac009_sdk/` codecs/safety/mock), evidence docs
  (`python-zac009/docs/field-evidence-matrix.md`,
  `EVIDENCE.md`), offline examples and the stdlib test suite. It is the
  differential oracle for the Rust port: **do not change its behaviour**
  to make Rust tests pass; golden vectors must match Python bytes.
  Ordinary desktop distribution has no Python runtime dependency.
- `fixtures/manifest.json` — the machine-readable provenance index
  (schema `zac009-fixture-manifest/1`, `schema_version 1.0.0`); see §5.
  The app embeds byte-identical copies of
  `python-zac009/export-01/bank-03.bin` / `bank-04.bin` under
  `apps/studio/src-tauri/fixtures/` (SHA-256 pinned by tests) — never
  edit either copy independently.
- Tests: `crates/*/tests/`, Python `python-zac009/tests/`,
  Studio `apps/studio/src-tauri/tests/` + Vitest `apps/studio/src/test/`
  (incl. the axe accessibility suite). Offline entry point
  [`../scripts/ci.sh`](../scripts/ci.sh); checker
  [`../scripts/check_fixtures.py`](../scripts/check_fixtures.py).
- `docs/architecture/` — roadmap, ADRs, task board, per-phase
  readiness/review docs. This is the ledger: every task updates its
  task-board row and, where behaviour/evidence claims change, the
  relevant phase doc. Historical reverse-engineering reports at the
  repo root are evidence — preserve them, do not silently rewrite.

**Safety gates reminder:** hardware gates **H1** (read-only real-device
comparison) and **H2** (minimal write/readback/restore) are
`NOT_REQUESTED` (task board). The shipped build has no hardware path:
`zac009-usb` returns `Unsupported` and the app talks only to the
simulator.

---

## 2. Adding a firmware profile

There is **no pluggable profile registry today**: `MLPH-EV1.03` is the
single verified profile, hard-gated in two places — `APP_VERSION`
(`crates/zac009-protocol/src/lib.rs`, the `A2/09/04` version payload)
and `Session::open` (`crates/zac009-core/src/session.rs`), which requires
VID `0x0483` / PID `0x5750` **and** an exact `MLPH-EV1.03` reply; any
mismatch forces read-only (unknown firmware ⇒ read-only, roadmap §2.3).
Adding a profile means extending those gates deliberately, not
configuring a string.

Procedure:

1. **Evidence first.** Land the firmware dump/capture and its analysis
   as repo artifacts with hashes; record it in
   `fixtures/manifest.json` (ADR-0004): `path`, `size`, `sha256`,
   `kind`, `provenance` (cite an existing artifact/doc/test),
   `evidence_class`, `limitations`, `firmware_version`, and
   `mode`/`block`/`record`/`raw_values`/`test_ids` (`null` = not
   established; never invent a value to fill a gap). Real captures and
   `SYNTHETIC` generated stimuli are different classes — synthetic data
   is never hardware evidence. Never edit a fixture in place: add a new
   hashed entry. Then `python3 scripts/check_fixtures.py` must pass.
2. **Gating/profile records safely.** New firmware ⇒ default-deny:
   extend the exact-version checks (`APP_VERSION`, session open) only
   for the evidenced version; unknown firmware/records remain read-only
   with raw bytes preserved. Mirror the profile in
   `python-zac009/docs/field-evidence-matrix.md` **and** the Rust
   `FIELD_EVIDENCE` table (`crates/zac009-core/src/evidence.rs`) — the
   two must not drift. Embedded app fixtures are updated only as
   byte-identical copies of tracked originals.
3. **Fields stay evidence-labelled** (§4): no fabricated fields, names
   or ranges. A field becomes a writable control only with runtime
   evidence **plus** fault-injection tests; until then it is decoded
   read-only (or shown as opaque raw bytes) and RMW preserves it.
4. **Compatibility tests/contracts:** golden protocol vectors matching
   the Python reference bytes for the same input (ADR-0004); negative
   tests that a wrong version/identity yields read-only or refusal with
   zero writes; Studio contract goldens updated if DTOs change.
5. **Hardware gates:** real-device verification needs owner approval
   per exact scope — **H1 read-only before H2 write**, with a verified
   backup snapshot captured before any write and restore preconditions
   proven (§4). **Never auto-write**: opening a known profile must not
   enable mutation by itself; writes still go through the
   dry-run → confirmation → apply → readback pipeline.

---

## 3. Adding a transport (e.g. a future native Bluetooth/USB bridge)

Implement the existing contract boundary; do not fork the domain model
(ADR-0002):

1. **Implement `zac009_transport::Transport`** (`identity`, `state`,
   `send`, `receive`, `close` with explicit `Duration` deadlines and
   typed `TransportError`s), one `&mut self` I/O owner, bounded
   messages. For a USB-HID-shaped adapter, implement `HidBackend`/
   `HidIo` in `zac009-usb` instead (one 64-byte report per call; the
   adapter owns report-ID/framing translation; core owns frame
   reassembly). A future BLE/SPP transport implements its **own
   discovered framing/codec** — never assume BLE/SPP is USB HID
   tunnelled unchanged, and never forward raw HID frames to the frontend.
2. **Mock/simulator first.** Land a scripted in-memory transport
   (pattern: `crates/zac009-simulator/src/transport.rs`, the mock
   `HidBackend` in `zac009-usb` tests, core's scripted-transport tests)
   and full offline tests before any native backend exists. Offline
   tests must never open HID/USB/UART/Bluetooth.
3. **Read-only/passive gates before writes.** New transports start
   `ConnectionState::ReadOnly`/`WritePolicy::ReadOnly`; identity and
   firmware are verified before any write capability (same session-open
   rules as §2). Writes additionally require per-operation owner
   approval through the plan pipeline (§4) — transport availability
   alone never authorizes a write, and no auto-retry after a timeout
   (delivery state is unknown until readback).
4. **Platform permissions stay narrow.** Keep Tauri capabilities at
   `core:default` unless a reviewed need arises; OS permissions
   (USB/Bluetooth/location as applicable) are requested minimally, for
   the exact device class, and documented. No shell/filesystem/HTTP
   plugins as a side effect.
5. **Bluetooth specifically:** control may be implemented **only if a
   control protocol is evidenced**. Current verdict (P5-03,
   [`phase-5-bluetooth-discovery.md`](architecture/phase-5-bluetooth-discovery.md)):
   ATS2825 "dsp play" proves Bluetooth **audio** only; no BLE GATT/SPP/
   vendor control protocol was found, so no adapter exists and none
   should be stubbed as if functional. Any future work starts from the
   passive-discovery plan in that document under a separate owner gate.
6. **Required transport tests:** disconnect mid-transaction (pending
   work freezes, nothing replays on reconnect), ordering/serialization
   (one transaction at a time, response-context matching, stale/late
   responses dropped rather than applied), duplicate suppression
   (single-use plans/apply attempts; duplicate/late replies cannot
   execute a second write), timeout-after-send ⇒ `UNKNOWN` state with
   no blind retry/rollback, and message-size bounds.

---

## 4. Verified fields, evidence ranges & safety invariants

### 4.1 Evidence labels (ADR-0003)

Core classes (`crates/zac009-core/src/evidence.rs`, `EvidenceClass`):
`VERIFIED_STATIC` (firmware/dump/datasheet citation),
`VERIFIED_RUNTIME` (observed on the physical unit, documented scope
only), `OFFLINE_EMULATED` (emulator/harness reproduction — not physical
proof), `INFERRED` (engineering inference; legacy `HYPOTHESIS`),
`UNKNOWN` (insufficient evidence). `SYNTHETIC` is an auxiliary fixture
marker only and can **never** be promoted to a hardware class. Legacy
Python confidence strings are preserved verbatim and never
auto-upgraded (`verified-static` → `VERIFIED_STATIC`; `unverified-*` /
`verified-dynamic-offline` map conservatively to `UNKNOWN`).

### 4.2 Ranges: nominal/representable ≠ verified

`FieldEvidence` tracks axes **separately**: function, numeric encoding,
`transport_range` (wire-representable), `candidate_range`
(documented/static), `software_range` (sanity limits),
`TestedScope` (channel/block/record + discrete values or continuous
window actually runtime-tested), and `persistence_verified`. Example
of the discipline: only H3 Bank04 block 2 record r17 PEQ values are
runtime-verified; most encodings are `INFERRED`/nominal. Never treat
u16 max, a UI slider range, or a successful ACK as a safe DSP range
(roadmap §2.3). Expanding a range = fixture + manifest evidence first,
then codec, then UI, with golden-vector tests.

### 4.3 Mutation pipeline (invariants, do not weaken)

`zac009-core` (`plan.rs`, `safety.rs`, `session.rs`) + Studio service:

1. **Dry-run by default.** A `WritePlan` binds target identity,
   firmware, mode, bank/block/record, current raw snapshot (predecessor
   bytes), desired changes, exact byte diff, expected readback and
   evidence/risk class. Planning sends **zero** write frames.
2. **Explicit confirmation** bound to session + plan id + predecessor
   bytes; the predecessor is re-read immediately before apply. Stale,
   expired, reused or lifecycle-invalidated plans are rejected with
   zero writes (`stale_plan`).
3. **RMW preservation:** untouched bytes, padding and unknown records
   are preserved verbatim; only narrow typed fields inside
   `validate_record_mutation` may change. Unknown/reserved records are
   read-only; limiter-associated records r34..r36 are opaque `UNKNOWN`
   (`LIMITER_CONTROLS_WRITABLE = false`) and must never gain writable
   controls without runtime evidence. Crossover type/slope and TA
   encoding remain partially `UNKNOWN`/`INFERRED` — presented as such.
4. **Readback verification is separate** from apply: fresh RAM readback
   is compared to the expected block; `persistedVerified` /
   `dspAudioEffectVerified` / `hardwareValidated` stay `false` unless
   independently evidenced (they always are `false` in this build).
5. **Restore is its own explicit operation** (own plan + confirmation +
   predecessor verification + per-record reporting); apply never
   auto-restores, and partial completion is reported, never dressed up
   as atomic. Timeout after a possible write ⇒ state `UNKNOWN` until
   explicit readback; no blind retry, no blind rollback.
6. **Lifecycle invalidation:** suspend/hide/disconnect bumps the Studio
   lifecycle generation (`studio_lifecycle_invalidate`); every plan
   from an older generation becomes `stale_plan`
   (`lifecycle_invalidated`) with zero writes, and resume reloads reads
   only — **no stale-write replay**.

### 4.4 Analysis limits (fail-closed)

`zac009-analysis` + the Studio Analysis bridge are **proposal-only**:
zero device/simulator I/O, zero A1/A2 frames. Measurements are forced
uncalibrated (`calibratedSpl: false`; self-attested calibration flags
are rejected) and nominal models are never labelled as measured audio.
Auto EQ / Auto TA refuse with typed reasons (clipping, low SNR,
ambiguity, incompatible grids, non-finite bounds, …) instead of
fabricating a proposal; there is no apply/stage/save path from
Analysis. Any change that softens a refusal gate needs adversarial
regression tests in the style of the Phase 4 review history
(`docs/architecture/phase-4-review*.md`) — see
`crates/zac009-analysis/README.md`.

### 4.5 Golden/contract discipline

Golden protocol vectors must byte-match the Python reference; Studio
DTO goldens (`apps/studio/contracts/`) must match the typed boundary.
A behavioural change without a corresponding golden/contract update —
or a golden quietly regenerated to hide a regression — is a review
blocker.

---

## 5. Fixtures, tests & CI workflow

### 5.1 Fixtures

- `fixtures/manifest.json` (schema `zac009-fixture-manifest/1`,
  `schema_version 1.0.0`): every `fixtures`/`metadata_fixtures` entry
  carries `path`, `size`, `sha256`, `kind`, `provenance`,
  `evidence_class`, `limitations`, `firmware_version`, `mode`,
  `block`, `record`, `raw_values`, `test_ids`; protocol entries carry
  frame-hex structure checked for sync/length/checksum/terminator and
  64-byte reports (ADR-0004). Firmware entry: `MLPH-EV1.03`,
  `verified-run/input/flash_64k.bin`, 65,536 B.
- Deterministic checker (stdlib-only, read-only, fail-closed):

```bash
python3 scripts/check_fixtures.py
# fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries
```

Regenerate hashes **from the files** (`sha256sum`), never hand-edit a
digest; never replace a fixture binary in place under the same path —
add a new entry/version and record why. No new live-device identifiers
or secrets in fixtures (historical exception documented in ADR-0004).

### 5.2 Offline test gates (exact commands)

```bash
./scripts/ci.sh   # fixtures + Python + cargo fmt --check + clippy -D warnings + workspace tests
PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q   # 308 tests, OK (skipped=7: optional Unicorn absent)
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace   # 354 passed at P6-02
(cd apps/studio && npm test -- --run && npm run build)        # Vitest incl. axe: 198 passed / 21 files at P6-02
(cd apps/studio/src-tauri && cargo test --offline)            # Studio Rust: 99 passed at P6-02
python3 python-zac009/tests/test_mcu_a1_forwarding.py -v      # optional; needs unicorn venv (EMULATOR_PYTHON)
```

Counts above are the P6-02 re-measured values
([`release-report.md`](release-report.md)); re-measure, never cite
stale numbers as fresh. Known gaps, honestly: `scripts/ci.sh` does
**not** run the Studio-crate or frontend suites (separate workspace);
the Studio crate has pre-existing `cargo fmt --check` drift on the
P6-02 host rustfmt (recorded in the release report, untouched there).

### 5.3 CI workflow template

The GitHub Actions workflow lives at
[`architecture/templates/ci.yml`](architecture/templates/ci.yml)
(Linux `ubuntu-latest` only: fixtures + Python + Rust workspace +
frontend test/build; read-only token, no secrets, no publish/signing).
It is **not** installed under `.github/workflows/` because that requires
a maintainer token with `workflow` scope — copying it across after
review is a maintainer action, and the first real runner execution is
still unproven until it runs. **Untested-OS honesty:** no Windows/macOS/
Android/iOS job exists because no such build is tested; do not add jobs
(or claims) ahead of evidence (P6-01 §3.2). No secrets/telemetry in CI;
clean up `/tmp` build/smoke artefacts after runs.

---

## 6. Release, version & licence process

- **Versions today:** `0.1.0` hand-synced in **four** places — root
  `Cargo.toml` `[workspace.package]`, `apps/studio/src-tauri/Cargo.toml`,
  `apps/studio/package.json`, `apps/studio/src-tauri/tauri.conf.json` —
  with no single source of truth and no automated consistency check.
  Proposed next step (P6-01 decision D2): SemVer policy + a CI/test
  assertion that all four surfaces agree, before any tag. Until then,
  bump all four in one commit and grep-verify.
- **Absent artefacts:** no `CHANGELOG`, no SBOM (SPDX/CycloneDX) yet
  (proposed: generate offline from the three lockfiles per release,
  D4). **Licence: owner decision required before any public release**
  — there is no `LICENSE` file and no manifest `license` fields (the
  root README line is prose, not a grant). Do not choose or commit a
  licence in a maintainer/docs change.
- **Local release candidate:** build/extract/smoke procedure and the
  smoke evidence for the current candidate live in
  [`architecture/phase-6-release-readiness.md`](architecture/phase-6-release-readiness.md) §4
  and [`release-report.md`](release-report.md); end-user steps in
  [`user-manual.md`](user-manual.md) §2/§7. Reuse those exact commands —
  do not invent a parallel packaging path.
- **No publish/tags/signing without owner approval; no store
  publication; no telemetry by default.** `publish = false` /
  `"private": true` everywhere today; updates are manual `.deb`
  replacement (presets survive in app-data). Known gaps: no licence
  (D1, blocker for public release), no `CHANGELOG`/SBOM, version
  consistency unchecked (D2), unsigned artefact, first CI runner
  execution unproven.

---

## 7. Maintainer checklist

### 7.1 Pre-change

- [ ] Re-read the governing ADR(s) and task-board row; confirm the
      change is in scope and no hardware gate (H1/H2/H3) is implicitly
      required. If it is, stop and request owner approval for the
      exact scope first.
- [ ] Evidence/contract review: which fields/classes/ranges change?
      Do fixtures, manifest entries, Python reference bytes and Studio
      contract goldens need updating in the same change (§4.5, §5.1)?

### 7.2 Change + tests (all offline; exact commands in §5.2)

```bash
python3 scripts/check_fixtures.py
./scripts/ci.sh
(cd apps/studio && npm test -- --run && npm run build)
(cd apps/studio/src-tauri && cargo test --offline)
git diff --check
```

- [ ] Rust workspace green (`fmt --check`, `clippy -D warnings`,
      `cargo test --workspace`); Python suite green (308, skipped=7
      expected without the optional Unicorn venv); frontend green
      incl. axe; Studio-crate tests green.
- [ ] Safety/security check: no new capability widening, no raw
      HID/shell/filesystem exposure, no secrets/telemetry added,
      unknown/limiter records still read-only, no auto-write/retry
      introduced, ACK/readback/persistence/audio-effect still labelled
      separately.
- [ ] Docs/ledger: user-manual/release-report/phase doc updated where
      behaviour claims change; task-board row updated with commits,
      actual test counts and skip reasons (roadmap §12).

### 7.3 Release-run checklist (local candidate; no publish)

```bash
# 1) gates (above), then build from apps/studio/ (release profile):
npm ci --offline --ignore-scripts --no-audit --no-fund
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/p6-02-cargo=/build-target \
  --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo \
  --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/p6-02-cargo CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true \
npm run tauri -- build --bundles deb
# 2) record hash + inspect (extract-only; never dpkg -i in smoke):
sha256sum "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb"
dpkg-deb --info "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb"
mkdir -p /tmp/zac-deb-smoke && dpkg-deb -x "/tmp/p6-02-cargo/release/bundle/deb/ZAC Studio_0.1.0_amd64.deb" /tmp/zac-deb-smoke
```

- [ ] Build hash recorded in `docs/release-report.md`; strings audit
      shows no host paths.
- [ ] Extract-only Xvfb smoke renders Connection/`MLPH-EV1.03`/
      `ZAC009-SIMULATOR` (exact env in [`user-manual.md`](user-manual.md) §2).
- [ ] Preset persistence: save → quit → relaunch over the same data
      dir → preset still listed/loadable.
- [ ] Update-over-data: second binary over the same data dir lists the
      v1 preset unchanged (state the same-version limit honestly).
- [ ] Unsupported platforms stated; licence/gaps re-checked (D1/D2/D4);
      no tag/sign/publish/store action without owner approval.
- [ ] Clean up `/tmp` build/smoke artefacts; commit `docs:` only.

---

## 8. Known limitations / contacts

- **Untested/unsupported:** Windows, macOS, Android, iOS (no builds;
  Android/iOS native blocked — no SDK/NDK/Xcode on the test host; the
  tested mobile-adjacent target is only the offline responsive web
  frontend in a narrow window, not phone evidence).
- **Bluetooth control:** evidence-blocked (audio name only) — no
  adapter; see
  [`phase-5-bluetooth-discovery.md`](architecture/phase-5-bluetooth-discovery.md).
- **Hardware gates H1/H2/H3:** `NOT_REQUESTED`; this build has no
  hardware path (`zac009-usb` stub returns `Unsupported`).
- **4D/live capture** (Phase 4 hardware characterization): operator-gated,
  not performed; Analysis remains nominal/uncalibrated, proposal-only.
- **Licence pending** (owner decision D1) — no `LICENSE`; do not
  redistribute publicly. **Unsigned artefact**; no updater/repository.
- **Pause/park guidance:** routine offline work proceeds autonomously;
  pause only the operation that needs hardware, credentials, payment,
  publication or a scope-changing decision, request the smallest exact
  owner decision, and continue other safe work in parallel (roadmap
  §3). Record hardware operations as `NONE` unless specifically
  approved, and state whether restore/persistence were verified.
- **Pointers:** task board
  [`architecture/task-board.md`](architecture/task-board.md); release
  report [`release-report.md`](release-report.md); user manual
  [`user-manual.md`](user-manual.md); app detail
  [`../apps/studio/README.md`](../apps/studio/README.md).

---

## 9. Qt/QML Q1 (additive — `apps/studio-qt` + `zac009-qtbridge`)

This section extends, and does not replace, §§1–8. Q0 history remains in
[`architecture/q0-01-baseline-architecture.md`](architecture/q0-01-baseline-architecture.md),
[`q0-03-appimage-package.md`](architecture/q0-03-appimage-package.md) and
[`q0-gentoo-acceptance.md`](q0-gentoo-acceptance.md); Q1 records are
[`architecture/q1-01-audit-response.md`](architecture/q1-01-audit-response.md),
[`q1-02-backend-api.md`](architecture/q1-02-backend-api.md),
[`q1-03-ui.md`](architecture/q1-03-ui.md),
[`q1-04-parity.md`](architecture/q1-04-parity.md) and
[`q1-05-release-report.md`](architecture/q1-05-release-report.md).

### 9.1 Architecture Q0 → Q1

- **Q0:** read-only bridge (`zac009-qtbridge`, `zac_q0_*` C ABI) +
  `apps/studio-qt` C++/QML shell; snapshot-only display.
- **Q1-01:** shared nominal response model in `zac009-analysis`
  (`response.rs`; RBJ cascade, bandwidth raw→octaves INFERRED, Fs assumed
  48 kHz, crossover nominal from decoded cutoffs only) + H1 export
  foundation (`export01.rs`, `zac_h1_export` bin). QML does no filter math.
- **Q1-02:** service layer in `crates/zac009-qtbridge/src/q1.rs` behind
  `zac_q1_command_json`/`zac_q1_state_json` (JSON strings, freed via
  `zac_q0_free`). Immutable snapshot vs editable draft (bounded undo/redo
  50), generation-guarded commands (`expected_generation` →
  `E_STALE_GENERATION`), core-bounded edit ranges, conservative routing
  (`0x00`/`0x64`), provisional-labelled TA preview, proposal-only Auto
  EQ/TA/measurement, Qt preset store (own dir, Tauri-compatible shape).
  Every physical-commit command is refused in Rust with
  `E_H2_NOT_REQUESTED`; there is no A1/write API in the bridge.
- **Q1-03:** QML workspaces (Tuning/Routing/TA/Presets/Measurement/
  Diagnostics) over an async C++ `Backend` (worker thread, request-id +
  generation discard). Q0 C++ API preserved.
- There is deliberately **no shared service crate** with Tauri: Tauri’s
  service is adapter-shaped (`apps/studio/src-tauri`); both frontends
  share `zac009-core`/`zac009-analysis`/`zac009-simulator`/`zac009-usb`.
  See `q1-04-parity.md` for the capability matrix (incl. the deliberate
  absence of Tauri’s simulator plan/execute lifecycle in Qt).

### 9.2 Tests/build (Qt 6.4.2 compatibility)

```bash
PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --offline
# Qt (host): bash apps/studio-qt/scripts/build.sh ; packaging build: §9.3
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software apps/studio-qt/build/zac009-qt-tests  # 34 tests
bash apps/studio-qt/scripts/screenshot-smoke-q1.sh   # dev build
APPIMAGE=<path> APPIMAGE_ARGS="--appimage-extract-and-run --software" \
  bash apps/studio-qt/scripts/screenshot-smoke-q1.sh apps/studio-qt/build apps/studio-qt/screenshots/q1-packaged
```

Q1 compiles cleanly under Debian bookworm **Qt 6.4.2** (the packaged
baseline) — no compatibility shims were needed. Gotcha found in Q1-05:
bookworm also needs `qml6-module-qtquick-dialogs` (`Main.qml` imports
`QtQuick.Dialogs`); without it the *packaged* app fails to load while host
builds still work. Keep the apt list in §9.3 complete whenever QML imports
change, and always smoke the packaged binary, not just the dev build.

### 9.3 Packaging container recipe (proven Q0/Q1 baseline)

```bash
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
docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && cargo fetch'
docker exec q0-bookworm bash -lc 'export HOME=/home/xdien CARGO=/usr/local/cargo/bin/cargo CARGO_TARGET_DIR=/tmp/q1-cargo-bookworm PATH=/usr/local/cargo/bin:$PATH; cd /src && bash apps/studio-qt/scripts/build-appimage.sh /src/apps/studio-qt/dist-q1'
```

Pinned linuxdeploy tool SHAs are verified inside `build-appimage.sh`
(unchanged from Q0). Output name is versioned
(`ZAC-Studio-Qt-Q1.0.0-x86_64.AppImage`, override `APPIMAGE_NAME=…`);
never overwrite the Q0 deliverable. Move any host `build-release` aside
first so the container build is fresh. Measured ABI floor: `GLIBC_2.35`.

### 9.4 Extending features without breaking the read-only gates

1. Add capability in Rust (`zac009-core` ranges first — the registry is
   the only source of editable bounds), then service (`q1.rs`), then C++
   `Backend`, then QML. Unknown/unverified fields stay read-only with a
   visible reason; never invent encodings to fill a control.
2. Keep snapshot immutable; edits touch only the draft; carry
   `expected_generation` on mutating commands; additive JSON fields only
   (old consumers must keep working).
3. New commands must pass the zero-A1 recording-transport tests, incl.
   forbidden-command and stale-generation attacks. Physical commit paths
   stay refused (`E_H2_NOT_REQUESTED`) until a separately authorized H2
   task exists — do not “prep” a hidden write path in UI code.
4. Presets: preserve unknown bytes, validate schema/firmware, atomic
   writes, reject symlink/traversal; keep the Qt store separate from
   Tauri’s. Loading a preset must never imply a device write.
5. UI: no filter/analysis math in QML (Rust `zac009-analysis` only);
   label simulator/demo/mock data everywhere; test at 1280×720 and
   1920×1080 under software rendering; packaged-binary smoke is mandatory
   for packaging-affecting changes.
