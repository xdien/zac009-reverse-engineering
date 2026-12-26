# TEST-013 prep — PEQ frequency encoding validation (H3 r17)

Prepared: 2026-12-26. Status: **STOPPED_BEFORE_HARDWARE_WRITE**.
No hardware write, batch execution, retry, power cycle or unrelated mutation
was performed for TEST-013. Fresh read-only backups were taken.

## 1. Objective

Validate that moving the r17 frequency raw word from `775` to `1250` moves the
PEQ center accordingly, holding gain raw 540 and bandwidth raw 112 constant
during the A/B/A sequence. Measure H1 and H3 Vpp at **500, 775, 1250 and
2000 Hz**. Restore all original baseline values at the end.

Bench unchanged: CH1 H1 RCA reference, CH2 H3 RCA target, Optical Left only,
Time Alignment = 0, Polarity = Normal, speaker power outputs disconnected.
Firmware `MLPH-EV1.03`. Target Bank04 block2 (H3), record r17 (`0x11`), group 4,
address 1, slot 0.

## 2. Fresh backups and baseline verification

- H3 block2: `test013-prep-b02-20261226T152700Z` — SHA-256
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  exact post-W4 baseline; r17 `07 03 51 02 70 00 00 00`, r31
  `01 00 58 02 00 00 00 06`.
- H1 block0: `test013-prep-b00-20261226T152709Z` — SHA-256
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- Backups copied locally to
  `/home/xdien/workspaces/zac009-eq-runtime-20261226/`.
- Prior TEST-012 S4 and this fresh backup match byte-for-byte; all four TEST-012
  ACKs/readback SHAs/diffs/H1 integrity passed. `persisted_verified=false`.

## 3. Static frequency-field range/encoding checks

- `parameter-map.md` Bank04: `r00..r30` layout
  `[u16 LE freq Hz][u16 LE gain raw][u16 LE Q raw][u8 pad][u8 pad]`; frequency
  is **u16 Hz**, ISO valid range **20..20000 Hz** (`VERIFIED_STATIC` layout,
  peer decoding confidence separate).
- Raw 775 = `0x0307` → LE `07 03` (current r17 bytes at block offset
  `0x88..0x89`); raw 1250 = `0x04E2` → LE `E2 04`. Both are positive u16 and
  inside `20..20000`.
- Static block evidence: baseline r18 at offset `0x90` is
  `e2 04 58 02 00 00 00 00` (freq word `E2 04` = 1250 Hz, gain raw 600, Q raw 0).
  Thus raw 1250 already exists in the same block's frequency field layout;
  runtime behavior when written into r17 remains to be validated by TEST-013.
- Runtime DSP acceptance/frequency response remains `UNKNOWN` before the test;
  no sweep, no automatic candidate scan.

## 4. A/B/A states and exact writes

All writes target r17 (`0x11`), absolute offset `0x88..0x8F`; frequency word
`0x88..0x89`, gain `0x8A..0x8B`, bandwidth `0x8C..0x8D`, pad `0x8E..0x8F`.

| State | Meaning | r17 raw | Full-block SHA-256 |
|---|---|---|---|
| S0 | current baseline: freq775, gain593, bw112 | `07 03 51 02 70 00 00 00` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| A1 | A reference: freq775, gain540, bw112 | `07 03 1C 02 70 00 00 00` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| B | B: freq1250, gain540, bw112 | `E2 04 1C 02 70 00 00 00` | `071ba05ba7e1c9eec24b9fc7199bd45b464952aba6f2d3f286fdc852fe40b2c9` |
| A2 | A repeat: freq775, gain540, bw112 | `07 03 1C 02 70 00 00 00` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| S4 | original baseline restored: freq775, gain593, bw112 | `07 03 51 02 70 00 00 00` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |

### W1 — S0 → A1 reference (set gain 593→540; freq/bw unchanged)

- Payload: `07 03 1C 02 70 00 00 00`.
- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- Diff: `0x8A: 0x51→0x1C` only.
- Expected SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- Phrase: `CONFIRM TEST-013 W1 block=2 record=0x11 gain=540 frequency=775 bandwidth=112`.

### W2 — A1 → B (move frequency raw 775→1250; gain540/bw112 fixed)

- Payload: `E2 04 1C 02 70 00 00 00`.
- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 E2 04 1C 02 70 00 00 00 37 AA`.
- Diff: `0x88: 0x07→0xE2`, `0x89: 0x03→0x04` (both bytes of frequency word).
- Expected SHA: `071ba05ba7e1c9eec24b9fc7199bd45b464952aba6f2d3f286fdc852fe40b2c9`.
- Phrase: `CONFIRM TEST-013 W2 block=2 record=0x11 frequency=1250`.

### W3 — B → A2 (restore frequency raw 1250→775; gain540/bw112 fixed)

- Payload: `07 03 1C 02 70 00 00 00`.
- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`.
- Diff: `0x88: 0xE2→0x07`, `0x89: 0x04→0x03`.
- Expected SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`.
- Phrase: `CONFIRM TEST-013 W3 block=2 record=0x11 frequency=775`.

### W4 — A2 → S4 original baseline restore (gain540→593; freq775/bw112)

- Payload: `07 03 51 02 70 00 00 00`.
- Frame: `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`.
- Diff: `0x8A: 0x1C→0x51` only.
- Expected SHA: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- Phrase: `CONFIRM TEST-013 W4 block=2 record=0x11 gain=593 frequency=775 bandwidth=112`.

Expected ACK for all four writes:
`77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA` (type 81, address 1,
slot 0, group 4, opcode 2, block 2, selector/record 17, echo 0000).

## 5. Predicted responses

Nominal standard peaking model with Q from the strongly-supported octave-style
bandwidth formula for raw112 ≈ 1.17 Oct → Q ≈ 1.20, gain raw540 nominal
−6.0 dB; fs 48 kHz inferred. Values are approximate dB relative flat, not a
calibration claim:

| State (center) | 500 Hz | 775 Hz | 1250 Hz | 2000 Hz |
|---|---:|---:|---:|---:|
| A1 (775 Hz) | −2.76 | **−6.00** | −2.49 | −0.79 |
| B (1250 Hz) | −0.85 | −2.49 | **−6.00** | −2.53 |
| B − A1 | **+1.91** | **+3.51** | **−3.51** | **−1.74** |

Key validation: A1 should be deepest at **775 Hz**; B should be deepest at
**1250 Hz**; B−A1 should be positive at 775/500 (less attenuation) and
negative at 1250/2000 (more attenuation). A2 should repeat A1; S4 should return
to the flat/no-EQ baseline. Absolute center depth may differ from nominal −6 dB
(nominal model only); judge the center location and directional pattern.

## 6. Measurement and baseline-anomaly gate

1. In S0 before W1, measure H1/H3 at 500, 775, 1250, 2000 Hz and verify the
   baseline is flat/no-EQ like TEST-012 S4 (`H3/H1 ≈ 0.99–1.00`, no strong
   775 Hz dip). **If S0 instead resembles the preserved TEST-012 S0 anomaly
   (strong 775 Hz attenuation like A1), stop before all writes** and resolve
   state/measurement chronology; do not relabel measurements.
2. After each gated write, measure H1/H3 at all four frequencies and record raw
   mVpp; archive M0–M4.
3. Normalize `H3/H1` per state/frequency; compare B vs A1 and A2 vs A1.
   Require repeatability A2≈A1; confirm B center moves to 1250 Hz.
4. No automatic retries, batch execution, power cycling or unrelated mutations.

Plan JSON: `test-013-plan.json`; predicted values:
`test-013-predictions.csv`.
