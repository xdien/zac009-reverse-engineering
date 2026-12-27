# ZAC Studio — Phase 1 Implementation & Evidence Coverage

- **Phase:** Phase 1 — Rust protocol and typed DSP core SDK (`MLPH-EV1.03`).
- **Status:** offline implementation complete; P1-05 review findings B1/H1/H2/M1/M2
  and coverage items L2–L4 addressed on `feat/zac-studio-p1-fix`; independent
  re-review pending. Hardware gates **H1** and **H2** remain **unauthorized /
  not requested**; no hardware write, probe, flash or EEPROM operation was
  performed.
- **Evidence classes:** `VERIFIED_STATIC`, `VERIFIED_RUNTIME`, `INFERRED`,
  `UNKNOWN` (plus auxiliary `SYNTHETIC` / `OFFLINE_EMULATED` fixture markers);
  per-field classes and scopes mirror `python-zac009/zac009/core.py`
  `FIELD_EVIDENCE` in `crates/zac009-core/src/evidence.rs` and are asserted by
  `crates/zac009-core/tests/evidence.rs`. ACK, RAM readback, DSP audio effect
  and EEPROM persistence are distinct; `dsp_effect_verified` and
  `persisted_verified` are always `false`.

## Implementation matrix

| Area | Status | Coverage / notes |
|---|---|---|
| 1A Protocol framing, requests, ACK/error/read parsing | **Implemented** | `crates/zac009-protocol`: USB HID long frames, strict length/sync/checksum/padding/bounds, `A1`/`A2` request codecs, `0x51` ACK, `0x52` error, `0x53` read reassembly. Golden tests include r17 (`TEST-012/010`), r31 polarity, r32 crossover, r33 routing, r35 `TEST-015`, `TEST-009` G1/block replies and firmware version. |
| 1B PEQ `r00..r30` codecs | **Implemented** | Frequency/gain/bandwidth decode/encode/RMW, no clamping, NaN/inf rejection, pad bytes `6..7` preserved. Functional runtime evidence is **H3 block 2 r17 only** for tested values (freq 775/1250 Hz, gain raw 593/540, bandwidth raw 112/224); encodings are `INFERRED`; all other bands/channels remain `UNKNOWN` for runtime verification. |
| 1B Output `r31` codecs | **Implemented** | Enable/polarity maps (`0`/`1`), verified gain window raw `480..=600`, time-alignment hypotheses kept separate (`INFERRED` 48 kHz encoding; functional `VERIFIED_RUNTIME` on H3 r17 for raw `0/5/10/20`), bytes `6..7` preserved. |
| 1B Crossover `r32`, routing `r33`, globals | **Implemented** | Crossover frequency candidate `1..=20000` Hz with type/slope bytes preserved; routing conservative lane values `{0x00, 0x64}` with lane-side parity explicitly a hypothesis; G0/G1/G2 decode/RMW preserving unknown bytes. |
| 1B Typed channels & routing lanes | **Implemented** | `ChannelId` (`H1..H10` / `1..=10` ↔ internal Bank04 block `0..=9`, rejects `0`, `11+`, bool-like/non-ASCII strings) and `normalize_lanes` (unique sorted lanes `0..=7`), mirroring Python `normalize_channel` / `normalize_lanes`. |
| 1C Session lifecycle & transport | **Implemented (offline)** | Version-gated open (`MLPH-EV1.03` exact), one version read on open, serialized reads/writes/deadlines, strict response-key matching, immutable snapshots. Device VID/PID policy expected `0x0483:0x5750` (configurable for mock transports); unknown/mismatched identity is forced read-only and write ops return structured `DeviceIdentityUnverified`; identity is revalidated before planning/confirm/apply and immediately before `A1` send. |
| 1C Transport mutability gate | **Implemented (offline)** | Planning/confirmation/apply require `ConnectionState::Ready`; `ReadOnly` allows reads and recovery readback but rejects all write operations with zero `A1` frames (`TransportNotReady`). `Disconnected` blocks reads/recovery too. |
| 1D Write plans, confirmation, RMW, stale check | **Implemented** | Dry-run plan with private fields, deterministic SHA-256 plan ID, non-forgeable session/plan/predecessor-bound confirmation, immediate predecessor re-read and stale rejection before send, exact 8-byte record write, ACK validation, full-block readback, RMW preservation of unrelated block/record bytes, no blind retry/rollback. |
| 1D Write value policy gate | **Implemented** | `validate_record_mutation` (and apply defensive revalidation) enforces: PEQ `r00..r30` freq `20..=20000` Hz, gain raw `0..=1200`, bandwidth raw `0..=1000`, bytes `6..7` unchanged; `r31` enable/polarity `{0,1}`, gain raw `480..=600`, time raw `{0,5,10,20}`, bytes `6..7` unchanged; `r32` freq `1..=20000`, type/slope bytes preserved; `r33` lanes `{0x00,0x64}`. Out-of-policy values are rejected with structured field/value/range errors, never clamped and no frame sent. |
| 1D Explicit operator experimental override | **Deferred** | No silent override exists. A future typed, operator-approved experimental-range option (e.g. broader `r31` gain/time) must be represented in plan options/ID/assessment; conservative P1 rejects out-of-range values. |
| 1D Recovery & restore | **Implemented** | Fault/unknown-after-timeout latch; `recover_by_readback` accepts only the ambiguous block for `WriteUnknownAfterTimeout` (`RecoveryBlockMismatch` otherwise, state retained); generic read-fault recovery remains. `plan_next_restore_block` re-reads the live block and plans one differing record at a time; `restore_block_status` reports matching/pending per record. `plan_restore_block` is explicitly preview-only (shared predecessor, not sequentially applicable). No false atomicity. |
| 1D Snapshot / export | **Implemented (binary P1) / Deferred (portable)** | `ZACBLK01` / `ZACDEV01` binary snapshot with version, bounds, geometry, SHA-256 per block and trailer validation; mode is always `None` (unknown, never inferred). Portable JSON and typed-field export are **deferred** to a later phase (roadmap §7 preset portability, P3). |
| 1D Global/EEPROM/config mutations | **Unsupported** | No `A1/09` path, no global write, mode/profile selection, EEPROM save/flush, power-cycle or reset; snapshot captures G0/G1/G2 read-only. |
| 1E Offline negative/edge coverage | **Implemented** | Malformed/short/checksum/padding/bounds, stale/mismatched responses, stale plans, confirmation binding, timeout/ACK/readback failure/mismatch, out-of-policy PEQ/r31/r32/r33 values across all plan/restore/stepwise paths, `ReadOnly`/identity transitions, recovery block mismatch, multi-record stepwise restore partial failure. Property/fuzz testing beyond these cases is deferred. |

## Unsupported / read-only and UNKNOWN items

| Item | Classification | Notes |
|---|---|---|
| `r34`/`r35`/`r36` records (incl. limiter candidates) | **Unsupported / read-only** | Rejected by mutation policy (`LIMITER_CONTROLS_WRITABLE = false`); decoders expose raw/preserved bytes only. Limiter semantics remain `UNKNOWN`. |
| Bank03 diagnostic blocks | **Unsupported / read-only** | Readable via read path; never sent to peer, no audio-control write API; MCU semantics `UNKNOWN`. |
| `r31` bytes `6..7` | **UNKNOWN** | Preserved byte-for-byte; not EQ bypass/enable or preset semantics. |
| `r32` filter type/slope/family | **UNKNOWN** | Preserved byte-for-byte; only frequency words change. |
| `r33` even/odd lane side mapping | **UNKNOWN / INFERRED hypothesis** | Only conservative `{0x00, 0x64}` values writable; no physical connector claim. |
| PEQ calibration/range beyond tested H3 r17 values | **UNKNOWN** | Static candidate/software ranges gate writes; only tested values have runtime evidence. |
| Time-alignment maximum delay, exact encoding, persistence | **UNKNOWN** | Encoding `raw/48000` is `INFERRED`; only `{0,5,10,20}` writable; EEPROM persistence unproven. |
| Device mode/profile mapping | **UNKNOWN** | Session/snapshot mode is always `None`; never inferred from bytes. |
| DSP audio effect / EEPROM persistence verification | **UNKNOWN (by design)** | Always reported `false`; ACK/readback are distinct states. |

## Hardware gates

- **H1 (read-only real-device comparison):** **unauthorized / not requested /
  not performed.**
- **H2 (minimal approved writes/readback/restore):** **unauthorized / not
  requested / not performed.**
- All Phase 1 verification is offline with scripted mock transports and the
  preserved Python reference test suite; Python SDK source is unchanged.
