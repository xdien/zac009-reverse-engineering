# ZAC Studio — Phase 3 scaffold (Tauri 2 + React/TypeScript)

Read-only, simulator-only desktop scaffold for the ZULEX ALFINE / CARDA ZAC-009
(`MLPH-EV1.03`). It establishes the app shell and a narrow typed Tauri command
boundary over the existing `zac009-simulator` + `zac009-core` session. No
hardware path exists in this build.

> **Status:** P3-01/P3-02 scaffold. Connection/Offline Demo, safe diagnostics and
> a read-only channel inspector are implemented against the in-memory simulator.
> Overview, Mixer, PEQ, Crossover, Time Alignment and Presets are explicit
> navigation placeholders (no fake values or controls). Hardware gates H1/H2
> remain unauthorized and no hardware validation is claimed.

## What is guaranteed / what is not

- **Simulator only.** `StudioService` loads the tracked export-01 fixtures
  `python-zac009/export-01/bank-03.bin` and `bank-04.bin` (size + SHA-256
  verified by `zac009-simulator`), builds a fresh in-memory `SimulatorDevice`
  per app start and opens one `Session<SimulatorTransport>` with
  `WritePolicy::ReadOnly`. Globals are the simulator defaults and are labeled
  `notDeviceCapture: true` / `source: "simulator-default"`.
- **Read-only.** No apply, restore, reset, mode-change, save, flush or
  persistence command is registered or exposed. The session never sends `A1`
  write frames; the only session calls are open version read `A2/09/04` and
  Bank04 block reads.
- **No hardware/OS HID/network/shell access.** No `hidapi`, `zac009-usb`,
  shell/fs/http/process Tauri plugin, arbitrary command bridge, device-node path
  or network API is used or depended on. Tauri capabilities contain only
  `core:default` for the single `main` window.
- **No proof claims.** `persistedVerified`, `dspEffectVerified` and
  `hardwareValidated` are always `false`; `mode` is always `null` with
  `modeStatus: "unknown"`; `hardwareAccess`, `networkAccess` and
  `persistenceEnabled` are always `false`. Unknown records `r34..r36`
  (limiter-associated candidates) are returned as opaque `UNKNOWN` read-only
  data; `LIMITER_SUPPORTED=false`.
- **Linux tested, Windows/macOS untested.** Build, tests and runtime smoke were
  performed on Linux only. No cross-platform claim is made.
- **No publishing/signing/bundling.** `publish = false`, `bundle.active = false`;
  no installer, package upload or store action is configured.

## Prerequisites (Linux, tested)

- Node `v22.23.4`, npm `10.9.9`
- Rust/cargo `1.100.1` (`rustc 1.100.1`). The studio crate declares
  `rust-version = "1.92"` because `tauri = 2.13.0` requires 1.92; the root
  workspace MSRV `1.85` is untouched because this app is its own workspace.
- `pkg-config`
- `libwebkit2gtk-4.1-dev` `2.52.6`, `libgtk-3-dev` `3.24.52`,
  `libsoup-3.0-dev` `3.6.6`, plus `librsvg2-dev`, `libxdo-dev`, `libssl-dev`,
  `libayatana-appindicator3-dev` (standard Tauri 2 Linux prerequisites).
- Optional for headless smoke: `xvfb-run`, `xdotool`, ImageMagick `import`.

## Pinned versions

Frontend (`package.json` exact + `package-lock.json`, lockfile v3):

| Package | Version |
|---|---|
| `react` / `react-dom` | `19.3.1` |
| `@tauri-apps/api` | `2.13.0` |
| `@tauri-apps/cli` (dev) | `2.13.1` |
| `vite` (dev) | `7.3.8` |
| `@vitejs/plugin-react` (dev) | `5.2.0` |
| `typescript` (dev) | `5.9.3` |
| `vitest` (dev) | `5.1.2` |
| `jsdom` (dev) | `26.1.0` |
| `@testing-library/react` | `16.3.3` |
| `@testing-library/dom` | `10.4.2` |
| `@testing-library/jest-dom` | `7.0.0` |
| `@testing-library/user-event` | `14.6.15` |
| `@types/react` / `@types/react-dom` | `19.3.4` / `19.3.0` |
| `@types/node` | `22.20.8` |

Backend (`src-tauri/Cargo.toml` exact pins + `src-tauri/Cargo.lock`):

| Crate | Version |
|---|---|
| `tauri` | `=2.13.0` (default features, no plugins) |
| `tauri-build` | `=2.8.1` |
| `serde` | `=1.0.230` (`derive`) |
| `serde_json` | `=1.0.157` |
| `zac009-core`, `zac009-protocol`, `zac009-simulator`, `zac009-transport` | path dependencies into `crates/` |

### Self-contained workspace

`apps/studio/src-tauri/Cargo.toml` declares its own `[workspace]` and has a
separate `src-tauri/Cargo.lock`. It is intentionally **not** added to the root
`Cargo.toml` workspace, so the root offline CI (`scripts/ci.sh`) remains
unchanged and does not need Tauri/GTK dependencies. Root crates are consumed by
path (`../../../crates/...`). The generated Tauri schemas directory
(`src-tauri/gen/`) and build outputs (`dist/`, `node_modules/`,
`src-tauri/target/`) are gitignored.

## Install, build, test, run

```bash
cd apps/studio

# 1. Frontend install/tests/build
npm ci
npm test                     # Vitest + Testing Library + shared contract goldens
npm run build                # tsc --noEmit && vite build -> dist/

# 2. Backend tests/checks (separate Cargo workspace/lockfile)
cd src-tauri
cargo test                   # service/DTO, contract goldens, boundary checks
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
cd ..

# 3. Desktop binary (debug, no bundle/installer)
npm run tauri -- build --debug --no-bundle
# -> src-tauri/target/debug/zac-studio

# 4. Run
./src-tauri/target/debug/zac-studio
# or dev mode (Vite dev server + Tauri):
npm run tauri -- dev
# headless smoke without a physical display:
xvfb-run -a -s "-screen 0 1440x1000x24" ./src-tauri/target/debug/zac-studio
```

Fixture resolution: by default the backend looks for
`python-zac009/export-01/{bank-03.bin,bank-04.bin}` relative to the crate's
compile-time repository location (`env!("CARGO_MANIFEST_DIR")/../../..`). For a
relocated binary or tests, set `ZAC_STUDIO_FIXTURE_DIR` to a directory
containing those two files. Both files are size- and SHA-256-verified; failures
return a structured `fixture_load_failed` error with the repository-relative
fixture name and remediation, never an absolute host path.

## Architecture

```
apps/studio/
├── index.html, vite.config.ts, tsconfig.json, package.json, package-lock.json
├── src/                          React + TypeScript static SPA
│   ├── api/types.ts              explicit TS interfaces mirroring Rust DTOs
│   ├── api/client.ts             narrow StudioClient + Tauri invoke adapters
│   ├── navigation.ts             nav labels + honest placeholder copy
│   ├── App.tsx                   responsive shell, status header, nav routing
│   ├── components/               ConnectionScreen, DiagnosticsScreen,
│   │                             PlaceholderScreen, BrandMark
│   ├── styles.css                original dark engineering visual system
│   └── test/                     connection/diagnostics/placeholder tests,
│                                 contract golden validation, jest-dom setup
├── contracts/*.json              shared Rust/TS contract goldens
├── screenshots/*.png             runtime evidence from the built Linux binary
├── src-tauri/                    self-contained Cargo workspace
│   ├── Cargo.toml, Cargo.lock, build.rs, tauri.conf.json
│   ├── capabilities/default.json minimal permission: ["core:default"]
│   ├── icons/icon.png            original app icon (generated for this app)
│   ├── src/dto.rs                serde camelCase DTOs
│   ├── src/error.rs              structured path-free StudioError + mapping
│   ├── src/mapping.rs            core/simulator -> DTO mapping (hex, evidence)
│   ├── src/service.rs            StudioService (fresh read-only session)
│   ├── src/commands.rs           studio_connection / studio_diagnostics /
│   │                             studio_read_channel
│   ├── src/messages.rs           shared warnings/limitations wording
│   ├── src/lib.rs, main.rs       Tauri builder + no-panic startup
│   └── tests/                    service, contracts, boundary scans
└── README.md
```

### Command boundary

Only three Tauri commands are registered (no generic invoke/eval/command bridge):

1. `studio_connection() -> Result<ConnectionResponse, StudioError>`
   Returns `{ ok, simulated: true, transport: "simulator", readOnly: true,
   appVersion, contractVersion, fixtureSource, device, fixtures, globals,
   protocol, verification, warnings, limitations }`.
   `device` contains `identity: "0483:5750"`, `firmware: "MLPH-EV1.03"`,
   `serial: "ZAC009-SIMULATOR"`, `state`, `mode: null`,
   `modeStatus: "unknown"`, `readOnly: true`, `writePolicy: "read-only"`.
   `fixtures[]` carries `name`, `sha256`, `expectedSha256`, `size`,
   `evidenceClass`, `mode`, `firmwareVersion`, `provenance`, `limitations`
   (repository-relative names only). `globals` is labeled
   `source: "simulator-default"`, `notDeviceCapture: true`.
2. `studio_diagnostics() -> DiagnosticsResponse`
   Safe summary of service readiness, session health (`writePolicy`, `verified`,
   `faulted`, `closed`, `readCalls`, `writeRecoveryState`, non-proof flags),
   fixtures, globals, ADR-0003 evidence vocabulary (`VERIFIED_STATIC`,
   `VERIFIED_RUNTIME`, `OFFLINE_EMULATED`, `INFERRED`, `UNKNOWN`; auxiliary
   marker `SYNTHETIC`), explicit `unsupported`/read-only list, warnings,
   limitations and `hardwareAccess`/`networkAccess`/`persistenceEnabled: false`.
   If fixture/session setup failed it still returns `ok: true` with
   `serviceReady: false` and a path-free `failure` object.
3. `studio_read_channel(channel: String) -> Result<ChannelReadResponse, StudioError>`
   Validates `H1..H10` via `zac009_core::ChannelId::parse` (case-insensitive,
   trimmed), reads one Bank04 block through the read-only session, and returns:
   - `channel`, `channelNumber`, `blockIndex`, `group`, `blockSize`,
     `blockSha256`, full `rawHex` (592 chars), and `records[37]` raw 8-byte hex
     (`kind` = `peq`/`output`/`crossover`/`routing`/`unknown`);
   - decoded `output` (r31: enable/polarity/gain/time/unknown bytes `6..7`
     with all evidence classes and `verifiedWindowMin/Max`, tested raw values);
   - decoded `peq` (31 bands: freq/gain/bandwidth/pad, INFERRED encodings,
     `runtimeVerifiedScope` only on H3 block 2 r17);
   - decoded `crossover` (r32: HPF/LPF freq, UNKNOWN/INFERRED code bytes,
     `togglesSupported: false`);
   - decoded `routing` (r33: 8 lanes, conservative verified flags, unverified
     side hypothesis, outside-verified list);
   - `unknownRecords` r34..r36 (`evidenceClass: "UNKNOWN"`, `readOnly: true`);
   - `evidence[]` field -> functional/encoding classes + basis, `unsupported[]`,
     `limitations[]`, `verification` all false.

### Structured errors

`StudioError` serializes as `{ code, message, details? }` (details omitted when
absent). Codes used: `invalid_channel`, `fixture_load_failed`, `session_init_failed`,
`channel_read_failed`, `decode_failed`. Error messages/details are constructed
from repository-relative fixture names and static diagnostics and are covered by
tests that assert no `/home/`, temp-dir, manifest-dir or Windows user path is
ever present. Fixture errors include actionable remediation
(`ZAC_STUDIO_FIXTURE_DIR`, restore tracked fixture) and reasons
`io_error` / `size_mismatch` / `sha256_mismatch` / `path_rejected` /
`duplicate_bank` / `invalid_fixture`.

Production backend code contains no `unsafe` (`unsafe_code = "forbid"`), no
`.unwrap()`/`.expect(` and no panicking paths on input/fixture/session errors;
the mutex lock recovers poisoned state with `PoisonError::into_inner`.

### Concurrency note

The in-memory simulator transport is synchronous and nonblocking, so the
service guards its `Session<SimulatorTransport>` with a `Mutex` on the Tauri
command path. A future physical USB transport must not reuse this directly: per
ADR-0002 it needs a dedicated I/O worker thread with serialized typed requests.

### DTO drift protection

Chosen mechanism: **explicit TS interfaces + Rust contract tests + shared JSON
goldens**:

1. Rust DTOs in `src-tauri/src/dto.rs` (`serde(rename_all = "camelCase")`).
2. Rust `tests/contracts.rs` serializes `connection`, `diagnostics`,
   `read_channel_h1` and `invalid_channel` error into
   `apps/studio/contracts/*.json` goldens and fails on any byte/order drift.
   `tests/service.rs` also asserts exact serialized key sets and invariant
   values (simulated/read-only/mode null/flags false, no host paths).
3. TS interfaces in `src/api/types.ts` use literal safety types
   (`simulated: true`, `readOnly: true`, `mode: null`, verification flags
   `false`).
4. `src/test/contract.test.ts` imports the same goldens, checks exact key sets
   using compile-time `exactKeys<Interface>()` (missing or extra interface keys
   fail `tsc`; extra/missing golden keys fail Vitest) and recursively forbids
   any truthy hardware/persistence/DSP proof flag or host path.

After an intentional contract change, update Rust DTOs + `src/api/types.ts`,
run `UPDATE_STUDIO_CONTRACTS=1 cargo test --test contracts` in `src-tauri`,
review the golden diff, and run both test suites in the same commit.

## Frontend UX and original UI intent

The interface is an original "signal bench" design, not a DCP680 clone:

- Obsidian/navy engineering surface with a faint calibration grid, hairline
  panels, monospace technical labels and a custom 10-bar + waveform brand mark.
- **Simulation is amber and striped** (`Offline Demo · Simulator`,
  `Simulated device`); **read-only is teal** (`Read-only`, `No write path`);
  evidence classes use labeled chips, never color alone.
- Connection screen shows identity (`0483:5750`), firmware (`MLPH-EV1.03`),
  serial (`ZAC009-SIMULATOR`), mode `unknown` (`mode: null`), read-only policy,
  protocol/handshake status, explicit proof flags (`false · not proven`),
  fixture hashes/provenance/limitations, simulator-default globals labeled as
  not a device capture, warnings/limitations and the read-only boundary.
- Navigation has functional Connection and Diagnostics ("Scaffold") entries and
  honest "Planned" placeholders for Overview, Mixer, PEQ, Crossover, Time
  Alignment and Presets. Placeholder screens contain no controls, sliders,
  curves or fake values.
- Diagnostics is a real read-only console: service/session health, evidence
  vocabulary, unsupported list, and a channel inspector (`H1..H10`) showing
  decoded fields, evidence chips, unknown/read-only records, and collapsible raw
  block/record/evidence details.
- Accessibility/responsiveness: single `banner` header, labeled `<nav>`, single
  `h1` per view, labeled regions, visible `:focus-visible` outlines, skip link,
  ARIA live status/alert regions, text + color state, horizontal nav scroll and
  single-column cards at narrow widths. Verified visually at 1280px and 390px
  widths (Linux Tauri WebKitGTK under Xvfb).

## Tests and verification (Linux, 2026-12-27)

| Check | Command | Result |
|---|---|---|
| Frontend unit/contract | `npm test` (in `apps/studio`) | 2 files, 12 tests passed |
| Frontend build + typecheck | `npm run build` | `tsc --noEmit` + Vite production build OK |
| Backend tests | `cargo test` (in `apps/studio/src-tauri`) | 19 passed (1 unit, 10 service, 4 contract, 4 boundary) |
| Backend lint | `cargo clippy --all-targets -- -D warnings` | clean, no exceptions |
| Backend format | `cargo fmt --all -- --check` | clean |
| Desktop binary build | `npm run tauri -- build --debug --no-bundle` | built `src-tauri/target/debug/zac-studio` |
| Runtime smoke | binary under `xvfb-run` + `xdotool` | app stays running; Connection loaded via IPC; Diagnostics loaded; channel H1 read decoded and rendered |
| Root offline CI | `scripts/ci.sh` (repo root) | unchanged by this app; still passing |

### Runtime screenshots (built binary, Linux/Xvfb)

- `screenshots/desktop-connection-full.png` — full Connection screen at 1280px,
  backend-provided identity/fixtures/proof flags. Proves `studio_connection` IPC.
- `screenshots/mobile-connection.png` — 390×844 narrow layout, no page
  horizontal overflow/clipping.
- `screenshots/diagnostics-runtime.png` — Diagnostics screen from
  `studio_diagnostics` (service ready, read-only session, evidence classes,
  unsupported list).
- `screenshots/channel-read-runtime.png` — channel inspector after clicking
  "Read channel (read-only)", decoded H1 block from `studio_read_channel`
  (raw block/record hex, typed fields, evidence chips, unknown r34..r36).

These are Linux WebKitGTK runtime captures. Windows/macOS runtime behavior and
packaging are untested.

## Deviations / limitations in this scaffold

- The app lives outside the root Cargo workspace with its own lockfile and
  requires Rust 1.92+ for Tauri 2.13.0 (host tested with 1.100.1); root workspace
  MSRV/lockfile/CI are untouched.
- Default fixture lookup uses the compile-time repository path; a relocated
  binary must set `ZAC_STUDIO_FIXTURE_DIR` (or a future slice should bundle
  read-only fixtures). No absolute path is ever returned to the frontend.
- No Tauri bundle/installer is produced (`bundle.active = false`); no icon set
  beyond `icons/icon.png`, no signing, no store metadata.
- Only the three read-only commands exist. No draft state, presets, apply,
  restore, logging export, measurement, mobile or Bluetooth functionality.
- The simulator session is guarded by a mutex (fine for in-memory simulator);
  a real USB transport must add the ADR-0002 worker boundary first.
- On timeout/failure the simulator session latches faulted; this scaffold
  exposes no reopen/recovery command (app restart yields fresh state).

## Suggested next Phase 3 slices (not implemented here)

1. **P3-03 Overview/Diagnostics expansion:** add `studio_read_globals` and
   `studio_overview` read commands (all H1–H10 summary) and render Overview with
   evidence badges; add sanitized diagnostic export (no paths/secrets).
2. **P3-04 PEQ/mixer/crossover/time-alignment views:** read-only decoded views
   first (31-band PEQ table, routing matrix, crossover supported fields,
   distance/delay calculator with nominal model labeled unmeasured); draft state
   local + undo with explicit before/after preview but no apply yet.
3. **P3-05 Preset schema + explicit apply:** versioned local preset format,
   lockfile-style validation, dry-run plans and confirmation bound to
   session/plan/predecessor, failure/timeout UI (`UNKNOWN` state) and restore as
   a separate flow — still simulator-only; keep write commands policy-gated and
   absent until reviewed.
4. **ADR-0002 worker boundary:** move the session behind a typed worker thread
   before any physical USB transport is introduced; keep no hardware path until
   H1/H2 approval.
5. **Packaging spike:** icon set, Linux `.deb`/AppImage build in a separate
   owner-approved slice; document untested Windows/macOS targets.
