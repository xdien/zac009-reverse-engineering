# TEST-014 — Limiter candidate threshold runtime evidence (closed)

Closed: 2026-12-27. Firmware `MLPH-EV1.03`. Bench: Optical Left only, 1 kHz
sine, CH1 H1 reference RCA, CH2 H3 target RCA, Time Alignment = 0, Polarity =
Normal, speaker power outputs disconnected. Target: H3 Bank04 block 2 record
`0x23` (r35) word0 only (`0x118..0x119`). No hardware writes beyond the four
approved stages; no activation/enable bit, r34, r31 or other record changed.

## 1. Write / ACK / SHA / H1 audit

| Step | r35 payload | Full-block diff | Block SHA-256 |
|---|---|---|---|
| S0 baseline | `a4 01 38 00 f4 01 00 01` | — | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| W1 A1 raw420→200 | `c8 00 38 00 f4 01 00 01` | `0x118 A4→C8`, `0x119 01→00` | `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7` |
| W2 B restore420 | `a4 01 38 00 f4 01 00 01` | `0x118 C8→A4`, `0x119 00→01` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |
| W3 A2 raw420→200 | `c8 00 38 00 f4 01 00 01` | `0x118 A4→C8`, `0x119 01→00` | `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7` |
| W4 S4 restore420 | `a4 01 38 00 f4 01 00 01` | `0x118 C8→A4`, `0x119 00→01` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` |

- All four writes returned ACK type `81`, address 1, slot 0, group 4, opcode 2,
  block 2, selector/record `35` (`0x23`), echo `0000`; `ack_ok=true`.
- Every expected TX frame and expected target SHA was pre-declared; each live
  readback matched the target SHA (`readback_verified=true`, `writes_sent=1`).
- Audit from independent local post-write backups (296 bytes): every transition
  changed **only** offsets `280..281` (`0x118..0x119`); no other byte changed.
  r31 stayed `0100580200000006`, r34 stayed `03003800f4010100`, H1 block 0
  stayed `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  before, after each write and in the final backup. `final_equals_S0 = true`
  and S4 SHA equals S0 SHA byte-for-byte.
- `persisted_verified=false` throughout; no EEPROM/power-cycle persistence
  claim is made. One pre-W3 read-only attempt failed with no exact ZAC009 HID
  match and sent no bytes (`writes_sent=0`); after operator power-on, fresh
  dry-run matched B and W3 completed.
- Write protocol/readback confirms field writability and surgical restoration;
  it does not by itself prove limiter semantics.

## 2. Operator measurements and normalized response

Raw mVpp values are archived verbatim in `test-014-measurements.csv`. Normalized
response is `20 log10((H3/H1)_state / (H3/H1)_S0)`; positive value means H3 is
relatively higher than S0. The 40% point has small absolute mVpp and baseline
H3/H1 difference, so small-percentage readings there are noisy; no value is
discarded or relabeled.

| State | 40% | 50% | 60% | 70% | 80% |
|---|---:|---:|---:|---:|---:|
| S0 | 0.0000 | 0.0000 | 0.0000 | 0.0000 | 0.0000 |
| A1 (raw200) | +0.9645 | +0.1531 | +0.1810 | +0.1018 | **+0.0394** |
| B (restore420) | 0.0000 | 0.0000 | 0.0000 | −0.0587 | +0.0983 |
| A2 (raw200 repeat) | +0.1496 | 0.0000 | +0.1150 | +0.1018 | **−0.0393** |
| S4 (restore420) | +0.1496 | 0.0000 | 0.0000 | 0.0000 | −0.0386 |

- A1 and A2 at 80% are +0.0394 dB and −0.0393 dB versus S0; they bracket zero
  within about 0.08 dB. The conditional prediction derived from nominal DCP680
  scaling (raw200 → −10.0 dBu threshold ≈0.693 Vpp, crossing baseline H3
  0.879 Vpp at 80%) was about **−2.07 dB** attenuation; it was **not observed**.
- A/B/A repeat is consistent with no independent H3 attenuation in this range;
  baseline B and final S4 restore back to baseline. No observed point shows a
  selective H3 limiting signature. No higher source volume than 80% was used.
- Source volume percentage is not calibrated PCM amplitude; absolute H1/H3
  values are not converted into a source dBFS claim.

## 3. Evidence classification

- **VERIFIED_RUNTIME — execution/restore:** r35 word0 raw420→200 was written
  twice transcutaneously (ACK/readback/SHA) and each transition moved only
  `0x118..0x119`; H1 block 0 stayed byte-identical; final S4 equals S0 baseline.
- **VERIFIED_RUNTIME — conditional negative:** under these tested conditions
  (H3 Bank04 block2 r35 word0 raw200 vs raw420, 1 kHz optical-left sine, H1/H3
  RCA, 40–80% volume), no observable independent H3 limiting appeared; the
  predicted ~2.07 dB attenuation at 80% was not measured and A2 repeated the
  null result.
- **HYPOTHESIS NOT SUPPORTED (scope-limited):** \"lowering r35 word0 420→200
  activates a ZAC threshold that limits H3 at 80% with the nominal DCP scaling\"
  is not supported by this experiment.
- **UNKNOWN:** r35 word0 semantics/units on ZAC; whether a limiter is dormant,
  gated by a separate enable/flag field, uses another output/frequency/amplitude
  range, or is shared between H1/H3. **Do not classify the threshold field as
  universally disproven.** No claim about other channels, other values, >80%
  source, other frequencies, higher amplitude, DSP-internal topology or EEPROM
  persistence is made. No enable bit or activation flag was changed here.

## 4. Files and follow-up

- Plan/execution audit: `test-014-prep-report.md`; machine plan
  `test-014-plan.json`; raw measurements `test-014-measurements.csv`.
- Next track: DCP680 GUI enable/disable and setter/serializer trace; ZAC mode
  0x02/0x04 r35/r34 defaults and candidate flags; RCA pre-out processing path;
  static support for a lower candidate (raw140); prepare TEST-015 with separate
  operator confirmation. Stop before any new hardware write.
