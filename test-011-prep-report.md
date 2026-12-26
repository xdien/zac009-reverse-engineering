# TEST-011 prep — EQ bypass candidate `r31[6]` A/B/A (H3 block 2)

Prepared: 2026-12-26. Status: **STOPPED_BEFORE_HARDWARE_WRITE**.
No hardware writes, A1 commands, EEPROM changes, firmware flashing, automatic
execution, retries, power cycling or unrelated mutations were performed for
TEST-011. This is a dry-run plan only.

## 1. Scope and preconditions

Bench (unchanged):

- CH1: H1 RCA reference; CH2: H3 RCA target; Optical Left only; Time Alignment =
  0; Polarity = Normal; speaker power outputs disconnected.
- Target: Bank04 block 2 (H3); 296-byte block; group 4; address 1; slot 0.
- Firmware bench: `MLPH-EV1.03`.
- H1 block0 must remain SHA-256
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  (`eq-prep-b00-20261226T133324Z`).
- Current verified H3 baseline must match SHA-256
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
  (`eq-prep-b02-20261226T133322Z`; restored at `2026-12-26T14:07:59Z`).
- r17 baseline `07 03 51 02 70 00 00 00`; r31 baseline
  `01 00 58 02 00 00 00 06` (`r31[6]=00`).
- Persistence is not verified (`persisted_verified=false`); no power cycle is
  part of this plan.

The experiment is a four-write A/B/A sequence, each write individually approved:

1. W1 — set r17 gain raw 593→540 (`NEG6`) while keeping `r31[6]=0`; this is
   state **A1**.
2. W2 — change **only** `r31[6]` `0→1` while leaving r17 gain=540; this is
   state **B**.
3. W3 — restore **only** `r31[6]` `1→0`; this is state **A2**.
4. W4 — restore r17 gain raw 540→593; this is final baseline **S0**.

No write is batched with another. If any step fails ACK/readback/SHA checks,
stop; do not automatically retry. The restore procedure is W3 followed by W4
(or direct restoration from the verified baseline backup if a write is
aborted, subject to a separate operator-approved single write).

## 2. State table — payloads, diffs, full-block SHA-256

Record offsets in Bank04 block 2:

- r17 (`0x11`) at `0x88..0x8F`; gain low byte at absolute `0x8A`.
- r31 (`0x1F`) at `0xF8..0xFF`; `r31[6]` at absolute `0xFE`.

| State | Meaning | r17 raw | r31 raw | Full-block SHA-256 | Diff vs previous state |
|---|---|---|---|---|---:|
| S0 | baseline | `07 03 51 02 70 00 00 00` | `01 00 58 02 00 00 00 06` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | — |
| A1 (S1) | r17 gain=540, r31[6]=0 | `07 03 1C 02 70 00 00 00` | `01 00 58 02 00 00 00 06` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` | `0x8A: 51→1C` |
| B (S2) | r17 gain=540, r31[6]=1 | `07 03 1C 02 70 00 00 00` | `01 00 58 02 00 00 01 06` | `d7ee05aa6f48c11cea89b9820b1af497e6c90d41b3397e834ca96b9fb3fe6280` | `0xFE: 00→01` |
| A2 (S3) | r17 gain=540, r31[6]=0 | `07 03 1C 02 70 00 00 00` | `01 00 58 02 00 00 00 06` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` | `0xFE: 01→00` |
| S4 | baseline restored | `07 03 51 02 70 00 00 00` | `01 00 58 02 00 00 00 06` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `0x8A: 1C→51` |

Full-block diffs against baseline S0:

- A1: only `0x8A: 0x51→0x1C`.
- B: `0x8A: 0x51→0x1C` and `0xFE: 0x00→0x01`.
- A2: only `0x8A: 0x51→0x1C`.
- S4: empty (exact baseline).

All other bytes remain unchanged; H1 must be unchanged after every step.

## 3. Exact A1 frames and expected ACKs

Host framing is `77 77 77 EE <body> <xor8(body)> AA`; A1 body begins
`A1 01 00 04 02 <record> 00 00 08 00` followed by 8 payload bytes.

### W1 — S0 → A1 (r17 gain=540, r31[6]=0)

- Payload: `07 03 1C 02 70 00 00 00`
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`
- Expected ACK object: `type=81`, `group=4`, `block=2`, `record=17`, `echo=0000`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
- Expected post SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
- Change: `0x8A: 51→1C` (record `0x11`, offset +2)
- **Exact phrase for W1:** `CONFIRM TEST-011 W1 block=2 record=0x11 gain=540 r31[6]=0`

### W2 — A1 → B (only r31[6] 0→1; r17 gain stays 540)

- Payload: `01 00 58 02 00 00 01 06`
- TX frame: `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 01 06 ED AA`
- Expected ACK object: `type=81`, `group=4`, `block=2`, `record=31`, `echo=0000`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 1F 00 00 00 00 49 AA`
- Expected post SHA: `d7ee05aa6f48c11cea89b9820b1af497e6c90d41b3397e834ca96b9fb3fe6280`
- Change: `0xFE: 00→01` (record `0x1F`, byte +6); r17 unchanged
- **Exact phrase for W2:** `CONFIRM TEST-011 W2 block=2 record=0x1F r31[6]=1 r17_gain=540`

### W3 — B → A2 (only r31[6] 1→0; r17 gain stays 540)

- Payload: `01 00 58 02 00 00 00 06`
- TX frame: `77 77 77 EE A1 01 00 04 02 1F 00 00 08 00 01 00 58 02 00 00 00 06 EC AA`
- Expected ACK: `type=81`, `group=4`, `block=2`, `record=31`, `echo=0000`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 1F 00 00 00 00 49 AA`
- Expected post SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
- Change: `0xFE: 01→00` (record `0x1F`, byte +6)
- **Exact phrase for W3:** `CONFIRM TEST-011 W3 block=2 record=0x1F r31[6]=0 r17_gain=540`

### W4 — A2 → S4 baseline (restore r17 gain=593; r31[6]=0)

- Payload: `07 03 51 02 70 00 00 00`
- TX frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`
- Expected ACK: `type=81`, `group=4`, `block=2`, `record=17`, `echo=0000`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
- Expected post SHA: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
- Change: `0x8A: 1C→51`; block returns exactly to baseline
- **Exact phrase for W4:** `CONFIRM TEST-011 W4 block=2 record=0x11 gain=593 r31[6]=0`

## 4. Execution protocol and safety gates

For each write, before sending:

1. Re-read firmware version and H1 block0; require firmware `MLPH-EV1.03` and H1
   SHA `df8fc0...9afa`.
2. Re-read H3 block2 and require exact predecessor state SHA from the table.
   If it does not match, stop (`REFUSED_UNEXPECTED_STATE`) without sending.
3. Verify the precomputed frame and expected post SHA internally; require the
   operator phrase for that single write exactly.
4. Send exactly one A1 write, never retry automatically.
5. Verify ACK fields/echo, read back full block2 and H1; require exact expected
   block SHA and H1 unchanged. On any mismatch, stop and mark
   `RESTORE_REQUIRED`; do not send another write automatically.

Backup/restore:

- Pre-existing verified baseline backup
  `eq-prep-b02-20261226T133322Z/block-04-b02.bin` and H1
  `eq-prep-b00-20261226T133324Z/block-04-b00.bin` remain the restore reference.
- After each successful write, a read-only post-state backup is taken and
  SHA-checked before the next measurement/write.
- Planned restore is W3 then W4. Do not power-cycle; `persisted_verified=false`.

## 5. Measurement plan

Keep all bench/source/scope settings unchanged. Measure **H1 and H3 Vpp at both
775 Hz and 2000 Hz** at each state. Record both raw values; normalize H3/H1
before comparing states.

| Measurement point | State | Frequencies (Hz) | Purpose |
|---|---|---|---|
| M0 | S0 baseline | 775, 2000 | baseline reference; also re-check 2000 not in TEST-010 sweep |
| M1 | A1 after W1 | 775, 2000 | NEG6 with r31[6]=0 |
| M2 | B after W2 | 775, 2000 | effect of changing only r31[6] 0→1 |
| M3 | A2 after W3 | 775, 2000 | A repeatability after returning r31[6]=0 |
| M4 | S4 after W4 | 775, 2000 | confirm baseline restoration |

Interpretation rules:

- Compare normalized `(H3/H1)` at each frequency: `M2` vs `M1` tests whether
  changing `r31[6]` alone changes the response; `M3` vs `M1` tests
  repeatability; `M4` vs `M0` checks restoration.
- 775 Hz probes the r17 band center; 2000 Hz probes outside that band and
  detects a global/other-band effect if `r31[6]` alters overall EQ.
- A change at only one frequency is not enough to assign semantics such as
  "bypass", "enable", "all-band" or "polarity"; preserve raw outcomes and
  classify only what is observed. No effect at these two points would not prove
  `r31[6]` has no effect elsewhere.
- `r31[6]` semantics on ZAC remain `UNKNOWN` until this A/B/A is measured.

## 6. Static Q investigation (parallel note)

Read-only DCP680 static analysis (`q-encoding-static-analysis.md`) found:

- DCP680's band-record word `+4` is converted as
  `Oct_octaves = raw*0.01 + 0.05` (constants 0.01/0.05 in PE `.rdata`; setter
  `FUN_0047a1d0`); `raw=112` displays as `1.17 Oct` (`%0.2fOct` formatter).
- Under a standard RBJ bandwidth-to-Q conversion, 1.17 oct ≈ Q 1.20, which
  does not match the TEST-010 fitted Q≈1.55; this is DCP680 static only, not
  ZAC runtime truth.
- **ZAC Q encoding remains `UNKNOWN`**; TEST-010's Q≈1.55 is a coarse
  fixed-center fit (RMS ≈0.77 dB), not a calibration. No Q writes are included
  in TEST-011.
