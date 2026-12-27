# ADR-0003 — Evidence, safety and write semantics

- Status: Accepted (Phase 0)
- Date: 2026-12-27
- Owners: Core / safety / lead

## Context

Reverse-engineering evidence spans static firmware analysis, runtime bench
observations, offline emulation and inferred engineering encodings. A successful
USB ACK is not a physical validation, DSP readback or EEPROM persistence proof.
The owner's roadmap forbids treating this brief as authorization for hardware
mutation.

## Decision

### Evidence classification

Every behavior/field carries an evidence class and explicit scope:

- `VERIFIED_STATIC` — verified in firmware/dump/datasheet/code with cited
  address or artifact.
- `VERIFIED_RUNTIME` — observed on the physical device in a documented test.
- `OFFLINE_EMULATED` — reproduced by an offline emulator/harness; not physical
  proof.
- `INFERRED` — engineering inference from evidence (legacy docs may say
  `HYPOTHESIS`; the manifest/API maps `HYPOTHESIS` to `INFERRED`).
- `UNKNOWN` — insufficient evidence.

`SYNTHETIC` is an auxiliary fixture-source marker for generated test
stimuli/selftest data; it is not evidence that any device behavior was
observed and must never be promoted to a hardware evidence class. The fixture
manifest uses `OFFLINE_EMULATED` as a core evidence class and lists `SYNTHETIC`
separately under `evidence_class_vocabulary.auxiliary_markers`.

Track independent axes: transport, function/mapping, numeric encoding,
tested operating range, persistence and channel/band coverage. Never collapse
them into one "supported" boolean. Keep legacy confidence/metadata strings in
the Python reference intact and document any mapping.

### Write policy

- Default all mutation paths to **dry-run**. A write requires an explicit apply
  decision bound to session, device identity, target, plan and predecessor
  bytes.
- A write plan includes: target identity, mode, bank/block/record, current raw
  snapshot, desired changes, byte diff, expected readback and evidence/risk
  class. Show/read the plan before apply.
- Re-read the predecessor immediately before applying; reject stale plans and
  unknown device/firmware or unsafe concurrent actions.
- Unknown/reserved fields and records are read-only. Do not auto-flatten EQ,
  auto-change crossover, add limiter controls or scan flags.
- RMW preserves unknown/padding bits and unrelated fields; verify full affected
  record/block and reference data, not merely the ACK.
- After timeout/ambiguous send, state is `UNKNOWN` until explicit readback.
  Do not blind-retry or blind-rollback. Restore is a separate explicit
  operation with predecessor verification and per-record completion reporting.
- ACK, active RAM readback, measured audio effect and verified EEPROM
  persistence are distinct. Never report `persisted_verified=true` without
  evidence; historical baseline remains `persisted_verified=false`.
- No hardware operation in Phase 0/P1 offline work. Hardware gates H1/H2 are
  separate owner approvals; do not fabricate a confirmation phrase.

### Logging and presentation

Log connection, intent, timing, exact diffs, responses and uncertainty without
unnecessary personal paths/serials. UI must clearly distinguish read-only,
draft, pending, acknowledged, verified, failed and unknown states, and label
simulated/modeled results as such.

## Consequences

- Every typed operation can carry evidence metadata and tested-range warnings.
- The core API can be exercised safely against mock/simulator transports.
- Some tempting shortcuts (single boolean "writable", silent retries, treating
  ACK as success) are prohibited even if convenient.
