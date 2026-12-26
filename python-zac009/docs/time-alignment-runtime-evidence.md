# CAND-02 Time Alignment — Phase 2 runtime evidence

Date: 2026-12-26 (UTC+7 bench session). Firmware: `MLPH-EV1.03`.
Scope: Bank04 block 2 (`H3` target), record `0x1F`, field `r31[4:6]` (bytes at block
offset `0xFC..0xFD`). H1 block 0 was retained as the unchanged reference.

## 1. Classification (conservative)

**`RUNTIME_SUPPORTED_HYPOTHESIS` — not `VERIFIED_RUNTIME`, not `CONFIRMED`.**

Collected evidence supports CAND-02 as a per-output time-delay field with provisional
encoding:

- `r31[4:6]`: uint16 little-endian.
- `delay_seconds = raw / 48000` (20.8333 us/unit; 48 kHz is a provisional fit).
- Range written and read back: `raw` 5, 10 and 20; baseline `raw` 0.
- All writes preserved all other 294 bytes of the 296-byte block and left H1 block 0
  byte-identical.

**Not established:** the internal DSP sample rate is not independently verified; the
maximum supported delay is not independently verified; `raw 0..65535` is only the
uint16 transport range. Sine-burst cycle de-aliasing, multi-frequency checks,
repeatability and power-cycle/EEPROM persistence remain pending. A final restore to
raw 0 was executed and readback-verified at 2026-12-26T12:27:36.203Z (`RESTORED_VERIFIED`).
ACK frames and RAM readback are protocol/readback evidence only, not proof of physical
delay or EEPROM persistence (`persisted_verified=false`).

## 2. Actual tool logs (writes, readback, restores)

Machine-readable rows: `time-alignment-runtime-logs.csv`. Every write/restore below
used the single-record Phase 2 path (`Bank04 group 4`, block 2, record `0x1F`), with
dry-run default and an exact operator confirmation phrase before execution. Each
write/restore result reported `writes_sent=1`, verified full-block readback and
`persisted_verified=false`.

| UTC timestamp | Event | Raw | r31 payload / readback | Block SHA-256 | Result |
|---|---|---|---:|---|---|---|
| 2026-12-26T11:27:43.388Z | write | 5 | `0100580205000006` | `33dd5295da515f2b6ffa863d67e99355643eab3235b737e04bcf10bc800daa96` | verified; ACK type 81 |
| 2026-12-26T11:36:19.215Z | restore | 0 | `0100580200000006` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `RESTORED_VERIFIED` |
| 2026-12-26T11:42:15.443Z | write | 10 | `010058020a000006` | `8b2bc16ae26bcb719856e34b93dd1cdbd7d290309cc02e5d826371b57ab9d980` | verified; ACK type 81 |
| 2026-12-26T11:47:07.647Z | restore | 0 | `0100580200000006` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `RESTORED_VERIFIED` |
| 2026-12-26T11:47:47.644Z | write | 20 | `0100580214000006` | `1978c350a3c0e2d9037d467e85d36914e20044fd7595748cc8719d14edaf4eef` | verified; ACK type 81 |
| 2026-12-26T12:27:36.203Z | restore | 0 | `0100580200000006` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | `RESTORED_VERIFIED` |

Additional checks:

- Each write/restore changed only the `r31[4:6]` bytes; raw 10 and raw 20 changed only
  offset `252` relative to the restored raw 0 baseline (`00 -> 0a` and `00 -> 14`).
- r31 record SHA-256: raw 0 `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`;
  raw 5 `98e2ca171a68c8a5392759710a3459284e035bf9c67d58a5289f1c875ba63bae`;
  raw 10 `d5a90dd362db461be0a4655b41b343e3b376b8af5fd007761d590896617ea7d3`;
  raw 20 `1bd7c8fa01c699e9f527e1221a4e4ce15309d4aa5984a7d4cb6e36adb47c7451`.
- Independent readback artifacts after raw 10 and raw 20: `post-raw10-b0-20261226T1142Z`,
  `post-raw10-b2-20261226T1142Z`, `post-raw20-b0-20261226T1148Z`,
  `post-raw20-b2-20261226T1148Z` under the local phase-2 artifact directory and remote
  `runs/`. H1 block 0 stayed `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  (`r31=0100580200000006`).
- Restore phrase when approved:
  `CONFIRM RESTORE block=2 record=0x1F r31=0100580200000006`.
- Current hardware state after this evidence update: **raw 0 restored and readback-verified; H1 block 0 unchanged (`df8fc0fd...9afa`)**. Independent post-restore artifacts: `runs/post-raw20-restore-b0-20261226T1228Z` and `runs/post-raw20-restore-b2-20261226T1228Z` (copied locally under the phase-2 artifact directory).

## 3. Operator-reported observations (kept separate from predictions)

Machine-readable rows: `time-alignment-runtime-observations.csv`.

- **Baseline, raw 0 (operator report before writes):** Optical input, 1 kHz sine, Left
  only; CH1 H1 RCA pre-out reference, CH2 H3 RCA pre-out target; AC coupled, 1X,
  100 mV/div, 200 us/div; H1 340 mVpp, H3 373 mVpp; H1/H3 nearly in phase, absolute
  delay not determined. Probe amplitude skew between channels was ~2.65%.
- **raw 5 (operator report):** H1 344 mVpp, H3 377 mVpp; H3 shifts right approximately
  0.5 division (~100 us); no visible waveform distortion or significant relative gain
  change.
- **raw 10 (operator report 2026-12-26):** operator reports a successful test with
  observed horizontal waveform displacement matching the `raw/48000` hypothesis and
  the interactive simulation; no significant amplitude change or waveform distortion
  observed. No numeric division/mVpp reading was included in this report.
- **raw 20 (operator report 2026-12-26):** operator reports a successful test with
  observed horizontal waveform displacement matching the `raw/48000` hypothesis and
  the interactive simulation; no significant amplitude change or waveform distortion
  observed. No numeric division/mVpp reading was included in this report. Raw 20 is
  still active.

## 4. Calculated predictions (not observations)

These were derived from the candidate encodings before comparing measurements:

| raw | H1: 0.1 ms/unit (`delay = raw * 0.1 ms`) | H2: sample/unit at 48 kHz (`delay = raw / 48000 s`) |
|---:|---|---|
| 0 | 0.0 ms; 0 deg at 1 kHz | 0 us; 0 deg at 1 kHz |
| 5 | 0.5 ms (2.5 div at 200 us/div); 180 deg at 1 kHz | 104.17 us (~0.52 div); 37.5 deg at 1 kHz |
| 10 | 1.0 ms (5 div); 0 deg (360 deg) at 1 kHz | 208.33 us (~1.04 div); 75 deg at 1 kHz |
| 20 | 2.0 ms (10 div); 0 deg (720 deg) at 1 kHz | 416.67 us (~2.08 div); 150 deg at 1 kHz |

Raw 5's approximate 100 us right shift is consistent with H2 (104.17 us) and
inconsistent with H1 (500 us / 180 deg). Raw 10/20 operator reports are consistent with
H2, but at 1 kHz the H1 phase predictions wrap to 0 deg, so phase alone cannot
distinguish the encodings; this is why sine-burst/envelope validation is still
required.

## 5. Final sine-burst validation — prepared, not executed

Input file: `python-zac009/docs/examples/time-alignment/ta_bursts_500ms.wav`
(48 kHz mono 16-bit PCM, 1 kHz tone bursts of 20 ms repeated every 500 ms, 12 bursts;
SHA-256 `cfa8dec1281f4c17ec69efcec93226d83a62a7ce87e967379d1042b0b935c767`).

Recommended operator procedure (no additional EEPROM/write command needed to measure
the currently active raw 20):

1. Feed the WAV to the same optical input; keep CH1=H1 reference and CH2=H3 target,
   AC coupling, 1X, 100 mV/div (or matched vertical scale), timebase 500 us/div
   initially; use the same trigger/edge for both channels.
2. Trigger on the first burst edge of H1 and measure the burst-envelope delay of H3
   relative to H1 across at least 3 bursts, using the same amplitude threshold or
   envelope cross-correlation; record H1/H3 mVpp and delay in divisions/us.
3. Repeat at baseline (raw 0 after restore) and compare the envelope delay:
   - H2 expectation: raw 20 `416.67 us` (0.83 div at 500 us/div; 2.08 div at
     200 us/div); raw 10 `208.33 us`; raw 5 `104.17 us`.
   - H1 expectation: raw 20 `2.0 ms` (4.0 div at 500 us/div); raw 10 `1.0 ms`;
     raw 5 `0.5 ms`.
4. The burst envelope has a non-periodic edge every 500 ms, so envelope delay removes
   the 1 kHz cycle ambiguity; also compare a second tone (e.g. 500 Hz or 2 kHz) if
   available to check time-based scaling.

Status: **prepared, not executed**; awaiting operator measurements / approval for any
additional sequence.

## 6. Repeatability and restore — restore complete; repeatability pending

Raw 20 was restored to raw 0 at `2026-12-26T12:27:36.203Z`:

- Result: `RESTORED_VERIFIED`; block 2 SHA `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`;
  `readback_block_equals_backup=true`; only offset 252 changed `14 -> 00`; `writes_sent=1`;
  `persisted_verified=false`.
- Independent post-restore backup: block 0 `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  (unchanged), block 2 `b5bd743a...a9165f`, r31 `0100580200000006`.
- No license for another write: repeatability requires a new explicit operator approval.

Repeatability plan (separate approval required for any new write):

1. Capture baseline sine-burst measurement at raw 0 (current state) if not already done.
2. After explicit approval, repeat one nonzero setting in a fresh cycle (suggest raw 20,
   or raw 10 for a second independent point), capture burst/envelope delay, restore raw
   0, verify block SHA and H1 again.
3. Compare repeated delay within stated scope/probe uncertainty; only then consider
   upgrading from `RUNTIME_SUPPORTED_HYPOTHESIS`.

## 7. Python Core SDK preparation

`zac009.core` now exposes provisional, evidence-gated Time Alignment support:

- Constants: `TIME_ALIGNMENT_SAMPLE_RATE_HZ=48000`,
  `TIME_ALIGNMENT_SECONDS_PER_UNIT=1/48000`, `TIME_ALIGNMENT_UNIT_US`,
  `TIME_ALIGNMENT_RAW_MIN=0`, `TIME_ALIGNMENT_RAW_MAX=0xFFFF`,
  `TIME_ALIGNMENT_CLASSIFICATION='RUNTIME_SUPPORTED_HYPOTHESIS'`.
- Pure conversions: `time_raw_to_seconds`, `time_raw_to_ms`,
  `time_seconds_to_raw`, `time_ms_to_raw` (nearest-sample rounding; strict validation;
  u16 transport range only, not a verified delay limit).
- Read/readback: `Channel.get_time_alignment()` and `Channel.read()['time_alignment']`
  decode the full 8-byte r31 record/block readback, with `sample_rate_verified=False`
  and `max_supported_verified=False`.
- Write: `Channel.set_time_alignment(raw=..., delay_ms=..., delay_seconds=...)` performs
  read-modify-write of r31[4:6] only; dry-run by default; requires `dry_run=False` and
  `confirm=True` plus SafetyLayer gates for a real write; preserves every other byte.
- Evidence label in `FIELD_EVIDENCE`: `INFERRED` with basis explicitly carrying
  `RUNTIME_SUPPORTED_HYPOTHESIS`, pending validation list and unverified sample rate /
  maximum delay.
- Offline tests cover conversion round-trips, invalid types/ranges, readback decoding,
  dry-run byte diffs and real-write preservation of all other block bytes.

## 8. Candidate matrix update

`time-alignment-candidates.csv` updated:

- CAND-01: `EXCLUDED_AS_DELAY` — runtime-verified output gain H8 (TEST-006).
- CAND-02: `RUNTIME_SUPPORTED_HYPOTHESIS` — this evidence; provisional `raw/48000`.
- CAND-03/CAND-04: `EXCLUDED_AS_DELAY` — runtime crossover / routing fields.
- CAND-07: `EXCLUDED_AS_DELAY` — group-3 serializer not Time Alignment.
- CAND-05/CAND-06 remain opaque; CAND-08 remains evidence-only.
