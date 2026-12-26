# TEST-010 — Parametric EQ (H3 r17) runtime evidence

Status: **RESTORED_VERIFIED** (bench returned to baseline after the sweep).
Date: 2026-12-26. Firmware: `MLPH-EV1.03`.
Firmware/transport: USB HID `0483:5750`; host A1 frame `77 77 77 EE ... AA`.

## 1. Scope and classification vocabulary

Bench configuration reported by the operator:

- CH1: H1 RCA reference; CH2: H3 RCA target.
- Optical Left only; Time Alignment = 0; Polarity = Normal.
- Speaker power outputs disconnected.
- Scope measurements are Vpp (mV). No production/unrelated system touched.

Classifications used below, in the task vocabulary:

- `VERIFIED_STATIC`: from static binary/data analysis.
- `VERIFIED_RUNTIME`: observed on the live ZAC-009 bench, limited to the stated
  record, channel and test conditions.
- `HYPOTHESIS`: plausible / data-based interpretation, not calibrated.
- `UNKNOWN`: not established.

## 2. Hardware write/restore verification

All writes were single A1 group-4 block-2 writes to one 8-byte record; each
returned ACK type `81` with matching block/record and echo `0000`. Full block
size is 296 bytes. All other bytes were preserved.

| Event (UTC, 2026-12-26) | Record | Payload raw | Diff vs previous | Full block SHA-256 after | Result |
|---|---|---|---|---|---:|---:|
| Baseline (`eq-prep-b02-20261226T133322Z`) | r17 | `07 03 51 02 70 00 00 00` | — | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | baseline |
| NEG6 #1 `13:45:16Z` | r17 | `07 03 1C 02 70 00 00 00` | `0x8A: 51→1C` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` | verified |
| Restore #1 `13:52:17Z` | r17 | `07 03 51 02 70 00 00 00` | `0x8A: 1C→51` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | baseline restored |
| NEG6 #2 (rerun) `13:58:25Z` | r17 | `07 03 1C 02 70 00 00 00` | `0x8A: 51→1C` | `8fa97471f706c63363e0f32e9639eb17c2fd26b9ad262ca93c86a40ddeff997e` | verified |
| Restore #2 `14:07:59Z` | r17 | `07 03 51 02 70 00 00 00` | `0x8A: 1C→51` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | baseline restored |

ACK object fields for all four transitions: `type=81`, `address=1`, `slot=0`,
`group=4`, `opcode=2`, `block=2`, `selector=17`, `record=17`, `echo=0000`
(`0x11`). The script reported `writes_sent=1`, `readback_verified=true` for each
transition.

Integrity checks:

- H1 block0 SHA was `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  before and after every write/restore (`h1_unchanged=true` on the tool
  results); H1 was never modified.
- H3 r31 record remained `01 00 58 02 00 00 00 06` throughout; r31[6]=0 for the
  whole TEST-010 sweep and restore.
- The only changed byte in the full 296-byte H3 Bank04 block2 was offset
  `0x8A` (r17 gain low byte `+2`). All 295 other bytes matched at each step.
- Baseline block backup and all four post-write/post-restore block backups have
  matching SHA-256 values and are archived locally under
  `/home/xdien/workspaces/zac009-eq-runtime-20261226/`.
- `persisted_verified=false`: ACK and RAM readback verify only; EEPROM flush,
  power-cycle retention and reload behavior were not tested.

## 3. Operator-supplied sweep measurements

Raw values are archived byte-exactly in `test-010-measurements.csv`. All values
are mVpp as reported by the operator. No values were invented or interpolated.

| Frequency (Hz) | NEG6 H1 (mVpp) | NEG6 H3 (mVpp) | Restored H1 (mVpp) | Restored H3 (mVpp) |
|---:|---:|---:|---:|---:|
| 500 | 332 | 280 | 328 | 330 |
| 600 | 324 | 250 | 324 | 335 |
| 700 | 320 | 240 | 320 | 330 |
| 750 | 320 | 190 | 316 | 325 |
| 775 | 320 | 180 | 316 | 320 |
| 800 | 316 | 190 | 316 | 325 |
| 850 | 316 | 190 | 316 | 320 |
| 900 | 320 | 200 | 320 | 330 |
| 1000 | 324 | 220 | 324 | 330 |
| 1100 | 324 | 230 | 324 | 330 |
| 1250 | 324 | 250 | 324 | 330 |

Earlier observation preserved separately: an earlier 775 Hz NEG6 H3 reading of
**230 mVpp** was reported, differing from the later table's **180 mVpp**. No
simultaneous H1/restored row was supplied for the earlier reading, so it cannot
be normalized or compared directly. It is kept as an unpaired observation and
excluded from the normalized table. The discrepancy is unresolved; do not
discard either observation.

## 4. Normalized response

To remove the reference-channel level/drift, normalize each target reading by
its simultaneous H1 reference:

```
ΔdB(f) = 20 log10( (NEG6_H3 / NEG6_H1) / (Restored_H3 / Restored_H1) )
```

| Frequency (Hz) | NEG6 H3/H1 ratio | Restored H3/H1 ratio | ΔdB (NEG6 vs restored) |
|---:|---:|---:|---:|
| 500 | 0.843373 | 1.006098 | −1.5324 |
| 600 | 0.771605 | 1.033951 | −2.5421 |
| 700 | 0.750000 | 1.031250 | −2.7661 |
| 750 | 0.593750 | 1.028481 | −4.7719 |
| **775** | **0.562500** | **1.012658** | **−5.1068** |
| 800 | 0.601266 | 1.028481 | −4.6626 |
| 850 | 0.601266 | 1.012658 | −4.5279 |
| 900 | 0.625000 | 1.031250 | −4.3497 |
| 1000 | 0.679012 | 1.018519 | −3.5218 |
| 1100 | 0.709877 | 1.018519 | −3.1357 |
| 1250 | 0.771605 | 1.018519 | −2.4115 |

Reported normalized center gain change at 775 Hz is **−5.1068 dB**. The payload
changed gain raw 593 → 540; under the inferred `0.1 dB/raw` encoding with
`600 = 0 dB`, the predicted change is **−5.3 dB** (deviation +0.1932 dB from
prediction, i.e. slightly less attenuation). The largest sampled attenuation
occurs at 775 Hz, consistent with the r17 frequency word being 775 Hz.

Curve-fit note (operator-supplied and independently consistent at the reported
precision): fitting a fixed-center (775 Hz), fixed-gain (−5.3 dB) standard
peaking-EQ response gives an effective Q ≈ **1.55** with RMS residual ≈
**0.77 dB** (independent check of the same model gives ≈1.55/0.78). This is a
curve-fit estimate only, not a Q calibration. The sweep is coarse (11 points,
50–100 Hz spacing, mV resolution), and the response shape is not a high-SNR
transfer-function measurement.

## 5. Evidence classifications (updated carefully)

- `VERIFIED_RUNTIME`: on H3 Bank04 block2 r17, changing the record gain word
  `593 → 540` while `r31[6]=0` produced a frequency-selective attenuation of
  H3 relative to H1; the deepest normalized sample was at the r17 frequency
  word's 775 Hz point. This is limited to this bench/channel/record/sweep.
- `VERIFIED_RUNTIME`: r31[6]=0 was present for both NEG6 and restored states in
  this sweep, so the observed single-band PEQ effect operated with r31[6]=0.
- `VERIFIED_RUNTIME`: r17 write/restore payloads, single-byte diffs, ACKs and
  full-block SHA checks above; no other byte or H1 changed.
- `HYPOTHESIS` (strongly supported, not fully calibrated): gain encoding
  `600 = 0 dB`, `0.1 dB/raw` (raw 540 ≈ −6.0 dB relative to 600, raw 593 ≈ −0.7
  dB, encoded delta −5.3 dB). The measured normalized delta −5.1068 dB supports
  the scale, but one center point and one sweep do not establish absolute gain
  calibration or linearity across the range.
- `HYPOTHESIS`: r17 frequency word 775 Hz is consistent with the deepest sampled
  attenuation. Exact frequency calibration across the tuning range was not
  measured; only this raw value and nearby test frequencies were sampled.
- `HYPOTHESIS` / curve-fit only: Q ≈ 1.55 and RMS residual ≈ 0.77 dB for the
  fixed-center peaking fit. **Q encoding remains UNKNOWN**; see
  `q-encoding-static-analysis.md`.
- `UNKNOWN`: Q raw semantics/units; flags bytes `+6..+7` semantics; behavior of
  other bands, other channels/outputs, other gain signs/amplitudes, +6 dB
  headroom behavior, and all EEPROM/power-cycle persistence.
- `UNKNOWN` / unresolved: why earlier 775 Hz NEG6 H3 was 230 mVpp while later
  sweep gave 180 mVpp. Both are preserved; no cause is asserted.
- `UNKNOWN`: whether `r31[6]` is an EQ bypass/enable on ZAC-009. TEST-011 is
  prepared to test an A/B/A change while holding r17 gain=540; no write has
  been sent for TEST-011.

## 6. Artifacts

- Raw + normalized machine-readable table: `test-010-measurements.csv`.
- Local normalized JSON archive with provenance and unpaired 230 mVpp note:
  `/home/xdien/workspaces/zac009-eq-runtime-20261226/test-010-measurements-normalized.json`.
- Transition audit: `test-010-report.md` and
  `/home/xdien/workspaces/zac009-eq-runtime-20261226/test-010-neg6-result.json`.
- Backups: `eq-prep-b02-20261226T133322Z`, `post-eq-neg6-b02-20261226T134516Z`,
  `post-eq-restore-b02-20261226T135217Z`,
  `post-eq-neg6-rerun-b02-20261226T135825Z`,
  `post-eq-restore2-b02-20261226T140759Z`; H1 baseline
  `eq-prep-b00-20261226T133324Z` with SHA `df8fc0fd...9afa`.
