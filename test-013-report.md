# TEST-013 — PEQ frequency raw775↔1250 A/B/A report

Prepared 2026-12-26. Bench: CH1 H1 RCA reference, CH2 H3 RCA target,
Optical Left only, Time Alignment = 0, Polarity = Normal, speaker power
outputs disconnected. Firmware `MLPH-EV1.03`. Target Bank04 block2 r17
(`0x11`), group 4, address 1, slot 0.

## Current state

**S4_BASELINE_RESTORED** — W1–W4 executed and verified; bench returned to
exact baseline (r17 `07 03 51 02 70 00 00 00`, block SHA
`b5bd743a…a9165f`). Operator measurements M0–M4 at 500, 775, 1250, 2000 Hz
remain pending before closing TEST-013. No further writes planned.
`persisted_verified=false`.

## W1 — S0 → A1 reference (executed 2026-12-26T23:39Z)

- A power outage occurred after the previous connection failure and before
  this write; after reconnect, the pre-W1 live dry-run readback still matched
  the verified S0 baseline SHA exactly. No write occurred before W1.
- Operator confirmation phrase:
  `CONFIRM TEST-013 W1 block=2 record=0x11 gain=540 frequency=775 bandwidth=112`.
- Tool: `test-013-eq-frequency.py w1 --backup runs/test013-prep-b02-20261226T152700Z --execute`.
- Dry-run verified predecessor S0 SHA `b5bd743a…a9165f`, target A1 SHA
  `8fa97471…ff997e`, diff only `0x8A: 0x51→0x1C`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 70 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W1 backups: `post-t013-w1-b02-20261226T233919Z`, H1
  `post-t013-w1-b00-20261226T233925Z`.

## W2 — A1 → B frequency 1250 (executed 2026-12-26T23:44Z)

- Operator confirmation phrase:
  `CONFIRM TEST-013 W2 block=2 record=0x11 frequency=1250`.
- Tool: `test-013-eq-frequency.py w2 --backup runs/test013-prep-b02-20261226T152700Z --execute`.
- Dry-run verified predecessor A1 SHA `8fa97471…ff997e`, target B SHA
  `071ba05b…40b2c9`, diffs `0x88: 07→E2`, `0x89: 03→04`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 E2 04 1C 02 70 00 00 00 37 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `E2 04 1C 02 70 00 00 00` (gain raw 540, freq raw 1250,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `071ba05ba7e1c9eec24b9fc7199bd45b464952aba6f2d3f286fdc852fe40b2c9`.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W2 backup: `post-t013-w2-b02-20261226T234419Z`.

## W3 — B → A2 frequency 775 restore (executed 2026-12-26T23:48Z)

- Operator confirmation phrase:
  `CONFIRM TEST-013 W3 block=2 record=0x11 frequency=775`.
- Tool: `test-013-eq-frequency.py w3 --backup runs/test013-prep-b02-20261226T152700Z --execute`.
- Dry-run verified predecessor B SHA `071ba05b…40b2c9`, target A2 SHA
  `8fa97471…ff997e`, diffs `0x88: E2→07`, `0x89: 04→03`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 70 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
  (matches A1 repeat state).
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W3 backup: `post-t013-w3-b02-20261226T234837Z`.

## W4 — A2 → S4 baseline restore (executed 2026-12-26T23:51Z)

- Operator instruction: `Chuyển baseline s0`; confirmation phrase:
  `CONFIRM TEST-013 W4 block=2 record=0x11 gain=593 frequency=775 bandwidth=112`.
- Tool: `test-013-eq-frequency.py w4 --backup runs/test013-prep-b02-20261226T152700Z --execute`.
- Dry-run verified predecessor A2 SHA `8fa97471…ff997e`, target baseline S4
  SHA `b5bd743a…a9165f`, diff only `0x8A: 0x1C→0x51`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 51 02 70 00 00 00` (baseline gain593/freq775/bw112);
  r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  byte-identical to original baseline.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W4 backups: `post-t013-w4-b02-20261226T235146Z`,
  `post-t013-w4-b00-20261226T235148Z`.
- All W1–W4 ACKs/readback SHAs/diffs/H1 integrity verified; final baseline
  restoration exact. No further writes planned.

## Pending measurements before closure

- Operator measurements M0/S0, M1/A1, M2/B, M3/A2, M4/S4 at 500, 775, 1250,
  2000 Hz remain needed to determine whether frequency raw 775↔1250 moves the
  center as predicted. Do not claim frequency validation before archive.
- No M0/S0 Vpp sweep was supplied before W1; baseline state was verified by
  full-block hash only, not by a response measurement. Preserve this limitation
  and do not relabel later S0 observations; the prior TEST-012 S0 anomaly
  remains unresolved.
- No automatic retries, batch writes, power cycling, or unrelated mutations.
