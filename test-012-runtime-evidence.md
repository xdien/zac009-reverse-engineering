# TEST-012 — PEQ bandwidth r17[4:6] runtime evidence (closed)

Closed: 2026-12-26. Bench: CH1 H1 RCA reference, CH2 H3 RCA target, Optical
Left only, Time Alignment = 0, Polarity = Normal, speaker power outputs
disconnected. Firmware `MLPH-EV1.03`. Target Bank04 block 2, record r17
(`0x11`), group 4, address 1, slot 0. `persisted_verified=false`.

## 1. Write/readback/ACK audit (verified 2026-12-26)

| Step | Phrase | Frame | ACK | Full-block diff vs S0 | Post SHA-256 |
|---|---|---|---|---|---|
| W1 S0→A1 | `CONFIRM TEST-012 W1 block=2 record=0x11 gain=540 bandwidth=112` | `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA` | type 81, addr 1, slot 0, group 4, opcode 2, block 2, sel/rec 17, echo 0000 | `0x8A 51→1C` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| W2 A1→B | `CONFIRM TEST-012 W2 block=2 record=0x11 bandwidth=224` | `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 E0 00 00 00 45 AA` | type 81, addr 1, slot 0, group 4, opcode 2, block 2, sel/rec 17, echo 0000 | `0x8A 51→1C`, `0x8C 70→E0` | `934c3f4329e05915f4b69df38d46b37d771df9f07db193ddc9b841c2e5826c34` |
| W3 B→A2 | `CONFIRM TEST-012 W3 block=2 record=0x11 bandwidth=112` | `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA` | type 81, addr 1, slot 0, group 4, opcode 2, block 2, sel/rec 17, echo 0000 | `0x8A 51→1C`, `0x8C E0→70` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| W4 A2→S4 | `CONFIRM TEST-012 W4 block=2 record=0x11 gain=593 bandwidth=112` | `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA` | type 81, addr 1, slot 0, group 4, opcode 2, block 2, sel/rec 17, echo 0000 | none (exact baseline) | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |

- Predecessor/target SHAs and prepared frames matched on every step; each write
  sent once; readbacks returned exact target SHAs. W4 block is byte-identical
  to prepared baseline S0 SHA and the fresh TEST-013 prep backup SHA.
- H1 block0 SHA before/after every write:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`; post-W1
  backup confirms unchanged.
- Post-step backups: W1 `post-t012-w1-b02-20261226T150920Z`, W2
  `post-t012-w2-b02-20261226T151551Z`, W3
  `post-t012-w3-b02-20261226T151924Z`, W4
  `post-t012-w4-b02-20261226T152248Z`. Fresh TEST-013 read-only backups:
  `test013-prep-b02-20261226T152700Z` (SHA `b5bd743a…a9165f`) and
  `test013-prep-b00-20261226T152709Z` (H1 SHA `df8fc0fd…9afa`).
- `writes_sent=1` each; `readback_verified=true` each; `persisted_verified=false`.

## 2. Operator measurements (mVpp, original values preserved)

Archived verbatim in `test-012-measurements.csv`:

| State | H1@500 | H3@500 | H1@775 | H3@775 | H1@1250 | H3@1250 |
|---|---:|---:|---:|---:|---:|---:|
| S0 | 352 | 269 | 340 | 190 | 352 | 277 |
| A1 | 352 | 269 | 340 | 190 | 352 | 273 |
| B | 352 | 217 | 340 | 190 | 352 | 220 |
| A2 | 352 | 269 | 340 | 190 | 352 | 273 |
| S4 | 352 | 348 | 340 | 336 | 352 | 352 |

Normalized response `H3/H1`, dB change vs A1:
`20*log10((H3/H1)_state / (H3/H1)_A1)`:

- S0: `0.0000 dB @500`, `0.0000 dB @775`, `+0.1263 dB @1250`.
- A1: `0.0000`, `0.0000`, `0.0000`.
- B: **`−1.8659 dB @500`, `0.0000 dB @775`, `−1.8748 dB @1250`**.
- A2: `0.0000`, `0.0000`, `0.0000`.
- S4: `+2.2365 dB @500`, `+4.9517 dB @775`, `+2.2076 dB @1250`
  (restored response near flat relative to A1 EQ).

## 3. Findings and model residuals

- **Bandwidth functionality — `VERIFIED_RUNTIME`**: with gain raw 540,
  frequency raw 775 held fixed, changing bandwidth raw 112→224→112 increased
  attenuation on both sides of 775 Hz; A1/A2 repeats identical raw readings
  (repeatability); B differs at 500/1250 but not at 775.
- **Octave bandwidth candidate — strongly supported (`HYPOTHESIS`, not exact
  calibration)**: nominal standard peaking predictions (fs 48 kHz assumed, gain
  −6 dB/Q from `raw*0.01+0.05` Oct formula) predict B−A1
  `−1.938 dB @500`, `0 @775`, `−2.009 dB @1250`; measured
  `−1.8659`, `0`, `−1.8748`; RMS residual **0.0882 dB** over the three points.
- **Direct Q candidate (`Q=raw/100`) — contradicted under tested conditions**:
  predicted B−A1 `+1.741 @500`, `0 @775`, `+1.6383 @1250`; RMS residual
  **2.9070 dB**, and direction is opposite the observed increase in
  attenuation. Do not claim direct Q encoding for ZAC beyond this disproof.
- Exact octave encoding formula/scale, absolute Q calibration, valid DSP raw
  range beyond `112` and `224` tested, multi-frequency replication and all
  channels/bands remain **incompletely calibrated / `UNKNOWN`**.

## 4. S0 anomaly (preserved, unresolved)

- The S0 row does **not** resemble the flat restored baseline seen in S4:
  S0 normalized `H3/H1` at 775 Hz is `190/340 = 0.5588`, matching A1 exactly;
  at 500 Hz `269/352` also equals A1 exactly; at 1250 Hz `277/352` differs from
  A1 by only `+0.1263 dB`.
- S4 instead shows `348/352`, `336/340`, `352/352` — consistent with restored
  flat/no-EQ baseline expected from baseline block SHA `b5bd743a…`.
- Verified chronology: prep backup and readbacks show baseline block was exact
  at S0 (pre-W1) and exact again after W4; no hidden write occurred in the
  script. Therefore S0 table cannot be silently relabeled or discarded.
- Possible causes include measurement-order/labeling mismatch or actual DSP
  state differing from the block at the time of the S0 measurement; the data
  do not distinguish them. Classification: **anomaly/`UNKNOWN`**, original S0
  values preserved in CSV and report.
- A1/B/A2 remain independently useful: they share verified gain 540, freq 775,
  bw 112 states with A1=A2 repeatability and identical bench/signal chain.
- Follow-up precaution for TEST-013: measure the new baseline before W1 and
  verify the flat baseline response vs the prior flat S4 response; if a
  strongly attenuated/NEG6-like S0 recurs, stop before write and resolve
  measurement/state chronology rather than relabeling.

## 5. Closure

TEST-012 is **closed** with bench at exact S4 baseline and no further planned
writes. TEST-013 preparation is separate and stops before hardware writes.
