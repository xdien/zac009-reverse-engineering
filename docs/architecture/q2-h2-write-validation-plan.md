# Q2 — H2 hardware-write validation plan (OFFLINE ONLY)

Status: **preparation only. H2 is `NOT_REQUESTED`; real-device writes
remain blocked.** Nothing in this document authorizes connecting to
hardware, opening `/dev/hidraw*`, or sending any write frame to a real
device. The shipped Qt bridge guard `E_H2_NOT_REQUESTED`
(`crates/zac009-qtbridge/src/q1.rs`) is unchanged by this work and is
asserted by tests in the new harness crate.

Deliverable implemented here: an **offline emulator harness**
(`crates/zac009-h2-harness`) that rehearses the exact H2 procedure
against `zac009-simulator` (in-memory `SimulatorTransport`) so that a
future, separately owner-authorized hardware run reuses a proven
sequence, evidence schema, and rollback discipline.

## 1. Scope and authorization gate

H2 (minimal write / readback / restore on the real ZAC-009) requires a
**separate, explicit owner authorization** for the exact scope, recorded
before any real-transport code path exists. Until that authorization:

* the Qt bridge refuses every physical-commit command with
  `E_H2_NOT_REQUESTED` (14 forbidden names: `apply_to_device`, `apply`,
  `write`, `write_to_device`, `restore_to_device`, `restore`,
  `preset_restore_to_device`, `execute_plan`, `plan_apply`,
  `firmware_flash`, `reset_device`, `factory_reset`, `set_globals`,
  `set_routing_mode`) — verified unchanged by
  `crates/zac009-h2-harness/tests/offline_harness.rs`;
* the harness accepts **only** `Session<SimulatorTransport>` — there is
  no generic-transport entry point and **no dependency on
  `zac009-usb`** in the harness crate, so a real hidraw transport cannot
  be substituted without adding a new, separately reviewed code path;
* harness writes additionally require an explicit single-run test-only
  arming token (`OFFLINE-EMULATOR-H2-VALIDATION`; binary `--arm` flag or
  `HarnessArming::grant_test_token()`). Disarmed ⇒ every case `BLOCKED`,
  zero `A1` frames. This token is a *test* arming concept — it is **not**
  owner authorization for H2 on hardware.

A future hardware enablement (post-authorization only) would: (a) add a
separately reviewed real-transport constructor behind an
authorization-record check; (b) keep the same matrix, backup, evidence
schema and rollback logic, changing only the transport label to
`real_hardware`; (c) re-run the full offline suite first. That step is
out of scope here and must not be inferred from this document.

## 2. Design: backup, readback, restore, rollback

The harness reuses the existing core primitives unchanged
(`zac009-core` `Session` / `WritePlan` / safety policy, `zac009-cli`
`plan`/`apply --confirm` semantics):

1. **Baseline backup (read-only).** Capture all 10 Bank04 blocks
   (296 B each) plus the 24-byte globals blob (G0+G1+G2) in one coherent
   read sweep. Record per-block SHA-256, whole-Bank04 SHA-256,
   globals SHA-256 and whole-device SHA-256, firmware version and serial
   — persisted as a `zac009-h2-backup-v1` manifest
   (`Backup::to_json`, `crates/zac009-h2-harness/src/backup.rs`).
   Globals are backed up but **never written** (no core global
   device-write path exists).
2. **Plan (dry-run, zero frames).** For one parameter, compute the
   alternate record with the typed core patcher (RMW over the baseline
   record, preserving every unrelated byte) and build a
   `WritePlan` via `Session::plan_record_write`. Core mutation policy
   revalidates ranges/reserved bytes; the harness additionally checks
   that the planned byte diff is confined to the target field bytes and
   is non-empty.
3. **Arming.** Refuse to proceed unless the run is armed (§1).
4. **Apply (emulator).** `Session::confirm_plan` + `Session::apply`:
   predecessor re-read (stale ⇒ refuse, no send), one 8-byte `A1` record
   write, strict ACK validation, full-block readback comparison. All
   `A1` frames are counted from the simulator protocol log
   (`frame_counts`) and attributed per case.
5. **Readback verification (independent).** Re-read the block; decoded
   field value must equal the alternate, and the whole-block diff must
   be confined to the field bytes. ACK alone is never success.
6. **Restore.** `Session::plan_restore_record` from the baseline
   snapshot + `Session::apply_restore`; then verify the whole block is
   **byte- and hash-identical** to baseline.
7. **Rollback (on any verification failure).** No blind retry, ever:
   core `Session` latches `WriteUnknownAfterTimeout` for ambiguous
   outcomes. The harness (a) recovers only via the explicit
   `recover_by_readback` of the affected block, taking its bytes as the
   live truth; (b) if the block differs from baseline, performs exactly
   one explicit restore apply; (c) records `rollback_performed`,
   `restored_to_baseline` and the resulting hashes. If recovery is
   impossible (transport down), the case is recorded `FAIL` with
   `restored_to_baseline=false` — never silently retried or assumed.

ACK, RAM readback, measured audio effect and verified EEPROM
persistence are distinct states throughout: the harness records only
`ack_received` / `ram_readback_matches`; `dsp_effect_verified` and
`persisted_verified` are always `false`.

## 3. Per-parameter verification matrix

Source of truth: `zac009-core` evidence (`FIELD_EVIDENCE`,
`validate_record_mutation`) encoded in
`crates/zac009-h2-harness/src/matrix.rs` (`VERIFIED_PARAMETER_MATRIX`).
Each row writes **only inside the runtime-tested scope**; the alternate
is the deterministic other tested value. Broader candidate/software
ranges are documentation only and are never written.

| # | id | channel (block) | record/field | verified raw values (legal harness window) | deterministic alternate | documented candidate range (never written) | evidence |
|---|---|---|---|---|---|---|---|
| 1 | `peq.freq.h3.r17` | H3 (2) | r17 +0..1 `eq.freq` | {775, 1250} Hz | other of {775,1250} | 20..20000 Hz | VERIFIED_RUNTIME TEST-013 |
| 2 | `peq.gain.h3.r17` | H3 (2) | r17 +2..3 `eq.gain` | {540, 593} | other of {540,593} | 0..1200 (software) | VERIFIED_RUNTIME TEST-010/012/013 |
| 3 | `peq.bandwidth.h3.r17` | H3 (2) | r17 +4..5 `eq.bandwidth` | {112, 224} | other of {112,224} | 0..1000 (software) | VERIFIED_RUNTIME TEST-012 |
| 4 | `output.enable.h8` | H8 (7) | r31 +0 `output.enable` | {0, 1} | 1 − baseline | — | VERIFIED_RUNTIME TEST-008A |
| 5 | `output.polarity.h3` | H3 (2) | r31 +1 `output.polarity` | {0, 1} | 1 − baseline | — | VERIFIED_RUNTIME H3 A/B/A |
| 6 | `output.gain.h8` | H8 (7) | r31 +2..3 `output.gain` | {480, 600} | other endpoint | 480..600 (verified window) | VERIFIED_RUNTIME TEST-006 |
| 7 | `output.time_alignment.h3` | H3 (2) | r31 +4..5 `output.time_alignment` | {0, 5, 10, 20} | first other tested value | — (u16 is transport only) | VERIFIED_RUNTIME H3 (encoding INFERRED) |
| 8 | `crossover.hpf_freq.h8` | H8 (7) | r32 +0..1 `crossover.hpf_freq` | {60, 1000} Hz | other of {60,1000} | 1..20000 Hz | VERIFIED_RUNTIME TEST-002/004 |
| 9 | `crossover.lpf_freq.h8` | H8 (7) | r32 +4..5 `crossover.lpf_freq` | {100, 16000} Hz | other of {100,16000} | 1..20000 Hz | VERIFIED_RUNTIME TEST-001 |
| 10 | `routing.lane0.h8` | H8 (7) | r33 lane 0 | {0, 100} (0x00/0x64) | 100 − baseline | — | VERIFIED_RUNTIME TEST-004/005 |

Explicitly **excluded** (never written; preserved byte-for-byte):
limiter records r34/r35 and r36 (UNKNOWN/opaque at the MCU;
`LIMITER_SUPPORTED=false`, core rejects r34..r36 writes before any
frame); r31 bytes 6..7 (`eq_on`/`eq_preset`, UNKNOWN on ZAC); crossover
type/slope/filter-code bytes r32[2,3,6,7] (DCP680 candidates only);
all globals G0/G1/G2 including master volume, source/mode and the G1
gate byte (no core global device-write path; read-only in Q1); PEQ pad
bytes r00..r30 +6..+7; untested bands/channels; `time_alignment`
max-delay/persistence claims (UNKNOWN).

## 4. Exact procedure (per parameter)

1. Confirm harness armed (test token); if not, stop — `BLOCKED`, 0 `A1`.
2. Read baseline block; assert byte-identity with the backup manifest.
   Mismatch ⇒ stop (`BLOCKED`, stale oracle), 0 `A1`.
3. Decode baseline field raw; assert it is in the verified set (§3).
   Otherwise stop (`BLOCKED`), 0 `A1`.
4. Compute alternate (deterministic other tested value); patch via core
   codec; build + policy-validate the single-record plan; assert the
   byte diff is confined to the field bytes and non-empty.
5. Apply once (confirm-bound). Record `A1` attribution from the log.
6. Verify ACK **and** independent readback: decoded value == alternate,
   whole-block diff confined to field bytes.
7. Restore the baseline record (explicit restore plan + apply).
8. Verify restored whole block is byte/hash-identical to baseline.
9. Emit the evidence row (§6). `PASS` only if 5–8 all succeed.

Abort immediately (stop the case, rollback per §2.7, record `FAIL`) on:
stale predecessor, policy refusal, ACK rejection/mismatch, readback
mismatch or failure, restore failure, transport disconnect, or any diff
escaping the field bytes. Never retry a write blindly; never proceed to
the next parameter after an unrecovered unknown state on the same
session (reopen/recover explicitly first).

## 5. Fault / rollback drills (offline, implemented)

Each drill targets one representative case with a write-targeted
simulator fault, on a fresh session; all must end `FAIL` (never `PASS`)
with rollback attempted and attributable `A1` accounting:

| drill | case | fault mechanics | required outcome |
|---|---|---|---|
| NACK | `output.gain.h8` | `0x52` reply, no dispatch | FAIL; ACK rejected; recover+verify baseline (restored) |
| Timeout | `output.time_alignment.h3` | no ACK (pre-dispatch) | FAIL; unknown latched; recovery readback proves baseline (restored) |
| Corrupt readback | `peq.gain.h3.r17` | post-write read payload XOR | FAIL; ACK ok but readback mismatch; rollback restores |
| Drop ACK report | `crossover.hpf_freq.h8` | dispatched, ACK dropped | FAIL; unknown; recovery shows applied; rollback restores |
| Bad ACK checksum | `output.polarity.h3` | dispatched, ACK corrupted | FAIL; ACK rejected; rollback restores |
| Disconnect | `routing.lane0.h8` | transport dies on send | FAIL; restored=false honestly recorded (no silent retry) |

Observed offline result (this change): 10/10 clean cases `PASS`
(2 `A1` each: apply+restore); 6/6 drills `FAIL` closed; 5 drills
restored chip RAM to baseline identity via rollback, disconnect drill
honestly `restored_to_baseline=false`; 28 `A1` frames attributable on
the main device. See §7 for the test-asserted numbers.

## 6. Evidence schema

One JSON document (`zac009-h2-evidence-v1`, `RunEvidence::to_json`):
`schema`, `kind`, `status: OFFLINE_EMULATOR_ONLY`,
`h2_authorized_on_real_hardware: false`, `real_device_write_guard:
E_H2_NOT_REQUESTED`, `transport` (`simulator_emulator` here; a future
authorized hardware run would use `real_hardware` — never conflated),
timestamps, the `zac009-h2-backup-v1` baseline manifest, summary counts
(`parameters_total/pass/fail/blocked`, `total_a1_frames`,
`total_a2_frames`), and one row per case (`ParameterEvidence`):
parameter id, field, channel/block/record/offset, transport label,
baseline/alternate raw, pre/post/restored record hex, pre/post/restored
block SHA-256, changed block offsets, verification flags
(`ack_received`, `ram_readback_matches`, `restored_to_baseline`,
`rollback_performed`, plus always-false `dsp_effect_verified` /
`persisted_verified` with the distinct-states note),
`a1_frames_attributable`, result (`PASS`/`FAIL`/`BLOCKED`), notes,
timestamp. A future owner-authorized hardware run reuses this schema
verbatim with the transport label changed.

Binary: `zac009-h2-harness [--arm <token>] [--out <path.json>]`
(no real-hardware flag exists by design).

## 7. Verification performed for this change (offline only)

* `cargo test -p zac009-h2-harness` — new: 4 unit + 6 integration tests
  (disarmed⇒BLOCKED/0 `A1`; armed suite 10 `PASS` + 6 drill `FAIL` with
  rollback; single-case flow; unsupported r34..r36 refused pre-frame;
  Qt guard `E_H2_NOT_REQUESTED` unchanged for all 14 forbidden names).
* Workspace `cargo test`, `cargo fmt --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `git diff --check` — results and exact
  counts recorded in the commit/report (prior Q1 baseline: 408 Rust
  tests; combined with H1 audited-capture tooling (+8) and this harness
  (+10) the workspace now has 426 tests, all passing; no test weakened).
* No `/dev/hidraw` access, no real USB, no AppImage rebuild, no Tauri
  changes (Tauri diff vs `492e9ac` empty).

## 8. Independent review requirements (before any hardware step)

1. Reviewer re-runs the offline suite + workspace gates and confirms
   10 `PASS` / 6 `FAIL`-closed drills with exact `A1` accounting.
2. Reviewer confirms the harness crate has no path to a real transport
   (no `zac009-usb` dependency; only `SimulatorTransport` accepted) and
   that the Qt guard is byte-unchanged.
3. Reviewer confirms excluded scope (§3) is enforced by core policy
   tests (r34..r36, r31[6..7], r32 codes, globals never written).
4. Any future real-hardware enablement requires its own reviewed change
   + recorded owner authorization; this document alone authorizes
   nothing.

## 9. Current status

`H2 NOT_REQUESTED`. Offline harness + runbook prepared; **no hardware
write validation has been performed or claimed**. Next gate: owner
decision on H2 authorization scope (separate from this offline work),
plus the still-pending H1 formal 15-block export (AUTHORIZED read-only · 0/15, device not attached).
