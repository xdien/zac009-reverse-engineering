# ZAC Studio — Phase 3 scaffold + Overview + read-only editor screens

Read-only, simulator-only desktop scaffold for the ZULEX ALFINE / CARDA ZAC-009
(`MLPH-EV1.03`). It establishes the app shell and a narrow typed Tauri command
boundary over the existing `zac009-simulator` + `zac009-core` session. No
hardware path exists in this build.

> **Status:** P3-01/P3-02 scaffold, P3-03 Overview slice and P3-04 read-only
> PEQ / Mixer-Routing / Crossover / Time-Alignment screens are implemented
> against the in-memory simulator. Every editor screen supports **local drafts
> only** (explicit banner, field validation without clamping, Undo/Reset, no
> apply/write path). Presets remains an explicit navigation placeholder (no fake
> values or controls). Hardware gates H1/H2 remain unauthorized and no hardware
> validation is claimed.

## What is guaranteed / what is not

- **Simulator only.** `StudioService` loads the tracked export-01 fixtures
  `python-zac009/export-01/bank-03.bin` and `bank-04.bin` (size + SHA-256
  verified by `zac009-simulator`), builds a fresh in-memory `SimulatorDevice`
  per app start and opens one `Session<SimulatorTransport>` with
  `WritePolicy::ReadOnly`. Globals are the simulator defaults and are labeled
  `notDeviceCapture: true` / `source: "simulator-default"`.
- **Read-only.** No apply, restore, reset, mode-change, save, flush or
  persistence command is registered or exposed. The session never sends `A1`
  write frames; the only session calls are open version read `A2/09/04`,
  global reads (`G0`/`G1`/`G2`, used by Overview), and Bank04 block reads.
- **Local drafts are not device writes.** PEQ, Mixer, Crossover and Time
  Alignment drafts live only in React component memory for the current app
  session. They are never shown as applied, never sent to a backend command,
  never persisted to `localStorage`/disk and never written to a device. Each
  screen displays **“Local draft — not written to device; validation only”**,
  validates against Phase 1 policy **without clamping**, and offers Undo / Reset
  draft. Switching channels keeps separate per-channel drafts where applicable;
  Mixer/Crossover/PEQ/TA drafts are scoped to the selected channel only.
- **No new DTO/contract changes in P3-04.** The four existing commands and
  contract goldens are unchanged; the editor screens consume decoded
  `studio_read_channel` data (`peq`, `output`, `crossover`, `r33`, raw hex,
  evidence classes). No write fields were added.
- **No hardware/OS HID/network/shell access.** No `hidapi`, `zac009-usb`,
  shell/fs/http/process Tauri plugin, arbitrary command bridge, device-node path
  or network API is used or depended on. Tauri capabilities contain only
  `core:default` for the single `main` window.
- **No proof claims.** `persistedVerified`, `dspEffectVerified` and
  `hardwareValidated` are always `false`; `mode`/`deviceMode` are always `null`
  with `modeStatus`/`deviceModeStatus: "unknown"`; `hardwareAccess`,
  `networkAccess` and `persistenceEnabled` are always `false`. Unknown records
  `r34..r36` (limiter-associated candidates) are returned as opaque `UNKNOWN`
  read-only data; `LIMITER_SUPPORTED=false` / `limiterSupported: false`.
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
npm test -- --run             # Vitest + Testing Library + shared contract goldens
npm run build                 # tsc --noEmit && vite build -> dist/

# 2. Backend tests/checks (separate Cargo workspace/lockfile)
cd src-tauri
cargo test --offline
cargo clippy --all-targets --offline -- -D warnings
cargo fmt --all -- --check
cd ..

# 3. Desktop binary (debug, no bundle/installer)
# If host disk is tight, point cargo at /tmp (tmpfs):
CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle
# -> /tmp/zac-studio-target/debug/zac-studio (or src-tauri/target/debug/zac-studio)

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
│   ├── navigation.ts             nav labels, status tags + honest placeholder copy
│   ├── channelLabels.ts          localStorage-only local label/role metadata
│   ├── byteHex.ts                pure hex/u16 LE RMW preview helpers
│   ├── draftHistory.ts           in-memory per-channel draft + undo/reset hook
│   ├── peqMath.ts                nominal RBJ PEQ model, codec parity, PEQ draft validation
│   ├── routing.ts                r33 lane validation + local draft helpers
│   ├── crossover.ts              r32 frequency validation + RMW preview helpers
│   ├── timeAlignment.ts          delay calculator + r31 time raw/delay model helpers
│   ├── App.tsx                   responsive shell, status header, nav routing
│   ├── components/               Connection, Overview, Diagnostics, Placeholder,
│   │                             Mixer, PEQ, Crossover, TimeAlignment,
│   │                             EditorShared (selector/banner/evidence/chrome),
│   │                             BrandMark
│   ├── styles.css                original dark engineering visual system
│   └── test/                     connection/overview/diagnostics/screens/math
│                                 tests, contract golden validation, jest-dom setup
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
│   │                             studio_read_channel / studio_overview
│   ├── src/messages.rs           shared warnings/limitations wording
│   ├── src/lib.rs, main.rs       Tauri builder + no-panic startup
│   └── tests/                    service, contracts, boundary scans
└── README.md
```

### Command boundary

Only four Tauri commands are registered (no generic invoke/eval/command bridge;
unchanged in P3-04):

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

All editor screens call `studio_read_channel` only: PEQ/Crossover/Time
Alignment read the selected channel; Mixer reads all ten channels to build the
H1–H10 matrix. No other command is invoked by editor screens.

### Structured errors

`StudioError` serializes as `{ code, message, details? }`. Codes used:
`invalid_channel`, `fixture_load_failed`, `session_init_failed`,
`channel_read_failed`, `overview_read_failed`, `decode_failed`. Error
messages/details are constructed from repository-relative fixture names and
static diagnostics and are covered by tests that assert no host path is ever
present.

Production backend code contains no `unsafe` (`unsafe_code = "forbid"`), no
`.unwrap()`/`.expect(` and no panicking paths on input/fixture/session errors.

### DTO drift protection

Unchanged in P3-04: Rust DTOs + contract goldens (`contracts/*.json`) +
exact-key Rust/TS tests remain in place and green. If a future slice
intentionally changes the backend DTOs: update Rust DTOs + `src/api/types.ts`,
run `UPDATE_STUDIO_CONTRACTS=1 cargo test --test contracts` in `src-tauri`,
review the golden diff, and run both suites in the same commit.

## Screens and local-draft semantics

Navigation statuses are honest: Connection `Active`, Overview/Mixer/PEQ/
Crossover/Time Alignment `Ready`, Diagnostics `Scaffold`, Presets `Planned`.
No `LIVE` badge is rendered anywhere. Every editor screen shows:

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
  `Undo last change` and `Reset draft`. Typing into one field coalesces into a
  single undo step; clearing starts a new step. Drafts are in-memory only.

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
  individual selected-band curve and summed curve over all valid bands,
  explicitly labeled **Nominal modeled response (not measured, not calibrated)**,
  `INFERRED_NOMINAL_MODEL`, `nominal-unmeasured`, model
  `RBJ peaking biquad with octave-bandwidth Q = sqrt(2**N)/(2**N - 1)`,
  assumed `fs = 48000 Hz`. Bands outside policy/invalid are excluded from the
  summed curve and named; if the selected band draft is invalid no individual
  curve is drawn. Accessible SVG title/desc, visible peak/min summary and a
  sampled nominal table (tested against Python/Rust golden values including
  TEST-013 and H1 fixture sums).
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

### Overview / Connection / Diagnostics

- Connection: simulator identity (`0483:5750`), firmware `MLPH-EV1.03`, serial
  `ZAC009-SIMULATOR`, mode `unknown` (`mode: null`), fixture hashes/provenance,
  `export mode 2` capture metadata clarified, proof flags false.
- Overview: G0/G1/G2 summary (mode byte UNKNOWN, proof flags false),
  H1–H10 cards with output/PEQ summary/crossover/routing/unknown records,
  evidence chip legend, local label/role inputs in `localStorage` only
  (“not device data and never written to the device”), empty/partial states.
- Diagnostics: service/session health, evidence vocabulary, unsupported list,
  read-only channel inspector (`H1..H10`) with raw block/record hex, decoded
  fields, unknown read-only records.

## Tests and verification (Linux, 2026-12-27)

| Check | Command | Result |
|---|---|---|
| Frontend unit/contract/screen/math | `npm test -- --run` (in `apps/studio`) | 8 files, 57 tests passed |
| Frontend build + typecheck | `npm run build` | `tsc --noEmit` + Vite production build OK |
| Backend tests | `CARGO_TARGET_DIR=/tmp/zac-studio-target cargo test --offline` (in `apps/studio/src-tauri`) | 23 passed (1 unit, 13 service, 5 contract, 4 boundary) — unchanged by P3-04 |
| Backend lint | `cargo clippy --all-targets --offline -- -D warnings` | clean, no exceptions |
| Backend format | `cargo fmt --all -- --check` | clean |
| Desktop binary build | `CARGO_TARGET_DIR=/tmp/zac-studio-target npm run tauri -- build --debug --no-bundle` | built `/tmp/zac-studio-target/debug/zac-studio` |
| Runtime smoke / screenshots | built binary under `xvfb-run` + `xdotool` + `import` | see screenshots below |
| Layout DOM checks (mocked IPC preview) | Chromium headless + DevTools Protocol against `dist` with mock `__TAURI_INTERNALS__.invoke` serving contract goldens | no horizontal page overflow at 390×844 and 1280×900; see screenshots section |
| Root offline CI | `scripts/ci.sh` (repo root) | unchanged by this app |

Disk note: the host `/` volume is tight, so backend commands and the debug
binary use `CARGO_TARGET_DIR=/tmp/zac-studio-target` (tmpfs). On a normal
checkout the standard command writes `src-tauri/target/debug/zac-studio`.

### Runtime screenshots (built binary, Linux/Xvfb)

Existing scaffold/Overview captures remain under `screenshots/`:
`desktop-connection-full.png`, `mobile-connection.png`,
`desktop-overview.png`, `mobile-overview.png`,
`diagnostics-runtime.png`, `channel-read-runtime.png`.

P3-04 editor captures (built Tauri binary, simulator fixture data):

- `screenshots/desktop-peq.png`, `screenshots/mobile-peq.png`
- `screenshots/desktop-mixer.png`, `screenshots/mobile-mixer.png`
- `screenshots/desktop-crossover.png`, `screenshots/mobile-crossover.png`
- `screenshots/desktop-time-alignment.png`, `screenshots/mobile-time-alignment.png`

These are Linux WebKitGTK runtime captures showing read-only fixture data,
local-draft banners, evidence labels and responsive layout at desktop (1280px
wide) and narrow (390px wide) widths. Each capture is tall enough to include the
key controls (PEQ band detail/chart, Mixer matrix + lane editor, Crossover
frequency draft + disabled controls, Time Alignment decode + draft + calculator
results).

Mocked-IPC Chromium preview layout measurements (clearly labeled visual/layout
QA only, not runtime proof) for all four editor screens at 1280×900 and 390×844:
`pageHorizontalOverflow: false`, `clippedControls: 0`, 8/8 nav buttons inside
the viewport (`navClipped: 0`), draft banner present, no `LIVE` text; document
`scrollWidth` 1265 ≤ 1280 at desktop and 375 ≤ 390 at mobile (scrollbar
included). The real Tauri runtime was separately smoke-launched and captured for
the same screens. Windows/macOS runtime behavior and packaging are untested.

## Deviations / limitations

- The app lives outside the root Cargo workspace with its own lockfile and
  requires Rust 1.92+ for Tauri 2.13.0 (host tested with 1.100.1); root workspace
  MSRV/lockfile/CI are untouched.
- Default fixture lookup uses the compile-time repository path; a relocated
  binary must set `ZAC_STUDIO_FIXTURE_DIR` (or a future slice should bundle
  read-only fixtures). No absolute path is ever returned to the frontend.
- No Tauri bundle/installer is produced (`bundle.active = false`); no icon set
  beyond `icons/icon.png`, no signing, no store metadata.
- Only the four read-only commands exist. No draft persistence, presets, apply,
  restore, mode-change, save/flush, logging export, measurement, mobile or
  Bluetooth functionality exists.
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
  only in component memory and are lost on app reload/navigation reset.
- The simulator session is guarded by a mutex (fine for in-memory simulator);
  a real USB transport must add the ADR-0002 worker boundary first.
- On timeout/failure the simulator session latches faulted; this scaffold
  exposes no reopen/recovery command (app restart yields fresh state).

## Suggested next Phase 3 slices (not implemented here)

1. **P3-05 Presets + explicit apply:** versioned local preset format, preview
  compare, draft serialization of raw snapshots/typed fields, dry-run plans and
  confirmation bound to session/plan/predecessor, failure/timeout UI (`UNKNOWN`
  state) and restore as a separate flow — still simulator-only; keep write
  commands policy-gated and absent until reviewed.
2. **P3-06 Simulator E2E + visual QA + review:** automate screen flows against
  the simulator backend, extend layout checks to all new screens, independent
  review of draft/apply boundaries and evidence labels, and packaging spike.
3. **Sanitized diagnostic export:** path-free JSON of connection, diagnostics
  and overview/editor summaries with explicit evidence labels (no host paths or
  secrets).
4. **ADR-0002 worker boundary:** move the session behind a typed worker thread
  before any physical USB transport is introduced; keep no hardware path until
  H1/H2 approval.
5. **Packaging spike:** icon set, Linux `.deb`/AppImage build in a separate
  owner-approved slice; document untested Windows/macOS targets.
