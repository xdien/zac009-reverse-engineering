# ZAC-009 — Experimental Evidence Summary (TEST-001 … TEST-008A + Master Volume)

Consolidated from the committed reports in the repository root:

- `test-001-report.md`, `test-002-report.md`, `test-003-report.md`
- `test-004-report.md`, `test-005-report.md`, `test-006-report.md`
- `test-007-prep-report.md`, `test-008a-report.md`
- `test-009-prep-report.md`, `test-009-report.md`, `TEST-009_Master_Volume.txt`
- `test-003-hpf-code.py`, `test-001-h8-lpf.py`, `test-004-lane-write.py`,
  `test-005-config-write.py`, `test-006-gain-write.py`,
  `test-008a-prep-m1.py`, `test-008a-m2.py`, `test-009-g1-write.py`

**Bench unit:** USB HID `0483:5750`, serial `497521743638`, firmware
`MLPH-EV1.03`. All writes used the single-write, ACK/echo/XOR/readback/diff
procedure with slot 0 and no automatic retry. **Every functional result below
applies only to the tested output (H8, Bank04 block 7) and the tested values;
anything not listed as tested remains `UNKNOWN`.**

USB/tooling checks (ACK `0x51`, readback diff confined to the target record,
block SHA-256, global snapshots) were performed by the bench scripts. Audio,
oscilloscope and listening results were reported by the owner and are marked
**user-reported**; where a committed report does not contain a measurement, its
provenance is stated explicitly instead of presenting it as recorded runtime
evidence.

---

## 1. Summary table

| Test | Question | Write / protocol action | Readback proof | Functional result | Classification |
|---|---|---|---|---|---|
| TEST-001 | r32 LPF frequency | `A1/04/07/20` HPF 60 Hz, LPF 16000 → 100 Hz (`3C 00 00 01 80 3E 00 01` → `3C 00 00 01 64 00 00 01`) | Diff only `0x104` `0x80→0x64`, `0x105` `0x3E→0x00`; rollback byte-exact | User heard **bass only** at LPF 100 Hz; full range after rollback | LPF word consumed + Hz interpretation: `VERIFIED_RUNTIME` (tested 16000/100 Hz, H8) |
| TEST-002 | r32 HPF frequency | `A1/04/07/20` HPF 60 → 1000 Hz (`E8 03 00 01 80 3E 00 01`) | Diff only `0x100` `0x3C→0xE8`, `0x101` `0x00→0x03`; restored 60 Hz in TEST-004 step 1, byte-exact | TEST-003 baseline at HPF 1000 Hz (user-reported scope trace) shows 250/500 Hz at noise floor vs 275/329 mV at 1000/2000 Hz | HPF word consumed + Hz interpretation: `VERIFIED_RUNTIME` (tested 60/1000 Hz, H8) |
| TEST-003 | r32+3 HPF filter code | `A1/04/07/20` code `0x01→0x03` at HPF 1000 Hz | Diff only `0x103` `0x01→0x03`; rollback byte-exact to `0x01` | User-reported follow-up in TEST-004 handoff (`test-4.md`, 2026-12-23T11:33Z): steeper transition, ~7.5 dB lower at 750 Hz after noise-floor estimation | Code byte consumed: `INFERRED` (user-reported, not in committed test-003-report); no dB/oct, family or order claim |
| TEST-004 | r33 routing matrix | `A1/04/07/21` lanes 0..7 written one at a time, plus restore of r32 to 60 Hz baseline | Each diff confined to r33 (7 bytes first, then 2 bytes per lane); SHA table recorded | User-confirmed lane signals: 0 L, 1 R, 2 L, 3 R, 4 L, 5 R, 6 L, 7 R (amplitude to verify) | r33 write path: `VERIFIED_RUNTIME`; lane semantics `INFERRED` |
| TEST-005 | r33 mixing gain / normalization | `A1/04/07/21` configs T0 (all off) → T5 (all on) | T5 returns block 7 to baseline SHA `f30966…` | RMS 530 → 1060 → 1610 → 2150 mV (T1..T4/T5): +6.02 / +9.65 / +12.16 dB; 4 Left lanes ≈ +11.89 dB Vpp | In-phase summing ≈ linear, no normalization observed in T4/T5: `INFERRED` (limits below) |
| TEST-006 | r31 output gain word | `A1/04/07/1F` raw 600/570/540/510/480 | Only `0xFA–0xFB` moved; word wraps across `0x100` | RMS 529/372/265/189/134 mV → 0.00/−3.06/−6.00/−8.94/−11.93 dB (formula `(raw−600)/10`, deviation < 0.1 dB) | `VERIFIED_RUNTIME` raw 480..600, H8; raw 600 = 0 dB reference |
| TEST-007 | r00..r30 EQ per-field words | `A1/04/07/13` r19 E1 gain 600→510, E2 freq 1600→2500, E3 Q 112→224, E4 Q 224→311; rollback to E0 in TEST-008A | Final E4 state `C4 09 FE 01 37 01 00 00`; rollback diff `0x98..0x9D` to `40 06 58 02 70 00 00 00` | Word offsets confirmed: freq `0x98–0x99`, gain `0x9A–0x9B`, Q/bandwidth `0x9C–0x9D` (u16; high byte moved at E4) | Offsets/widths `VERIFIED_RUNTIME`; gain/bandwidth scaling `INFERRED` |
| TEST-008A | r31+0 output enable/mute | `A1/04/07/1F` M1 `0x01→0x00`, M2 `0x00→0x01` | M1 diff only `0xF8` `0x01→0x00`; M2 diff only `0xF8` `0x00→0x01`; SHA returns to pre-M1 `e1480f…` | M1: H8 fully silent (user); M2: audio restored (user) | `VERIFIED_RUNTIME` 0x00/0x01, H8 only |
| TEST-009 | G1 master volume | `A1/09/05` G1 word0 raw 66 → 60 → 54 → 48 → 42, then restore 66 | Only `G1[0]` changed per write; G0/G2 and Bank04 block 7 SHA unchanged | RMS 536/271/134/70 mV → 0 / −5.92 / −12.04 / −17.68 dB; raw 42 written but unmeasured (26 mV noise floor) | `VERIFIED_RUNTIME` raw 48..66, H8; whole range and all-output effect `UNKNOWN` |

---

## 2. Per-test details and provenance

### TEST-001 — H8 LPF validation (`test-001-report.md`)

- Write: `A1 01 00 04 07 20 00 00 08 00 3C 00 00 01 64 00 00 01 D3 AA`;
  ACK `0x51` with echo `01 00 04 07 20 00 00`.
- Readback diff exactly two bytes (`0x104: 0x80→0x64`, `0x105: 0x3E→0x00`);
  after SHA `5d4ee4…6bf96d`.
- User observation (message 2026-12-23T10:38:52Z / rollback request):
  *"Haha chỉ nghe âm trầm"* — only bass audible with LPF at 100 Hz.
- Rollback at `2026-12-23T10:39:37Z`: two bytes reversed, full 296-byte block
  matched the pre-write backup (`f30966…ba13e4`); user confirmed full-range at
  10:41Z.
- Limit: only 16000 Hz and 100 Hz tested on H8; other frequencies and other
  outputs `UNKNOWN`.

### TEST-002 — HPF validation (`test-002-report.md`)

- Write: `77 77 77 EE A1 01 00 04 07 20 00 00 08 00 E8 03 00 01 80 3E 00 01 DE AA`
  (HPF `0x03E8` = 1000 Hz; LPF kept 16000 Hz).
- Readback diff exactly two bytes (`0x100: 0x3C→0xE8`, `0x101: 0x00→0x03`);
  after SHA `84d3ae…facebb`.
- The committed `test-002-report.md` ends at "No rollback executed. Waiting for
  manual audio validation." **The committed report contains no explicit
  "sub-only" measurement.** Audio evidence that survives in the repo is the
  TEST-003 baseline table (below), taken with HPF 1000 Hz, LPF 16000 Hz, and
  user-reported on an oscilloscope: 250 Hz = 160 mV and 500 Hz = 165 mV (at the
  160 mV silence/noise floor), 1000 Hz = 275 mV, 2000 Hz = 329 mV, 4000 Hz =
  285 mV.
- Restore to 60 Hz happened in TEST-004 step 1 (`2026-12-23T11:35:58Z`):
  diff `0x100: 0xE8→0x3C`, `0x101: 0x03→0x00`; block back to original baseline
  `f30966…ba13e4`.
- Limit: only 60 Hz and 1000 Hz tested on H8; the nominal filter slope/family
  is not established by TEST-002.

### TEST-003 — HPF filter code validation (`test-003-report.md` + user follow-up)

- Write: `A1 01 00 04 07 20 00 00 08 00 E8 03 00 03 80 3E 00 01 DC AA`
  (only `r32+3` changed `0x01→0x03`, HPF fixed 1000 Hz).
- Readback diff one byte (`0x103: 0x01→0x03`); after SHA `7dc253…0f033d`.
- Committed report records the Filter 01 baseline table and ends with "Filter 03
  measurement pending; no interpretation assigned yet."
- **User-reported follow-up (provenance: user-supplied TEST-004 handoff
  document `test-4.md`, delivered in chat at 2026-12-23T11:33:45Z; not in the
  committed test-003-report):** *"Thay đổi HPF filter code từ 01 sang 03 tạo
  vùng chuyển tiếp dốc hơn. Tại 750 Hz, filter 03 suy giảm khoảng 7,5 dB so
  với filter 01 sau khi ước tính loại bỏ nhiễu nền. Chưa xác định được độ dốc
  danh định, filter family hoặc filter order."* (Code 01→03 produces a
  steeper transition; at 750 Hz ~7.5 dB lower after noise-floor subtraction;
  nominal dB/oct, family and order undetermined.)
- Rollback at `2026-12-23T11:27:24Z`: `0x103: 0x03→0x01`, block SHA back to
  `84d3ae…facebb` (HPF stayed at 1000 Hz until TEST-004 restore).
- Limit: no dB/oct, filter family or filter order may be reported as verified;
  only codes `0x01` and `0x03` were tried, on H8.

### TEST-004 — Bank04 r33 routing matrix mapping (`test-004-report.md`)

- Preparation restored r32 to full-range baseline `3C 00 00 01 80 3E 00 01`
  (diff 2 bytes, block byte-identical to original backup).
- Single-lane writes `A1 01 00 04 07 21 00 00 08 00 <lane pattern> <xor> AA`;
  each ACK `0x51` echo `01 00 04 07 21 00 00`. Each diff was confined to r33:
  7 bytes on the first write from all-`0x64`, then 2 bytes per later lane
  (previous lane `0x64→0x00`, new lane `0x00→0x64`). r31/r32/r34/r35, EQ and
  G0/G1/G2 unchanged.
- Lane SHAs after lanes 1..7: `7ea97d…21f7d9`, `e457e7…797929`,
  `916645…270da`, `90631c…2d6f`, `98ca67…4dff5`, `94ee60…f7c4`,
  `174b6d…beddf`.
- **User-verified lane mapping (Bluetooth listening):** lane 0 Left, 1 Right,
  2 Left, 3 Right, 4 Left, 5 Right, 6 Left, 7 Right (lane 7 amplitude to
  verify). All lanes produced 250 Hz, 1000 Hz and 5000 Hz on H8; lane 5 was
  not bass-only under these conditions; front/rear/surround physical names are
  not determined.
- Limit: lane semantics are `INFERRED`; the ZAC MCU passes r33 verbatim to the
  peer DSP. `0x00`/`0x64` are the only values used by Core SDK v0.1.

### TEST-005 — Routing matrix mixing gain and normalization (`test-005-report.md`)

| Config | Lanes | Payload | RMS (mV) | Vpp (mV) | RMS vs T1 | Vpp vs T1 |
|---|---|---|---:|---:|---:|---:|
| T0 | all-off | `00` × 8 | 0 | 285 | noise floor | noise floor |
| T1 | lane 0 | `64 00 00 00 00 00 00 00` | 530 | 1550 | 0.00 dB | 0.00 dB |
| T2 | 0,2 | `64 00 64 00 00 00 00 00` | 1060 | 3000 | +6.02 dB | +5.74 dB |
| T3 | 0,2,4 | `64 00 64 00 64 00 00 00` | 1610 | 4500 | +9.65 dB | +9.26 dB |
| T4 | 0,2,4,6 | `64 00 64 00 64 00 64 00` | 2150 | 6090 | +12.16 dB | +11.89 dB |
| T5 | all-on | `64` × 8 | 2150 | 6090 | +12.16 dB | +11.89 dB |

- T5 returned r33 to `64` × 8 and block 7 SHA to baseline
  `f30966…ba13e4`; no rollback write was needed.
- User-reported conclusions: in-phase lanes sum approximately linearly; four
  Left lanes produced about +11.89 dB (Vpp; +12.16 dB RMS from reported
  values); **no normalization by active-lane count was observed in T4/T5**.
- Limits: do not claim "no limiter/normalization under all conditions";
  out-of-phase signals, clipping, other source levels, other output blocks,
  other records and other modes are `UNVERIFIED`.
- G0 was observed as `0x04` during some tests and `0x02` during others with no
  mode/source write sent; G1/G2 stayed unchanged.

### TEST-006 — r31 output gain calibration (`test-006-report.md`)

| Raw | Formula `(raw−600)/10` | RMS (mV) | Vpp (mV) | RMS rel. to 600 | Deviation from formula |
|---:|---:|---:|---:|---:|---:|
| 600 | 0.0 dB | 529 | 1560 | 0.00 dB | 0.00 dB |
| 570 | −3.0 dB | 372 | 1150 | −3.06 dB | −0.06 dB |
| 540 | −6.0 dB | 265 | 840 | −6.00 dB | 0.00 dB |
| 510 | −9.0 dB | 189 | 670 | −8.94 dB | +0.06 dB |
| 480 | −12.0 dB | 134 | 490 | −11.93 dB | +0.07 dB |

- Writes `A1 01 00 04 07 1F 00 00 08 00 <8-byte r31> <xor> AA`; ACK
  `77 77 77 EE 51 01 00 04 07 1F 00 00 00 00 4C AA`. Only the u16 LE gain word
  (`0xFA–0xFB`) moved; crossing the `0x100` boundary changed two bytes.
- Formula `gain_db = (raw − 600) / 10` verified on H8 for raw 480..600 with
  deviation below 0.1 dB; raw 600 is the 0 dB reference.
- Limit: raw > 600, raw < 480, clipping and other output blocks/modes remain
  `UNVERIFIED`; Core SDK rejects out-of-window gain values.

### TEST-007 — Parametric EQ fields (`test-007-prep-report.md` + TEST-008A rollback)

- Prep restored r31 to raw 600 and verified r19 baseline
  `40 06 58 02 70 00 00 00` (candidate decode: freq raw 1600, gain raw 600,
  Q raw 112, bytes 6–7 zero). E0 baseline sent **no write**.
- Stages registered: E1 gain 600→510 (`40 06 FE 01 70 00 00 00`), E2 frequency
  1600→2500 (`C4 09 FE 01 70 00 00 00`), E3 Q 112→224
  (`C4 09 FE 01 E0 00 00 00`), E4 Q 224→311 (`C4 09 FE 01 37 01 00 00`).
- The committed `test-007-prep-report.md` records the preparation and E0 state.
  The E4 state is recorded in `test-008a-report.md` (before SHA `458bbe…10609`,
  r19 `C4 09 FE 01 37 01 00 00`) and the rollback diff there shows
  `0x98:C4→40`, `0x99:09→06`, `0x9A:FE→58`, `0x9B:01→02`, `0x9C:37→70`,
  `0x9D:01→00` — proving the frequency word at `+0..1`, gain word at `+2..3`
  and a **u16** Q/bandwidth word at `+4..5` (high byte moved at E4).
- Limit at TEST-007 time: no bench-measured response curve/dB result for the EQ
  stages was in the committed reports. Later TEST-010 adds an 11-point H3 r17
  amplitude sweep (see below). The data-based codec guesses
  `raw = round(600 + dB*10)` (gain; strongly supported but not fully
  calibrated) and `raw = round(oct*100)` (bandwidth) remain `HYPOTHESIS` for
  ZAC; DCP680 static analysis instead maps field `+4` as
  `Oct = raw*0.01 + 0.05` (raw 112 → 1.17 Oct), which cannot be assumed for
  ZAC. Bytes `+6..7` are `UNKNOWN` and preserved.

### TEST-008A — r31+0 output enable/mute (`test-008a-report.md`)

- M1 (`A1 01 00 04 07 1F 00 00 08 00 00 00 58 02 00 00 00 06 E8 AA`):
  diff only `0xF8: 0x01→0x00`; after SHA `1d4505…e5a391`. User reported H8
  completely silent.
- M2 (`... 01 00 58 02 00 00 00 06 E9 AA`): diff only `0xF8: 0x00→0x01`;
  SHA returns to `e1480f…b9cc6d`. User confirmed audio restored.
- Limit: only `0x00`/`0x01` on H8 verified; internal "mute" vs "channel
  disable" is not separable by audio alone; other values and other outputs
  `UNKNOWN`. Static analysis: the ZAC MCU has no consumer for `r31+0`; it is
  interpreted by the peer DSP.

### TEST-009 — G1 Master Volume (`test-009-report.md`, `TEST-009_Master_Volume.txt`)

- Read baseline G0 `04 00 03 00 00 00 00 00`, G1 `42 00 19 00 00 32 01 00`,
  G2 `06 0C 0F 12 16 17 00 00`, block 7 SHA `e1480f…b9cc6d`.
- Write protocol: `A1 01 00 09 05 00 00 08 00 <8-byte G1> <xor> AA`, ACK
  `77 77 77 EE 51 01 00 09 05 00 00 00 00 00 5C AA` (echo `01 00 09 05 00 00 00`).
  Only `G1[0]` (low byte of word0) changed each step; G0/G2 and Bank04 block 7
  SHA were unchanged.
- Ladder: G0 raw 66 → G1 raw 60 → G2 raw 54 → G3 raw 48 → G4 raw 42 (written,
  not measured: expected ≈34 mV vs 26 mV noise floor) → RESTORE raw 66
  (`2026-12-23T14:33:11Z`, status `RESTORED_G1_RAW_66`).

| Raw | RMS (mV) | Measured dB vs raw 66 | Formula `raw−66` | Absolute deviation |
|---:|---:|---:|---:|---:|
| 66 | 536 | 0.00 dB | 0 dB | 0.00 dB |
| 60 | 271 | −5.92 dB | −6 dB | +0.08 dB |
| 54 | 134 | −12.04 dB | −12 dB | −0.04 dB |
| 48 | 70 | −17.68 dB | −18 dB | +0.32 dB |

- Per-step slope over the 3 intervals is 0.987 / 1.020 / 0.940 dB per raw step,
  i.e. deviation from −1 dB/raw **≤ 0.06 dB/step**. The formula `raw − 66` is an
  approximation: its absolute deviation is not ≤ 0.09 dB at raw 48 (it is
  0.32 dB there).
- Limit: measurements at H8 only, one source/level, raw 48..66 only; raw 42
  unmeasured; whole-range law, raw < 48, raw > 66, whether raw 0 is a mute and
  whether every output follows are `UNKNOWN`. Core SDK v0.1 exposes Master
  Volume read-only.

### TEST-010 — Parametric EQ single-band r17 runtime (`test-010-runtime-evidence.md`)

- Baseline H3 block2 SHA `b5bd743a…a9165f`; H1 block0 SHA `df8fc0fd…9afa`.
  NEG6 writes r17 `07 03 51 02 70 00 00 00` → `07 03 1C 02 70 00 00 00`
  (`gain raw 593→540`), diff only `0x8A:51→1C`, ACK type 81, block SHA
  `8fa97471…ff997e`. Restores returned exactly to baseline SHA; H1 unchanged
  throughout; r31 remained `0100580200000006` (`r31[6]=0`).
- Operator sweep: 11 frequencies 500–1250 Hz (mVpp H1/H3 before/after).
  Normalized `ΔdB = 20 log10((NEG6_H3/H1)/(Restored_H3/H1))`; deepest sample
  at 775 Hz = **−5.1068 dB**; encoded gain delta prediction −5.3 dB.
  All raw/normalized values in `test-010-measurements.csv`.
- Classifications: `VERIFIED_RUNTIME` for frequency-selective H3 attenuation
  on r17 with r31[6]=0 (limited to this bench/record/sweep), and for byte/SHA/
  H1/ACK audit. `HYPOTHESIS` (strong support) for gain `0.1 dB/raw` with
  `600≈0 dB`, 775 Hz center consistency, and fixed-center fit Q≈1.55/RMS
  0.77 dB. `UNKNOWN`: Q raw encoding, exact calibration, flags +6/+7, other
  bands/channels, 230 vs 180 mVpp replay discrepancy, and persistence
  (`persisted_verified=false`). No +6 dB/headroom test was performed.
- DCP680 static Q investigation: raw field+4 `112` maps via `raw*0.01+0.05`
  to 1.17 Oct (not Q=1.12); standard conversion ≈Q1.20 does not match fit
  Q≈1.55. DCP680 static only; ZAC Q encoding remains `UNKNOWN`.
- TEST-011 closed (`test-011-report.md`, `test-011-measurements.csv`): at fixed
  r17 gain=540/bw=112, changing `r31[6]` `0→1→0` gave identical operator mVpp
  readings at 775 Hz (H1 336/H3 190 across A1/B/A2) and 2000 Hz (H1 356/H3
  328); normalized Δ vs S0 was −5.4848 dB@775 and −0.7115 dB@2000 for all
  three. `VERIFIED_RUNTIME`: no observable amplitude effect at tested points;
  `HYPOTHESIS not supported`: r31[6] EQ bypass/enable; `UNKNOWN`: r31[6]
  semantics elsewhere. Final restore S4 normalized residual −0.6358 dB@775
  (H3 336 same as S0; H1 340 vs 316) preserved; 0.0000 dB@2000. All ACKs, full-
  block SHAs/diffs and H1 integrity verified; `persisted_verified=false`.
- TEST-012 closed (`test-012-report.md`, `test-012-runtime-evidence.md`,
  `test-012-measurements.csv`, `test-012-model-residuals.csv`): at fixed r17
  gain540/freq775, bandwidth raw 112→224→112 increased attenuation at 500 and
  1250 Hz; B−A1 normalized Δ **−1.8659 dB@500, 0.0000@775,
  −1.8748 dB@1250**; A1=A2 identical; all ACKs/SHAs/diffs/H1 verified and S4
  block restored byte-identical. Bandwidth functionality `VERIFIED_RUNTIME`.
  Octave-bandwidth model strongly supported (nominal RMS residual 0.0882 dB),
  direct `Q=raw/100` contradicted (RMS 2.9070 dB, opposite direction);
  exact encoding/valid raw range beyond 112/224 remain incompletely calibrated
  (`UNKNOWN`). **S0 anomaly preserved**: S0 readings match A1 within 0.13 dB
  (190/340@775) rather than flat S4 (336/340); chronology says S0 block was
  baseline — unresolved, not relabeled/discarded. `persisted_verified=false`.
- TEST-013 closed (`test-013-report.md`, `test-013-runtime-evidence.md`,
  `test-013-measurements.csv`, `test-013-model-residuals.csv`): at H3 r17
  fixed gain540/bw112, frequency raw `775→1250→775` moved the selective
  attenuation center to 1250 Hz; B−A1 normalized **+1.8277@500,
  +3.1482@775, −3.1482@1250, −1.4876@2000 dB**; nominal prediction RMS
  residual **0.2882 dB**; A2−A1 max **0.1066 dB**, S4−S0 max **0.1028 dB**.
  All W1–W4 ACKs/readback SHAs/diffs/H1 integrity verified; baseline restored
  exact SHA `b5bd743a…a9165f`. **Frequency-shift functionality
  `VERIFIED_RUNTIME`** on H3 r17 for tested values `775↔1250 Hz` only; raw-Hz
  numeric encoding `INFERRED`, u16 transport != verified hardware range,
  documented ISO candidate 20..20000 Hz; all 310 bands/channels NOT
  independently verified. Consolidated PEQ evidence in
  `test-013-runtime-evidence.md`; r31[6] remains `UNKNOWN`/not EQ bypass.
- TEST-014 closed (`test-014-prep-report.md`, `test-014-runtime-evidence.md`,
  `test-014-measurements.csv`): on H3 Bank04 block2 r35 word0 raw
  `420→200→420→200→420` (only offsets `0x118..0x119`), ACKs/readback
  SHAs/diffs/H1 full-block integrity and final byte-exact S0 restore verified.
  No observable independent H3 limiting at 1 kHz, 40–80% volume; normalized
  **A1 +0.0394 dB and A2 −0.0393 dB at 80% versus S0**, not the nominal
  DCP-scaling −2.07 dB prediction; A2 repeats the null. **`VERIFIED_RUNTIME`
  conditional negative** within tested conditions; r35 word0 semantics/
  activation remain `UNKNOWN`, threshold field **not universally disproven**,
  no claim beyond 80%, one frequency/record/channel, or EEPROM persistence.
- TEST-015 closed (**baseline restored**): H3 r35 word0
  raw420→100 (`64 00 38 00 F4 01 00 01`) W1 write/ACK/readback/SHA/H1/diff
  verified (`0x118 A4→64`, `0x119 01→00`); operator reports **no observable
  difference at 40/60/80% source volume** (qualitative only; no numeric mVpp
  fabricated, no normalized table claimed). Combined TEST-014/015 do not
  support expected DCP680 threshold behavior under current conditions;
  scope-limited conditional negative, semantics still `UNKNOWN`. W2 restored
  byte-exact S0 (`a4013800f4010001`, SHA `b5bd743a...a9165f`, r31
  `0100580200000006`, H1 unchanged, `persisted_verified=false`); no W3/W4
  repeat performed.
- TEST-015 static follow-up (`test-015-limiter-enable-investigation.md`):
  no DCP680 Limiter Enable/Disable control, getter/setter/offset, or
  serialized enable byte found in dialog 108/r34/r35 paths; DLG136
  `ALLBYPASS`/`BY` targets separate 31-item block; r35 writer only writes
  words 0..2 and bank init zeroes bytes 6/7; r35[6]=0 constant and r35[7]
  varies by mode/form/template, not supported as enable. No enable experiment
  prepared. STM32→DSP USART2 raw path is `VERIFIED_STATIC`; wire capture
  `UNKNOWN`; RCA pre-out limiter topology `UNKNOWN`.

---

## 3. Cross-test observations

- **Mode/source byte G0[0] drifts without a USB mode command.** It read `0x04`
  with Bluetooth off and `0x02` with Bluetooth connected on the same unit; no
  `A1/09/02` mode write was sent by the bench scripts. Always re-read G0 at the
  start of a session and never assume a remembered mode.
- **Baseline restoration:** TEST-001/002/003/004/006/008A/TEST-009 each restored
  their modified record/global; the recurring full-range H8 baseline with lane 0
  is `e1480f…b9cc6d`, and the all-`0x64` r33 baseline is `f30966…ba13e4`.
- **Unknown bytes preserved:** all diffs stayed inside the target record; no
  script wrote polarity, time alignment, EQ pad, r34/r35/r36, G0, G2 or Bank03.

---

## 4. Not verified (pending hardware validation)

- Input Source values/names (`G0[0]`), source switch frames, priority/auto-switch
  — see `docs/input-source-backlog.md`.
- r32 filter type/slope enum labels and dB/oct for filter codes; LPF slope mode
  outside the record.
- PEQ calibration across all bands/channels and full ranges. TEST-010/012/013
  establish functional gain/bandwidth/frequency on H3 r17 only for tested
  values (gain raw540/593; bandwidth raw112/224; frequency raw775/1250 Hz).
  INFERRED numerical codecs: gain `raw*0.1-60 dB`, bandwidth octave candidate
  `raw*0.01+0.05`. Absolute Q, exact full-range formulas, +6 dB/headroom,
  other bands/channels and all 310 bands remain unverified. r31[6] is NOT an
  EQ bypass (`UNKNOWN`).
- Master Volume full range (raw 0..47, > 66) and effect on all outputs.
- Output enable/gain/r33 behavior on outputs other than H8; clipping behavior.
- r34/r35/r36 semantics (peer candidates only); Bank03 field layout.
- EEPROM persistence verification (slot 0 flush is asynchronous, RAM readback
  only).
