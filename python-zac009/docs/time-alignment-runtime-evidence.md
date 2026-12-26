# CAND-02 Time Alignment — Phase 2 runtime evidence

Date: 2026-12-26 (UTC+7 bench session). Firmware: `MLPH-EV1.03`.
Scope: Bank04 block 2 (`H3` target), record `0x1F`, field `r31[4:6]` (bytes at block
offset `0xFC..0xFD`). H1 block 0 was retained as the unchanged reference.

## 1. Classification

**Functional delay: `VERIFIED_RUNTIME` on H3 (for tested raw `0/5/10/20`).**
**Numerical encoding: separate and `INFERRED` (`raw/48000`).**
Maximum supported delay and EEPROM persistence: `UNKNOWN`. Independent burst
repeatability: **pending**.

Collected evidence:

- `r31[4:6]`: uint16 little-endian; per-output delay functionality on H3 verified at
  the waveform level.
- Final operator report: raw 20 sine burst had H1 approximately 2 divisions before H3
  at 200 us/div (~400 us); no significant amplitude change or waveform distortion.
  After restoring raw 0, H1 and H3 appeared simultaneous within oscilloscope
  observation resolution. A/B/A causal validation was reported completed at waveform
  level.
- Values written and read back: raw 0 (baseline), 5, 10, 20; every write/restore
  preserved all other 294 bytes of the 296-byte block and left H1 block 0
  byte-identical.
- Final restore to raw 0 was executed and readback-verified at
  `2026-12-26T12:27:36.203Z` (`RESTORED_VERIFIED`).

**Explicitly not established:**

- Numerical fit `delay_seconds = raw / 48000` and the 20.833 us/unit resolution are
  **INFERRED**, consistent with raw 5/10/20 observations (e.g. raw 20 predicted
  416.67 us versus coarse ~2-division/~400 us observation), not an independently
  verified internal DSP sample rate.
- Maximum supported delay is `UNKNOWN`; `raw 0..65535` is only the u16 transport
  range, **not** a verified or safe hardware write range.
- Independent burst repeatability (repeat the burst at the same raw and compare with
  scope precision) and multi-frequency replication remain pending.
- EEPROM persistence is not verified (`persisted_verified=false`); ACK/RAM readback
  are protocol/readback evidence only, and power-cycle persistence is untested.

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
- Restore execution log is recorded in `time-alignment-runtime-logs.csv` at
  `2026-12-26T12:27:36.203Z` (`RESTORED_VERIFIED`, `writes_sent=1`,
  `readback_block_equals_backup=true`, `persisted_verified=false`); the operator
  approval phrase used was `CONFIRM RESTORE block=2 record=0x1F r31=0100580200000006`.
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
- **raw 20 — final sine-burst operator report:** H1 appears approximately 2 divisions
  before H3 at 200 us/div (~400 us); no significant amplitude change or waveform
  distortion. Exact amplitude/residual precision was not supplied; the operator
  reports the result is consistent with the `raw/48000` fit within this coarse
  observation.
- **After raw 0 restore — operator report:** H1 and H3 appear simultaneous within
  oscilloscope observation resolution; A/B/A causal validation completed at waveform
  level. No numerical residual was supplied.
- **Repeatability:** independent burst repeatability explicitly remains pending; the
  above is one final burst/causal sequence and is not represented as repeated-precision
  evidence.

## 4. Calculated predictions (not observations)

These were derived from the candidate encodings before comparing measurements:

| raw | H1: 0.1 ms/unit (`delay = raw * 0.1 ms`) | H2: sample/unit at 48 kHz (`delay = raw / 48000 s`) |
|---:|---|---|
| 0 | 0.0 ms; 0 deg at 1 kHz | 0 us; 0 deg at 1 kHz |
| 5 | 0.5 ms (2.5 div at 200 us/div); 180 deg at 1 kHz | 104.17 us (~0.52 div); 37.5 deg at 1 kHz |
| 10 | 1.0 ms (5 div); 0 deg (360 deg) at 1 kHz | 208.33 us (~1.04 div); 75 deg at 1 kHz |
| 20 | 2.0 ms (10 div); 0 deg (720 deg) at 1 kHz | 416.67 us (~2.08 div); 150 deg at 1 kHz |

Raw 5's approximate 100 us right shift is consistent with H2 (104.17 us) and
inconsistent with H1 (500 us / 180 deg). At 1 kHz the H1 phase predictions for raw
10/20 wrap to 0 deg, so the burst-envelope test was used to resolve the cycle
ambiguity; the final operator report (~2 divisions at 200 us/div for raw 20, then
simultaneous after raw 0 restore) supports the H2-type fit at coarse resolution while
leaving independent repeatability and exact numerical encoding as pending/INFERRED.

## 5. Final sine-burst validation — operator report received

Prepared artifact: `python-zac009/docs/examples/time-alignment/ta_bursts_500ms.wav`
(48 kHz mono 16-bit PCM, 1 kHz tone bursts of 20 ms repeated every 500 ms, 12 bursts;
SHA-256 `cfa8dec1281f4c17ec69efcec93226d83a62a7ce87e967379d1042b0b935c767`).

Operator final report:

- Raw 20 sine burst: H1 appears approximately 2 divisions before H3 at 200 us/div
  (~400 us); no significant amplitude change or waveform distortion.
- After restore to raw 0: H1 and H3 appear simultaneous within oscilloscope
  observation resolution; A/B/A causal validation completed at waveform level.
- Prior raw 5/10/20 observations are consistent with the `raw/48000` fit.
- Independent burst repeatability remains pending; no numeric capture/residual was
  supplied, and this report is not inflated into fine measurement precision.

For reference, the pre-measurement predictions were: H2 `raw/48000` → raw 5
`104.17 us`, raw 10 `208.33 us`, raw 20 `416.67 us`; H1 `0.1 ms/unit` → raw 5
`500 us`, raw 10 `1000 us`, raw 20 `2000 us`. The observed raw 20 approximately
`2 divisions` (~400 us) is consistent with H2 at this coarse reading and inconsistent
with H1's 10 divisions at 200 us/div.

Status: burst/restore functionality validation **operator-reported complete**;
independent repeatability and multi-frequency replication remain pending. No further
device write is authorized.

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
3. Compare repeated delay within stated scope/probe uncertainty; functional
   classification is already `VERIFIED_RUNTIME` on H3, while independent
   repeatability/multi-frequency evidence is still needed before treating the
   inferred `raw/48000` encoding as verified.

## 7. Python Core SDK implementation

`zac009.core` exposes evidence-separated Time Alignment support:

- Constants: `TIME_ALIGNMENT_SAMPLE_RATE_HZ=48000`,
  `TIME_ALIGNMENT_SECONDS_PER_UNIT=1/48000`, `TIME_ALIGNMENT_UNIT_US`,
  `TIME_ALIGNMENT_RAW_MIN=0`, `TIME_ALIGNMENT_RAW_MAX=0xFFFF` (transport only),
  `TIME_ALIGNMENT_VERIFIED_RAW_VALUES=(0, 5, 10, 20)`,
  `TIME_ALIGNMENT_VERIFIED_CHANNEL='H3'`,
  `TIME_ALIGNMENT_CLASSIFICATION='VERIFIED_RUNTIME'`,
  `TIME_ALIGNMENT_ENCODING_CLASSIFICATION='INFERRED'`.
- Pure conversions: `time_raw_to_seconds`, `time_raw_to_ms`,
  `time_seconds_to_raw`, `time_ms_to_raw` (`u16` transport conversion, nearest-sample
  rounding, strict type/range validation); `time_raw_is_verified_safe(raw)` identifies
  only `0/5/10/20`. Conversion range is explicitly **not** a safe hardware write range.
- Read/readback: `Channel.get_time_alignment()` and `Channel.read()['time_alignment']`
  decode the full 8-byte r31 record/block with `classification=VERIFIED_RUNTIME`
  (functional, H3 scope), `encoding_classification=INFERRED`,
  `sample_rate_verified=False`, `max_supported_verified=False`,
  `persistence_verified=False`, `burst_repeatability_verified=False`, and separate
  encoding/max-delay/persistence evidence.
- Write: `Channel.set_time_alignment(raw=..., delay_ms=..., delay_seconds=...,
  allow_unverified=False)` performs read-modify-write of r31[4:6] only; dry-run by
  default; requires `dry_run=False` + `confirm=True` + SafetyLayer gates for a real
  write. **Default safe write restriction:** rejects any raw outside `{0,5,10,20}`
  with an explicit error stating that `0..65535` is transport range only; only an
  explicit `allow_unverified=True` permits another u16 value. Real write preserves
  every other byte.
- `FIELD_EVIDENCE`: `output.time_alignment = VERIFIED_RUNTIME` (function, H3 tested
  values), `output.time_alignment.encoding = INFERRED`, `max_delay = UNKNOWN`,
  `persistence = UNKNOWN`.
- Offline tests cover conversion round-trips, invalid types/ranges, readback decoding,
  separation of functional vs encoding evidence, rejection of non-safe default writes
  (including 24 and 65535), explicit override, dry-run byte diffs and real-write
  preservation of all other block bytes.

## 8. Candidate matrix update

`time-alignment-candidates.csv` updated:

- CAND-01: `EXCLUDED_AS_DELAY` — runtime-verified output gain H8 (TEST-006).
- CAND-02: `VERIFIED_RUNTIME` — functional delay on H3 for tested raw 0/5/10/20;
  numerical encoding `raw/48000` remains `INFERRED`; independent burst repeatability,
  sample rate, max delay and EEPROM persistence remain unverified.
- CAND-03/CAND-04: `EXCLUDED_AS_DELAY` — runtime crossover / routing fields.
- CAND-07: `EXCLUDED_AS_DELAY` — group-3 serializer not Time Alignment.
- CAND-05/CAND-06 remain opaque; CAND-08 remains evidence-only.
