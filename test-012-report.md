# TEST-012 — PEQ bandwidth encoding runtime report (H3 r17)

Prepared/executed: 2026-12-26. Target: H3 Bank04 block 2, record r17 (`0x11`),
group 4, address 1, slot 0. Firmware `MLPH-EV1.03`.

## Current state

**CLOSED — S4 BASELINE RESTORED** — W1–W4 executed and verified; bench
returned to exact baseline (r17 `07 03 51 02 70 00 00 00`, block SHA
`b5bd743a…a9165f`). Measurements archived; octave-bandwidth model strongly
supported, direct Q=raw/100 contradicted, exact encoding/range limitations
recorded. See `test-012-runtime-evidence.md` for audit, residuals and the
preserved S0 anomaly. No further writes planned.

## W1 — S0 → A1 reference (executed 2026-12-26T15:09Z)

- Operator confirmation phrase:
  `CONFIRM TEST-012 W1 block=2 record=0x11 gain=540 bandwidth=112`.
- Tool: `test-012-eq-bandwidth.py w1 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor baseline `b5bd743a…a9165f`, target A1
  `8fa97471…ff997e`, diff only `0x8A: 0x51→0x1C`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 70 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`,
  matching target/prepared SHA.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W1 backups:
  `post-t012-w1-b02-20261226T150920Z` (block SHA `8fa97471…ff997e`),
  `post-t012-w1-b00-20261226T150926Z` (H1 SHA `df8fc0fd…9afa`).

## W2 — A1 → B bandwidth 224 (executed 2026-12-26T15:15Z)

- Operator confirmation phrase:
  `CONFIRM TEST-012 W2 block=2 record=0x11 bandwidth=224`.
- Tool: `test-012-eq-bandwidth.py w2 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor A1 SHA `8fa97471…ff997e`, target B SHA
  `934c3f43…826c34`, diff only `0x8C: 0x70→0xE0`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 E0 00 00 00 45 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 E0 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 224); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `934c3f4329e05915f4b69df38d46b37d771df9f07db193ddc9b841c2e5826c34`,
  matching target/prepared SHA.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W2 backup: `post-t012-w2-b02-20261226T151551Z` (block SHA
  `934c3f43…826c34`).

## W3 — B → A2 bandwidth 112 restore (executed 2026-12-26T15:19Z)

- Operator confirmation phrase:
  `CONFIRM TEST-012 W3 block=2 record=0x11 bandwidth=112`.
- Tool: `test-012-eq-bandwidth.py w3 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor B SHA `934c3f43…826c34`, target A2 SHA
  `8fa97471…ff997e`, diff only `0x8C: 0xE0→0x70`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 1C 02 70 00 00 00` (gain raw 540, freq raw 775,
  bandwidth raw 112); r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`,
  matching A1 reference (A/B/A repeatability state).
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W3 backup: `post-t012-w3-b02-20261226T151924Z` (block SHA
  `8fa97471…ff997e`).

## W4 — A2 → S4 baseline restore (executed 2026-12-26T15:22Z)

- Operator instruction: `S4 — Restore`.
- Confirmation phrase:
  `CONFIRM TEST-012 W4 block=2 record=0x11 gain=593 bandwidth=112`.
- Tool: `test-012-eq-bandwidth.py w4 --backup runs/test012-prep-b02-20261226T145421Z --execute`.
- Dry-run verified predecessor A2 SHA `8fa97471…ff997e`, target S4 baseline
  SHA `b5bd743a…a9165f`, diff only `0x8A: 0x1C→0x51`.
- TX frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  selector/record `17`, echo `0000`; `ack_ok=true`.
- Readback r17: `07 03 51 02 70 00 00 00` (baseline gain593, freq775, bw112);
  r31 unchanged `01 00 58 02 00 00 00 06`.
- Readback full-block SHA-256:
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  byte-identical to verified baseline.
- H1 block0 before/after unchanged:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- `writes_sent=1`, `write_attempted=true`, `readback_verified=true`,
  `persisted_verified=false`.
- Post-W4 backup: `post-t012-w4-b02-20261226T152248Z` (block SHA
  `b5bd743a…a9165f`).

## Closure summary (2026-12-26)

- Bench at exact S4 baseline; all four ACKs, predecessor/target SHA, diffs
  and H1 integrity verified; full-block restoration byte-identical to baseline.
- Measurements archived in `test-012-measurements.csv` and
  `test-012-runtime-evidence.md`.
- B−A1 normalized response: **−1.8659 dB @500 Hz**, **0.0000 dB @775 Hz**,
  **−1.8748 dB @1250 Hz**. A1=A2 identical. Increasing bandwidth raw 112→224
  increased attenuation both sides of center → bandwidth functionality
  `VERIFIED_RUNTIME`.
- Model residuals over the three frequencies: octave-bandwidth model RMS
  **0.0882 dB** (strong support, not exact calibration); direct Q=raw/100
  RMS **2.9070 dB** and wrong direction (contradicted under tested conditions).
- **S0 anomaly preserved, not relabeled/discarded**: S0 readings match A1
  within 0.13 dB (e.g. 190/340 at 775 Hz), unlike flat restored S4
  (336/340). Verified block chronology says S0 was baseline; cause unresolved
  (`UNKNOWN`). A1/B/A2 remain independently useful. TEST-013 must re-check
  baseline flatness before any write.
- Exact octave encoding/absolute Q/valid DSP raw range beyond 112/224 remain
  incomplete/`UNKNOWN`; `persisted_verified=false`; no power cycle/EEPROM test.
