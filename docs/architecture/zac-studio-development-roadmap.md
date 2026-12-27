# ZAC Studio — Master Development Roadmap & Team Execution Brief

**Owner:** Xuan Dien
**Executor:** Hermes Agent + development team
**Target:** ZULEX ALFINE / CARDA ZAC-009, firmware MLPH-EV1.03
**Status:** implementation brief; not an authorization for hardware mutation
**Language:** Rust core, TypeScript/React UI, Tauri 2 application shell
**Repository:** https://github.com/xdien/zac009-reverse-engineering
**Date:** 2026-12-27 (Asia/Ho_Chi_Minh)

---

## 0. Mission and execution mandate

Build an original, maintainable, production-quality DSP tuning application for the reverse-engineered ZAC-009. Preserve the existing Python SDK, reverse-engineering evidence, firmware emulator and hardware safety discipline. Deliver a usable desktop application first; keep the architecture ready for mobile and future Bluetooth control without rewriting the domain logic.

Hermes is the technical lead, coordinator and integration owner. Use the available dev team for independent workstreams, not merely suggestions. Execute the roadmap proactively: inspect, plan, assign, implement, test, review, integrate, document and move to the next unblocked phase. Do not wait for the owner to authorize routine offline tasks individually. When a hardware-dependent gate is blocked, continue independent software work in simulator/mock mode and report the specific operator action required.

**Do not treat this brief as permission to execute hardware writes, flash, reset/power-cycle, debug attach, serial injection, modify a live device, publish packages or bypass repository permissions.** Any such operation requires the owner's explicit approval for its actual scope. Never manufacture a confirmation phrase or circumvent policy. Review and local commits are authorized for this project; push only when the current interaction and repository policy permit it. Do not force-push or delete existing branches.

Prefer a working thin vertical slice over elaborate abstractions. All design names in this brief are proposed; revise them with documented reasoning if existing project architecture warrants it.

## 1. Baseline and evidence contract

### 1.1 Existing project assets

Before coding:
- Fetch or inspect the current authorized repository state, not a stale commit. Verify clean worktree, HEAD and upstream; do not overwrite user edits. If network access is unavailable, record it and work from the authorized local copy.
- Read project instructions, existing Python SDK, field evidence matrix, protocols, EEPROM maps, runtime tests, backup/restore procedures and mutation safety policy.
- Preserve Python SDK behavior as the reference and keep original evidence files intact.
- Preserve the Unicorn STM32 offline emulator and its tests. It executes a limited MCU path, not the DSP itself, and cannot validate audio response.
- Known historical baseline: 308 tests passing with optional dependencies changing skip counts; re-run and record the actual current baseline instead of asserting this is still current.
- Check whether earlier local commits were pushed. Do not cherry-pick or rewrite automatically when histories diverge.
- Create a requirements/evidence inventory and machine-readable fixture manifest with provenance, firmware, mode, block, record, raw values, test IDs, limitations and hashes.

### 1.2 Device facts to verify against repo

| Area | Working knowledge | Boundary |
|---|---|---|
| USB | HID VID/PID 0483:5750, 64-byte report, firmware MLPH-EV1.03 | Verify actual report-ID, framing, checksum and command sequencing against Python and captures. |
| Bank04 | 10 logical blocks; stride 0x128; 8-byte records; H1/block0, H3/block2 | Do not expose out-of-bounds block 10 or unverified reserved records. |
| Output r31 | byte0 enable mapping; byte1 polarity 0/1; bytes2–3 gain; bytes4–5 time delay | Gain and delay numeric mappings have scope and calibration limits; preserve bytes6–7. |
| Delay | approximately raw/48000 seconds | H3 tested at 0,5,10,20; exact internal fs and max unverified. |
| PEQ | 31 candidate records 0..30 per output; +0..1 frequency, +2..3 gain, +4..5 bandwidth, +6..7 unknown | TEST-010/012/013 verify effects on H3 r17, not all bands/outputs. |
| PEQ encoding | freq raw Hz; gain (raw−600)/10 dB; bandwidth raw/100+0.05 octave | Numeric encoding inferred from evidence; do not claim absolute calibration, complete ranges or signedness beyond verified codecs. |
| Crossover | r32, HPF/LPF frequency functionality tested in existing records | Reuse verified mapping; slope/type or bypass only if evidence supports it. |
| Routing | r33 lane values 0x00/0x64 observed; mode 0x04 used in current bench | Do not assume all input modes have the same routing; inspect mapping. |
| Unknown fields | r31[6], r34/r35 semantics on ZAC (DCP680 labels do not establish ZAC semantics) | Limiter and EQ bypass NOT in initial hardware-write scope. |
| MCU forwarding | Generic group-4 forwarding for r17/r31/r35, static and limited offline emulation; USB ACK independent of DSP response | Not physical wire-level proof; readback is not proof of DSP application or EEPROM durability. |

Reference the actual repo for authoritative exact details. If this table conflicts with stronger current evidence, correct the roadmap via an ADR/evidence note instead of assuming the table is correct. Maintain separate classifications for transport, function, numerical mapping, tested operating values, persistence and channel coverage.

### 1.3 Explicit exclusions from initial release

- Limiter/compressor control, unknown flags, unconfirmed DSP bypass, DSP firmware acquisition, flashing, custom firmware and blind probing.
- Bluetooth control discovery is separate and optional; Bluetooth audio alone is not a control interface.
- No claiming all 310 bands, all output channels, full raw ranges or all input modes are verified.
- No automatically flattening 31-band EQ or changing crossover when connecting.
- No cloud backend, user account or required internet connection for core tuning. Local-first.

## 2. Architecture and contracts

### 2.1 Cargo workspace (proposed)

```text
zac009-reverse-engineering/
  crates/
    zac009-protocol/       # binary codecs, typed fields, fixtures
    zac009-transport/      # transport traits, errors, shared abstractions
    zac009-core/           # client/session, operations, safety, presets
    zac009-usb/            # desktop HID adapter
    zac009-simulator/      # deterministic stateful mock device
    zac009-analysis/       # DSP response, measurement processing, Auto EQ
    zac009-cli/            # headless usage and diagnostic commands
  apps/zac009-studio/
    src/                   # React, TypeScript, responsive UI
    src-tauri/             # shell, commands, application state
  python-zac009/           # existing reference; retain
  docs/
    architecture/
    evidence/
    user-guide/
  fixtures/
    protocol/
    snapshots/
    measurements/
```

Adjust to existing repo conventions. Do not create empty crates solely for future modules. Bluetooth adapters can be added later without changing the core domain model.

### 2.2 Layer boundaries

- **Protocol:** no HID, Tauri, GUI, filesystem side effects. Pure frame and byte codecs; parse strict length, checksums, endianness, bounds and unknown enums. Report structured errors, never panic on untrusted input.
- **Transport:** typed device identity, capabilities, connection lifecycle, sending/receiving bounded byte messages with deadlines, cancellation and disconnect semantics. Normalize HID report IDs and fragmentation at the correct boundary. Future byte transports may use a different wire codec; never assume BLE/SPP is USB HID tunneled unchanged.
- **Core:** one session per physical device; serialize transactions, match response context, expose typed operations and write plans; RMW, safety policies, exact readback and local backup/restore. Pure conversion utilities separate from transport.
- **Analysis:** independent of real hardware and UI. Return numerical arrays, filter coefficients/response, optimizer results and diagnostics.
- **App:** state management, presentation and user intent; no raw protocol generation in frontend. Use a Tauri command/event bridge exposing narrow typed DTOs. Native Android/iOS transport implementations can integrate through a plugin/FFI adapter later.
- **Python reference:** fixture generator and differential test oracle, not a Python runtime dependency for ordinary desktop app distribution.
- **Simulator:** a pure Rust, stateful mock device for app development; this is distinct from the existing Unicorn emulator. Do not falsely label simulated audio response as device measurement.

Document crate dependency graph and avoid cycles. Keep public API usable separately from UI. Choose an async/session strategy (dedicated I/O worker or async transport abstraction) that handles blocking HID calls without blocking the GUI. Record decision in ADR.

### 2.3 Safety and state semantics (non-negotiable)

- Default all hardware mutation routes to dry-run; explicit apply required. On first connect, read only. Verify VID/PID, serial/descriptor where available, firmware, mode and profile. Unknown device/firmware => read-only.
- Write plan: target identity, mode, preset/bank/block/record, current raw snapshot, desired changes, byte diff, expected readback and risk/evidence class. Show plan before apply.
- Maintain distinct **verified hardware values**, **inferred engineering encoding**, **transport representable range** and **operator-approved experimental range**. Do not treat u16 max, static UI range, arbitrary slider range or successful ACK as safe DSP operating range.
- Writes require an explicit confirmation bound to session, plan and current predecessor bytes. Re-read precondition immediately before write. Reject stale plans and unsafe concurrent actions.
- RMW must preserve unknown/padding bits, unrelated fields and records. Verify full affected record/block and appropriate reference data, not merely ACK.
- On timeout after a possible write, state is UNKNOWN until explicit readback; no blind retry and no blind rollback. Never claim a failed/ambiguous operation was successful.
- Restore is a separate explicit operation. Verify target and predecessor before applying a restore plan. Multi-record changes report each confirmed operation, partial completion and pending records; no false atomicity.
- ACK, active RAM readback, evidence of audio effect and verified EEPROM persistence are distinct states. Avoid implicit EEPROM flush, power cycling or hardware testing.
- Apply frontend debounce/coalescing in preview only; no write on every slider movement. During initial release use explicit Apply. Later live tuning, if approved, needs bounded queue, rate limits and safeguards against stale writes.
- Unknown features: display raw data read-only; no toggles guessing meanings.
- Log connection, command intent, timing, exact diffs, responses, verification, and known uncertainty. Redact unnecessary personal paths/serial in shared logs; allow local diagnostic export.

## 3. Team structure and autonomy

Hermes lead owns phase gates, integration and final reporting. Suggested independent roles (adapt to available team):

| Role | Ownership |
|---|---|
| Architecture / protocol engineer | Rust workspace, codecs, frame fixtures and ADRs |
| Core / safety engineer | Session, typed operations, evidence policy, backup/restore |
| Transport engineer | HID adapter, platform packaging concerns, I/O tests |
| DSP engineer | Response calculations, offline analysis, later Auto EQ/TA |
| Frontend engineer | Design system, UI, simulator-backed UX, mobile layout |
| QA / independent reviewer | Differential tests, error injection, safety review, UI and release checks |

Execution:
1. Lead creates issue/task IDs, expected inputs/outputs, acceptance criteria, dependencies and ownership.
2. Isolate parallel code in separate branches/worktrees where available. One integration owner merges compatible changes; never have multiple agents mutate a shared physical device or same files simultaneously.
3. Assign QA to review an implementation they did not author; resolve blocking findings before integration.
4. Run focused tests in each branch, full regression at integration, and distinguish test failures from environment limitations. Do not invent test results.
5. Publish a compact phase report: summary, commits, test counts/skip reasons, artifacts, open risks, next steps and hardware approval requests (if any).
6. Routine offline work may proceed autonomously across phases. If a required gate needs hardware, credentials, payments or owner preference, pause that operation only; continue other safe work in parallel.
7. Preserve source history, don't silently modify historical evidence, don't mix unrelated refactors into migration. Keep task ledger and checkpoint after each phase. Do not push when policy prohibits it.

## 4. Phase 0 — Repository audit, plan and foundations

**Goal:** know current behavior and establish reliable working ground.

Tasks:
- Run Python baseline tests and emulator tests with optional dependencies as feasible; preserve output and environment/toolchain details.
- Establish Rust toolchain/MSRV, reproducible lockfiles, license review, dependency policy, workspace skeleton, fmt/clippy/test commands. Prefer stable Rust; avoid unnecessary native dependencies.
- Create architecture ADRs: transport contract, session concurrency, evidence/safety model, human confirmation, fixture versioning and app platform choice.
- Inventory all supported Python operations and map them to Rust migration status. Explicitly document excluded features and unresolved blockers.
- Generate sanitized fixtures from actual existing captures and approved snapshots with exact provenance. Do not fabricate observed bytes.
- Define MVP boundaries and task backlog. Set up CI workflow or local equivalent subject to repository policy; no package publish.

**Exit gate P0:** audit report, task ownership, workspace compiles, Python baseline preserved, fixture manifest checked, reviewer accepts architecture and safety model. If existing baseline fails, document and isolate failure; do not erase tests to get green.

## 5. Phase 1 — Rust protocol and typed DSP core SDK

**Goal:** offline parity with the existing Python SDK.

Parallel tracks:
- **1A Protocol:** exact HID framing, validation, ACK/error parsing, request codecs, record sizes, checksum; strict bounds. Golden vectors including r17/r31/r33 and firmware/global reads.
- **1B Field codecs:** typed channels and records, endian helpers, PEQ raw vs engineering units, output gain, polarity, time alignment, crossover frequency, routing, globals and evidence metadata. Preserve unknown fields; expose raw values with uncertainty metadata. Conversion rounding must match agreed Python semantics; prove boundary behavior.
- **1C Session:** connection lifecycle, serialized request/response, deadline, ACK matching, readback, stale response handling, errors, immutable snapshots.
- **1D Safety / preset:** dry-run, transport-level mutability gate, write plans, RMW, snapshot/export schema, restore/partial recovery.
- **1E QA:** byte-for-byte differential checks with Python fixtures; malformed/short frames, checksum corruption, invalid record/block, invalid floats/NaN/inf, unknown feature values, property/fuzz tests where useful.

Expected API design (illustrative, not literal signatures):
```rust
let snapshot = client.read_channel(ChannelId::H3)?;
let plan = client.plan_update(ChannelId::H3, update)?;
let result = client.apply(plan, explicit_confirmation)?;
```
Keep measurement functions and presentation independent of hardware I/O. Add roundtrip tests for every known field, verified examples for all implemented operations, and rejection tests for out-of-range input.

**Exit gate P1:** cargo fmt, clippy and test pass; protocol fixtures match reference bytes; every supported mutation tested via mock transport plus safety negative cases; no new hardware writes; evidence matrix includes exact implementation coverage. Independent review of risk controls.

## 6. Phase 2 — USB HID, CLI and device simulator

**Goal:** a usable headless application and a realistic no-device environment for UI.

### USB adapter
- Use a desktop HID library (hidapi candidate). Verify actual VID/PID/interface, OS permissions, report size and report-ID conventions against reference and official documentation; avoid wide device permission changes.
- Device enumeration, connect/disconnect, structured timeout and I/O errors. Keep a single I/O owner.
- No auto write, reset, save, mode selection or probing on enumeration.

### CLI
Suggested commands (adapt names): devices, info, read-channel, snapshot, diff, validate-preset, plan, simulator, diagnostics, explicitly approved apply/restore. JSON output and stable exit codes suitable for Hermes automation. CLI should work with the mock transport without requiring hardware or driver permissions.

### Stateful simulator
- Model known command responses, global settings, bank/block/record store and dirty state. Use evidence-backed fixtures, not invented hardware semantics.
- Support canned failures: wrong ACK, timeout-before/after-send, mismatch, disconnect, stale context, partial writes. Test UI/core behavior.
- Model predicted PEQ curves via analysis library, labeled nominal, independent of measured values.
- Provide demo snapshot and scripted interactions. Explicit simulator/real-device discriminator to prevent accidental physical I/O.
- Keep the Unicorn harness in Python for independent verification of MCU forwarding.

**Exit gate P2-offline:** CLI and simulator complete read/plan/apply/readback/restore roundtrips; verified no auto physical I/O; tests cover missed ACK and partial errors; instructions for Windows/macOS/Linux.

**Hardware gate H1 (optional until owner is ready):** obtain explicit approval for connection and read-only comparison of Rust vs Python on real hardware. No parameter mutation. Report differences; if blocked, continue development against simulator.

**Hardware gate H2:** separate per-operation approvals for minimal writes within verified scope, with known snapshots, predecessor check, independent readback and restore. Use oscilloscope/operator observation when testing physical effects. Do not perform automatically. Only afterwards label tested paths as hardware validated.

## 7. Phase 3 — ZAC Studio desktop application

**Goal:** local-first Tauri 2 + React/TypeScript application usable in simulator mode and, after relevant gates, real USB mode.

### Technology
- Tauri 2, React + TypeScript, Vite suggested for static frontend. Avoid requiring Next.js SSR/server runtime for a local desktop app.
- Verify current platform/toolchain/plugin support against official docs before locking dependencies.
- Use an original, visually distinct interface suitable for professional audio tuning; do not clone DCP680 or any other commercial DSP UI.
- Tauri commands return typed results; generate or validate TypeScript DTO schemas to avoid drift. No arbitrary shell or unrestricted raw command bridge exposed to frontend.
- Responsive single frontend, use adaptive layouts for mouse/keyboard/touch; chart library or canvas/SVG as appropriate, editable/accessible input controls.

### Feature slices
1. Connection screen: clear Offline Demo / USB / future transport state, device info, identity/mode and read-only status. Simulated results labeled.
2. Overview: H1–H10, names/roles as user-defined metadata, gain, mute/enable evidence, polarity and delay; show unknown vs unsupported accurately.
3. Mixer: routing matrix, current and proposed values, verified lane modes. No changing other channels implicitly.
4. PEQ editor: per-output 31-slot representation where known, log frequency axis, individual band and summed modeled curve, numeric controls, frequency/gain/bandwidth octave, Q display derived from selected model. Unknown/padding values preserved. Evidence/calibration status and validated range visible. Don't treat modeled curve as measured curve.
5. Crossover: HPF/LPF known frequencies, supported fields only; type/slope controls disabled if not decoded. Display predicted response only where model is documented.
6. Time alignment: per-output distance/manual raw or time as supported. Proposed delay = (max distance−speaker distance)/speed of sound; choose farthest as reference, user-configurable temperature/reference, unit rounding. Do not clamp silent overflow; show out-of-policy values and refuse apply.
7. Presets: local save/load/compare; versioned portable format, raw snapshot plus typed fields, device firmware/mode identity, atomic file writes, no secrets. Opening preset is preview; explicit Apply and verified restore.
8. Diagnostics: raw frames, ACK/readback distinction, logs, error details, evidence status, export sanitized diagnostic bundle.
9. Offline demo: meaningful interactions for all screens using mock state, no hardware attached. Independently simulate intended filter response.

### UX requirements
- Device status and unsaved/draft/apply/verified/unknown state always obvious. On disconnect, freeze write actions and preserve explicit draft; never auto-apply draft on reconnect.
- Numeric editing and keyboard navigation, touch-friendly controls, log-frequency charts, units, undo for local drafts. Explain unsupported capabilities; avoid filler UI.
- Explicit before/after preview, per-record diff where relevant, warning for experimental/unverified values, confirmation and completion report.
- Accessibility: readable text and contrast, labels, focus outlines, avoid relying only on color.
- Handle narrow mobile layouts now; do not enable Bluetooth prematurely.
- Package demo build on available desktop OS; document untested packaging targets.

**Exit gate P3:** working demo app with each MVP screen; end-to-end simulator tests; visual QA at desktop and mobile widths; no clipping/overflow; safe apply path and failure UI tested; build artifacts/demo instructions; independent review. Hardware-tested build status requires H1/H2 separately.

## 8. Phase 4 — Measurement engine, Auto EQ and Auto Time Alignment

**Goal:** useful offline and live-assisted measurement, not magic one-click hardware writes.

### 4A Analysis foundation
- Implement numerical PEQ response matching documented RBJ model and Python oracle, frequency-grid handling, cascade, unit conversions, sample rate parameter, numerical stability near Nyquist. Model is nominal; no claim DSP exact internal fs.
- Implement FFT/windowing and transfer-response tools, import WAV/measurement CSV with sample rate and units. Add synthetic calibration fixtures, known filter responses and edge cases. Avoid conflating raw phone microphone readings with calibrated SPL.
- Measurement acquisition interface separated from analysis. Desktop audio capture library candidate such as cpal (validate platform/device support before selection); native mobile capture adapter later. Allow imported measurement first.

### 4B Auto EQ
- Use controlled measurement signal (e.g. original log sweep or test noise), reference/calibration and measurement position. Keep output levels safe; do not automatically start playback or expose high test volumes. Plan live measurements with owner.
- Account for mic calibration, noise floor, clipping, smoothing, repeatability and invalid measurement flags. Support multiple measurement positions and documented averaging strategy.
- Target curve editable; optimize per-channel PEQ with constrained frequency/gain/bandwidth, prefer cuts, limit boosts and narrow notches; do not try to fill deep acoustic cancellations or exceed headroom/speaker capabilities.
- For optimizer: use deterministic objective over weighted log-frequency grid, regularization, bounded search/iterations, filter-count limit; compare baseline vs proposed modeled response. Include residual, uncertainty, headroom budget and reasons for rejected bands. Do not promise flat response.
- Export proposal only; require explicit user review, validated ranges and hardware gate before applying. Verify measured before/after, with rollback plan. No automatic application of unsupported values.

### 4C Auto Time Alignment
- Manual distance calculator first.
- For acoustic measurement use repeatable isolated per-channel test signal, common time reference, calibrated path latency or reference channel, impulse correlation with confidence/peak ambiguity. Guard Bluetooth/OS latency and sequential drift; if reference unreliable, refuse automated delay estimation.
- Delay nearby speakers to match farthest arrival; do not imply absolute accuracy with arbitrary microphone positions or reflectivity. Separate electronic delay vs acoustic arrival vs crossover-related group delay.
- Allow user to inspect impulse response, detected peak, relative arrival and proposed raw. Confirm policy/range before any hardware writes.

### 4D Hardware characterization (parallel, operator gated)
- Time delay range: H3 raw0/5/10/20 tested. Plan increasing candidate values (e.g. 48, 96, 144, 240 only after static/safety review), each separate reversible test; use burst and correct timebase, no blind jumps or treating these as verified.
- PEQ: test additional bands and outputs, positive/negative gain where headroom allows, band spacing, bandwidth and frequency ranges, cross-channel isolation. Avoid high boosts and clipping; calibrate repeatability. Crossover: expand only supported fields; no unknown slope scan.
- Routing and mute/enable safety: verify exact mapping and preserve speaker protection.
- Each test has exact baseline/SHA, expected behavior, single-variable A/B/A, explicit write/restore confirmation and operator measurement. Log raw observations separately from predictions.
- No work on limiter/unknown bypass unless a new approved research task opens.

**Exit gate P4:** offline analysis/optimization regression passes; reproducible synthetic examples; import measurements, preview proposal and export from UI; live device measurement integration documented separately and only enabled when validated. Hardware test outcomes update evidence and safe ranges; no unsupported auto-write.

## 9. Phase 5 — Mobile readiness and Bluetooth control (conditional)

**Goal:** reuse Rust domain logic and React UI on Android/iOS; add actual wireless transport only if discovered.

### 5A Mobile offline readiness
- Audit Tauri 2 build requirements and supported plugins, Rust target toolchains, native permissions and app lifecycle. Build Android simulator/demo when toolchain available; iOS when macOS/Xcode and signing setup available. Do not promise untested device/platform builds.
- Adapt charts and routing matrix for touch, scrolling and small screens; maintain simulator UX.
- Account for background/foreground, suspend/resume, disconnect, permission denial and pending operations. No replay of stale writes.
- Investigate Android USB host/OTG as optional bridge, with platform permission and native adapter. Do not assume desktop hidapi works identically on phones.

### 5B Bluetooth discovery — separate read-only research gate
- Existing ATS2825 advertises audio name "dsp play"; this proves Bluetooth audio only.
- Determine if BLE GATT, Bluetooth Classic SPP or other vendor control protocol exists. Collect public documentation and authorized passive/read-only service discovery; no blind writes, pairing manipulation or firmware modification.
- If possible, map control message framing, MTU, fragmentation, responses, latency, authentication, connection roles and read/write permissions. Compare with USB protocol, do not assume raw HID frames can be forwarded.
- Assess Android and iOS API/access limitations for the actual profile, not generic Bluetooth support. If no control service is found, report blocker and stop rather than building a nonfunctional adapter.
- Implement per-platform native adapter in Kotlin/Swift or appropriate Rust library behind transport/codec contract, based on discovered profile. Keep platform permissions narrowly scoped.
- Test mock, then authorized read-only connection, then individually approved hardware writes. Verify disconnect recovery, response ordering, duplicate suppression and coexistence with Bluetooth audio.

**Exit gate P5:** mobile simulator/demo works on actually tested targets; real Bluetooth integration only when protocol and validation gates pass; report unsupported platforms/profile restrictions honestly. No store publication by default.

## 10. Phase 6 — Stabilization, distribution and ongoing maintenance

- CI matrix for supported OS, deterministic fixture tests, full Python/Rust regressions, UI tests, docs and build checks. Keep optional hardware tests excluded from normal CI.
- Version SDK/app; changelog, migration strategy, dependency lockfiles, licenses/SBOM as appropriate. No signing secrets in repo.
- Package local-first desktop releases for tested platforms; user manual, troubleshooting, backup/restore, Linux permissions, simulator demo and explicit evidence limitations.
- Test fresh install and updates without losing local presets. Default no telemetry; opt-in if separately requested.
- Maintainer guide for adding new firmware profiles, transports, verified fields and expanding evidence ranges. Keep unknown records read-only.
- Release report with supported/untested OS, actual test counts, known flaws, safety limitations, artifacts and reproduction instructions. Do not publish installers, push tags or deploy without authorized release approval.

**Exit gate P6:** reproducible release candidate, review sign-off, install/smoke tests on available environments, backward-compatible preset migration and no unresolved critical safety defects.

## 11. Acceptance matrix and implementation priorities

| Item | First deliverable | Done when |
|---|---|---|
| Protocol codecs | P1 | Golden captured/reference vectors match exactly. |
| Safety layer | P1 | Mutation defaults dry-run, precondition/readback enforced, failure cases tested. |
| SDK API | P1 | Supported fields typed, unknown bytes preserved, evidence visible. |
| CLI/simulator | P2 | Complete offline workflow, fault injection and recovery. |
| USB | P2 + H1/H2 | Real device access verified within approved scope. |
| Desktop UI | P3 | End-to-end simulated tuning and preset workflows; no unintended writes. |
| Auto EQ / TA | P4 | Reproducible offline proposals and transparent measurement validation. |
| Mobile/Bluetooth | P5 | Offline mobile UX; real wireless functionality only with discovered protocol and approved validation. |
| Release | P6 | Tested installable artifact, documented limitations and maintainer handoff. |

Suggested priority: P0→P1→P2; frontend design and offline analysis may begin in parallel once contracts are stable. Do not block P3 demo on hardware availability or Bluetooth research. P4 live measurement and H2 hardware scope wait for operator when necessary. Limiter is deliberately deferred, not a blocker.

## 12. Progress reporting template

At every phase gate provide:
- Phase/task IDs, status (DONE / IN_PROGRESS / BLOCKED / NOT_STARTED), owners and actual commits.
- Implemented changes and key decisions with ADR/evidence links.
- Tests run, counts, failures, skip reasons, exact reproduction steps.
- Independent review verdict and resolved/unresolved findings.
- Artifact locations and demo instructions.
- Hardware operations: NONE unless specifically approved; if any, exact authorization and evidence. State whether restore and persistence were verified.
- Open risks, platform limitations and what remains inferred.
- Next autonomous tasks and the smallest required operator decision, if blocked.

## 13. Start now — first mission for Hermes

Begin P0 immediately, make a task board and assign available dev agents. Read current repo and confirm the migration baseline. Prepare architecture ADRs, fixture manifest and worktree/integration strategy. Then proceed with P1 implementation using parallel tracks and independent review. Continue P2/P3 offline where dependencies permit. Keep Python unchanged except justified non-destructive fixture/documentation work, and preserve historical tests.

Owner should not have to tell the team to run tests or review every routine code change. Escalate only real blockers/decisions: hardware access or mutations, permissions, costs, conflicting repository state, publication, security-sensitive operations, or scope-changing product decisions.

**Final success:** an original ZAC Studio application with reusable Rust SDK, reliable USB control under evidence-based gates, offline simulator, usable cross-platform tuning UI, transparent diagnostics and a credible path to Auto EQ and mobile control — without requiring discovery of Limiter or replacement of the ZAC-009 hardware.
