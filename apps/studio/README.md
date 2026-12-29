# ZAC Studio — simulator-only local presets, staged drafts, explicit apply/verify/restore, diagnostics and offline Analysis UI

Simulator-only desktop app for the ZULEX ALFINE / CARDA ZAC-009
(`MLPH-EV1.03`). P3-05a added the versioned local preset library, snapshot
capture, read-only compare, narrow typed dry-run plan builders, explicit
confirmed simulator apply, fresh readback verification and a separate explicit
restore flow on top of the existing `zac009-simulator` + `zac009-core` session.
P3-05b wired the Presets UI to those commands: local preset library / save /
inspect / delete with inline confirmation / read-only compare, a shared
in-memory draft store that stages narrow typed changes from the editor screens,
dry-run plan review, exact typed confirmation, explicit simulator apply,
separate verification and an independent restore confirmation flow. P3-07
adds the Diagnostics trace/export UI (bounded raw simulator log, operation
history and sanitized in-memory export), explicit persisted-preset source
snapshot loading for restore across app restarts, truthful/scoped status copy,
automated axe/keyboard tests, request race guards, mobile polish and fresh
runtime screenshots. P4-04b adds the offline **Analysis** workspace
(Measurements / Auto EQ / Auto TA) on top of the P4-04a bridge: synthetic or
imported CSV/WAV files are held in bounded session-only memory, imported
measurements and bounded previews are reviewed, and Auto EQ / Auto Time
Alignment proposals are computed as nominal, uncalibrated/INFERRED,
proposal-only outcomes with refusal/limit reporting and copy/download
exports. The Phase 4 review remediation scopes all Analysis claims precisely:
**Analysis commands perform zero device/simulator reads or writes, zero A1/A2
frames and no backend filesystem/network/audio/hardware access**; imported
CSV/WAV files are read locally by the browser renderer (FileReader/file
picker), and exports use browser Copy/Download only (the browser may save a
downloaded file where the user chooses; no Tauri filesystem plugin or path
command and no backend file write). Analysis has no auto-apply/stage/
preset-save path. No hardware path exists in this build.

> **Status:** P3-01/P3-02 shell, P3-03 Overview, P3-04 read-only editor
> screens, **P3-05a backend** (presets/plans/apply/verify/restore), **P3-05b
> Presets/Apply UI**, **P3-07 backend** (diagnostics trace/export, preset
> load-snapshot, embedded fixtures, `.deb` bundling), **P3-07b frontend
> remediation**, **P4-04a backend** (offline measurement/Auto EQ/Auto TA
> bridge), **P4-04b Analysis UI** and **Phase 4 review remediation** are
> implemented. Navigation labels are non-state: Connection is `Default` and
> the other 8 screens (including Analysis) are `Ready` (no `Active` tag on
> Connection and no `LIVE` badge anywhere). Editor screens (PEQ, Mixer,
> Crossover, Time Alignment) edit **local drafts only** in an app-level
> in-memory store and never call a write command; explicit simulator-only
> staging/planning/apply/verify/restore lives on the Presets screen. Analysis
> is offline proposal-only and never reads or writes the device/simulator.
> Hardware gates H1/H2 remain unauthorized and no hardware validation is
> claimed.
>
> **P5-02 (mobile offline UX/demo):** lifecycle invalidation (`studio_lifecycle_invalidate` bumps a backend generation so suspend/hidden/disconnect stales every pending plan with `stale_plan`/`lifecycle_invalidated` and zero writes; frontend clears confirmations and token-guards in-flight plan/execute responses; resume reloads reads only, never replays), safe-area insets + `viewport-fit=cover` + `100dvh`, ≥44px checkbox/radio label rows, sticky routing-matrix first column + scroll hints, chart pan at ≤560px, Overview channel disclosure (collapsed below 861px), and sticky section-jump bars on Presets/Diagnostics/Analysis. **Tested targets are only the offline responsive web/simulator frontend (Vitest/jsdom structural checks at 320/360/390px) and the Linux desktop Tauri build; captures are narrow-window evidence, not phone captures. No Android/iOS native build, Bluetooth, or hardware path is claimed.**

## What is guaranteed / what is not

- **Simulator only.** `StudioService` loads the tracked export-01 fixtures
  `python-zac009/export-01/bank-03.bin` and `bank-04.bin` (size + SHA-256
  verified by `zac009-simulator`), builds a fresh in-memory `SimulatorDevice`
  per app start and opens **two sessions over the same shared simulator
  handle**: a permanent `WritePolicy::ReadOnly` session for all existing read
  commands, snapshots, compare and verification reads, plus a separate
  write-enabled simulator session used only by explicit confirmed apply/restore
  execution. Globals are simulator defaults labeled `notDeviceCapture: true` /
  `source: "simulator-default"`.
- **Read-only source vs simulator-only writes.** The read-only session never
  sends `A1` frames; existing connection/diagnostics/channel/overview envelopes
  remain `readOnly: true` / `writePolicy: "read-only"` for that source.
  Mutations are permitted **only** in the in-memory simulator through the
  explicit plan → confirmation → execute flow, using core `WritePlan` /
  `Session::apply` / `Session::apply_restore`. No hardware, HID, USB, UART,
  reset, mode-change, EEPROM flush or persistence path exists. Simulator
  mutation is ephemeral. The header badges are scoped: non-Analysis screens
  show `Device reads: read-only` (plus `Simulator writes: explicit confirm` on
  Presets); the Analysis screen replaces the global read badge with
  `Analysis commands: zero device/simulator I/O` and `Other screens: device
  reads read-only`, so the app's read-only startup connection status is not
  misread as Analysis reading the device.
- **Local presets are local library files, not device writes.** Presets are
  immutable JSON records under the Tauri app-data `presets/` directory (one
  file per generated `[A-Za-z0-9_-]+` id, injected temp dir in tests) with raw
  Bank03/Bank04/globals bytes plus typed decoded channel summaries, identity
  (mode unknown), provenance fixture hashes, schema/record version and
  timestamps. Each save creates a new immutable version record (same name →
  same `seriesId`, incremented `version`, new `presetId`/file; never
  overwrites). Strict JSON loading (`deny_unknown_fields`), typed-field
  re-decode with integrity warnings, identity digest binding warnings, atomic
  no-overwrite commits, 1 MiB file limit, symlink/traversal rejection,
  corrupt-file reporting on list and structured errors on get. No cloud sync;
  no secrets; no host paths in DTOs/errors. Prior-session presets offer an
  explicit zero-write **Load source snapshot for restore** action that
  revalidates SHA-256 and registers the snapshot in this session's in-memory
  registry; it never applies the preset or auto-plans/restores.
- **Dry-run plans are zero-write.** `studio_plan_apply` accepts only narrow
  typed PEQ band fields (`freqHz`/`gainRaw`/`bandwidthRaw`), routing lanes
  (`value` only 0/100), crossover frequency words and time-alignment raw
  (`{0,5,10,20}`) for one explicitly requested channel. Arbitrary byte/record/
  address edits, unknown records, out-of-policy values and duplicate targets
  are rejected with structured errors (`deny_unknown_fields` + core safety).
  Planning sends zero `A1` frames, performs no mutation, preserves unknown/
  padding bytes and returns exact per-record diffs, evidence/risk, session/
  state/predecessor/target digests, a unique `planId`, confirmation value
  (`confirmPlanId == planId`), expiry and `approvedToApply` (false for no-op).
- **Explicit apply/restore, separate flows.** Execution requires the plan id
  plus `confirmPlanId` equal to it; missing → `confirmation_required`,
  mismatch → `confirmation_mismatch`, wrong command/kind → `wrong_plan_kind`,
  consumed → `plan_already_used`, not approved → `plan_not_approved`,
  expired/changed state/session/predecessor → `stale_plan`; all with **zero
  writes**. A valid plan is one-time consumed, captures and returns a backup
  snapshot before the first write, then applies records through core
  `Session::apply` / `apply_restore` with predecessor re-read. Restore is a
  separate command (`studio_plan_restore` → `studio_execute_restore`) with its
  own plan id/confirmation; apply never auto-restores.
- **Truthful accounting; ACK != readback != persistence != audio effect.**
  Execute/verify return `writesAttempted`, `writesPerformed == (a1Frames > 0)`,
  `a1Frames`/`a2Frames`, `stateMutated`/`stateMutatedObserved` (observed live
  state, not inferred), per-record `ackReceived`/`readbackPerformed`/
  `readbackMatches`, and separate `readbackVerification` plus
  `verification` classes. `persistedVerified`, `dspAudioEffectVerified` and
  `hardwareValidated` are always `false`. On NACK/timeout/partial/readback
  mismatch execution stops truthfully without blind retry or automatic
  rollback, reports `partial` / `unknown_after_write` and leaves the backup
  snapshot for an explicit restore.
- **Local drafts are not device writes.** PEQ, Mixer, Crossover and Time
  Alignment drafts live only in the app-level React draft store
  (`src/studioDraftStore.tsx`) for the current app session. They are never shown
  as applied, never persisted to `localStorage`/disk and never written to a
  device; editor screens only call `studio_read_channel`. Each screen displays
  **“Local draft — not written to device; validation only”** and explains the
  local-draft → Presets staging flow: valid drafts are staged as narrow typed
  changes on Presets, reviewed as zero-write dry-run plans, and applied/verified
  only after exact typed confirmation (or restored via the separate flow). No
  hardware write, reset, mode-change, EEPROM flush or persistence path exists;
  Undo/Reset only affect the in-memory local draft. Validation matches Phase 1
  policy **without clamping** and shows exact per-field messages. Invalid or
  out-of-policy drafts stay visibly invalid and cannot be planned. This is not
  a hardware write.
- **Analysis is offline, zero-device and proposal-only.** The Analysis screen
  (Measurements / Auto EQ / Auto TA) is a frontend-only consumer of the P4-04a
  commands: **Analysis commands perform zero device/simulator reads or writes,
  zero A1/A2 frames and have no backend filesystem, network, audio
  playback/capture or hardware access**; there is no Tauri filesystem plugin or
  path command and no apply/stage/preset-save action. Imported CSV/WAV files
  are read locally by the browser renderer (FileReader/file picker) and
  exports use browser Copy/Download only (the browser may save a downloaded
  file where the user chooses). CSV text/file imports are guarded at ≤2 MiB;
  WAV files are read as ArrayBuffer → base64 (≤4 MiB encoded guard) with an
  explicit `impulse_response` (mono) or `measurement_block` (stereo ch0 input /
  ch1 output) role; no host path is sent. Imported measurements live only in
  in-memory app-session store (bounded to 32 entries and ~32 MiB estimated
  bytes; preview ≤256 points), are lost on exit, and are always uncalibrated/
  relative (`calibratedSpl: false`, `calibrationValidated: false`). **SPL
  calibration validation is not implemented in this offline build**: the
  self-attested calibration-claim checkboxes were removed, Auto EQ always sends
  `calibratedSpl: false` / `calibrationValidated: false`, imported
  measurements/proposals are treated as uncalibrated relative dB, and a stale
  API/backend `calibration_validation_unsupported` error renders a safe
  user-facing message. Previews are bounded SVGs (log-frequency magnitude dB
  for CSV; channel-0 amplitude vs time for WAV) plus accessible tables,
  labelled nominal/uncalibrated. **No proposal is auto-applied**: every
  proposal/refusal carries `Proposal only`, `No device writes`, `Hardware gate
  required`, `Not measured before/after`, `Not DSP-verified`. Auto EQ outputs a
  constrained nominal RBJ PEQ proposal (global flat target or user-edited
  control points override, optional weights/constraints/regularization, caller
  flags defaulting false) or a refusal with reasons and no fabricated bands;
  continuous nominal values are not device-validated. Auto TA manual distances
  use the nominal ideal-gas c(T) model and show per-channel electronic delay /
  acoustic offset / display / raw candidates with **INFERRED** mapping, H3
  policy set `{0, 5, 10, 20}`, and out-of-policy candidates flagged without
  clamping. Auto TA acoustic is gated: explicit calibration/validation flags
  default false/unset, reference validation/common clock/latency uncertainty
  are required, loopback/Bluetooth/sequential-capture gates are explicit,
  unreliable references refuse with reasons, and accepted proposals show
  relative arrivals, confidence/ambiguity/drift diagnostics and repeat CSV
  exports — never absolute latency, calibrated SPL or arbitrary-microphone
  accuracy. New refusal reasons from the remediated library — unmeasurable SNR
  (`SnrNotMeasurable`: no noise-floor samples outside the peak exclusion
  window), single-repeat sequential drift (`SequentialDriftUnmeasurable`: at
  least 2 repeats per channel required) and close-equal/ambiguous acoustic
  peaks (`AmbiguousPeak`: competing arrivals fail the peak-to-sidelobe gate) —
  render with concise human-readable descriptions plus the exact backend reason
  string in the refusal list; no proposal is fabricated. The UI aligns input
  limits with library defaults and shows them visibly: up to 32 acoustic
  channel rows (`max_channels=32`), up to 16 repeat WAVs per channel
  (`max_repeats=16`), and up to 64 manual rows (bridge cap); it also documents
  the default min SNR 20 dB, 4-sample peak exclusion radius and 6 dB minimum
  peak-to-sidelobe ratio and the resulting narrowband/ambiguous/short-input
  false-refusal tradeoff. Known acoustic resolution limits are documented and
  not deconvolved: overlapping band-limited equal arrivals closer than the
  correlation main lobe (e.g. bandwidth 0.125 sinc pulses separated by 1-7
  samples, or Gaussian pulses within ~3 samples) can merge into one
  conclusive midpoint proposal; a clean wideband half-sample Gaussian
  (`sigma = 0.5`) aliases into two equal adjacent samples and is conservatively
  refused `AmbiguousPeak`; and band-limited sinc measurement-block inputs can
  deconvolve to responses whose sidelobes trip `AmbiguousPeak` while delta and
  wideband chirp/noise blocks are accepted (documented PSLR/threshold
  tradeoff). The UI only shows the refusal and limits note; it exposes no
  acoustic configuration override. The library remains the authority. Warnings are
  deduplicated into one human-readable list with raw warning codes and returned
  limitations in a single collapsed technical-details area; per-channel raw
  mappings show the selected candidate once (marked `Selected for proposal`)
  instead of repeating a separate selected-raw block. Exports expose canonical
  `proposalJson` / `refusalJson` plus CSV/diagnostics items once each (the
  duplicate `exportJson` item is gone). Analysis sub-tabs and inner Auto TA
  sections stay mounted (hidden, lazily after first visit), preserving form,
  preview and result state across tab switches while hidden panels are excluded
  from the accessibility tree. `SYNTHETIC` demo CSV / impulse-pair buttons are
  clearly labelled synthetic nominal inputs, not hardware captures or measured
  data.
- **P3-05a/P3-07 DTO/contract additions.** Existing four command envelopes
  remain contract-compatible apart from updated simulator-only wording; new
  command DTOs and contract goldens (`snapshot`, `preset_save`, `preset_list`,
  `preset_delete`, `preset_load_snapshot`, `compare`, `plan_apply`,
  `plan_restore`, `execute_plan`, `verify_state`, `diagnostics_trace`,
  `diagnostics_export`, structured errors) are pinned by Rust and TS exact-key
  tests. `StudioBackendClient` extends `StudioWriteClient` with
  `diagnosticsTrace`, `diagnosticsExport` and `presetLoadSnapshot`.
- **Diagnostics trace/export and preset load are zero-write.** Reading the
  bounded raw simulator protocol log/operation history and generating the
  path-free in-memory sanitized JSON export send zero A1 frames and never write
  files from the app (Copy/download are browser-side only, no filesystem
  plugin). Explicit preset snapshot loading revalidates a local preset and
  registers a snapshot only; restore still requires a separate dry-run plan and
  exact typed confirmation.
- **No hardware/OS HID/network/shell access.** No `hidapi`, `zac009-usb`,
  shell/fs/http/process Tauri plugin, arbitrary command bridge, device-node path
  or network API is used or depended on. Tauri capabilities contain only
  `core:default` for the single `main` window. Filesystem access is isolated to
  `src-tauri/src/preset_store.rs` for the local preset library only.
- **No proof claims.** `persistedVerified`, `dspEffectVerified` /
  `dspAudioEffectVerified` and `hardwareValidated` are always `false`;
  `mode`/`deviceMode` are always `null` with `modeStatus`/
  `deviceModeStatus: "unknown"`; `hardwareAccess`, `networkAccess` and
  `persistenceEnabled` are always `false`. Unknown records `r34..r36`
  (limiter-associated candidates) are returned as opaque `UNKNOWN` read-only
  data; `LIMITER_SUPPORTED=false` / `limiterSupported: false`.
- **Local channel labels are not device data.** The Overview screen allows
  renaming channels / assigning roles (`Front Left`, `Subwoofer`, …). Those
  strings are stored only in the local browser profile (`localStorage` key
  `zac-studio.channel-labels.v1`); they are never read from or written to the
  device, never sent to a backend command, and do not map to protocol writes.
  Editor screens read the same local labels for display only.
- **Fixture mode clarified.** Fixture metadata `mode: 2` is labeled `export
  mode 2` in the UI and documented as capture metadata; it is not a device or
  preset mode. Device/preset mode remains `unknown` (`mode: null`).
- **Linux tested, Windows/macOS untested.** Build, tests and runtime smoke were
  performed on Linux only. No cross-platform claim is made.
- **No publishing/signing.** `publish = false`; Linux debug `.deb` bundling is
  configured (`bundle.active = true`, target `deb`), but no AppImage/Windows/
  macOS bundle, package upload, store action or signing is configured.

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
npm test -- --run             # Vitest + Testing Library + shared contract goldens
npm run build                 # tsc --noEmit && vite build -> dist/

# 2. Backend tests/checks (separate Cargo workspace/lockfile)
cd src-tauri
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
cargo fmt --all -- --check
cd ..

# 3. Desktop binary (debug, no bundle/installer)
# If host disk is tight, point cargo at /tmp (tmpfs). The custom-protocol
# feature embeds dist/ so the debug build renders offline (without it the dev
# build points at devUrl http://localhost:5173):
CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol
# -> /tmp/zac-studio-target/debug/zac-studio (or src-tauri/target/debug/zac-studio)

# 4. Run
./src-tauri/target/debug/zac-studio
# or dev mode (Vite dev server + Tauri):
npm run tauri -- dev
# headless smoke without a physical display:
xvfb-run -a -s "-screen 0 1440x1000x24" ./src-tauri/target/debug/zac-studio
```

Fixture resolution: default services load compile-time embedded copies of
`python-zac009/export-01/{bank-03.bin,bank-04.bin}` under
`src-tauri/fixtures/` via `include_bytes!`, still size- and SHA-256-
verified against the tracked manifest hashes. No host checkout path is used at
runtime, so a relocated/installed binary works without fixture files or env
vars. For explicit dev/test overrides, set `ZAC_STUDIO_FIXTURE_DIR` to a
directory containing those two files. Failures return a structured
`fixture_load_failed` error with the repository-relative fixture name and
remediation, never an absolute host path.

## Architecture

```
apps/studio/
├── index.html, vite.config.ts, tsconfig.json, package.json, package-lock.json
├── src/                          React + TypeScript static SPA
│   ├── api/types.ts              explicit TS interfaces mirroring Rust DTOs
│   ├── api/client.ts             narrow StudioClient + Tauri invoke adapters
│   ├── navigation.ts             nav labels and honest status tags
│   ├── channelLabels.ts          localStorage-only local label/role metadata
│   ├── byteHex.ts                pure hex/u16 LE RMW preview helpers
│   ├── draftHistory.ts           in-memory per-channel draft + undo/reset hook
│   ├── studioDraftStore.tsx      app-level shared in-memory drafts + stage contributions
│   ├── presetStaging.ts          pure draft -> narrow ChangeSet builders + per-channel staging
│   ├── presetExecution.ts        pure confirmation-gating + execution outcome helpers
│   ├── peqMath.ts                nominal RBJ PEQ model, codec parity, PEQ draft validation
│   ├── routing.ts                r33 lane validation + local draft helpers
│   ├── crossover.ts              r32 frequency validation + RMW preview helpers
│   ├── timeAlignment.ts          delay calculator + r31 time raw/delay model helpers
│   ├── App.tsx                   responsive shell, status header, nav routing
│   ├── components/               Connection, Overview, Diagnostics, Mixer, PEQ,
│   │                             Crossover, TimeAlignment, EditorShared,
│   │                             PresetsScreen, PresetsLibrary, CompareSection,
│   │                             ApplyFlow, RestoreFlow, PlanReview,
│   │                             ExecutionResult (incl. VerifyPanel), PresetShared,
│   │                             BrandMark, AnalysisScreen + analysis/
│   │                             (MeasurementsPanel, AutoEqPanel, AutoTaPanel,
│   │                             AnalysisShared, analysisUtils)
│   ├── styles.css                original dark engineering visual system
│   └── test/                     connection/overview/diagnostics/editor/math,
│                                 staging + execution helpers, presets/apply/restore
│                                 screen tests, contract golden validation, fixtures,
│                                 Analysis measurements/Auto EQ/Auto TA/utility/a11y tests
├── contracts/*.json              shared Rust/TS contract goldens
├── screenshots/                  runtime captures + README (inventory, method, real-vs-preview)
├── scripts/capture-screenshots.sh reproducible main-screen capture helper (Xvfb/xdotool/import)
├── scripts/capture-analysis-screenshots.sh reproducible 16-state Analysis capture helper (Xvfb/xdotool/import; isolated /tmp dirs; exits 0 on success)
├── src-tauri/                    self-contained Cargo workspace
│   ├── Cargo.toml, Cargo.lock, build.rs, tauri.conf.json
│   ├── capabilities/default.json minimal permission: ["core:default"]
│   ├── icons/icon.png            original app icon (generated for this app)
│   ├── src/dto.rs                serde camelCase DTOs
│   ├── src/error.rs              structured path-free StudioError + mapping
│   ├── src/mapping.rs            core/simulator -> DTO mapping (hex, evidence)
│   ├── src/dto_ops.rs            P3-05a request/response DTOs (camelCase)
│   ├── src/service.rs            StudioService (read-only + write sim sessions)
│   ├── src/snapshots.rs          snapshot capture, digests, bank decode checks
│   ├── src/operations.rs         plan/apply/verify/restore + fault accounting
│   ├── src/preset_store.rs       isolated atomic immutable JSON preset store
│   ├── src/presets.rs            preset save/list/get/delete + read-only compare
│   ├── src/commands.rs           narrow typed Tauri commands (26 total)
│   ├── src/diagnostics.rs        bounded path-free trace + sanitized export
│   ├── src/analysis.rs           P4-04a offline measurement/Auto EQ/Auto TA bridge
│   ├── src/messages.rs           shared warnings/limitations wording
│   ├── src/lib.rs, main.rs       Tauri builder + no-panic startup
│   └── tests/                    service, presets_ops, analysis_service, contracts,
│                                 boundary scans, mock-runtime IPC commands, remediation tests
└── README.md
```

### Command boundary

26 narrow Tauri commands are registered (no generic invoke/eval/command bridge;
no shell/fs/http/process plugins). The four original read-only commands below
are unchanged in shape; P3-05a adds 11 simulator-only snapshot/preset/plan/
execute/verify/restore commands documented after them; P3-07 adds three
zero-write commands (`studio_diagnostics_trace`, `studio_diagnostics_export`,
`studio_preset_load_snapshot`) documented in the P3-07 section below; P4-04a
adds eight offline analysis commands (`studio_measurement_import_csv`,
`studio_measurement_import_wav`, `studio_measurement_list`,
`studio_measurement_preview`, `studio_measurement_delete`,
`studio_auto_eq_propose`, `studio_auto_ta_manual`, `studio_auto_ta_acoustic`)
documented in the P4-04a section below.

#### Existing read-only commands

1. `studio_connection() -> Result<ConnectionResponse, StudioError>`
   Returns `{ ok, simulated: true, transport: "simulator", readOnly: true,
   appVersion, contractVersion, fixtureSource, device, fixtures, globals,
   protocol, verification, warnings, limitations }`.
2. `studio_diagnostics() -> DiagnosticsResponse`
   Safe summary of readiness, session health, fixtures, globals, ADR-0003
   evidence vocabulary (`VERIFIED_STATIC`, `VERIFIED_RUNTIME`,
   `OFFLINE_EMULATED`, `INFERRED`, `UNKNOWN`; auxiliary marker `SYNTHETIC`),
   unsupported/read-only list, warnings/limitations and
   `hardwareAccess`/`networkAccess`/`persistenceEnabled: false`.
3. `studio_read_channel(channel: String) -> Result<ChannelReadResponse, StudioError>`
   Validates `H1..H10` via `zac009_core::ChannelId::parse` (case-insensitive,
   trimmed), reads one Bank04 block through the read-only session, and returns:
   - `channel`, `channelNumber`, `blockIndex`, `group`, `blockSize`,
     `blockSha256`, full `rawHex` (592 chars), and `records[37]` raw 8-byte hex;
   - decoded `output` (r31: enable/polarity/gain/time/unknown bytes `6..7`
     with evidence classes and `verifiedWindowMin/Max`, tested raw values);
   - decoded `peq` (31 bands r00..r30: freq/gain/bandwidth/pad, rawHex,
     INFERRED encodings, `runtimeVerifiedScope` only on H3 block 2 r17);
   - decoded `crossover` (r32: HPF/LPF freq, UNKNOWN/INFERRED code bytes,
     `togglesSupported: false`);
   - decoded `routing` (r33: 8 lanes, conservative verified flags, unverified
     side hypothesis, outside-verified list);
   - `unknownRecords` r34..r36 (`UNKNOWN`, read-only), `evidence[]`,
     `unsupported[]`, `limitations[]`, verification flags false.
4. `studio_overview() -> Result<OverviewResponse, StudioError>`
   Reads `G0`/`G1`/`G2` and all ten Bank04 blocks read-only and returns the
   bounded G0/G1/G2 + H1..H10 summary (see Overview UI below).

#### P3-05a simulator-only preset/plan/apply/verify/restore commands

Request-bearing commands take one strict JSON `request` argument deserialized
into a `#[serde(deny_unknown_fields)]` typed request DTO; unknown fields or bad
shapes return structured `invalid_request` (path-free). Every new response
envelope has `simulated: true`, `transport: "simulator"` and explicit non-proof
verification flags.

5. `studio_snapshot_capture() -> Result<SnapshotDto, StudioError>`
   Reads current simulator state through the **read-only** session (G0/G1/G2,
   5 Bank03 blocks, 10 Bank04 blocks) and returns a content-addressed
   `snapshotId` (`snap_<digest>`), `capturedAt` (Unix ms), `source:
   "simulator"`, `schemaVersion`/`protocolVersion`, device identity/firmware
   (`mode: null`, `modeStatus: "unknown"`), fixture provenance hashes, raw
   block hex + per-block/bank SHA-256 digests, globals, warnings/limitations
   and false safety flags. Snapshots reflect current live state after
   apply/restore and are kept in a per-session in-memory registry.
6. `studio_presets_list() -> Result<PresetListResponse, StudioError>`
   Lists valid local presets as summaries (`presetId`, `seriesId`, `version`,
   name/description, timestamps, identity/firmware/mode unknown, snapshot/bank
   digests) and reports corrupt/invalid/symlink files in `errors[]` without
   failing. `localLibraryOperation: true`, `deviceWrite: false`.
7. `studio_preset_save(request: { name, description?, snapshotId? }) -> Result<PresetResponse, StudioError>`
   Captures current state (if `snapshotId` absent) and writes a **new immutable
   version record** under app-data `presets/`: same trimmed name → same
   `seriesId`, next `version`, new generated `presetId`/file; never overwrites.
   Record carries raw Bank03/Bank04/globals snapshot + digests, typed decoded
   per-channel summaries (`typedFields.channels`), identity/firmware/mode
   unknown, schema/record version, provenance fixture hashes, warnings/
   limitations. No A1 frames; no simulator mutation.
8. `studio_preset_get(request: { presetId }) -> Result<PresetResponse, StudioError>`
   Reads and integrity-validates one stored preset; corrupt JSON/schema/hash
   returns `preset_corrupted`; missing returns `preset_not_found`; invalid id
   returns `invalid_preset_id`.
9. `studio_preset_delete(request: { presetId }) -> Result<PresetDeleteResponse, StudioError>`
   Deletes one local preset file (no overwrite; symlink rejected); not found →
   `preset_not_found`.
10. `studio_compare(request: { base, target }) -> Result<CompareResponse, StudioError>`
    Each side is exactly one of `{ presetId }`, `{ snapshotId }` or
    `{ current: true }` (current captured via read-only session). Returns
    metadata warnings (identity/firmware/serial/vendor-product mismatches plus
    a mode-unknown warning), bank/global equality and readback digests, totals
    (`totalRecords: 370`, `unchangedRecords`, `changedRecords`), and per-channel
    changed records with base/target raw hex, byte diffs and decoded field
    diffs using core codecs. Unknown records/padding bytes are reported raw with
    `UNKNOWN` evidence and never as writable. Zero writes/A1.
11. `studio_plan_apply(request: { channel, changes }) -> Result<PlanResponse, StudioError>`
    Narrow typed change set: `peqBands[{band, freqHz?/gainRaw?/bandwidthRaw?}]`,
    `routingLanes[{lane, value}]`, `crossover{hpfFrequencyHz?, lpfFrequencyHz?}`,
    `timeAlignment{timeRaw}`. Only the named channel block is targeted; only
    changed records appear. Planning sends zero A1 frames and performs no
    mutation; returns `planId`, `planKind: "apply"`, `approvedToApply`,
    `confirmationRequired: true`, `confirmationValue` (== `planId`),
    `expiresAt`, channel/block, session/state/predecessor/target/targetSnapshot
    digests, exact record diffs (`predecessorHex`, `proposedHex`,
    `byteDiffs`), per-record evidence/risk, `writesAttempted: 0`,
    `writesPerformed: false`, `a1Frames: 0`, `a2Frames`, warnings/limitations.
    No-op changes return `approvedToApply: false` with `writeCount: 0`.
12. `studio_execute_plan(request: { planId, confirmPlanId }) -> Result<ExecutePlanResponse, StudioError>`
    Explicit apply: requires `confirmPlanId == planId`; validates one-time
    consumption, approval, expiry, write-session binding, live state digest and
    predecessor records before any write. Missing/mismatched confirmation,
    wrong kind, consumed or stale plans return structured zero-write errors.
    Captures/returns a backup snapshot (`backupSnapshotId`), executes each
    record via core `Session::apply` (predecessor re-read, ACK, full-block
    readback) and returns truthful accounting: `result` (`applied`, `partial`,
    `unknown_after_write`, `failed_before_write`), `writesAttempted`,
    `writesPerformed == (a1Frames > 0)`, `a1Frames`/`a2Frames`,
    `stateMutated`/`stateMutatedObserved`, per-record `status`/`ackReceived`/
    `readbackPerformed`/`readbackMatches`, `readbackVerification` against the
    intended target (with mismatches), `failure`, and `verification` classes
    (`ackReceived`, `readbackPerformed`, `readbackMatches`,
    `persistedVerified: false`, `dspAudioEffectVerified: false`,
    `hardwareValidated: false`). On faults it stops (no blind retry, no automatic
    rollback; backup remains for explicit restore).
13. `studio_verify_state(request: { snapshotId? | planId? }) -> Result<VerifyStateResponse, StudioError>`
    Fresh read-only Bank04 readback compared to snapshot bytes or a plan's
    stored target; returns `matched`, target/readback digests, per-block
    digests, record/byte diffs and counts, `a1Frames: 0`,
    `writesPerformed: false`, `stateMutated: false`, and explicit ACK vs
    readback vs persistence vs audio-effect classes. Integrity checks prevent
    mutation; zero writes.
14. `studio_plan_restore(request: { snapshotId }) -> Result<PlanResponse, StudioError>`
    Dry-run restore diff from current state to the snapshot (all Bank04 records
    that differ, validated by core restore policy); emits metadata warnings
    (mode unknown; identity/firmware/serial mismatch makes the plan unapproved).
    Bank03/globals differences cannot be restored through Bank04 writes and are
    rejected (`restore_not_supported`). Zero A1 frames; separate `restore_*`
    plan id/confirmation.
15. `studio_execute_restore(request: { planId, confirmPlanId }) -> Result<ExecutePlanResponse, StudioError>`
    Separate explicit restore execution with its own plan kind/id/confirmation,
    same one-time/stale/state-digest/backup validation, core
    `Session::apply_restore` per record, truthful accounting and independent
    readback verification. Apply never invokes restore automatically.

### Preset storage location, format and immutability

- **Location:** Tauri app-data directory + `/presets/` (`app.path()
  .app_data_dir()` in `lib.rs`; tests inject a temp directory via
  `StudioService::with_preset_dir`/`with_fixture_dir_and_preset_dir`;
  `ZAC_STUDIO_PRESET_DIR` overrides the library/tests fallback).
- **Layout:** one pretty JSON file per preset, filename `<presetId>.json`,
  where ids match `[A-Za-z0-9_-]+` (max 128). Dot-prefixed temp files are
  ignored. Records include `schemaVersion: 1`, `recordKind:
  "zac009.preset.v1"`, `protocolVersion: 1`, `presetId`, `seriesId`, `version`,
  `name`, `description`, `createdAt`, `source`, `identity` (mode null/unknown),
  `provenance` (fixture source + hashes), `sourceSnapshotId`,
  `sourceCapturedAt`, `snapshot` (`bank03`/`bank04` raw hex + block/bank
  SHA-256 digests, `globals` raw hex + digest), `typedFields.channels` (decoded
  core-codec summaries), warnings and limitations.
- **Versioning/immutability:** saving never edits or overwrites an existing
  file. A new unique `presetId` file is written atomically (same-directory
  temp file, fsync, re-check target absence/symlink, rename) with a next
  `version` in the same `seriesId` when the trimmed name matches. Deleting one
  version leaves others intact.
- **Validation:** ids are strict allowlisted; root/target symlinks and
  non-regular files are rejected; files over 1 MiB are refused; reads verify
  schema/record kind, filename↔`presetId` match, block geometry, hex and
  SHA-256 digests. Corrupt files return `preset_corrupted` on get and are
  skipped with a path-free report entry on list. IO errors map to stable reason
  labels only (no host paths).

### Plan, confirmation, expiry and one-time model

- `studio_plan_apply` / `studio_plan_restore` return a unique plan id and a
  `confirmationValue` equal to it; the plan is bound to the simulator session
  id/digest, current state digest, predecessor bytes/digest and expected target
  snapshot digest, with a default 600 s TTL (`with_plan_ttl` for tests).
- Execution requires `confirmPlanId` to be present and exactly equal to the
  plan id (`confirmation_required` / `confirmation_mismatch`), the right
  command/kind (`wrong_plan_kind`), `approvedToApply: true`
  (`plan_not_approved`), unconsumed (`plan_already_used`) and fresh
  (`stale_plan` with `reason` `expired` / `state_changed` / `session_mismatch`
  / `predecessor_changed`). All these rejections send zero A1 frames.
- A plan is marked consumed before the first write attempt; it cannot be
  replayed even if execution faults. Apply and restore plans are distinct
  kinds/digests and cannot be cross-executed.
- Dry-run planning never calls write transport (zero A1); state/digest reads
  use the read-only session. Execution is single-flight under the service
  mutex, re-reads predecessors inside core `Session::apply` and never blindly
  retries. After a fault latches the write session's unknown state, a fresh
  dry-run restore plan may explicitly recover by readback/reopen of the
  in-memory simulator session before planning; the backup snapshot remains
  available for explicit restore.

### Truthful accounting vocabulary

- `writesAttempted`: record write operations that reached the core apply call.
- `writesPerformed`: exactly `a1Frames > 0` (observed simulator request log).
- `a1Frames` / `a2Frames`: observed simulator log request frame counts for the
  operation (`A1` write/control, `A2` query/read). Planning/verify report zero
  `A1`.
- `stateMutated` / `stateMutatedObserved`: live simulator Bank04 bytes compared
  before vs after; never inferred from ACK or A1 count. `false` with
  `stateMutatedObserved: false` means observation unavailable, not "unchanged".
- `records[]`: per-record `status`, `ackReceived`, `readbackPerformed`,
  `readbackMatches`; core apply timestamps/steps stay distinct.
- `readbackVerification`: fresh full-Bank04 readback vs intended target
  (`performed`, `matches`, expected/actual SHA-256, per-block digests,
  mismatches).
- `verification`: `ackReceived` (all planned records ACKed), `readbackPerformed`
  / `readbackMatches`, and always-false `persistedVerified`,
  `dspAudioEffectVerified`, `hardwareValidated`. Simulator mutation is
  ephemeral in-memory live RAM; no EEPROM flush, power-cycle or persistence is
  performed.

All editor screens call `studio_read_channel` only: PEQ/Crossover/Time
Alignment read the selected channel; Mixer reads all ten channels to build the
H1–H10 matrix. No editor screen invokes any P3-05a snapshot/preset/plan/execute/
verify/restore command; only `PresetsScreen` (through `StudioWriteClient`) calls
those commands from explicit operator actions. Opening the Presets screen lists
local presets only; it never plans, executes, saves or deletes anything until
the operator acts.

### Structured errors

`StudioError` serializes as `{ code, message, details? }`. Existing codes:
`invalid_channel`, `fixture_load_failed`, `session_init_failed`,
`channel_read_failed`, `overview_read_failed`, `decode_failed`. P3-05a codes:
`invalid_request`, `invalid_preset_id`, `invalid_snapshot_id`,
`invalid_plan_id`, `invalid_preset_metadata`, `invalid_change`,
`policy_rejected`, `snapshot_capture_failed`, `snapshot_not_found`,
`preset_not_found`, `preset_corrupted`, `preset_store_error`, `plan_rejected`,
`plan_not_found`, `plan_already_used`, `plan_not_approved`,
`confirmation_required`, `confirmation_mismatch`, `wrong_plan_kind`,
`stale_plan`, `restore_not_supported`, `plan_read_failed`, `compare_failed`,
`preset_save_failed`, `session_reopen_failed`. P4-04a analysis codes:
`measurement_not_found`, `invalid_measurement_id`, `invalid_analysis_request`,
`measurement_import_rejected`, `incompatible_measurement`,
`analysis_output_too_large`, and `calibration_validation_unsupported` (rejects
any Auto EQ request that sets `calibratedSpl` or `calibrationValidated` true;
the UI always sends false and renders this safely if a stale API returns it).
Error messages/details are constructed from repository-relative fixture names,
allowlisted ids and static diagnostics; they never include host paths and are
covered by tests.

Production backend code contains no `unsafe` (`unsafe_code = "forbid"`), no
`.unwrap()`/`.expect(` and no panicking paths on input/fixture/session errors.

### DTO drift protection

Rust DTOs + contract goldens (`contracts/*.json`) + exact-key Rust/TS tests
cover the existing four commands and P3-05a/P3-07 additions (`snapshot`,
`preset_save`, `preset_list`, `preset_delete`, `preset_load_snapshot`,
`compare`, `plan_apply`, `plan_restore`, `execute_plan`, `verify_state`,
`diagnostics_trace`, `diagnostics_export`, `error_confirmation_required`,
`error_confirmation_mismatch`, `error_stale_plan`, `error_policy_rejected`,
`error_invalid_request`, `error_preset_corrupted`). Dynamic generated
ids/timestamps/session digest are normalized in contract tests.
`src/api/types.ts` mirrors all Rust DTOs and `src/api/client.ts` exposes
`StudioBackendClient` (all 18 commands), consumed by the Presets and
Diagnostics UIs.
If a future slice intentionally changes backend DTOs: update Rust DTOs +
`src/api/types.ts`, run `UPDATE_STUDIO_CONTRACTS=1 cargo test --test contracts`
in `src-tauri`, review the golden diff, and run both suites in the same commit.

## Screens and local-draft semantics

Navigation statuses are honest and non-state: Connection `Default`, all other
screens including Diagnostics and Analysis `Ready`. The selected page is
indicated by `aria-current="page"` and the teal active border (desktop and
mobile). No `LIVE` badge is rendered anywhere. Every
editor screen shows:

- **Simulation banner** (`Simulated device`, `Read-only`, `Offline Demo`,
  transport `simulator`, explicit `simulated`/`readOnly` values) and proof flags
  `persistedVerified: false`, `dspEffectVerified: false`,
  `hardwareValidated: false` (“not proven”).
- **Channel selector H1–H10** (reuses local label/role metadata as display-only
  “not device data”), loading / structured error / retry states, and an evidence
  vocabulary legend covering `VERIFIED_STATIC`, `VERIFIED_RUNTIME`,
  `OFFLINE_EMULATED`, `INFERRED`, `UNKNOWN`.
- **Local draft banner** with the exact label **“Local draft — not written to
  device; validation only”**, draft validity badge (`No draft changes` /
  `Valid draft (local only)` / `Not valid for apply`), field-level error text,
  `Undo last change` and `Reset draft`. The wording explains that edits stay in
  session memory and are never written directly; the explicit simulator-only
  workflow stages valid drafts on the Presets screen, reviews a zero-write
  dry-run plan, and applies/verifies only after exact typed confirmation (or
  restores separately); no hardware write, reset, mode-change, EEPROM flush or
  persistence path exists; Undo/Reset only affect the in-memory local draft.
  Typing into one field coalesces into a single undo step; clearing starts a new
  step. Drafts live in the app-level memory store only (no `localStorage`/disk).

### PEQ (`PEQScreen`, `src/peqMath.ts`)

- 31-slot representation `r00..r30` with per-slot flat/unknown/padding/scope
  tags (`flat 0.0 dB` when decoded gain raw = 600; `unknown / outside policy`
  when raw words fall outside policy; `pad XXXX` when bytes +6..+7 are nonzero;
  `H3 r17 runtime scope` for the single verified scope band).
- Selected-band detail and editable numeric controls:
  - **Frequency (Hz)**: integer `20..=20000` (raw identity, INFERRED).
  - **Gain (dB)**: core/Python parity `dB = raw × 0.1 − 60` rounded to 4 dp
    internally / shown to 1 dp; inverse `raw = round_ties_even((dB + 60) / 0.1)`
    validated to raw `0..=1200` (`-60.0..60.0 dB`). Raw shown alongside.
  - **Bandwidth (Oct)**: `Oct = raw × 0.01 + 0.05` (INFERRED /
    `HYPOTHESIS_STRONGLY_SUPPORTED`), inverse
    `raw = round_ties_even((Oct − 0.05) / 0.01)` validated to raw `0..=1000`
    (`0.05..=10.05 Oct`). Displays derived Q using the nominal model formula
    **`Q = sqrt(2^N) / (2^N − 1)`** (source:
    `python-zac009/zac009_sdk/peq_response.py` and
    `crates/zac009-simulator/src/peq_response.rs`; nominal/INFERRED, not a
    calibrated ZAC-009 DSP fact).
- **No silent clamping**: out-of-range input shows a field error, marks the
  draft `Not valid for apply`, and leaves the entered value unchanged. Empty or
  non-integer/non-finite values are rejected with messages.
- **RMW preview**: technical details preserve bytes `+6..+7` (UNKNOWN pad)
  byte-for-byte and show current/proposed 8-byte record hex
  (`bytes 0..1 freq, 2..3 gain, 4..5 bandwidth`, LE u16).
- **Nominal modeled response chart** (SVG, log frequency 20 Hz–20 kHz):
  individual selected-band contribution curve, summed curve over all valid
  bands, and an explicit dashed 0 dB baseline legend item, explicitly labeled
  **Nominal modeled response (not measured, not calibrated)**,
  `INFERRED_NOMINAL_MODEL`, `nominal-unmeasured`, model
  `RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)`,
  assumed `fs = 48000 Hz`. X-axis endpoints are stated as 20 Hz → 20 kHz (log
  scale) in the chart copy/label/desc, with a visible caution that summed
  nominal boost can become large and headroom/clipping are **not modeled**
  (no fabricated clipping prediction). Bands outside policy/invalid are
  excluded from the summed curve and named; if the selected band draft is
  invalid no individual curve is drawn. Accessible SVG title/desc, visible
  peak/min summary and a sampled nominal table (tested against Python/Rust
  golden values including TEST-013 and H1 fixture sums).
- Runtime-tested values are shown for scope transparency only: frequency
  `775/1250 Hz`, gain raw `540/593`, bandwidth raw `112/224` (H3 block 2 r17
  only). Other bands/channels are outside runtime-verified scope.

### Mixer / Routing (`MixerScreen`, `src/routing.ts`)

- Reads all ten channels read-only and renders the `r33` routing matrix H1–H10
  × lanes 0..7 with `0x00 · Off` / `0x64 · On (100% weight candidate)` and
  explicit `unsupported / unverified` + `UNVERIFIED` tags for any byte outside
  `{0x00, 0x64}`. Preserves the backend hypothesis text
  (`Left=even lanes 0,2,4,6 / Right=odd lanes 1,3,5,7` is unverified) and shows
  per-channel runtime scope (H8 block 7 only), outside-verified lanes and lane
  evidence classes.
- Local draft editor covers **only the selected channel's** 8 lanes. Controls
  accept only conservative verified lanes `{0x00, 0x64}`; unsupported current
  bytes are shown with a clear error and cannot be kept in a valid draft.
  Draft validation rejects any non-`{0x00,0x64}` value (never clamps), shows
  changed-lane current→proposed diff and current/proposed r33 record hex, and
  never changes other channels implicitly.
- Matrix table is wrapped in a responsive scroll region; lane controls reflow
  4→2→1 columns down to 390px.

### Crossover (`CrossoverScreen`, `src/crossover.ts`)

- Shows decoded `r32` HPF/LPF frequencies (Hz/raw, runtime-tested flags,
  evidence chips) and preserves code-byte notes/labels.
- **Type, slope/filter-code and on/off toggle controls are visibly disabled**
  with `not decoded / unsupported` reasons (UNKNOWN or INFERRED for ZAC-009;
  DCP680 candidate labels are labeled candidate-only; `togglesSupported:
  false`).
- No fabricated response curve: displays **“predicted response model not
  documented — no curve”** because filter family/order/slope mapping is not
  established for ZAC-009.
- Local draft edits only decoded HPF/LPF frequency words, integer `1..=20000`
  Hz, **no clamp**; out-of-range/empty/non-integer input shows field errors and
  marks the draft invalid. RMW preview preserves bytes `2, 3, 6, 7`
  (UNKNOWN/INFERRED type/slope codes) byte-for-byte and shows current vs
  proposed record hex/frequency diff.

### Time Alignment (`TimeAlignmentScreen`, `src/timeAlignment.ts`)

- Current read-only `r31[4:6]` decode shows raw, runtime-tested flag/set
  `{0, 5, 10, 20}`, Core provisional delay (`raw / 48000` s, INFERRED), DCP680
  formatter hypothesis (`raw<100 -> raw×0.1 ms`, `raw>=100 -> raw−90 ms`,
  INFERRED / `unverified-peer`), distance hypothesis (1 ms = 34.3 cm at 343 m/s
  at 20 °C, hypothesis only), max-delay UNKNOWN, persistence UNKNOWN, and
  `r31[6..7]` UNKNOWN bytes preserved/never editable.
- **Local draft** for the selected channel's `r31[4:6]` time raw:
  - Manual raw input u16 `0..=65535`; Phase 1 r31 policy accepts only
    `{0, 5, 10, 20}`. Transport-valid values outside that set are flagged
    “not valid for apply” and never clamped. Proposed r31 hex preserves bytes
    0..3 and unknown bytes 6..7.
  - Delay→raw converter uses the selected INFERRED model:
    - Core provisional 48 kHz: `raw = round_ties_even(delay_ms × 48)` up to
      raw 65535 (1365.3125 ms); out-of-range rejected.
    - DCP680 hypothesis: `<10 ms -> round_ties_even(ms×10) ∈ 0..99`;
      `≥10 ms -> round_ties_even(ms+90) ∈ 100..65535`; negative/out-of-range
      rejected.
  - The converted raw is model-derived, not a device value; policy check still
    applies.
- **Proposed-delay calculator** (local model, not device values):
  - `delay = (reference_distance − speaker_distance) / speed_of_sound`.
  - Default temperature `20 °C`; speed of sound formula shown:
    `c(T) = 343.0 × sqrt((273.15 + T) / 293.15) m/s` (ideal-gas model anchored
    to the core's 343.0 m/s at 20 °C). Invalid temperatures (≤ −273.15 °C)
    flagged.
  - Reference defaults to the farthest speaker (ties → lowest H-number) with a
    user-selectable explicit reference output H1–H10.
  - Distance unit cm/in; result unit ms/cm/in; display rounding rule stated:
    ms to 3 decimals, cm/in to 2 decimals (round half up), calculations use
    unrounded precision, raw encoding uses ties-to-even.
  - Negative delays (speaker farther than explicit reference), invalid/negative
    distances, raw out of range or outside `{0, 5, 10, 20}` are flagged and
    never clamped. Each result card shows distance, proposed delay, derived raw
    under the selected model, policy status, and (for the selected channel) a
    button to place the derived raw into the local draft (only when a raw is
    derivable; out-of-policy raw is then marked not valid for apply).

### Presets library, staged drafts, explicit apply/verify and separate restore (`PresetsScreen`)

`PresetsScreen` replaces the former placeholder (`Presets` nav status `Ready`)
and composes `PresetsLibrary`, `CompareSection`, `ApplyFlow`, `RestoreFlow`,
`PlanReview`, `ExecutionResult` and `VerifyPanel` over the typed
`StudioWriteClient`.

- **Local preset library** (`studio_presets_list`, `studio_preset_save`,
  `studio_preset_get`, `studio_preset_delete`):
  - Lists immutable local preset summaries: name/description, `seriesId`,
    `version`, `createdAt`, source snapshot id, identity/firmware/mode
    (`unknown` / `null`), bank03/bank04/globals SHA-256 digests, and local
    library-only / no-EEPROM wording. List summaries do not include byte sizes
    (backend DTO gap documented below); sizes/digests are shown in snapshot
    capture and the read-only detail panel.
  - Loading, empty, structured error + retry, and corrupt-file diagnostics
    (`errors[]` file basename, reason, path-free message) states. Host paths are
    never requested or rendered.
  - Optional read-only snapshot capture (`studio_snapshot_capture`) shows
    snapshot id, capture time, identity/firmware/mode, sizes/digests and false
    proof flags; save may reuse that captured `snapshotId` or let the backend
    capture current state. Name is required/non-empty (client-side field error
    and structured backend errors); description is optional. Saves create a new
    immutable version (same trimmed name → next version/same series, new
    `presetId`), never overwrite, and display created version/presetId/seriesId.
  - `Inspect preset (read-only)` fetches `studio_preset_get` and renders a
    read-only detail panel (metadata, provenance, snapshot sizes/digests, raw
    hex in collapsible blocks, typed channel summaries, warnings/limitations,
    false proof flags) without any write control.
  - `Delete preset` requires an explicit second inline confirmation with
    `Cancel`; errors display structured codes/messages; success refreshes the
    list. `Select source snapshot for restore flow` only selects a snapshot
    target; it does not plan or execute.
  - Clearly labeled as local app-data JSON, not EEPROM/device persistence.

- **Read-only compare** (`studio_compare`): choose base/target from saved local
  presets or `current` simulator state; shows reference metadata (base/target
  kind/name/id/capturedAt, identity/firmware/serial/mode unknown, fixture
  source, bank digests), metadata warnings (mode unknown, identity/firmware/
  serial/USB differences, Bank03/globals differences), totals
  `totalRecords/unchangedRecords/changedRecords`, per-channel changed records
  with base/target raw hex, exact byte diffs, decoded field diffs with evidence
  classes, unchanged channel counts, and explicit unknown/preserved
  read-only/zero-write wording. No writes or plan calls occur.

- **Shared in-memory draft store + staging** (`studioDraftStore.tsx`,
  `presetStaging.ts`): the four editor screens use the app-level store (React
  context; standalone screen tests fall back to local memory) with the same
  per-channel Undo/Reset semantics. Each screen publishes a typed
  `StageContribution` for its channel:
  - PEQ → `peqBands[{ band, freqHz?, gainRaw?, bandwidthRaw? }]` only for
    changed, valid fields; untouched fields/bands and pad bytes are excluded.
  - Mixer → `routingLanes[{ lane, value }]` only for changed lanes in
    `{0, 100}`; unsupported values block staging.
  - Crossover → `crossover{ hpfFrequencyHz?, lpfFrequencyHz? }` only for changed
    in-range frequencies.
  - Time Alignment → `timeAlignment{ timeRaw }` only when changed and inside
    `{0, 5, 10, 20}`.
  Any invalid/out-of-policy dirty draft keeps the channel visibly invalid with
  exact per-field messages (prefixed by kind/band) and disables planning for
  that channel; values are never clamped or dropped. Valid drafts on other
  channels remain independently selectable. One explicitly selected channel is
  planned at a time; no implicit multi-channel changes.

- **Explicit apply flow** (`ApplyFlow`, `PlanReview`, `ExecutionResult`,
  `VerifyPanel`):
  ```
  editor local draft (memory only)
    -> stage narrow typed ChangeSet per channel (invalid => blocked + exact errors)
    -> select exactly one valid channel
    -> "Review plan (dry run — no writes)" => studio_plan_apply({ channel, changes })
         zero A1 frames / zero writes; renders approvedToApply, zero-write formula,
         exact predecessor/proposed hex + byte diffs + evidence/risk, write count,
         preserved unknown/padding note, metadata warnings, binding digests, expiry
    -> type exact planId (never prefilled/defaulted/reused; button disabled otherwise)
    -> "Apply to simulator (ephemeral)" => studio_execute_plan({ planId, confirmPlanId })
         single attempt; no automatic retry or rollback
    -> truthful result: applied / partial / unknown_after_write / failed_before_write,
         writesAttempted, writesPerformed, a1Frames/a2Frames, stateMutated(+observed),
         separate per-record ACK vs readback, readback verification + blocks/diffs,
         backup snapshotId + backup restore path, false persistence/audio/hardware flags
    -> "Verify state (read-only readback)" => studio_verify_state({ planId })
         matched/mismatch, target+readback digests, block table, record diffs,
         zero writes/A1/stateMutated, separate ACK/readback/persistence classes
  ```
  Partial/unknown/failed results use danger styling (never success styling),
  highlight unknown write state and point to the backup snapshot for the
  separate restore flow. `failed_before_write`/draft-preserving errors keep the
  draft available for a fresh plan; any observed mutation clears the applied
  channel's drafts so stale edits cannot be re-planned. Structured rejection
  (`confirmation_required`, `confirmation_mismatch`, `stale_plan`,
  `plan_already_used`, `wrong_plan_kind`, `plan_not_approved`, policy errors)
  displays code/message/details, disables reuse of that plan/confirmation and
  offers `Re-plan`; no automatic retry happens. Navigating back to Overview or
  an editor screen mounts it fresh and re-reads current simulator state.

- **Separate restore flow** (`RestoreFlow`): independent from apply in state,
  plan id, confirmation input, Execute button and command. Target options are
  snapshots in the current session registry: captured snapshots, execution
  backup snapshots (returned by apply/restore and added only on execution),
  and local preset source snapshot ids (if not in the in-memory registry the
  backend returns structured `snapshot_not_found`, shown safely). Apply result
  exposes an explicit `Use backup snapshot for restore (separate flow)` button
  that selects the target only — it never plans or executes restore. Flow:
  ```
  select snapshot -> "Prepare restore (dry run — no writes)" => studio_plan_restore({ snapshotId })
    -> PlanReview (metadata warnings incl. mode unknown / identity mismatch;
       approvedToApply false disables confirmation; Bank03/globals mismatch rejected)
    -> type exact restore planId (separate input, never shared/prefilled)
    -> "Execute restore on simulator (ephemeral)" => studio_execute_restore({ planId, confirmPlanId })
    -> truthful ExecutionResult + backup path -> VerifyPanel(planId)
  ```
  Restore mutation clears all local drafts (Bank04-wide state change). Stale /
  used / mismatched / not-approved restore errors display safely with zero
  retry and `Re-plan restore`; apply never auto-restores.

- **Preset library location & cleanup:** Desktop uses Tauri
  `app_data_dir()/presets/` (on Linux this honors `XDG_DATA_HOME`; QA used a
  scratch `XDG_DATA_HOME=/tmp/.../data` and `ZAC_STUDIO_PRESET_DIR=/tmp/...`
  and removed them afterward). `ZAC_STUDIO_PRESET_DIR` is the service fallback/
  test override (`default_preset_dir`), not the desktop path when
  `app_data_dir()` resolves. Preset files are immutable JSON written atomically;
  no cloud sync/EEPROM/device persistence.

### Overview / Connection / Diagnostics

- Connection: simulator identity (`0483:5750`), firmware `MLPH-EV1.03`, serial
  `ZAC009-SIMULATOR`, mode `unknown` (`mode: null`), fixture hashes/provenance,
  `export mode 2` capture metadata clarified, proof flags false; truthful lede
  stating device reads are read-only and describing the Presets
  snapshot/preset/dry-run/explicit apply-verify/separate-restore boundary with
  no hardware/HID write, reset, mode-change, EEPROM flush or persistence path.
- Overview: G0/G1/G2 summary (mode byte UNKNOWN, proof flags false),
  H1–H10 cards with output/PEQ summary/crossover/routing/unknown records,
  evidence chip legend, local label/role inputs in `localStorage` only
  (“not device data and never written to the device”), empty/partial states.
- Diagnostics (`Ready`): service/session health, evidence vocabulary,
  unsupported list, bounded raw simulator trace (seq, direction, kind,
  address/slot/group/index/selector/echo, hex, length, note), bounded operation
  history (action, result/error, A1/A2 counts, ACK/readback classes), counts/
  limits/truncation indicators with `Refresh trace (read-only)`, sanitized
  in-memory diagnostic export (MIME/filename/byte length/SHA-256, path-free
  preview, Copy with clipboard fallback/status, Blob browser download, no
  filesystem plugin), and the read-only channel inspector (`H1..H10`) with raw
  block/record hex, decoded fields and unknown read-only records.

## Tests and verification (Linux, 2026-12-27/28)

New devDependency: `axe-core` `4.14.1` (exact pin, official npm registry) for
jsdom WCAG 2 A/AA accessibility automation; no runtime dependency, plugin or
capability was added.

| Check | Command | Result |
|---|---|---|
| Frontend unit/contract/screen/math/staging/apply/restore/diagnostics/analysis/a11y | `npm test -- --run` (in `apps/studio`) | **18 files, 186 tests passed**, 0 failed (~17 s; includes contract/UI/staging/apply/restore tests, diagnostics trace/export, persisted preset load→restore, race guards, keyboard/focus, P4-04b Analysis tests plus remediation assertions for scoped offline copy/header badges, calibration-control removal/fixed notice/stale-error handling, new acoustic refusal states, library-aligned limits, canonical exports/warning dedupe, tab/sub-section state preservation, and axe-core 0 violations across the 8 existing screens + loaded preset/diagnostics states + Analysis Measurements/preview/auto-EQ/refusal/Auto TA manual/acoustic refusal+proposal states) |
| Frontend build + typecheck | `npm run build` | `tsc --noEmit` + Vite production build OK; `dist` JS 579.60 kB (gzip 151.84 kB) with the accepted Vite >500 kB chunk warning (offline local desktop bundle; no code-splitting restructuring) |
| Backend tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --offline` (in `apps/studio/src-tauri`) | **96 passed**, 0 failed (1 lib + 13 analysis_service + 6 boundary + 28 contracts + 6 ipc_commands + 16 presets_ops + 13 remediation + 13 service; see backend section) |
| Root Rust tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --workspace --offline` (repo root) | **285 passed**, 0 failed (baseline 281 + 4 new Phase 4 r2 acoustic regression tests in `zac009-analysis`; no other root crates changed) |
| Root Python tests | `PYTHONPATH=python-zac009 python3 -m unittest discover -s python-zac009/tests -q` | **Ran 308 tests — OK (skipped=7)** (unchanged) |
| Backend lint | `cargo clippy --all-targets --offline -- -D warnings` | clean, no exceptions |
| Backend format | `cargo fmt --all -- --check` | clean |
| Desktop binary build | `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle --features tauri/custom-protocol` | rebuilt debug binary with remediated Analysis frontend embedded (Linux; custom-protocol embeds `dist/`) |
| Runtime smoke / screenshots | rebuilt debug binary under Xvfb + `xdotool` + `import` with scratch `XDG_DATA_HOME`/`ZAC_STUDIO_PRESET_DIR` | P3 flows (diagnostics, presets/apply/verify/restore/restart/error) plus Analysis runtime smoke: synthetic-labelled CSV + impulse-pair imports/list, CSV + WAV previews, Auto EQ proposal + clipping refusal, Auto TA manual out-of-policy proposal, acoustic default refusal + gated proposal; all 16 Analysis captures regenerated from the remediated UI (corrected scoped copy, no calibration-claim controls, canonical exports, deduped warnings, aligned limits); `scripts/capture-analysis-screenshots.sh` exit **0** on success (cleanup trap fixed) and scratch dirs removed; screenshots described in `screenshots/README.md` |
| Accessibility automation | included in `npm test -- --run` (`src/test/accessibility.test.tsx`) | axe-core WCAG 2 A/AA (color-contrast disabled in jsdom) 0 violations across Connection, Overview, Mixer, PEQ, Crossover, Time Alignment, Presets (library + loaded snapshot), Diagnostics (trace/export/channel), and Analysis (Measurements list/preview, Auto EQ form/proposal/refusal, Auto TA manual proposal, acoustic form/refusal/proposal); dark-theme token contrast checked manually |
| Root offline CI | `scripts/ci.sh` (repo root) | fixtures `73 fixtures, 6 metadata, 26 protocol entries`; Python 308 OK (skipped=7); root Rust fmt/clippy/tests pass (285 passed after the 4 acoustic regression tests) |

Disk note: the host `/` volume is tight, so backend commands and the debug
binary use `CARGO_TARGET_DIR=/tmp/zac-studio-target` (tmpfs); stale
`debug/build/zac-studio` and incremental artifacts were cleared to make room
for the rebuild. On a normal checkout the standard command writes
`src-tauri/target/debug/zac-studio`. Frontend verification used `npm ci
--offline` (no runtime dependency added; `axe-core` is the existing pinned
devDependency); `node_modules`, `dist` and build outputs are removed/untracked
before commit. Runtime/QA scratch directories under `/tmp` were removed after
capture.

### Runtime screenshots (built binary, Linux/Xvfb)

All 54 committed captures are **real runtime** states (no mocked-IPC preview
images) captured at 1280 px (desktop) and 390 px (mobile) widths with isolated
`HOME`/`XDG_*`/preset directories under `/tmp`. The full inventory, dimensions,
capture method, real-vs-preview notes, error-state provenance and reproduction
script/instructions are in **`screenshots/README.md`**,
**`scripts/capture-screenshots.sh`** (main screens/diagnostics) and
**`scripts/capture-analysis-screenshots.sh`** (16 current Analysis captures;
runs fresh isolated desktop/mobile sessions and exits 0 on success). The 38
Phase 3 captures are retained as **historical** Phase 3 evidence (they pre-date
the Analysis nav item/sidebar-note update, scoped Analysis/header copy and the
Connection `DEFAULT` tag); the 16 `*-analysis-*.png` captures are regenerated
from the current remediated branch (`feat/zac-studio-p4-remediate-ui`).
Coverage includes:

- All 8 existing screens at desktop and mobile, including the full Overview
  H1–H10 page (desktop 1280×11000, mobile 390×6700 with collapsed channel detail) and Diagnostics with raw
  trace/operation history/sanitized export/channel read.
- Presets library, inspect, compare, persisted-preset load snapshot, plan
  review/confirm, apply result, verify, restore confirm/result, and the second
  launch persisted-preset restore plan/result.
- Real runtime error captures: corrupt preset file diagnostics, missing preset
  load `preset_not_found`, and an expired-plan `stale_plan` restore error.
- P4-04b Analysis (desktop + mobile, synthetic labelled inputs only, regenerated
  from the remediated UI): scoped header/copy, synthetic CSV + impulse-pair
  imports and uncalibrated/session-only list; CSV log-frequency magnitude
  preview and WAV waveform preview; Auto EQ nominal proposal
  (bands/metrics/regions/canonical exports, no calibration-claim controls) and
  clipping-flag refusal; Auto TA manual out-of-policy candidate proposal (raw
  280 flagged once, never clamped); Auto TA acoustic default-unvalidated refusal
  and gated relative-arrival proposal (confidence/ambiguity/drift/repeat CSV
  exports, aligned-limits note).
- Partial/`unknown_after_write`/`failed_before_write`/NACK/timeout/readback
  mismatch/confirmation-mismatch states cannot be injected in the desktop
  runtime; they are covered by mocked frontend tests and backend IPC fault
  tests and are intentionally not presented as runtime screenshots (documented
  in `screenshots/README.md`). Analysis previews/proposals are synthetic/imported
  only, never hardware captures, measured data, calibrated SPL or playback.

Windows/macOS runtime behavior and packaging remain untested.

## Deviations / limitations

- The app lives outside the root Cargo workspace with its own lockfile and
  requires Rust 1.92+ for Tauri 2.13.0 (host tested with 1.100.1); root workspace
  MSRV/lockfile/CI are untouched.
- Default fixtures are compile-time embedded copies of the tracked export-01
  bytes (`src-tauri/fixtures/`, drift-checked against the originals);
  no host checkout path is used or embedded at runtime. `ZAC_STUDIO_FIXTURE_DIR`
  remains only as an explicit dev/test override. No absolute path is ever
  returned to the frontend.
- Linux debug `.deb` bundling is configured (`bundle.active = true`, target
  `deb`, 128×128 icon `icons/icon.png`); no AppImage, Windows/macOS bundle,
  signing or store metadata exists.
- P3-05a adds simulator-only snapshot/preset/compare/plan/apply/verify/restore
  backend commands; P3-05b adds the Presets UI consuming them; P3-07/P3-07b add
  bounded sanitized diagnostics trace/export UI and explicit persisted-preset →
  snapshot-registry load/restore UI (zero device writes); P4-04a/P4-04b add the
  offline measurement/Auto EQ/Auto TA bridge and Analysis UI (zero device
  reads/writes, no audio capture/playback). No mode-change, EEPROM flush,
  hardware measurement/capture or Bluetooth functionality exists; diagnostics
  export is bounded, sanitized and in-memory only (no app file write, no
  filesystem plugin). Analysis inputs are synthetic/imported files only and
  proposals are never applied, staged or saved to presets.
- Backend gap: `PresetSummaryDto` list entries expose snapshot ids and bank
  digests but no byte sizes; the UI therefore shows byte sizes in snapshot
  capture and the read-only preset detail panel, not in the list summary row.
- `apps/studio/src-tauri/src/measurements.rs` `ANALYSIS_NO_DEVICE_NOTE`
  (fixed in `e2fa308`) uses the scoped Analysis wording: analysis commands
  perform zero device/simulator reads or writes with no backend
  filesystem/network/audio/hardware access, while imported CSV/WAV files are
  read locally in the browser renderer and exports use browser copy/download.
  All 12 analysis contract goldens carry this scoped text; no legacy "no
  filesystem" wording remains in response `limitations` or contracts.
- Acoustic reference-row drift is not applicable for repeated captures: each
  repeat is aligned to its own reference, so the reference row keeps
  `measured_repeat_spread_ms = 0.0` as a sentinel (not a measured spread), sets
  `drift_within_bound = false` when `repeat_count >= 2`, and the proposal
  emits the `reference_drift_not_applicable` warning (no new/changed response
  fields; single-repeat captures keep the legacy `true` row). UI handoff: the
  existing drift card renders `driftWithinBound` directly and warning-code text
  falls back to the raw code; adding a friendly label for
  `reference_drift_not_applicable` and an N/A presentation for the reference
  drift row is a frontend-only follow-up outside this docs/analysis scope.
- Acoustic noiseless-floor SNR rule: a trace with all-zero outside-window
  samples is accepted only with at least `2 * peak_exclusion_radius + 1`
  outside-window samples (default 9), otherwise refused `SnrNotMeasurable`;
  accepted traces carry the Rust-side `noiseless_floor_assumed = true`
  diagnostic (JSON export schema unchanged). The existing `SnrNotMeasurable`
  refusal text and raw reason rendering remain accurate for short traces.
- Accepted frontend bundle warning: Vite reports the single JS chunk is over
  500 kB (579.60 kB minified / 151.84 kB gzip) for this offline local desktop
  bundle. No code-splitting restructuring or speed claim is made; the warning
  is accepted for the local desktop build.
- Frontend `node_modules`/`dist` and scratch capture directories are removed
  before commit; the debug build uses `CARGO_TARGET_DIR=/tmp/zac-studio-target`.
- Restore targets must be in the current in-memory snapshot registry.
  Prior-session preset source snapshots appear disabled/labelled unavailable in
  the Restore selector until the operator uses the explicit zero-write **Load
  source snapshot for restore** action on the Presets library; load revalidates
  a saved preset by SHA-256, registers its snapshot, shows metadata/warnings/
  integrity/source-preset notes, and never applies the preset or auto-plans/
  restores. After loading, the existing separate dry-run plan + exact typed
  restore confirmation flow applies (loading alone is zero-write).
- After an apply/restore mutation the UI clears affected local drafts (target
  channel after apply; all channels after restore) to avoid stale planning, and
  editor/Overview screens re-read current simulator state on navigation.
  `failed_before_write`/draft-preserving rejections keep drafts for a fresh
  explicit plan.
- Real-runtime QA drove diagnostics trace/export, capture/save/plan/confirm/
  apply/verify/restore, persisted-preset load→restore across two launches, and
  real corrupt/missing preset + expired-plan error states; all captures are
  1280 px or 390 px wide with no horizontal page overflow/clipping observed.
  Partial/`unknown_after_write`/`failed_before_write`/NACK/timeout/readback
  mismatch/confirmation mismatch states are covered by frontend tests with
  mocked `StudioBackendClient` and backend mock-runtime IPC fault tests, not by
  injecting faults into the desktop runtime (documented in
  `screenshots/README.md`).
- Local presets store simulator snapshots (raw blocks + typed summaries) under
  app-data `presets/`; they are not EEPROM persistence, not cloud-synced and
  reference the current simulator/export-01 provenance. Restore requires the
  target snapshot to be present in the per-session in-memory snapshot registry
  (backup snapshots from apply/restore, snapshot captures, and explicitly loaded
  persisted preset snapshots stay for the app session).
- Simulator writes mutate in-memory live RAM only (ephemeral); restarting the
  app yields fresh fixture state. Presets are not a device persistence claim.
- After a simulator write fault the write-enabled session latches unknown state;
  explicit readback recovery/reopen is performed only when preparing a new
  explicit restore plan, never as an automatic retry or rollback.
- PEQ numerical encodings and the nominal RBJ curve are INFERRED/nominal and not
  a measurement or calibration. All fixture default pads are `0000`; nonzero
  pad preservation is verified with tests and local RMW previews. Only H3
  block 2 r17 has runtime PEQ scope.
- Crossover type/slope/toggle semantics remain UNKNOWN/INFERRED; no predicted
  response curve exists until a documented ZAC-009 model is available.
- Time-alignment raw encoding is INFERRED with two separate models; only
  `{0, 5, 10, 20}` is H3-tested policy. The calculator and speed-of-sound
  formula are local models, not device values or calibrated measurements.
- Local channel labels/roles live in browser `localStorage`; local drafts live
  only in the app-level React memory store and are lost on app reload.
  Navigating between screens preserves the drafts in-session so they can be
  staged on Presets; navigating does not stage or plan automatically.
- The simulator session is guarded by a mutex (fine for in-memory simulator);
  a real USB transport must add the ADR-0002 worker boundary first.
- Plan requests in Apply/Restore are guarded by request tokens and selectors
  are disabled while planning; stale plan responses after a channel/snapshot
  change are ignored. Diagnostics trace tables scroll inside labelled regions
  on narrow screens; secondary font sizes were raised to ≥0.72 rem and chart
  axis labels to 12 px; nav/buttons/inputs have ≥44 px touch targets; view
  changes move focus to `<main>` and announce via an `aria-live` region.
- On timeout/failure the read-only session latches faulted (no reopen command;
  app restart yields fresh state). The separate write-enabled simulator session
  latches `write_unknown` on ambiguous writes and is only recovered by explicit
  readback when preparing a new restore plan.

## Remaining next slices (not implemented here)

1. **ADR-0002 worker boundary:** move the session behind a typed worker thread
   before any physical USB transport is introduced; keep no hardware path until
   H1/H2 approval. Hardware gates H1/H2 remain unauthorized.
2. **Runtime fault injection for UI E2E:** expose a test-only/mock-runtime fault
   injection harness so partial/unknown/NACK/timeout/readback-mismatch states
   can be captured through a live desktop UI (currently covered by mocked
   frontend tests and backend mock-runtime IPC command tests).
3. **Packaging follow-up:** Linux debug `.deb` is integrated and smoke-tested
   from an extracted package (see below); Windows/macOS targets, larger icon
   sets and signed/release packaging remain untested/unconfigured.
4. **Real transport / hardware validation:** only after explicit owner approval
   for H1/H2 scope; no hardware/HID/USB/UART path exists in this build.

## Backend / packaging (P3-07 remediation)

- New zero-write backend surface: `studio_diagnostics_trace` (bounded last
  200 raw simulator log entries + last 200 operation-history entries, sanitized
  and deterministic), `studio_diagnostics_export` (path-free JSON bundle
  returned as an in-memory string with MIME/filename hint; no file write), and
  `studio_preset_load_snapshot({presetId})` (revalidates a persisted preset and
  registers its snapshot for the existing `studio_plan_restore` +
  `studio_execute_restore` confirmation flow; never auto-plans/restores).
  Contracts/TS types (`StudioBackendClient`) are pinned by Rust/TS goldens.
- Preset JSON loading is strict (`deny_unknown_fields`), re-decodes typed fields
  from verified raw bytes with integrity warnings, binds identity provenance to
  the content digest with a warning on mismatch, and commits immutable files
  with an atomic no-overwrite link (no check-then-rename race).
- Linux debug `.deb` build (from `apps/studio`; remap flags keep host/source
  paths out of the binary/debug info):

```bash
ROOT=$(cd ../.. && pwd)
RUSTFLAGS="--remap-path-prefix=/tmp/zac-studio-target=/build-target --remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$ROOT=/src" \
CARGO_TARGET_DIR=/tmp/zac-studio-target CARGO_INCREMENTAL=0 \
npm run tauri -- build --debug --bundles deb
```

  Artifact: `/tmp/zac-studio-target/debug/bundle/deb/ZAC Studio_0.1.0_amd64.deb`
  (package `zac-studio` 0.1.0 amd64, ~40.8 MiB; contains `/usr/bin/zac-studio`,
  desktop entry, 128×128 icon, gstreamer asset helper). `bundle.active = true`
  with target `deb` only; no AppImage download/targets; no signing or publish.
  Without the `RUSTFLAGS` remap the build still works but debug/panic source
  paths include the local checkout; runtime fixture loading never does.
- Extracted-package smoke: `dpkg-deb -x <deb> /tmp/zac-deb-smoke`, then launched
  `/tmp/zac-deb-smoke/usr/bin/zac-studio` under `Xvfb :98` (`1280x900x24`) with
  isolated temp `HOME`/`XDG_*` dirs, `WEBKIT_DISABLE_COMPOSITING_MODE=1`,
  `LIBGL_ALWAYS_SOFTWARE=1`, and `ZAC_STUDIO_FIXTURE_DIR`/`PRESET_DIR` unset.
  The window rendered the Connection screen with `0483:5750` / `MLPH-EV1.03` /
  `ZAC009-SIMULATOR` from embedded fixtures; only Mesa DRI3 warnings were logged.
  String audit of both built and extracted binaries found zero home-directory,
  username, worktree or personal path strings. Windows/macOS packaging is
  untested.

## Offline measurement, Auto EQ and Auto TA bridge (P4-04a)

Typed Tauri command surface wrapping `crates/zac009-analysis`. P4-04b adds the
frontend Analysis UI consuming these commands; no new backend command,
capability or plugin is added by P4-04b.
Every new command is offline and zero-device: no simulator reads/writes, no A1/
A2 frames, no filesystem/network/audio capture/playback/hardware path, no new
Tauri capability/plugin (capabilities remain `core:default`), and no apply/save
of proposals to presets or device. All responses include explicit accounting
(`writesAttempted: 0`, `a1Frames: 0`, `a2Frames: 0`, `hardwareAccess: false`,
`networkAccess: false`, `hardwareValidated: false`); proposal responses also
carry `proposalOnly: true`, `autoApply: false`, `requiresUserReview: true`,
`hardwareGateRequired: true` plus library-mirrored flags.

### Commands and requests (strict `deny_unknown_fields`, camelCase)

- `studio_measurement_import_csv({ content, sourceName?, channelLabel? })`
  — bounded ≤2 MiB CSV text; calls `parse_measurement_csv`; returns
  `{ measurement: MeasurementSummaryDto, ... }` (id `m1`, `m2`, ... sequential
  per session, never reused).
- `studio_measurement_import_wav({ contentBase64, recordingKind, sourceName?,
  channelLabel? })` — strict standard base64 decoder in the backend, encoded
  cap ≤4 MiB (decoded ~3 MiB), then `parse_wav` (library caps 16 MiB/8M frames/
  64 channels). `recordingKind` is `impulse_response` or `measurement_block`.
  App-side convention for `measurement_block`: **stereo WAV, channel 0 = test
  input, channel 1 = measured output**; `impulse_response` must be mono for
  Auto TA use. Rejected inputs return `measurement_import_rejected` with a
  stable `details.reason` and no partial registration.
- `studio_measurement_list()` — summaries in import order plus store limits.
- `studio_measurement_preview({ measurementId })` — bounded ≤256 points:
  log-frequency bins (nearest to bin centre) for CSV `{frequencyHz,
  magnitudeDb}` (non-finite linear→dB values become `null`), or evenly spaced
  frames of channel 0 for WAV `{timeSeconds, amplitude}` (includes first/last).
- `studio_measurement_delete({ measurementId })` — removes one in-memory item;
  unknown id → `measurement_not_found`; malformed/path-like id →
  `invalid_measurement_id`.
- `studio_auto_eq_propose({ channelLabel, sampleRateHz, measurementIds,
  positionAveraging?, measurementFlags?, target, gridHz, weights?, constraints?,
  regularization? })` — CSV response positions only; empty ids, WAV ids,
  malformed ids/unknown fields are structured errors; linear units, mixed
  grids, declared sample-rate conflicts, calibration claims and other
  library validation return a typed refusal outcome (`status: "refused"`).
  Target `curve` is `per_grid` (no `frequenciesHz`) or `control_points`
  (requires `frequenciesHz`); `source` is `global` or `user_edited`; the
  library reports `targetOverridesGlobal`. Caller flags default all false
  (uncalibrated); calibration is never auto-claimed from CSV metadata.
  `positionAveraging` defaults to `arithmetic_db`. Constraints/regularization
  are partial objects over library defaults.
- `studio_auto_ta_manual({ channels: [{channel, distance?}], distanceUnit,
  displayUnit?, temperatureC?, reference?, encodingModel?, rounding? })` —
  `distanceUnit` `cm`/`in`; `reference` is `auto_farthest` (default) or a
  channel label; `temperatureC` defaults 20.0; `encodingModel` `core48k`
  (default) or `dcp680`; invalid inputs/units are typed refusals. Values are
  never clamped: out-of-policy raw candidates remain visible with
  `applyPolicyValid: false` and `issues`.
- `studio_auto_ta_acoustic({ referenceMeasurementId, channels: [{label,
  measurementIds, declaredSnrDb?}], calibration, validation, config? })` —
  `referenceMeasurementId` must belong to one channel (that channel label is
  the library reference); common sample rate is derived from the reference WAV.
  Each measurement id is a repeat; ids must be unique across the request.
  Measurements must be imported WAVs (CSV rejected with
  `incompatible_measurement`); calibration/validation flags are explicit
  booleans (numeric bounds optional), and config fields are partial overrides
  of `AutoTaConfig::default()` (`encodingModel` strings `core48k`/`dcp680`).
  Missing/invalid calibration gates return typed refusals via the library.

### Proposal outcomes, exports and summary

Auto EQ/Manual/Acoustic responses always return `status` (`proposal` or
`refused`) with deterministic strings:
`proposalJson`/`refusalJson` (the canonical library JSON, mutually exclusive on
the active outcome; the duplicate `exportJson` field was removed), `exportCsv`
(bands / manual proposal-or-refusal / acoustic proposal-or-refusal CSV), plus
Auto EQ `diagnosticsCsv` and acoustic `repeatDiagnosticsCsv` (proposal only;
`null` on refusal). The UI shows `Proposal JSON`/`Refusal JSON` plus CSV /
diagnostics exports once each. Compact `summary` objects expose the fields
needed for review (target override, bands freq/gain/oct/Q/direction, metrics,
residual issues, uncertainty, stop reason; manual per-channel
delay/display/raw candidate/policy issues/reference/speed; acoustic per-channel
delay/confidence/ambiguity/drift/raw mapping plus calibration), and `refusal`
mirrors the library refusal booleans/reasons. Exports and envelope strings are
capped at 4 MiB; bridge request bounds are grid ≤2048 points, target control
points ≤512, Auto EQ total measurement points ≤200k, manual/acoustic channels
≤64, acoustic repeats ≤64/channel and ≤1024 total. The UI further aligns
acoustic controls with the **library defaults** (`max_channels=32`,
`max_repeats=16`) and shows those visible caps; the library remains the
authority for gating/refusal. Exceeded bounds return structured path-free
errors.

### In-memory storage, privacy and non-persistence

- Imported measurements live only in `StudioService` process memory (bounded
  to 32 entries and ~32 MiB estimated stored bytes per session). Nothing is
  persisted to disk; exiting the app discards all imports (documented in every
  measurement response `limitations`).
- Requests never carry file paths. `sourceName` is reduced to its basename
  (both `/`/`\` and drive prefix neutralized), control characters are
  stripped and length is bounded (128 chars); `channelLabel` is bounded plain
  text (64 chars). CSV metadata strings are not echoed into responses; raw
  payloads are not logged. Error details contain bounded structured fields
  (reason, line/column/size/limits) and sanitized/truncated column/key text,
  never host paths or raw numeric field values.

### Contracts and TypeScript client

Contract goldens added under `apps/studio/contracts/` and pinned by Rust
(`tests/contracts.rs`) and TS (`src/test/analysisContract.test.ts`):
`measurement_import_csv/wav`, `measurement_list`,
`measurement_preview_csv/wav`, `measurement_delete`,
`auto_eq_proposal/refusal`, `auto_ta_manual_proposal/refusal`,
`auto_ta_acoustic_proposal/refusal`, and structured errors
(`error_measurement_not_found`, `error_invalid_measurement_id`,
`error_measurement_import_rejected_csv/wav`, `error_incompatible_measurement`,
`error_invalid_analysis_request`). Rust contract tests normalize only top-level
JSON float noise to 1e-9 for goldens; embedded library export strings stay
byte-exact/deterministic.

`src/api/client.ts` adds typed methods to `StudioBackendClient` (existing
methods unchanged): `measurementImportCsv`, `measurementImportWav`,
`measurementList`, `measurementPreview`, `measurementDelete`, `autoEqPropose`,
`autoTaManual`, `autoTaAcoustic`. Baseline test mocks gained matching `vi.fn()`
plugs; no existing screen behavior changed.

### UI handoff notes for P4-04b (now implemented in the Analysis screen)

- Measurement panel: CSV text/WAV base64 file picker (read file client-side as
  base64/text; no path command), source/channel fields, list with kind/units/
  ranges/flags, bounded preview chart (frequency-response or waveform), delete,
  clear "session-only, not persisted" messaging.
- Auto EQ workspace: CSV measurement multi-select, explicit channel label and
  sample-rate inputs, target editor (global label or user-edited control
  points), grid generation/validation (≤2048), optional weights/constraints/
  regularization advanced controls, flag toggles defaulting off, proposal
  preview (bands table freq/gain/oct/Q/direction, baseline-vs-proposed metrics,
  residual issues, warnings), refusal reasons, JSON/CSV export copy/download
  triggered from returned strings (no new backend file commands), and visible
  "proposal only / no apply / hardware gate required" state.
- Auto TA workspace: manual distance calculator form (channels, cm/in,
  temperature, reference auto/farthest or explicit, display unit/rounding,
  encoding model), per-channel delay/display/raw-candidate/policy-issue table
  with out-of-policy badges (never clamped); acoustic flow with WAV imports
  marked impulse-response vs stereo measurement-block, channel/repeat grouping,
  reference measurement selector, explicit calibration/validation checkboxes
  (unvalidated defaults refuse), confidence/ambiguity/drift/repeat CSV
  display, JSON/CSV export strings, and clear policy/no-write labels.

## Offline Analysis UI (P4-04b + Phase 4 remediation, frontend-only)

- **Navigation/shell:** a 9th nav item `Analysis` (`Ready`, no `LIVE`) renders
  `AnalysisScreen` with accessible tablist sub-tabs **Measurements / Auto EQ /
  Auto TA** (roving tabindex, Arrow/Home/End) and an inner Auto TA tablist
  (**Manual calculator / Acoustic estimator**). Connection uses the non-state
  `Default` tag (no static `Active` tag); selection is shown only by
  `aria-current="page"` plus the teal active border on desktop and mobile.
  On Analysis the header shows `Analysis commands: zero device/simulator I/O`
  and `Other screens: device reads read-only` (never the Presets
  simulator-writes badge and never an unscoped `Device reads: read-only` that
  could read as Analysis reading the device); other screens keep
  `Device reads: read-only`. Navigation announces the scoped
  zero-device/simulator-I/O proposal-only scope. Sub-tabs and inner sections
  stay mounted hidden (lazily after first visit) so form, preview and result
  state survive switching; hidden panels are excluded from the accessibility
  tree and all ids are unique. Existing 8 screens/flows are otherwise
  unchanged.
- **Measurements:** CSV paste textarea or local `.csv` file via FileReader with
  ≤2 MiB guard, source name/channel label, structured errors; WAV `.wav` file
  via FileReader ArrayBuffer → strict base64 with ≤4 MiB encoded guard and
  recording role `impulse_response` (mono) or `measurement_block` (stereo ch0
  input / ch1 output); clearly-labelled SYNTHETIC demo CSV and SYNTHETIC
  impulse-pair buttons (nominal, not hardware captures). Copy states that
  local files are read in the renderer, analysis commands perform zero
  device/simulator reads or writes, and exports are browser Copy/Download only
  (browser may save a downloaded file where the user chooses; no backend file
  write). List shows kind/role/source/channel/sample rate/frames/duration/
  points/units/warnings and false calibration flags with session-only/
  non-persistent messaging; bounded preview renders an SVG log-frequency
  magnitude chart (CSV) or channel-0 waveform (WAV) plus accessible data
  tables and metadata export (browser-side); inline-confirmed delete, refresh,
  empty/loading/error/race-guard states.
- **Auto EQ workspace:** multi-select measurement picker (WAV marked
  backend-rejected), channel label, sample rate 48000 default, position
  averaging, strict analysis grid validation, target editor (`global` flat
  per-grid target or `user_edited` control points with add/remove, finite +
  strictly increasing validation and explicit override notice), optional
  objective weights (one per grid point, nonnegative finite, at least one > 0),
  advanced constraints/regularization with documented nominal defaults, cuts-only,
  and measurement flags (clipping, low SNR/noise, phone mic) defaulting false.
  **Calibration-claim controls were removed:** a fixed notice states SPL
  calibration validation is not implemented in this offline build and that
  measurements/proposals are uncalibrated relative dB; the request always sends
  `calibratedSpl: false` / `calibrationValidated: false`, and a stale backend
  `calibration_validation_unsupported` error renders safely. Outcomes render
  refusal reasons with no fabricated proposal, or human-readable proposal
  bands (slot/freq/gain/oct/Q/direction), target summary, baseline vs proposed
  metrics, per-region residuals, residual issues, warnings, stop reason,
  uncertainty and headroom; raw codes/flags live in a collapsed technical
  details area. Exports are `Proposal JSON`, `Export CSV (bands)` and
  `Diagnostics CSV` (or `Refusal JSON` / `Refusal CSV` when present), once
  each. No apply/stage/preset-save action exists.
- **Auto TA workspace:** manual calculator with editable channel/distance rows
  (up to 64 bridge-cap rows shown), cm/in input, display unit/rounding,
  temperature default 20 °C, reference auto-farthest or explicit,
  `core48k`/`dcp680` INFERRED encoding model; per-channel proposal cards show
  delay/display/raw candidates/policy issues/out-of-policy badges (never
  clamped), with the selected raw candidate marked once instead of duplicated,
  plus JSON/CSV exports. Acoustic estimator selects a reference WAV and
  per-channel repeat WAV sets with visible library-aligned limits (**32 channel
  rows**, **16 repeat WAVs/channel**; Add/checkbox disabled at caps and
  defensive request validation; note documents default min SNR 20 dB, 4-sample
  peak exclusion radius, 6 dB min PSLR and the narrowband/ambiguous/short-input
  false-refusal tradeoff), shows explicit human-labelled calibration/timebase
  controls (`referenceValidated`, `commonClockSession`, `loopbackCalibrated` +
  latency, `sequentialCapture` + drift bound, `latencyUncertaintyMs`,
  `bluetoothPath`, validation flags/SNR) all defaulting false/unset, refusal
  reasons on gate failure (including new `SnrNotMeasurable`,
  `SequentialDriftUnmeasurable` and close-equal `AmbiguousPeak` safely rendered
  with human summaries + raw reason detail), and accepted proposals with
  per-channel delays/raw mappings, calibration/reference-latency diagnostics,
  confidence/repeats, ambiguity, drift, deduped warnings, repeat CSV preview
  and canonical JSON/CSV export copy/download. No playback/capture/apply path.
- **Limits/truthfulness:** imported measurements and synthetic demos are
  uncalibrated/relative (not SPL, not measured); Auto EQ is a nominal
  unmeasured RBJ model; Auto TA raw mapping is INFERRED with H3 verified policy
  set `{0, 5, 10, 20}`; acoustic estimates are relative arrival hypotheses with
  no absolute latency, calibrated SPL or arbitrary-microphone accuracy claim;
  every outcome shows `Proposal only`, `No device writes`, `Hardware gate
  required`, `Not measured before/after`, `Not DSP-verified` and
  `autoApply: false`. Exports are browser-side copy/download of returned
  strings only (the browser may save a downloaded file where you choose; no
  Tauri filesystem plugin/backend file write). Warnings are deduplicated into
  one human-readable list with raw codes and returned limitations in a single
  collapsed technical-details area.
