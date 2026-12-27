# ZAC Studio — Phase 1 Independent Review (P1-05)

- **Reviewed commit:** `317d57a4e8842dc025523f38e0ff0d84ce4d0d2c` (`feat/zac-studio`, base for this review)
- **Review branch:** `feat/zac-studio-p1-review` (base `317d57a`)
- **Review date:** 2026-12-27
- **Scope:** `crates/zac009-protocol` (P1-01), `crates/zac009-core` (P1-02/03/04),
  `crates/zac009-transport`, `fixtures/manifest.json`, `docs/architecture/ADR-0001..0006`,
  `docs/architecture/task-board.md`, and the unchanged `python-zac009/` reference.
- **Mode:** offline only. No hardware/HID/USB/UART, network, firmware/EEPROM write,
  Python SDK change, push or history rewrite was performed. Temporary probes live in
  untracked `.scratch/probe/` and are not committed.

## Verdict: CHANGES REQUIRED

The protocol codecs, field codecs, evidence metadata, snapshot format, serialized
session, dry-run plan/confirmation mechanics, stale-predecessor rejection, RMW
preservation, ACK/readback/persistence separation and no-retry/no-rollback behaviour
are largely sound and the full offline gate is green. However, the write-safety gate
has **Blocking/High defects** that let the public Phase 1 write API accept and send
out-of-policy values and bypass required mutability/recovery controls:

1. **B1 (Blocking):** `Session::plan_record_write*` / `validate_record_mutation` /
   `apply` accept arbitrary raw numeric bytes for PEQ `r00..r30` bytes 0..5 and
   `r31` bytes 0..5 (including enable/polarity/gain/time), bypassing the typed codec
   candidate/software/verified ranges and roadmap §2.3's non-negotiable
   "verified values vs encoding vs transport range vs operator-approved experimental
   range" policy. A mock apply of PEQ gain raw `0xFFFF` succeeds through the full
   apply path.
2. **H1 (High):** the transport-level mutability gate required by roadmap 1D is
   absent: `ConnectionState::ReadOnly` is never checked before planning/applying; a
   `ReadOnly` transport still receives an `A1` write frame and reports success.
3. **H2 (High):** `recover_by_readback(block)` clears
   `WriteRecoveryState::WriteUnknownAfterTimeout { block, record }` after reading
   **any** Bank04 block, so ambiguity about the actually-written block can be cleared
   without reading back that block.
4. **M1 (Medium):** `DeviceIdentity::unknown()` (no VID/PID) is accepted with
   `AllowWrites`; unknown device identity is not downgraded to read-only or rejected.
5. **M2 (Medium):** `plan_restore_block` returns per-record plans that all bind the
   same full-block predecessor, so every plan after the first is always stale; the
   batch cannot complete a multi-record restore and has no partial/pending reporting.

The P1 offline exit gate is therefore **not yet met**; see the explicit gate
disposition and required fixes below. No hardware gate was requested or exercised.

---

## Findings

### Blocking

#### B1 — Public write-plan/apply path accepts arbitrary out-of-policy raw numeric values (PEQ `r00..r30`, `r31` bytes 0..5)

- **Evidence (gate accepts):**
  - `crates/zac009-core/src/safety.rs:241-324` — `validate_record_mutation`:
    - PEQ `0..=LAST_PEQ_RECORD` (`safety.rs:258-270`) only rejects changed offsets
      `>= 6` (pad bytes 6..7); bytes 0..5 are not range-checked.
    - `r31` (`safety.rs:271-283`) only rejects changed offsets `>= 6`; bytes 0..5
      (enable, polarity, gain/level, time) are not range-checked.
    - Only `r32` frequencies (`safety.rs:294-311`, `1..=20_000`) and `r33` lanes
      (`safety.rs:314-320`, `{0x00,0x64}`) have value gates.
  - `crates/zac009-core/src/session.rs:817-857` — `build_record_plan` calls only
    `validate_record_mutation` before constructing the plan; all plan builders funnel
    through it: `plan_record_write` (`session.rs:868-887`),
    `plan_record_write_from_snapshot` (`session.rs:898-913`),
    `plan_restore_record` (`session.rs:927-956`), `plan_restore_block`
    (`session.rs:970-1012`).
  - `crates/zac009-core/src/session.rs:1157-1170` — `apply_inner` re-runs only
    `validate_record_mutation`; bytes 0..5 still pass.
- **Evidence (typed codecs do enforce ranges, and this policy is bypassed):**
  - `crates/zac009-core/src/fields/peq.rs:452-501` — `patch_record` rejects PEQ
    frequency outside `20..=20000` (`peq.rs:467-475`), gain outside `0..=1200`
    (`peq.rs:477-487`), bandwidth/Q outside `0..=1000` (`peq.rs:488-498`).
  - `crates/zac009-core/src/fields/output.rs:373-402` — `patch_r31` restricts
    enable/polarity to `0..=1` (`output.rs:382-391`); verified gain window
    `480..=600` exists at `output.rs:232-249`; time-alignment tested-value policy
    `{0,5,10,20}` unless explicit override exists at
    `crates/zac009-core/src/fields/time_alignment.rs:169-186`.
  - Evidence ranges in `crates/zac009-core/src/evidence.rs:390-407` (time),
    `evidence.rs:537-561` (freq candidate 20..=20000, u16 transport only),
    `evidence.rs:587-609` (gain software 0..=1200), `evidence.rs:619-643`
    (bandwidth software 0..=1000); `evidence.rs:362-373` (output gain verified
    window 480..=600).
  - These ranges are therefore *not* propagated to the only sanctioned write gate.
- **Reproduction (offline probe, untracked `.scratch/probe/`):**
  - `validate_record_mutation` returned `Ok` and `plan_record_write` returned `Ok`
    for PEQ `freq=0`, `gain=0xFFFF`, `bandwidth=0xFFFF`; `r31 enable=0xFF`,
    `polarity=2`, `level=0xFFFF`, `time=0xFFFF`.
  - Applying the PEQ gain `0xFFFF` plan through a scripted mock transport succeeded:
    `ack=true, readback=true, dsp=false, persisted=false`, one `A1` write frame sent
    with payload `0703ffff70000000` (PEQ `r17`, gain raw `0xFFFF` ≈ +6493.5 dB).
  - The `r31` out-of-policy plans likewise plan with no error and pass the apply
    revalidation.
- **Policy violation:** Roadmap §2.3 (`docs/architecture/zac-studio-development-roadmap.md:105-112`)
  requires distinct verified hardware values / inferred encoding / transport range /
  operator-approved experimental range and says: *"Do not treat u16 max, static UI
  range, arbitrary slider range or successful ACK as safe DSP operating range"*, and
  requires rejecting unsafe actions. ADR-0003
  (`docs/architecture/ADR-0003-evidence-and-safety.md:41-60`) requires evidence/risk
  metadata and conservative mutation policy. Exposing PEQ gain raw 65535, frequency
  0/65535, bandwidth 65535, r31 enable `0xFF`, polarity 2, gain 65535 and time 65535
  as an applicable plan with only a generic `ExperimentalUnverified` risk label
  violates the roadmap's write-plan/evidence policy. The mock apply must not be able
  to emit these values without an explicit, typed, operator-approved override path.
- **Suggested fix:**
  - Enforce per-field-family value policy inside `validate_record_mutation` (or a
    single shared validator used by both typed codecs and the plan gate) for changed
    bytes < 6:
    - PEQ `r00..r30`: frequency in `20..=20000`, gain raw `0..=1200`, bandwidth raw
      `0..=1000` (at least the static/software ranges; additionally mark runtime-only
      tested values distinctly rather than rejecting them silently).
    - `r31`: enable and polarity exactly `{0,1}`; gain within the verified
      `480..=600` window (or require an explicit plan-recorded experimental override
      flag if broader values must ever be planned); time within the H3-tested
      `{0,5,10,20}` set unless the same explicit override flag is recorded.
    - Keep `r32` frequency `1..=20000` and `r33 {0x00,0x64}` as implemented; preserve
      bytes 6..7 and r32 type/slope bytes.
  - If an operator-approved experimental range is needed later, represent it as a
    typed, explicit plan option that is reflected in the plan ID/assessment rather
    than as silent acceptance of arbitrary raw bytes.
  - Add negative tests for every out-of-range PEQ/r31 value above, including
    `plan_record_write`, `plan_record_write_from_snapshot`, `plan_restore_*` and
    `apply` paths.

### High

#### H1 — Transport `ConnectionState::ReadOnly` is not enforced as a write mutability gate

- **Evidence:**
  - `crates/zac009-transport/src/lib.rs:36-41` defines
    `ConnectionState::{Disconnected, ReadOnly, Ready}`.
  - `crates/zac009-core/src/session.rs:1104-1122` (`apply_inner`) checks only
    `WritePolicy`, closed, verified, recovery state, faulted and
    `ConnectionState::Disconnected` (line 1120); `ReadOnly` is not rejected.
  - `crates/zac009-core/src/session.rs:465-483` (`ensure_readable`) likewise only
    rejects `Disconnected` (line 479); reads should work in `ReadOnly`, but writes
    must not.
  - `Session::open` (`session.rs:341-363`) and `assert_can_plan`
    (`session.rs:773-791`) do not consult `transport.state()` either.
- **Reproduction (offline probe):** with a mock transport reporting
  `ConnectionState::ReadOnly`, `plan_record_write` + `confirm_plan` + `apply`
  returned `Ok(true)` for `readback_matches` and sent one `A1` write frame. The same
  occurred in `Ready`; the state was ignored.
- **Requirement:** Roadmap §5 track 1D explicitly requires a **transport-level
  mutability gate**
  (`docs/architecture/zac-studio-development-roadmap.md:161`). ADR-0002 defines
  `state()` as the capability state at the transport boundary
  (`docs/architecture/ADR-0002-transport-and-session.md:26-33`). A transport that
  reports `ReadOnly` is a hard "no writes" signal.
- **Suggested fix:**
  - Require `ConnectionState::Ready` for `plan_record_write*`, `confirm_plan` and
    `apply`/`apply_restore` — and re-check immediately before sending the write
    frame in `apply_inner` (failing with a structured error and no send if not
    `Ready`).
  - Allow reads and recovery reads in `ReadOnly`.
  - Add tests: `ReadOnly` transport cannot plan/confirm/apply (no write frame sent);
    a transport transitioning to `ReadOnly` between plan/confirm and apply is
    rejected before send.

#### H2 — `recover_by_readback(block)` clears `WriteUnknownAfterTimeout` using an unrelated block

- **Evidence:**
  - `crates/zac009-core/src/session.rs:1086-1089` — `mark_write_unknown(block, record)`
    records the ambiguous target block/record in
    `WriteRecoveryState::WriteUnknownAfterTimeout { block, record }`.
  - `crates/zac009-core/src/session.rs:665-706` — `recover_by_readback(block)` builds
    a read for whatever `block` the caller passes and, on success, clears both
    `faulted` and `write_recovery` (`session.rs:686-687`) without checking that
    `block` equals the unknown-write target block.
- **Reproduction (offline probe):** after an ACK timeout on block 6 record 31
  (`WriteUnknownAfterTimeout { block: 6, record: 31 }`), calling
  `recover_by_readback(0)` with a valid block-0 reply returned `Ok`, set
  `write_recovery_state()` to `Clear` and `is_faulted()` to `false`. The ambiguous
  block 6 was never read back.
- **Requirement:** Roadmap §2.3
  (`docs/architecture/zac-studio-development-roadmap.md:110`) and ADR-0003
  (`docs/architecture/ADR-0003-evidence-and-safety.md:55-57`): *"On timeout after a
  possible write, state is UNKNOWN until explicit readback"*. A readback of an
  unrelated block does not resolve the state of the target block/record.
- **Suggested fix:**
  - When `write_recovery` is `WriteUnknownAfterTimeout { block: expected_block, .. }`,
    reject `recover_by_readback(requested)` with a structured
    `RecoveryBlockMismatch`/`WriteStateUnknown` error (without clearing state) unless
    `requested == expected_block`.
  - Optionally return the readback record and note that clearing only confirms the
    readback occurred; it does not prove the earlier write applied or persisted.
  - Add a negative test for wrong-block recovery (state retained) and keep the
    existing matching-block recovery test.

### Medium

#### M1 — Unknown/absent device identity can open a writable session

- **Evidence:**
  - `crates/zac009-transport/src/lib.rs:14-32` — `DeviceIdentity` fields are all
    `Option`; `DeviceIdentity::unknown()` returns all `None`.
  - `crates/zac009-core/src/session.rs:341-363` — `open` captures
    `transport.identity()` but never validates VID/PID (or that identity is known);
    it sets `verified` from the version reply and keeps `config.write_policy`
    unchanged.
  - `crates/zac009-core/src/session.rs:1123-1142` — `apply_inner` only compares the
    plan identity to the session identity; equality of two "unknown" identities
    passes.
- **Reproduction (offline probe):** `Session::open` with `DeviceIdentity::unknown()`
  and `SessionConfig::allow_writes()` succeeded; `plan_record_write`,
  `confirm_plan` and `apply` all succeeded and reported `readback_matches = true`
  with a mock transport.
- **Requirement:** Roadmap §2.3
  (`docs/architecture/zac-studio-development-roadmap.md:105`): *"Verify VID/PID,
  serial/descriptor where available, firmware, mode and profile. Unknown
  device/firmware => read-only."* ADR-0003
  (`docs/architecture/ADR-0003-evidence-and-safety.md:49-50`): *"reject stale plans
  and unknown device/firmware or unsafe concurrent actions."* The firmware string
  `MLPH-EV1.03` is correctly verified, but the device identity is not.
- **Suggested fix:**
  - Define an explicit expected device identity policy (for the desktop USB path
    VID/PID `0483:5750`; for mock transports a test-provided expected identity).
  - If identity is unknown or does not match the expected vendor/product, either
    reject `open` or force `WritePolicy::ReadOnly` (and make `AllowWrites` unavailable)
    until a known identity is present; bind the expected identity into the session/
    plan identity.
  - Document that mode/profile remain unknown (`None`) because no verified mode
    mapping exists; do not infer mode from block/global bytes.
  - Add negative tests for unknown/mismatched identity with `AllowWrites`.

#### M2 — `plan_restore_block` returns plans that become stale after the first apply; no multi-record completion reporting

- **Evidence:**
  - `crates/zac009-core/src/session.rs:970-1012` — `plan_restore_block` iterates
    differing records and calls `build_record_plan` for each with the same
    `current_block.bytes` as `predecessor_block`.
  - `crates/zac009-core/src/session.rs:830-857` — every plan captures the full
    296-byte predecessor block; `expected_block` is predecessor with only the target
    record substituted.
  - `crates/zac009-core/src/session.rs:1177-1184` — `apply_inner` rejects the plan as
    `StalePlan` unless the live full block equals the plan's captured predecessor
    block. After applying plan 0 (which changes one record), every other plan from
    the same `plan_restore_block` call still carries the original predecessor block
    and is guaranteed stale.
  - `crates/zac009-core/src/session.rs:958-969` documents per-record confirmation and
    "no atomic multi-record claim", but not that the returned plans cannot be applied
    sequentially without re-planning.
- **Reproduction (offline probe):** a block differing from a snapshot in two records
  produced two restore plans. Applying plan 0 succeeded; confirming/applying plan 1
  against the post-plan-0 block returned `StalePlan`.
- **Requirement:** Roadmap §2.3
  (`docs/architecture/zac-studio-development-roadmap.md:111`): *"Multi-record changes
  report each confirmed operation, partial completion and pending records; no false
  atomicity."* Roadmap §5 1D
  (`docs/architecture/zac-studio-development-roadmap.md:161`): restore/partial
  recovery. ADR-0003 (`docs/architecture/ADR-0003-evidence-and-safety.md:56-57`):
  restore with predecessor verification and per-record completion reporting.
- **Suggested fix:**
  - Either provide a batch restore operation that, for each pending record, re-reads
    the live block, re-checks the predecessor, builds/applies/confirms one plan and
    returns a structured per-record outcome list (`confirmed`, `pending`, `failed`,
    `stale`) without false atomicity; or change `plan_restore_block` to document and
    test that callers must re-read and re-plan after each record and provide an
    explicit helper for that loop.
  - Add a test covering a block with ≥2 differing records and verifying the reported
    partial/pending state.

### Low

#### L1 — Task-board test counts are inaccurate

- `docs/architecture/task-board.md:28` (P1-02) says "47 core tests, 55 Rust tests
  total". At `94e1b11`, `#[test]` counts are core 47 + protocol 23 (7 frame + 16
  request/response) + transport 1 = **71** Rust tests, not 55.
- `docs/architecture/task-board.md:30` (P1-04) says "21 new tests", but `805995c`
  adds **23** `#[test]` functions (8 in `tests/session.rs`, 13 in `tests/plan.rs`,
  2 unit tests in `src/sha256.rs`). Current `317d57a` total is **94** Rust tests
  (core 70 + protocol 23 + transport 1).
- P1-01 (`task-board.md:27`) is accurate: 16 new tests, 23 protocol + 1 transport.
- **Suggested fix:** update counts after the B1/H1/H2/M1/M2 fixes; keep P1-05
  `IN_PROGRESS` until fixes are re-reviewed and integrated.

#### L2 — Snapshot/export scope: binary snapshot schema is sufficient for P1, portable JSON/typed-field export is deferred

- `crates/zac009-core/src/snapshot.rs:1-7` explicitly says "A portable JSON schema
  remains a later task; the binary encoding here is deterministic, length-bounded and
  integrity-checked with SHA-256."
- Implemented: `ZACBLK01`/`ZACDEV01` magic (`snapshot.rs:17-19`), format version 1
  (`snapshot.rs:21`), bounded metadata strings and device block count
  (`snapshot.rs:23-25`), geometry validation (`snapshot.rs:321-358`), block SHA-256
  (`snapshot.rs:347`, `404`, `459-464`), device-level consistency/duplicate checks
  (`snapshot.rs:536-583`), deterministic encode/decode with SHA-256 trailer and
  magic/version/length/checksum validation (`snapshot.rs:459-499`, `670-727`), and
  session/device/address/version/group validation before planning
  (`session.rs:793-815`). Mode is always `None` for session captures
  (`session.rs:708-729`, `739-771`; `snapshot.rs:603-607`), never invented.
- **Assessment:** the P1-04 "snapshot schema" requirement and P1 exit gate are **not
  blocked** by the binary format; snapshot/restore roundtrips and integrity checks
  pass. Roadmap §7 preset portability ("versioned portable format, raw snapshot plus
  typed fields, device firmware/mode identity") remains a later P3 deliverable. Record
  the JSON/typed-field export deferral in an ADR or Phase 2/3 note so it is not
  mistaken for completed portable preset export.

#### L3 — Phase 1 docs/evidence coverage not updated; no typed channel normalization

- `docs/architecture/README.md:5` still states "Current phase: Phase 0
  (audit/foundations), leading into Phase 1."
- Roadmap exit gate P1
  (`docs/architecture/zac-studio-development-roadmap.md:172`) requires an evidence
  matrix with exact implementation coverage. `crates/zac009-core/src/evidence.rs`
  mirrors the Python `FIELD_EVIDENCE` vocabulary and classes (verified against
  `python-zac009/zac009/core.py` keys/classes), and `tests/evidence.rs` asserts them,
  but no Phase 1 implementation-coverage/migration-status matrix was updated in
  `docs/architecture/`.
- Roadmap 1B
  (`docs/architecture/zac-studio-development-roadmap.md:159`) lists "typed channels
  and records"; Python's single normalization point (`normalize_channel`: public
  `H1..H10`/1..10 ↔ internal block 0..9; `normalize_lanes`) has no Rust counterpart
  in `crates/zac009-core` — callers pass raw block indices and lane indices.
- **Suggested fix:** add `ChannelId`/normalization and lane normalization helpers with
  boundary tests (reject 0, 11+, bools), update `docs/architecture/README.md`, and
  add a concise Phase 1 evidence/implementation coverage note (implemented vs deferred
  vs unsupported/UNKNOWN).

#### L4 — Protocol golden vectors: host r17 frame not in manifest/Rust tests

- Roadmap 1A
  (`docs/architecture/zac-studio-development-roadmap.md:158`) names golden vectors
  including r17/r31/r33 and firmware/global reads.
- `fixtures/manifest.json` has 25 protocol entries, including r31 polarity frames,
  r32, r33 (TEST-004), r35 (TEST-015), TEST-009 G1/block responses and version; r17
  appears only as an `OFFLINE_EMULATED` device-side USART2 frame
  (`offline_emulator_usart2.r17`, `5a 5a 5a ee ...`), not a host `A1` frame.
- The repository has a recorded TEST-012 r17 host frame
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`
  in `test-012-plan.json:79` and `test-010-prep-report.md:80`, but it is not indexed
  in manifest `protocol_fixtures` or asserted in `crates/zac009-protocol/tests`.
  r17 is covered at the field-codec level (`tests/peq.rs`) and via TEST-009 block
  fixture bytes.
- **Suggested fix:** add the TEST-012/010 r17 host frame as a manifest protocol
  fixture (with provenance) and a Rust protocol golden test; confirm checksum/length
  against the Python reference.

---

## Checked and verified (non-findings)

- **Gate:** `PYTHON_BIN=python3 ./scripts/ci.sh` exited 0. Fixture manifest verifier
  reported `fixture-manifest OK: 73 fixtures, 6 metadata, 25 protocol entries`.
  Python reference suite: `Ran 308 tests ... OK (skipped=7)`.
  `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D
  warnings` exit 0; `cargo test --workspace` all green (94 tests).
- **Protocol golden/fixture cross-check:** all 25 manifest `protocol_fixtures` entries
  were decoded/re-encoded (or length/XOR checked for the `5a 5a 5a ee` device-frame
  variant) with the Python reference `python-zac009/zac009/frame.py`; all matched
  their manifest `frame_hex`/`payload_hex`/`record_hex`/`checksum`. The Rust TEST-009
  64-byte report constants match the exact manifest-backed fixture files
  (`rx_ack_report.bin`, `g1_after_reports.bin`, `before_readback_reports.bin`); their
  source `tx_frame.bin` matches the recorded G1 write frame. All host request frames
  asserted in Rust tests match Python encoding. The three 64-byte padded report
  constants in Rust tests are validated through the report/reader path, not
  `Frame::decode` directly.
- **Protocol validation/ordering:** lengths, payload bounds, report size, sync,
  terminator, XOR checksum, padding and error ordering match the Python reference
  (`python-zac009/zac009/frame.py:44-120`,
  `python-zac009/zac009/client.py:196-220`). Rust `validate_ack` follows the same
  order as Python `_write_record` (size → sync → `0x52` → type → key/echo → length →
  terminator → XOR → padding); `ReadResponseReader` checks first-report size/sync/
  type/key before reassembly and reports `0x52` as a structured
  `DeviceValidationError` (Python client reports it as an unexpected type — same
  rejection, more structured Rust error).
- **Provider constraints:** no `unsafe` anywhere in `crates/`; workspace lints set
  `unsafe_code = "forbid"` and crates inherit `[lints] workspace = true`; `Cargo.lock`
  contains only `zac009-*` path crates (no hardware/network dependencies).
- **Read-only defaults and open lifecycle:** `WritePolicy` defaults to `ReadOnly`
  (`session.rs:69-85`, `98-106`); `SessionConfig::new` is read-only; `Session::open`
  performs exactly one `A2/09/04` version read and no other I/O
  (`session.rs:341-363`, test `session.rs:40-84`); wrong version is rejected with no
  session returned (`session.rs:553-555`; test `session.rs:86-114`); no implicit
  EEPROM flush/mode/save/global write exists (no `A1/09` path; `RecordWrite` and
  `RoutingWrite` are Bank04-only).
- **Write plan mechanics:** plan construction is dry-run/no I/O; plan fields private;
  `ApplyConfirmation` non-cloneable and bound to session ID, plan ID, predecessor
  SHA-256 and cannot be constructed by callers (`plan.rs:505-538`,
  `session.rs:1024-1044`); missing/mismatched/wrong-kind confirmation rejected;
  stale predecessor is re-read before any write and rejected with zero write frames
  sent (`session.rs:1172-1184`; test `plan.rs:202-241`); RMW preserves unrelated
  bytes/records and sends the exact 8-byte record (`session.rs:1186-1222`;
  tests `plan.rs:462-521`).
- **Failure semantics:** timeout during send, ACK timeout, ACK rejection/mismatch,
  readback failure and readback mismatch set `WriteRecoveryState::WriteUnknownAfterTimeout`
  and fault the session; no automatic retry or rollback; further plans/reads rejected
  until explicit recovery (`session.rs:1086-1089`, `1202-1286`; tests
  `plan.rs:523-901`). `dsp_effect_verified` and `persisted_verified` are always
  `false` on session, ACK and outcome flags (`session.rs:442-452`, `plan.rs:547-556`,
  `response.rs:53-63`); `readback_matches` is distinct from ACK.
- **Field codecs/evidence:** PEQ frequency/gain/bandwidth conversions and ties-to-even
  rounding, range rejection (no clamping), NaN/inf rejection, r31 enable/polarity
  maps, gain verified window, time-alignment DCP680 hypothesis vs inferred 48 kHz
  encoding, crossover frequency range/type-code preservation, routing conservative
  lanes, globals decode/RMW unknown preservation, and the `FIELD_EVIDENCE` matrix
  classes/scopes were reviewed against Python `core.py`/`zac009_sdk` and tests; no
  overstatement of UNKNOWN fields, limiter remains unsupported/read-only
  (`LIMITER_CONTROLS_WRITABLE = false`), r34/r35/r36 read-only, r31[6]/r31[7] and
  PEQ pad bytes preserved. Evidence vocabulary matches ADR-0003 and manifest
  (`SYNTHETIC` auxiliary marker not a hardware class).
- **Fixture/Python baseline:** `python3 scripts/check_fixtures.py` exit 0; firmware
  `verified-run/input/flash_64k.bin` SHA-256
  `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` matches manifest.
  `git diff --stat 7561959..HEAD -- python-zac009` and
  `git diff --stat 55775e8..HEAD -- python-zac009` are empty; P1 commits do not touch
  `python-zac009/`, `fixtures/`, or `scripts/`. Worktree clean; `.scratch/`, `target/`
  and `__pycache__/` are untracked/ignored, not committed. No personal paths or new
  device identifiers in P1-touched files (only test placeholder serial
  `SCRIPTED-TEST` in `tests/common/mod.rs:162`).
- **Snapshot integrity:** magic/version/checksum/trailing/truncation/metadata
  validation tested; corrupt snapshots reject; metadata mismatch (firmware) prevents
  planning from a foreign snapshot (`plan.rs:929-1006`).

---

## P1 exit gate disposition

| P1 exit-gate item (roadmap §5, line 172) | Disposition | Notes |
|---|---|---|
| `cargo fmt`, clippy and test pass | **Met** | fmt/clippy exit 0; 94 Rust tests pass; Python 308 tests OK (7 skipped). |
| Protocol fixtures match reference bytes | **Met (minor coverage gap L4)** | All 25 manifest protocol fixtures cross-checked with Python reference; TEST-009/TEST-015 fixture bytes match; r17 host frame golden not yet added. |
| Every supported mutation tested via mock transport plus safety negative cases | **Not met** | Good coverage for r33 ACK/readback, stale plan, confirmation binding, timeout/ACK/readback failure/mismatch, restore, unknown records/bytes, r32 range, r33 lanes; missing negative tests for out-of-policy PEQ/r31 numeric values (B1), `ReadOnly` transport state (H1), wrong-block recovery (H2), unknown device identity (M1), and multi-record restore completion (M2). |
| No new hardware writes | **Met** | Offline only; no hardware/network deps or commands; H1/H2 remain unauthorized and not requested. |
| Evidence matrix includes exact implementation coverage | **Not met / partial** | Code `FIELD_EVIDENCE` mirrors Python and is tested; no updated Phase 1 implementation-coverage matrix doc; `docs/architecture/README.md:5` still says Phase 0; missing typed channel normalization (L3). |
| Independent review of risk controls | **Not met — CHANGES REQUIRED** | B1/H1/H2/M1/M2 must be fixed and re-reviewed. |

### Track summary

- **1A Protocol:** met (add r17 host golden vector per L4).
- **1B Field codecs:** mostly met; codecs/evidence/RMW/rounding good; typed
  channel/lane normalization missing (L3).
- **1C Session:** serialization/deadlines/ACK matching/stale-response rejection/
  immutable snapshots mostly met; H1 (transport state), H2 (recovery target) and M1
  (device identity) defects.
- **1D Safety / preset:** **not met** — B1 numeric policy bypass, H1 mutability gate
  missing, H2 recovery ambiguity, M1 unknown device, M2 multi-record restore;
  dry-run/confirmation/stale/RMW/flags/restore/partial behaviour otherwise correct;
  snapshot schema binary met, JSON/typed export deferred (L2).
- **1E QA:** partially met — malformed/short/checksum/padding/out-of-range/NaN-inf
  cases present; add B1/H1/H2/M1/M2 negatives and optionally property/fuzz tests.

---

## Commands and exact results

Environment: `/home/xdien/workspaces/zac-studio-worktrees/p1-review`, branch
`feat/zac-studio-p1-review` at `317d57a`, Linux x86_64, Rust stable (`cargo` from
`~/.cargo/bin`), Python 3.14.9 (stdlib), no Unicorn installed.

1. `PYTHON_BIN=python3 ./scripts/ci.sh` — exit 0:
   - `fixture-manifest OK: 73 fixtures, 6 metadata, 25 protocol entries`
   - Python: `Ran 308 tests in 31.556s` / `OK (skipped=7)`
   - Rust: clippy/test all pass (see per-suite below).
2. `cargo fmt --all -- --check` — exit 0.
3. `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
4. `cargo test --workspace` — exit 0, 94 passed, 0 failed, 0 ignored, 0 doc-tests:
   - `zac009-core`: `sha256::tests` 2; `crossover` 5; `evidence` 6; `globals` 6;
     `output` 9; `peq` 9; `plan` 13; `routing` 7; `session` 8; `time_alignment` 5 →
     **70 core**.
   - `zac009-protocol`: `frame` 7; `requests_responses` 16 → **23 protocol**.
   - `zac009-transport`: `transport` 1 → **1 transport**.
5. `python3 scripts/check_fixtures.py` — exit 0 (73 fixtures / 6 metadata / 25
   protocol).
6. `sha256sum verified-run/input/flash_64k.bin` —
   `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`.
7. Python reference per-module test counts (308 total): `test_client_write` 4,
   `test_core_cli` 11, `test_core_facade` 42, `test_core_import_contract` 8,
   `test_core_peq_typed` 7, `test_experiment5_gpio` 8, `test_experiments` 6,
   `test_inspector` 6, `test_limiter_verifier` 8, `test_mcu_a1_forwarding` 5,
   `test_mock_dsp` 13, `test_monitor_input_source` 14, `test_polarity_phase1` 7,
   `test_polarity_phase_limiter` 10, `test_reference_index` 18, `test_safety` 14,
   `test_sdk_metadata` 7, `test_sdk_output_routing_crossover` 10, `test_sdk_peq` 11,
   `test_sdk_peq_response` 6, `test_sdk_preset` 5, `test_sdk_time_globals` 7,
   `test_sdk_transport` 4, `test_time_alignment_phase2` 33,
   `test_time_alignment_verifier` 30, `test_zac009` 14.
8. Python skips (7):
   - 5 × `test_mcu_a1_forwarding`: `unicorn optional dependency not installed`
     (`EMULATOR_PYTHON` unset; Unicorn import fails).
   - 1 × `test_inspector.test_fallback_fixture_and_separation_on_partial`:
     `pinned workspace flash not distributed with package`.
   - 1 × `test_zac009.Export.test_pinned_defaults`: `optional original firmware is
     not distributed with library`.
9. `git diff --stat 7561959..HEAD -- python-zac009` and
   `git diff --stat 55775e8..HEAD -- python-zac009` — empty (Python source/tests
   unchanged since Phase 0 baseline).
10. `git ls-files | grep -E '(^|/)\\.scratch/|(^|/)target/'` — empty (no scratch or
    build artifacts tracked).
11. `grep -rn unsafe crates/` — no matches; `Cargo.lock` lists only `zac009-core`,
    `zac009-protocol`, `zac009-transport` (path dependencies).
12. Untracked offline probes under `.scratch/probe/` (not committed):
    - `cargo run --offline` (safety probe) confirmed: typed codecs reject PEQ
      freq 0/gain 65535/bandwidth 65535 and r31 enable 255/polarity 2; plan/validator
      accept them; wrong-block `recover_by_readback(0)` clears unknown-write state for
      block 6; two-record restore batch second plan is `StalePlan`; unknown identity
      with `AllowWrites` plans and applies.
    - `cargo run --offline --bin outofpolicy` confirmed: PEQ gain `0xFFFF` applies
      with `ack=true, readback=true, dsp=false, persisted=false`, one `A1` frame with
      payload `0703ffff70000000`.
    - `cargo run --offline --bin state` confirmed: `ConnectionState::ReadOnly`
      transport plans/applies and sends one `A1` frame (`Ok(true)`).

## Limitations

- Offline review only: no hardware/HID/USB/UART access, no network, no device
  mutation, firmware flashing or EEPROM writes. **Hardware gates H1 (read-only
  real-device comparison) and H2 (minimal approved writes/readback/restore) remain
  unauthorized and were not requested or attempted.**
- No DSP audio effect and no EEPROM persistence proof; ACK, RAM readback, audio
  effect and persistence remain distinct; all `dsp_effect_verified` and
  `persisted_verified` flags are `false` by design and were confirmed `false` in
  mock outcomes.
- Optional Unicorn MCU-forwarding regression was not run (Unicorn not installed; 5
  related Python tests skipped).
- Phase 1 build is offline/mock only; no CLI/simulator/UI or USB adapter is present
  yet, so end-to-end hardware behaviour is untested.
- This review covers commit `317d57a` only; fixes for B1/H1/H2/M1/M2 require
  re-review before Phase 1 can be closed and Phase 2 offline work begun.
