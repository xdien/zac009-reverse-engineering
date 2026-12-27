# ZAC Studio — Phase 1 Independent Re-Review (P1-05 / P1-06)

- **Reviewed commit:** `3b0e134772992a6b8667317a5507cbd31f1902d8`
  (`fix(core): enforce Phase 1 review safety gates and coverage`; cherry-pick
  of remediation commit `e2874e5`)
- **Review branch:** `feat/zac-studio-p1-review-r2` (base `3b0e134`)
- **Review date:** 2026-12-27
- **Scope:** re-review of the integrated Phase 1 at `3b0e134` against roadmap
  §2.2/§2.3 and §5 Phase 1 (1A–1E + exit gate), including remediation of
  prior review findings B1/H1/H2/M1/M2/L1–L4 recorded in
  `docs/architecture/phase-1-review.md`, and the new
  `docs/architecture/phase-1-coverage.md`.
- **Mode:** offline only. No hardware/HID/USB/UART, network, firmware/EEPROM
  write, Python SDK change, push or history rewrite was performed. Temporary
  probe logs live in untracked/ignored `.scratch/` and are not committed.

## Verdict: PASS

Every prior Blocking/High/Medium finding (B1, H1, H2, M1, M2) is resolved with
implementation, structured errors, and test evidence. Coverage/documentation
items L2–L4 are resolved; L1 is reported below with actual test counts and
task-board comparison as requested. No blocking, high, or medium residual
findings were found; three Low, non-blocking documentation/test-coverage
residuals are listed below. The **Phase 1 offline exit gate is accepted**.

**Phase 2 offline work may start.** Hardware gates H1 (read-only real-device
comparison) and H2 (minimal approved writes/readback/restore) remain
**unauthorized / not requested / not performed**.

---

## Resolved / unresolved summary

| Finding | Status | Key evidence |
|---|---|---|
| **B1** PEQ `r00..r30` / `r31` value policy | **Resolved** | `crates/zac009-core/src/safety.rs:300-454` (PEQ `317-361`, `r31` `362-413`, pads `318-327`/`363-372`); applied in `build_record_plan` (`session.rs:997`) and defensively re-validated in `apply_inner` before any I/O (`session.rs:1439-1452`); all plan paths use the shared gate; tests `tests/remediation.rs:86-431`, `src/session.rs:1659-1727` |
| **H1** `ConnectionState::Ready` mutability gate | **Resolved** | `session.rs:918-945` (`assert_can_plan` `940-943`), called by all plan/confirm paths; `apply_inner` checks at `1396-1404` and re-checks immediately before `A1` send at `1482-1493`; reads/recovery only reject `Disconnected` (`592-610`, `806-808`); tests `tests/remediation.rs:433-603` |
| **H2** Recovery wrong-block rejection | **Resolved** | `session.rs:780-851`: mismatch rejected before I/O at `809-819` with `SessionError::RecoveryBlockMismatch` (`199-205`, display `251-258`), state retained; only matching-block valid reply clears (`830-833`); tests `tests/remediation.rs:605-665`, `1028-1042` |
| **M1** Device identity policy / TOCTOU | **Resolved** | Expected VID/PID `0483:5750` (`session.rs:40-43`, `SessionConfig` `92-158`); unknown/mismatched forced read-only at `open` (`426-463`); identity re-checked before plan/confirm/apply (`472-490`, `925-929`, `1381-1385`) and immediately before `A1` send (`1494-1498`); firmware exact `MLPH-EV1.03` (`protocol/src/response.rs:319-325`, `session.rs:663-685`); tests `tests/remediation.rs:667-814` |
| **M2** Stepwise restore / partial reporting | **Resolved** | `plan_next_restore_block` re-reads live block per call (`session.rs:1228-1282`, read `1256`), `restore_block_status` per-record pending/matching (`1174-1226`), `plan_restore_block` documented preview-only (`1112-1129`); tests multi-record success (`tests/remediation.rs:854-921`), preview staleness (`923-967`), partial failure/unknown/recovery (`969-1050`) |
| **L1** Rust test counts / task-board | **Resolved for review reporting; ledger update pending (Low-1)** | Actual: **109** tests = core **84**, protocol **24**, transport **1** (detail below). Task-board historical counts/status still stale; not edited per instruction |
| **L2** Binary snapshot scope document | **Resolved** | `src/snapshot.rs:1-7` documents binary format and deferred portable JSON/typed export; `docs/architecture/phase-1-coverage.md:32` records "Implemented (binary P1) / Deferred (portable)"; mode always `None` (`session.rs:872`, `911`, docs `793-815`, `879`) |
| **L3** `ChannelId` / lanes / coverage matrix | **Resolved** | `src/channel.rs:1-167` (`ChannelId::new` `41-50`, parse `62-85`, `block_index` `95-97`, `normalize_lanes` `141-167`), exported `lib.rs:37`; tests `tests/channel.rs:1-93`; `docs/architecture/phase-1-coverage.md` added; `docs/architecture/README.md` updated from Phase 0 |
| **L4** r17 host-frame fixture/golden test | **Resolved** | `fixtures/manifest.json:1899` entry `test012.r17_block2.w1_tx_frame` (provenance TEST-012 W1 / TEST-010 prep §6.1 NEG6); golden test `crates/zac009-protocol/tests/requests_responses.rs:309-364`; checksum/payload verified against Python reference; existing manifest entries/bytes unchanged (`git diff 317d57a..HEAD -- fixtures/` = 24 insertions in `manifest.json` only) |

---

## Detailed re-review verification

### B1 — PEQ `r00..r30` and `r31` value policy (Blocking, prior)

- **Policy gate in one pure validator:** `validate_record_mutation`
  (`crates/zac009-core/src/safety.rs:300-454`) enforces, for proposed bytes:
  - PEQ `0..=30` (`317-361`): changed bytes `>= 6` rejected as
    `UnsupportedByteMutation` (`318-327`); frequency (LE `u16`, bytes 0..1) in
    `20..=20000` (`328-339`); gain raw bytes 2..3 in `0..=1200` (`340-349`);
    bandwidth bytes 4..5 in `0..=1000` (`350-359`). Uses the same constants as
    the typed codecs (`fields/peq.rs:90-110`). Out-of-range values return
    structured `MutationError::NumericValueOutOfRange` (`171-182`), never clamp.
  - `r31` (`362-413`): bytes `>= 6` preserved (`363-372`); enable byte 0 in
    `{0,1}` (`373-381`); polarity byte 1 in `{0,1}` (`382-390`); gain raw bytes
    2..3 in verified window `480..=600` (`391-402`);
    `fields/output.rs:36-38`; time bytes 4..5 in H3-tested `{0,5,10,20}`
    (`403-411`, `fields/time_alignment.rs:56`). Structured
    `DiscreteValueNotAllowed` (`183-193`).
  - Existing `r32` (`414-443`) and `r33` (`444-451`) gates unchanged;
    `r34..r36` rejected by `UNKNOWN_RECORD_IDS` (`308-310`).
- **Enforced on every plan/restore path:** `build_record_plan`
  (`session.rs:971-1011`) calls `validate_record_mutation` at `997`; it is the
  single funnel used by `plan_record_write` (`1022-1041`),
  `plan_record_write_from_snapshot` (`1052-1067`), `plan_restore_record`
  (`1081-1110`), `plan_restore_block` (`1130-1172`), and
  `plan_next_restore_block` (`1244-1282`).
- **Enforced again on apply:** `apply_inner` re-runs
  `validate_record_mutation(plan.record(), plan.predecessor_record(),
  plan.proposed_record())` at `session.rs:1439-1452` before precondition read
  and before any send.
- **Tests:**
  - `tests/remediation.rs:86-285` rejects all out-of-policy PEQ freq/gain/Q
    (`19`, `20_001`, `0`, `0xFFFF`, `1201`, `1001`), r31 enable/polarity
    (`2`, `0xFF`), gain (`479`, `601`, `0xFFFF`), time (`1`, `21`, `0xFFFF`),
    and pad-byte changes (`6`, `7`) across `plan_record_write`,
    `plan_record_write_from_snapshot`, `plan_restore_record`,
    `plan_restore_block`, and `plan_next_restore_block`; asserts zero `A1`
    write frames and only the single `A2` live read for the stepwise path.
  - `tests/remediation.rs:287-431` accepts boundary positives (freq `20` /
    `20_000`, gain `0` / `1200`, bandwidth `0` / `1000`; r31 enable/polarity
    combinations, gain `480`/`600`, time `0`/`5`/`10`/`20`) across all paths,
    checks bytes 6..7 and all unrelated block bytes are preserved, and applies
    a PEQ boundary plan through the mock transport with
    `ack_received=true, readback_matches=true`, exact proposed payload and
    unchanged pads.
  - `src/session.rs:1659-1727` constructs forged plans internally (via
    `pub(crate) WritePlan::new`) for 13 out-of-policy records and confirms
    `Session::apply` returns `ApplyError::UnsupportedMutation`, sends zero
    messages, and does not fault the session.

### H1 — Transport mutability gate (High, prior)

- `assert_can_plan` (`session.rs:918-945`) requires
  `self.transport.state() == ConnectionState::Ready` (`940-943`), returning
  structured `PlanError::TransportNotReady { state }`. It is called first by
  `plan_record_write` (`1028`), `plan_record_write_from_snapshot` (`1058`),
  `plan_restore_record` (`1087`), `plan_restore_block` (`1135`),
  `plan_next_restore_block` (`1248`), and `confirm_plan` (`1295`).
- `apply_inner` checks transport state at `1396-1404` and **re-checks
  immediately before sending any `A1` report** at `1482-1493`; both reject
  `ReadOnly` with `ApplyError::TransportNotReady` and `Disconnected` with
  `TransportDisconnected` before any send (no write-unknown latch, no frame).
- Reads still work in `ReadOnly`: `ensure_readable` (`592-610`) rejects only
  `Closed`, `WriteStateUnknown`, `Faulted`, `NotVerified` and
  `Disconnected` (`606-608`). `recover_by_readback` (`796-851`) likewise only
  rejects `Disconnected` (`806-808`), allowing recovery readback in `ReadOnly`.
- **Tests:** `tests/remediation.rs:433-557` confirms `ReadOnly` blocks plan,
  snapshot-plan, restore-record, preview restore, stepwise restore, `confirm_plan`
  and `apply`/`apply_restore` with zero write frames, while `read_block` and
  `recover_by_readback` succeed in `ReadOnly`; `Disconnected` blocks both reads
  and recovery. `tests/remediation.rs:559-603` confirms a transition to
  `ReadOnly` after confirm blocks apply with zero frames, and a transition
  during the precondition read (immediately before `A1`) emits only the `A2`
  read, zero write frames, and leaves the session unfaulted with
  `WriteRecoveryState::Clear`.

### H2 — Wrong-block recovery rejection (High, prior)

- `recover_by_readback(block)` (`session.rs:780-851`) validates the requested
  block against `WriteRecoveryState::WriteUnknownAfterTimeout { block: expected,
  .. }` at `809-819` and returns structured
  `SessionError::RecoveryBlockMismatch { requested, expected }` (`199-205`)
  **before any I/O**, retaining `faulted` and `write_recovery`.
- On a valid full-block reply for the expected block, `faulted` and
  `write_recovery` clear only at `830-833`; an unexpected payload or read
  failure leaves the unknown state in place (`839-849`). Docs at `780-795`
  state that clearing confirms only the readback, not that the write applied
  or persisted.
- **Tests:** `tests/remediation.rs:605-665` times out ACK on block 6 r31,
  verifies `WriteRecoveryState::WriteUnknownAfterTimeout { block: 6, record: 31 }`,
  rejects `recover_by_readback(0)` with `RecoveryBlockMismatch` without I/O,
  fault clear, or state clear, and then clears with `recover_by_readback(6)`.
  `tests/remediation.rs:1028-1042` repeats the wrong-block/matching-block
  sequence inside partial restore recovery.

### M1 — Device identity policy and TOCTOU (Medium, prior)

- `DeviceIdentity` fields remain optional (`crates/zac009-transport/src/lib.rs:14-33`).
  `SessionConfig` defaults `expected_vendor_id = 0x0483`,
  `expected_product_id = 0x5750` (`session.rs:40-43`, `107-117`); override via
  `with_expected_usb_identity` is explicit and documented for mock/test
  transports (`132-138`).
- `Session::open` (`426-463`) evaluates
  `identity_matches_expected` (`341-343`); unknown/mismatched identity
  downgrades the requested `AllowWrites` to `WritePolicy::ReadOnly` (`436-440`)
  while reads remain available. `identity_issue` (`472-490`) returns
  `Unverified` when the captured identity is invalid and `Changed` when the
  live transport identity differs from the captured identity; it is checked in
  `assert_can_plan` (`925-929`, covering plan + confirm), in `apply_inner`
  before precondition read (`1381-1385`), and again immediately before `A1`
  send (`1494-1498`), returning structured `DeviceIdentityUnverified` /
  `DeviceIdentityChanged` (`plan.rs:120-124`, `666-670`).
- Firmware remains exact: response validation rejects any payload other than
  `MLPH-EV1.03` (`crates/zac009-protocol/src/response.rs:319-325`), mapped to
  `SessionError::UnsupportedVersion` on open (`session.rs:663-685`); `open`
  returns no session on failure (`458-462`).
- **Tests:** `tests/remediation.rs:667-762` covers `DeviceIdentity::unknown()`,
  wrong VID/PID, VID with missing PID, all with `AllowWrites`: forced
  `ReadOnly`, `DeviceIdentityUnverified` on plan/snapshot-plan/confirm/apply/
  stepwise restore, zero frames, reads still work; matching `0483:5750` allows
  mock writes; custom expected identity via config works.
  `tests/remediation.rs:764-814` covers identity change before planning/apply
  and during the precondition read before `A1`, with zero write frames and no
  fault.

### M2 — Stepwise restore and partial completion (Medium, prior)

- `plan_restore_block` (`session.rs:1112-1172`) now explicitly documents that
  every returned plan shares the same predecessor and the list is preview/diff
  only; executable multi-record restore must use `plan_next_restore_block`.
- `plan_next_restore_block` (`1228-1282`) requires writable planning state
  (`1248`), validates snapshot metadata, reads the live Bank04 block
  (`1256`), and returns at most one `Restore` plan for the first differing
  record against that fresh predecessor (`1264-1280`), or `Ok(None)` when
  complete. No write frame is sent by this method.
- `restore_block_status` (`1174-1226`) reports `matching_records` and
  `pending_records` per record with `is_complete()`; docs state `r34..r36`
  count as pending if differing and remain refused by the mutation policy.
- **Tests:**
  - `tests/remediation.rs:854-921`: two differing records restored in two
    confirmed/readback steps, status pending `[17,31]` → `[31]` → complete
    (37 matching), final `plan_next_restore_block` returns `None`, exactly two
    `A1` frames.
  - `tests/remediation.rs:923-967`: preview plans share the original
    predecessor; applying plan 0 succeeds, plan 1 is rejected as `StalePlan`
    with only one `A1` frame and remaining record still reported pending.
  - `tests/remediation.rs:969-1050`: second record ACK timeout latches
    `WriteStateUnknown { block, record: 31 }`, status still reports record 31
    pending, further stepwise planning refused with no I/O, wrong-block
    recovery rejected, matching recovery clears state and re-planning resumes.

### L2 — Snapshot/export scope (Low, prior)

- `crates/zac009-core/src/snapshot.rs:1-7` states the binary encoding is
  deterministic, length-bounded, SHA-256-integrity-checked and that a portable
  JSON schema remains a later task.
- Session captures always set `mode = None` (`session.rs:865-873`,
  `908-915`); no mode inference from bytes.
- `docs/architecture/phase-1-coverage.md:32` records "Implemented (binary P1) /
  Deferred (portable)" and ties portable JSON/typed-field export to roadmap §7
  (P3). This is honest and sufficient for P1.

### L3 — Typed channels, lanes, coverage matrix (Low, prior)

- `crates/zac009-core/src/channel.rs:1-167` implements `ChannelId` mirroring
  Python `normalize_channel` (`python-zac009/zac009/core.py:449-475`):
  `new(1..=10)` and `parse` for `1..=10` / `H1..=H10` case-insensitive with
  surrounding whitespace, rejecting `0`, `11+`, `H0`, `H11`, bool-like strings,
  signed/decimal/Unicode-digit inputs (`41-85`); `block_index()` maps
  `1..=10` → `0..=9` (`95-97`). `normalize_lanes` (`141-167`) enforces unique
  lanes in `0..=7`, max eight entries, returns sorted ascending, mirroring
  Python `normalize_lanes` (`core.py:478-493`). Both exported from
  `lib.rs:37`.
- `tests/channel.rs:1-93` covers acceptance of all `H1..H10` and variants,
  internal block mapping, rejection boundaries (including Unicode digits and
  bool-like strings), empty/single/all-lanes, sorting, duplicates and
  out-of-range lanes.
- `docs/architecture/phase-1-coverage.md` added with implementation matrix,
  unsupported/UNKNOWN items and hardware-gate status; `docs/architecture/README.md`
  updated to Phase 1 with coverage-matrix link.

### L4 — r17 host-frame fixture and golden test (Low, prior)

- `fixtures/manifest.json:1899` adds `test012.r17_block2.w1_tx_frame`
  (`usb-hid-long-frame`, request, frame hex
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`,
  length 24, checksum `0xD5`, payload `07031c0270000000`, block 2 record 17,
  mode `null`, `VERIFIED_RUNTIME`, limitations and provenance pointing to
  TEST-012 W1 runtime evidence, `test-012-plan.json`, and TEST-010 prep §6.1
  NEG6). Provenance strings exist in the referenced evidence files
  (`test-012-runtime-evidence.md:12`, `test-012-plan.json:79`,
  `test-010-prep-report.md:91`).
- `crates/zac009-protocol/tests/requests_responses.rs:309-364` decodes,
  re-encodes, checks payload/key/checksum/padding, constructs the same frame
  via `RecordWrite::new`, and checks checksum/length corruption rejection.
- Cross-checked against the Python reference `python-zac009/zac009/frame.py`:
  length 24, XOR checksum `0xD5`, payload and roundtrip match. All 26 manifest
  protocol entries were checked: 22 framed/protocol entries validated with the
  Python reference (22 framed entries including the new r17 entry; 4
  `bank04-record-state` entries have no `frame_hex` and are validated by the
  manifest checker schema/required fields). Existing manifest entries and
  fixture files are unchanged (`git diff 317d57a..HEAD -- fixtures/` adds only
  the 24-line manifest entry).

### L1 — Rust test counts and task-board comparison

Actual counts at `3b0e134` (`cargo test --workspace`):

- **`zac009-core` — 84 tests:**
  - lib unit tests 3 (`session::tests::apply_revalidates_mutation_policy_before_any_io`,
    `sha256::tests` 2)
  - `channel` 3, `crossover` 5, `evidence` 6, `globals` 6, `output` 9, `peq` 9,
    `plan` 13, `remediation` 10, `routing` 7, `session` 8, `time_alignment` 5
- **`zac009-protocol` — 24 tests:** `frame` 7 + `requests_responses` 17
- **`zac009-transport` — 1 test:** `transport` 1
- **Total: 109 Rust tests** (0 failed, 0 ignored, 0 doc-tests).

Task-board comparison (not edited, per instruction):
`docs/architecture/task-board.md:28` still says P1-02 "47 core tests, 55 Rust
tests total"; line 30 still says P1-04 "21 new tests"; lines 31-32 still show
P1-05/P1-06 `IN_PROGRESS` with "re-review required". Those are historical
counts/status from earlier commits; the actual current total is 109. This is
recorded as **Low-1** below for the integration owner to update.

---

## Adversarial / regression checks

- **Non-forgeable plans/confirmations:** `WritePlan` fields are private
  (`plan.rs:221-236`), `WritePlan::new` is `pub(crate)` (`313`),
  `ApplyConfirmation` derives only `Debug` (not `Clone`/`Default`, `527-532`)
  and its constructor `bind` is `pub(crate)` (`535-541`); no public constructor
  exists. Defensive `apply_inner` revalidation (`session.rs:1439-1452`) makes a
  forged in-crate plan fail with `UnsupportedMutation` before any read/write
  (`src/session.rs:1659-1727`).
- **Raw bytes paths:** `crates/zac009-core` constructs `RecordWrite` only in
  `apply_inner` (`session.rs:1469`) after policy validation, confirmation and
  predecessor re-read; no other mutation request path exists. The exported
  pure protocol codec (`zac009-protocol`) can encode arbitrary frames by design
  as a codec crate, but the sanctioned session path enforces the gate; no
  global/EEPROM/config write request (`A1/09`) exists.
- **Stale/predecessor paths:** `apply_inner` re-reads the live block and
  rejects any predecessor mismatch as `StalePlan` with zero write frames
  (`session.rs:1454-1466`; `tests/plan.rs:202-241`); preview restore staleness
  is tested (`tests/remediation.rs:923-967`).
- **Identity/state transitions:** covered before plan/confirm/apply and in the
  window after the precondition read immediately before `A1` send
  (`tests/remediation.rs:433-603`, `764-814`); in both mid-apply windows only
  the `A2` read is emitted, no `A1` frame, no fault, recovery state `Clear`.
- **Restore partial failure/unknown state:** covered in
  `tests/remediation.rs:969-1050` (pending status, refused planning,
  wrong-block recovery retained, matching recovery resumes).
- **Policy characteristic (not a defect):** `validate_record_mutation` checks
  the proposed PEQ/r31 fields even if a field is unchanged, so a record that
  already contains a pre-existing out-of-policy value cannot be planned/restored
  unless the resulting proposed record is fully in-policy. This is conservative
  and matches "reject out-of-policy values without clamping".
- **r32 note:** `r32` frequency range is checked only when the corresponding
  frequency data bytes change; an unchanged pre-existing value is preserved by
  RMW and never newly written. No new write of an out-of-policy r32 value is
  possible.

---

## New residual findings (all Low, non-blocking)

### Low-1 — Task-board/status ledger drift

- `docs/architecture/task-board.md:28,30,31,32` still carry earlier historical
  test counts ("47 core / 55 total", "21 new tests") and `IN_PROGRESS`
  P1-05/P1-06 status; `docs/architecture/README.md` and
  `docs/architecture/phase-1-coverage.md:4-8` still reference remediation
  branch `feat/zac-studio-p1-fix` and "re-review pending". Not edited in this
  review per instruction; integration owner should update the ledger after
  recording this PASS.

### Low-2 — Pre-existing author-local path in prior review document

- `docs/architecture/phase-1-review.md:446` contains an author-local
  environment path from the prior review. No personal paths,
  credentials or secrets were added by remediation-touched files
  (`crates/`, `fixtures/manifest.json`, `docs/architecture/phase-1-coverage.md`,
  `docs/architecture/README.md`) and this report uses relative paths only.
  Historical root scripts also retain author-local paths as pre-existing
  evidence; recommend redacting the review-document path when the ledger is
  next updated.

### Low-3 — `r32` crossover lacks a dedicated end-to-end mock apply test

- Crossover `r32` is covered by field-codec roundtrip/RMW tests
  (`tests/crossover.rs`), plan-policy positive and negative tests
  (`tests/plan.rs:368-411`, `453`), and manifest protocol fixtures. The
  record-agnostic `Session::apply` path is exercised end-to-end for PEQ `r17`
  (`tests/remediation.rs:406-431`), `r31` (`tests/plan.rs` apply cases) and
  `r33` (`tests/plan.rs:243-298`), but there is no dedicated `r32` apply +
  readback test. Non-blocking because the write/readback path is shared and
  policy validation is per-record; consider adding one during P2 QA.

---

## P1 exit gate disposition

| P1 exit-gate item (roadmap §5) | Disposition | Evidence |
|---|---|---|
| `cargo fmt`, clippy and test pass | **Met** | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets --offline -- -D warnings` exit 0; `cargo test --workspace` 109 passed, 0 failed, 0 ignored (core 84, protocol 24, transport 1). Python reference `Ran 308 tests ... OK (skipped=7)` |
| Protocol fixtures match reference bytes | **Met** | `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries`; 22 framed protocol entries (including new TEST-012/010 r17) cross-checked with Python reference encode/decode/checksum; 4 record-state entries validated by manifest schema/checks; existing entries/hashes unchanged |
| Every supported mutation tested via mock transport plus safety negative cases | **Met** | End-to-end mock apply/readback for PEQ `r17`, `r31`, `r33`; policy negatives across all plan/restore/stepwise paths and apply revalidation; H1/H2/M1/M2 negatives; RMW preservation; stale/confirmation/timeout/ACK/readback failures. Minor nuance Low-3 (`r32` dedicated apply test) |
| No new hardware writes | **Met** | Offline only; no hardware/HID/USB/UART or network operations; H1/H2 remain unauthorized and were not requested or attempted; no firmware/EEPROM writes |
| Evidence matrix includes exact implementation coverage | **Met** | `docs/architecture/phase-1-coverage.md` (implementation matrix, unsupported/UNKNOWN, deferred portable export, hardware gates); `docs/architecture/README.md` Phase 1 status; `ChannelId`/`normalize_lanes`; snapshot scope documented |
| Independent review of risk controls | **Met — PASS** | This re-review; prior B1/H1/H2/M1/M2 resolved; L2–L4 resolved; L1 counts reported; Low residuals non-blocking |

### Track summary (offline)

- **1A Protocol:** met — framing/validation/ACK/error/read parsing, golden
  vectors including r17/r31/r33, firmware/global reads, fixtures match Python.
- **1B Field codecs:** met — typed codecs/evidence/RMW/rounding/no clamping,
  typed `ChannelId` and `normalize_lanes` parity.
- **1C Session:** met (offline) — version-gated open, serialized transactions,
  deadlines, strict response matching/readback, immutable snapshots, READY
  mutability gate, VID/PID identity policy + TOCTOU re-checks, exact firmware.
- **1D Safety / preset:** met (offline) — dry-run plans, non-forgeable
  confirmation, stale predecessor check, RMW preservation, PEQ/r31/r32/r33
  value policy, `ReadOnly` gate, recovery block matching, stepwise restore with
  partial/pending reporting, binary snapshot with deferred portable export,
  distinct ACK/readback/DSP/persistence flags.
- **1E QA:** met (offline) — differential fixture checks, malformed/short/
  checksum/padding/bounds, stale/mismatched responses, safety negatives,
  boundary positives, state/identity transitions, restore partial failure;
  property/fuzz testing beyond these cases is documented as deferred.

---

## Commands and exact results

Environment: Linux, Rust `rustc 1.100.1` / `cargo 1.100.1`, Python 3.14.9,
offline (no network/HID/USB/UART). Working branch
`feat/zac-studio-p1-review-r2` at `3b0e134772992a6b8667317a5507cbd31f1902d8`.

1. `cargo fmt --all -- --check` — exit 0.
2. `cargo clippy --workspace --all-targets --offline -- -D warnings` — exit 0
   (no warnings).
3. `cargo test --workspace` — exit 0, **109 passed, 0 failed, 0 ignored, 0
   measured, 0 doc-tests**:
   - `zac009-core`: lib unit 3; `channel` 3; `crossover` 5; `evidence` 6;
     `globals` 6; `output` 9; `peq` 9; `plan` 13; `remediation` 10;
     `routing` 7; `session` 8; `time_alignment` 5 → **84**.
   - `zac009-protocol`: `frame` 7; `requests_responses` 17 → **24**.
   - `zac009-transport`: `transport` 1 → **1**.
4. `python3 scripts/check_fixtures.py` — exit 0:
   `fixture-manifest OK: 73 fixtures, 6 metadata, 26 protocol entries`.
5. `PYTHON_BIN=python3 ./scripts/ci.sh` — exit 0:
   - fixture manifest: `73 fixtures, 6 metadata, 26 protocol entries`
   - Python reference: `Ran 308 tests in 31.436s` / `OK (skipped=7)`
   - Rust fmt/clippy/test all pass as above.
6. Protocol fixture cross-check (inline offline Python against
   `python-zac009/zac009/frame.py`): 22 framed manifest protocol entries
   decoded/re-encoded (or 5a device-variant length/terminator/XOR checked)
   with matching lengths/checksums/payloads; 4 `bank04-record-state` entries
   have no `frame_hex` and are covered by `scripts/check_fixtures.py`.
7. `git diff --stat 317d57a..HEAD -- fixtures/` —
   `fixtures/manifest.json | 24 ++++++++++++++++++++++++` (additive only).
8. `git diff --stat 7561959..HEAD -- python-zac009` and
   `git diff --stat 317d57a..HEAD -- python-zac009` — empty (Python unchanged).
9. `grep -rn "unsafe" crates/` — no matches; `Cargo.toml:15-16` sets
   `[workspace.lints.rust] unsafe_code = "forbid"`. `Cargo.lock` lists only
   `zac009-core`, `zac009-protocol`, `zac009-transport` (no external deps);
   no Cargo.toml dependency changes in `317d57a..HEAD`.
10. `git ls-files | grep -E '(^|/)\.scratch/|(^|/)target/'` — empty; `.scratch/`
    and `target/` are ignored by `.gitignore` and untracked; no key/secret-like
    files tracked; no secret patterns in `docs/` or `fixtures/`.
11. Personal-path scan over `docs/architecture`, `crates`, `scripts`,
    `fixtures` — only `docs/architecture/phase-1-review.md:446` (Low-2);
    remediation-touched files and this report are clean.

## Limitations

- **Offline review only:** no hardware, HID, USB, UART, network, firmware
  flashing or EEPROM mutation was performed. **Hardware gates H1 (read-only
  real-device comparison) and H2 (minimal approved writes/readback/restore)
  remain unauthorized / not requested / not performed.**
- **Verification states remain distinct:** ACK, RAM readback, DSP audio effect
  and EEPROM persistence are not conflated; `dsp_effect_verified` and
  `persisted_verified` are always `false` by design (`plan.rs:562-578`,
  `session.rs:569-579`) and were confirmed `false` in mock outcomes.
- **Optional Unicorn regression not run:** Unicorn is not installed; 5 related
  Python tests are skipped (the 7 skips are the same optional-environment /
  pinned-asset skips as the Phase 1 baseline). Python source is unchanged.
- **Identity/scope boundaries:** VID/PID (`0483:5750` default, configurable for
  mocks) and exact firmware `MLPH-EV1.03` are verified; serial (when present)
  is bound for change detection but has no verified allowlist; mode/profile
  mapping remains `UNKNOWN` (always `None` for captures).
- **Conservative policy:** no operator-approved experimental-range override
  exists yet (documented deferred); out-of-policy PEQ/r31/r32/r33 values are
  rejected, never clamped. Property/fuzz testing beyond the listed cases is
  deferred per coverage matrix.
- **No Phase 2 artifacts yet:** no USB adapter, CLI, simulator or UI exists in
  this commit; all mutation verification is against scripted mock transports.
- This re-review covers commit `3b0e134` only. Documentation ledger updates
  (Low-1/Low-2) remain for the integration owner; they do not affect the
  offline safety verdict.

## Decision

**PASS.** Phase 1 offline exit gate accepted. **Phase 2 offline work may
start** (USB HID adapter, CLI, pure-Rust stateful simulator, offline
documentation/tests). **Hardware remains unauthorized:** H1/H2 require separate
explicit owner approval for the exact scope; no hardware operation is
authorized by this report.
