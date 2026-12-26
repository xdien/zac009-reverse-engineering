# TEST-012 prep — PEQ bandwidth encoding investigation (H3 r17)

Prepared: 2026-12-26. Status: **STOPPED_BEFORE_HARDWARE_WRITE**.
No hardware write, A1 command, retry, batch execution, power cycle or unrelated
mutation was performed for TEST-012. Read-only H3/H1 backups were taken.

## 1. Objective

Determine whether increasing r17[4:6] widens or narrows the H3 PEQ response,
and distinguish **direct Q encoding** from **octave-bandwidth encoding** with a
single-variable A/B/A test at fixed gain/frequency.

Bench unchanged: CH1 = H1 RCA reference, CH2 = H3 RCA target, Optical Left
only, Time Alignment = 0, Polarity = Normal, speaker power outputs
disconnected. Firmware `MLPH-EV1.03`. Target: Bank04 block2 (H3), 296 bytes,
group 4, address 1, slot 0.

## 2. Backup and current baseline (read-only)

Prepared fresh backups on 2026-12-26:

- H3 block2: `test012-prep-b02-20261226T145421Z` — SHA-256
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- H1 block0: `test012-prep-b00-20261226T145427Z` — SHA-256
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- Current r17 baseline: `07 03 51 02 70 00 00 00` (freq 775, gain 593,
  field+4 raw 112); r31 `01 00 58 02 00 00 00 06`.
- Backups copied locally to
  `/home/xdien/workspaces/zac009-eq-runtime-20261226/`.
- H1 must remain `df8fc0fd…9afa` through every future TEST-012 step;
  `persisted_verified=false`.

## 3. Static range/encoding investigation

See `q-encoding-static-analysis.md` for detailed DCP680 citations.

- **VERIFIED_STATIC (DCP680)**: record field `+4` is loaded with
  `movsx WORD PTR [record+4]` (`FUN_004bb5d0` at `0x4bb615`) and passed to
  setter `FUN_0047a1d0`; setter maps `raw` to displayed Oct as
  `raw*0.01 + 0.05` (no clamp in setter). `raw=112` → 1.17 Oct.
- **Range**: positive signed-16 raw range is `0..32767` (maps
  0.05..327.72 Oct); values above `0x7FFF` are negative in DCP semantics.
  Both proposed candidates `56` (0.61 Oct) and `224` (2.29 Oct) are inside
  that positive range. ZAC MCU static analysis shows the record is passed
  through without MCU clamp; peer DSP valid range is **UNKNOWN**.
- **Candidate selection**: `raw=224` selected as the single-variable target
  (2× reference raw; inside statically verified positive range). `raw=56`
  remains an evaluated alternative only and is not prepared as a write here.
  Actual DSP acceptance of 224 must be established by the first write's ACK,
  readback SHA and measurement; no range scan/retry.

## 4. Competing models and predictions

The two encodings predict **opposite changes** when raw is increased from 112
to 224:

- **Model A — direct Q encoding**: `Q = raw/100` (documented data-based
  hypothesis). Raw112 → Q 1.12; raw224 → Q 2.24 (narrower response, less
  attenuation away from center).
- **Model B — octave bandwidth encoding**: `BW_oct = raw*0.01 + 0.05` (DCP680
  static conversion), then standard peaking conversion
  `Q = sqrt(2^BW)/(2^BW - 1)`. Raw112 → 1.17 Oct → Q ≈ 1.20; raw224 → 2.29
  Oct → Q ≈ 0.568 (wider response, more attenuation away from center).

Standard RBJ peaking filter predictions at assumed 48 kHz (sample rate is
inferred, not independently verified) with center 775 Hz and gain −6.0 dB
(raw 540 = −6.0 dB relative to raw 600). Values are approximate model
magnitudes (dB relative to flat), not calibration claims:

| Model | Raw | Q | 300 Hz | 500 Hz | 775 Hz | 1250 Hz | 2000 Hz |
|---|---:|---:|---:|---:|---:|---:|---:|
| Direct Q (ref A) | 112 | 1.12 | −0.89 | −2.96 | −6.00 | −2.69 | −0.88 |
| Direct Q (B) | 224 | 2.24 | −0.25 | −1.22 | −6.00 | −1.05 | −0.25 |
| Octave (ref A) | 112 | 1.20 | −0.79 | −2.76 | −6.00 | −2.49 | −0.79 |
| Octave (B) | 224 | 0.568 | −2.37 | −4.70 | −6.00 | −4.50 | −2.35 |

Predicted **B − A** changed-shape difference (center unchanged):

- Direct Q: 500 Hz **+1.74 dB**, 1250 Hz **+1.64 dB** (less attenuated);
  optional 300 Hz +0.64 dB, 2000 Hz +0.63 dB.
- Octave BW: 500 Hz **−1.94 dB**, 1250 Hz **−2.01 dB** (more attenuated);
  optional 300 Hz −1.57 dB, 2000 Hz −1.57 dB.

At the center 775 Hz both models predict essentially no gain-state change
because only field `+4` changes. This directional opposition at 500/1250 Hz
is the primary discriminator. Raw56 would give the opposite directions with
similar magnitudes; it is recorded as an alternative for later, not part of
this write plan.

## 5. A/B/A states, exact payloads, frames, SHAs and diffs

All writes target record r17 (`0x11`), absolute offset `0x88..0x8F`:
field+0 frequency `0x88..0x89` (775 = `07 03`), field+2 gain `0x8A..0x8B`,
field+4 bandwidth/Q `0x8C..0x8D`, flags `0x8E..0x8F`.

| State | Meaning | r17 raw | Full-block SHA-256 |
|---|---|---|---:|
| S0 | current baseline (gain593,bw112) | `07 03 51 02 70 00 00 00` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| A1 | reference A: gain540, freq775, bw112 | `07 03 1C 02 70 00 00 00` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| B | A1 but bandwidth raw 224 | `07 03 1C 02 E0 00 00 00` | `934c3f4329e05915f4b69df38d46b37d771df9f07db193ddc9b841c2e5826c34` |
| A2 | bandwidth restored to 112 | `07 03 1C 02 70 00 00 00` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` |
| S4 | baseline restored (gain593,bw112) | `07 03 51 02 70 00 00 00` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |

### W1 — S0 → A1 (reference gain 540, bw 112)

- Payload: `07 03 1C 02 70 00 00 00`; frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
  (type 81, group 4, block 2, record 17, echo 0000)
- Diff: `0x8A: 0x51→0x1C` (gain only)
- Expected post SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
- Phrase: `CONFIRM TEST-012 W1 block=2 record=0x11 gain=540 bandwidth=112`

### W2 — A1 → B (single variable bandwidth 112→224)

- Payload: `07 03 1C 02 E0 00 00 00`; frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 E0 00 00 00 45 AA`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
- Diff: `0x8C: 0x70→0xE0` (field+4 low byte only; all else unchanged)
- Expected post SHA: `934c3f4329e05915f4b69df38d46b37d771df9f07db193ddc9b841c2e5826c34`
- Phrase: `CONFIRM TEST-012 W2 block=2 record=0x11 bandwidth=224`

### W3 — B → A2 (restore bandwidth 224→112)

- Payload: `07 03 1C 02 70 00 00 00`; frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 1C 02 70 00 00 00 D5 AA`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
- Diff: `0x8C: 0xE0→0x70`
- Expected post SHA: `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e`
- Phrase: `CONFIRM TEST-012 W3 block=2 record=0x11 bandwidth=112`

### W4 — A2 → S4 (baseline: gain 593, bw 112)

- Payload: `07 03 51 02 70 00 00 00`; frame:
  `77 77 77 EE A1 01 00 04 02 11 00 00 08 00 07 03 51 02 70 00 00 00 98 AA`
- Expected ACK frame: `77 77 77 EE 51 01 00 04 02 11 00 00 00 00 47 AA`
- Diff: `0x8A: 0x1C→0x51`
- Expected post SHA: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
- Phrase: `CONFIRM TEST-012 W4 block=2 record=0x11 gain=593 bandwidth=112`

## 6. Measurement plan

Measure **H1 and H3 Vpp** at every state; primary frequencies **500, 775,
1250 Hz**; optional **300 and 2000 Hz**. Keep all bench/source/scope settings
unchanged. Record raw pairs and normalize `H3/H1` per frequency/state.

- M0: S0 baseline before W1.
- M1: A1 after W1 (reference gain 540, bw112).
- M2: B after W2 (bw224).
- M3: A2 after W3 (bw112 restore).
- M4: S4 after W4 (baseline confirm).

Decision table:

- If off-center attenuation at 500/1250 Hz becomes **smaller** in B vs A1
  (positive B−A dB change), that supports **direct Q encoding** (higher raw =
  narrower/higher Q).
- If off-center attenuation becomes **larger** in B vs A1 (negative B−A dB
  change), that supports **octave bandwidth encoding** (higher raw = wider
  octave bandwidth / lower Q).
- If center 775 Hz changes materially despite only field+4 changing, or no
  off-center change appears, do not force either model; preserve raw results
  and classify Q encoding `UNKNOWN`. A2 vs A1 should repeat A within
  measurement resolution; S4 vs S0 should return to baseline unless a small
  reference/normalization residual recurs (preserve it).
- No interpretation beyond measured frequencies/bench.

## 7. Safety gates (future execution only)

Before each single write, verify firmware `MLPH-EV1.03`, H1 SHA `df8fc0fd…9afa`,
H3 block2 exact predecessor SHA from the state table, dry-run frame/expected
post SHA/diff, and the exact phrase for that stage. Send one write only; verify
ACK fields/echo, full-block readback SHA and unchanged H1; on mismatch stop,
do not auto-retry. Take a post-step read-only backup before next step. Planned
restore is W3 then W4. No automatic retries, batch execution, power cycling or
unrelated mutations.

Plan JSON: `test-012-plan.json`.
