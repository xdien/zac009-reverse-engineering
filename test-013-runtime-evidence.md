# TEST-013 — PEQ frequency-shift runtime evidence (closed)

Closed: 2026-12-26. Bench as reported: CH1 H1 RCA reference, CH2 H3 RCA
target, Optical Left only, Time Alignment = 0, Polarity = Normal, speaker
power outputs disconnected. Firmware `MLPH-EV1.03`. Target Bank04 block2 r17
(`0x11`), group 4, address 1, slot 0. No further hardware writes authorized.

## 1. Write / ACK / SHA / H1 audit

| Step | r17 payload | Full-block diff | Post block SHA-256 |
|---|---|---|---|
| S0 baseline | `07 03 51 02 70 00 00 00` | — | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| W1 gain540 | `07 03 1C 02 70 00 00 00` | `0x8A 51→1C` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| W2 freq1250 | `E2 04 1C 02 70 00 00 00` | `0x88 07→E2`, `0x89 03→04` | `071ba05ba7e1c9eec24b9fc7199bd45b464952aba6f2d3f286fdc852fe40b2c9` |
| W3 freq775 | `07 03 1C 02 70 00 00 00` | `0x88 E2→07`, `0x89 04→03` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| W4 baseline | `07 03 51 02 70 00 00 00` | `0x8A 1C→51` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |

- All four writes returned ACK type `81`, address `1`, slot `0`, group `4`,
  opcode `2`, block `2`, selector/record `17`, echo `0000`; readback matched
  each expected full-block SHA and `readback_verified=true`.
- H1 block0 SHA before/after every write and in pre/post backups:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- r31 remained `01 00 58 02 00 00 00 06`; only r17 low word/gain bytes changed;
  no other block bytes changed. Final W4 byte-identical to S0 baseline.
- `persisted_verified=false`; no power-cycle persistence claim. A power outage
  occurred before W1 and the pre-W1 dry-run still matched S0 full-block SHA;
  this is not an EQ-state persistence test.

## 2. Operator measurements and normalized response

Original mVpp values are archived in `test-013-measurements.csv`. Normalized
response uses `H3/H1`; `delta_db_vs_A1 = 20 log10((H3/H1)_state/(H3/H1)_A1)`.

| State | 500 Hz | 775 Hz | 1250 Hz | 2000 Hz |
|---|---:|---:|---:|---:|
| S0 | 0.0000 | 0.0000 | 0.0000 | 0.0000 |
| A1 | 0.0000 | 0.0000 | 0.0000 | 0.0000 |
| **B** | **+1.8277** | **+3.1482** | **−3.1482** | **−1.4876** |
| A2 | 0.0000 | −0.1028 | 0.0000 | +0.1066 |
| S4 | +2.3358 | +4.9517 | +2.2076 | +0.7210 |

- B moves the selective attenuation to **1250 Hz** (deepest at 1250 Hz;
  A1 deepest at 775 Hz). Direction at all four points matches the predicted
  frequency-center shift.
- Against the published nominal standard-peaking predictions
  (`+1.907, +3.51, −3.51, −1.741 dB`), residuals are
  `−0.0793, −0.3618, +0.3618, +0.2534 dB`; RMS **0.2882 dB**
  (`test-013-model-residuals.csv`). This is nominal model support, not a full
  calibration.
- A2−A1 maximum absolute normalized difference **0.1066 dB**; S4−S0 maximum
  absolute difference **0.1028 dB**. S0 in this dataset is flat unlike the
  preserved TEST-012 S0 anomaly; that earlier anomaly remains unresolved and
  is not relabeled here. A S0 sweep was not recorded before W1 in the write
  log; archive the operator-supplied table as-is.

## 3. Consolidated PEQ classification

### Frequency-shift functionality — `VERIFIED_RUNTIME` (H3 r17 only)

TEST-013 on H3 Bank04 block2 r17, fixed gain raw540 and bandwidth raw112:
moving frequency raw `775↔1250` moved the selective-attenuation center from
775 Hz to 1250 Hz with repeatable A/B/A (A2−A1 ≤0.1066 dB), RMS residual
0.2882 dB against nominal predictions, verified ACK/SHA/diffs/H1 and exact
baseline restore. Limited to the tested H3 r17 bench/firmware/values
`{775,1250}` Hz.

- Numerical encoding: raw u16 little-endian frequency in Hz is **`INFERRED`**
  (layout/fields static, observed ladder and TEST-013 behavior support it; not
  a full-range numerical calibration).
- Transport range: u16 wire field `0..65535` is encoding/transport only,
  **not** a hardware operating range.
- Documented/static candidate range: ISO/peer `20..20000 Hz`; **not** all
  values runtime-verified.
- Verified hardware operating range: only `775` and `1250` Hz on H3 r17 under
  TEST-013 conditions. All 310 bands/channels are **not** independently
  verified.

### Gain functionality — `VERIFIED_RUNTIME`, numerical encoding `INFERRED`

TEST-010 on H3 r17 changed raw gain `593→540` (`0.1 dB/raw`, 600≈0 dB
candidate) and measured center attenuation −5.1068 dB at 775 Hz vs nominal
−5.3 dB; TEST-012/013 held raw 540 fixed and observed selective attenuation.
Functional gain effect at tested values is runtime-supported; exact linear
0.1 dB/raw calibration and arbitrary gain values remain `INFERRED`, not a
full calibration. Static software range metadata and raw transport are
distinguished from verified tested values `{540,593}` on H3 r17.

### Bandwidth functionality — `VERIFIED_RUNTIME`, encoding strongly supported `HYPOTHESIS`

TEST-012 on H3 r17 changed raw bandwidth `112→224→112` at fixed gain540/freq775:
B−A1 normalized `−1.8659 dB@500`, `0.0000@775`, `−1.8748 dB@1250`, A repeats
identical. Tested bandwidth effect is runtime-verified. Octave model
`raw*0.01+0.05` (112→1.17 Oct, 224→2.29 Oct) had nominal RMS residual
0.0882 dB vs direct `Q=raw/100` RMS 2.9070 dB/opposite direction. Exact
encoding/formula and range remain `INFERRED`/incompletely calibrated; tested
hardware values only `{112,224}` on H3 r17.

## 4. Limits retained

- No r31[6] EQ bypass mapping: TEST-011 showed no observable amplitude effect
  at tested points and its semantics remain `UNKNOWN`.
- Only 10 blocks × 31 EQ records exist; only H3 block2 r17 was tested here.
- `persisted_verified=false`; EEPROM retention, all outputs/bands, +6 dB
  headroom, full gain/bandwidth/frequency ranges and exact Q calibration
  remain unverified. No additional hardware writes are authorized.
