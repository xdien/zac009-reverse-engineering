# TEST-014 — Limiter candidate threshold runtime experiment (closed)

Status: **CLOSED — S4 BASELINE RESTORED** (conditional negative; r35 word0
raw200 vs raw420 produced no observable independent H3 limiting at 1 kHz /
40–80%; no universal disproof of threshold semantics). No automatic
execution/retry/rollback. Firmware
`MLPH-EV1.03`; bench: Optical Left only, CH1 H1 reference RCA, CH2 H3 target
RCA, Time Alignment = 0, Polarity = Normal, speaker power outputs
disconnected. Scope is **H3 Bank04 block2 record `0x23` (r35) word0 only**.

## 1. S0 baseline (operator-supplied)

Input: Optical, Left only, sine 1 kHz. `delta` is `20 log10(H3/H1)` in dB; dBu
columns are geometric conversions from measured Vpp, **not** calibrated source
PCM or volume-percentage calibration.

| Volume % | H1 mVpp | H3 mVpp | H3/H1 | delta dB | H1 dBu* | H3 dBu* |
|---:|---:|---:|---:|---:|---:|---:|
| 40 | 132 | 122 | 0.9242 | −0.684 | −24.41 | −25.09 |
| 50 | 221 | 221 | 1.0000 | 0.000 | −19.93 | −19.93 |
| 60 | 375 | 375 | 1.0000 | 0.000 | −15.34 | −15.34 |
| 70 | 594 | 594 | 1.0000 | 0.000 | −11.34 | −11.34 |
| 80 | 883 | 879 | 0.9955 | −0.039 | −7.90 | −7.94 |

*Geometric Vpp→dBu only; not source calibration.*

- **VERIFIED_RUNTIME (operator baseline, measured range only):** H1/H3 track
  closely from 50–80%; no independent H3 limiting is observable in 40–80%.
- **UNKNOWN/HYPOTHESIS:** shared limiting, a higher threshold, or a dormant
  limiter cannot be excluded. Source volume percentage is not calibrated PCM
  amplitude; do not convert it into dBFS or claim threshold calibration.

## 2. Read-only backups and current state (captured before preparation)

- H3 block2: `runs/test014-prep-b02-20261227T002704Z`,
  SHA-256 `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  296 bytes, readback verified, firmware verified.
- H1 block0: `runs/test014-prep-b00-20261227T002705Z`,
  SHA-256 `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`.
- H3 timing record r31 (`0x1F`, `0xF8`): `01 00 58 02 00 00 00 06`;
  SHA-256 `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`.
- H3 r34 (`0x22`, `0x110`): `03 00 38 00 F4 01 01 00` — unchanged/untouched.
- H3 r35 (`0x23`, `0x118`): `A4 01 38 00 F4 01 00 01` — only word0 `A4 01`
  (raw 420) is proposed to change, then restore.
- Current bench remains S0; no hardware write was sent. The preparation tool
  dry-run on live H3 returned `status=dry_run`, `writes_sent=0`,
  `write_attempted=false`; only the read path contacted the device.

## 3. Candidate selection and conditional prediction

`r35[0:2]` is chosen as the single **candidate** limiter level/threshold field:

- DCP680 static default for this field in the peer layout is `420`; ZAC r35
  word0 is also `420` (`0x01A4`) and `r35[1:3]` is `56`, matching the peer
  formatter/At.Time column. DCP680 static display `raw*0.1 − 30 dBu`
  (formatter hypothesis only) maps `420→12.0 dBu`.
- `r34[0:2]` is not varied: on ZAC it tracks channel id (`3` on H3; `1..6`
  pattern across records), unlike peer default `300`; changing it could corrupt
  channel-id use. `r35[0:2]` is therefore the cleaner single candidate.

**Target W1/A1: lower `r35[0:2]` raw `420 → 200`** (`0x01A4 → 0x00C8`). Only
raw 200 is tested in this plan; no scan or automatic escalation.

Conditional on the DCP680 formatter applying to ZAC (HYPOTHESIS, not proven):
raw 420 nominally 12.0 dBu (~8.73 Vpp threshold) is far above measured S0 max
0.883 Vpp, while raw 200 nominally −10.0 dBu (~0.693 Vpp threshold) crosses
**only** the measured 80% point (H3 0.879 Vpp) and remains above measured 70%
(H3 0.594 Vpp). Expectation if the candidate is an active per-H3 threshold and
peer scaling applies: H3 40–70% unchanged, H3 80% attenuated toward the
threshold (roughly up to ~2.1 dB) while H1 remains at baseline, repeatable in
A2; baseline restored in B/S4. This is a prediction, not calibrated behavior.
No input above 80% is used.

Discrimination and limits:
- H3-only attenuation at 80% with H1 unchanged + repeat + restore supports
  candidate threshold/level behavior on H3.
- Both H3 and H1 changing suggests shared limiter/path or coupling; global gain
  change at all volumes suggests level/gain-like semantics rather than
  threshold (stop and reassess, do not scan).
- No observable change does **not** prove absence: ZAC scaling may differ,
  the limiter may be dormant/disabled (no enable bit is proposed or invented),
  or r35 word0 may not be the threshold. Keep ZAC semantics `UNKNOWN`.

## 4. Controlled A/B/A sequence, exact payloads and SHA

Every transition changes only record 0x23 (8-byte payload at global block
offset `0x118..0x11F`); all other 294 block bytes, r31, r34, unrelated
records and H1 block0 must remain unchanged. Confirmations are separate; run
each stage only after its own phrase. Dry-run is default and must match
predecessor SHA before execute.

| Step | State transition | Payload (r35) | Byte diffs in block2 | Expected block SHA-256 | Readback expectation |
|---|---|---|---|---|---|
| S0 | baseline untouched | `a4 01 38 00 f4 01 00 01` | — | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | r35 above; r31 `0100580200000006`; H1 `df8fc0fd…df9afa` |
| W1 S0→A1 | lower candidate threshold raw 420→200 | `c8 00 38 00 f4 01 00 01` | `0x118 A4→C8`, `0x119 01→00` | `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7` | r35 `c8003800f4010001`; r31 unchanged; H1 unchanged |
| W2 A1→B | restore baseline raw 200→420 | `a4 01 38 00 f4 01 00 01` | `0x118 C8→A4`, `0x119 00→01` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | baseline exact; H1 unchanged |
| W3 B→A2 | lower candidate threshold raw 420→200 repeat | `c8 00 38 00 f4 01 00 01` | `0x118 A4→C8`, `0x119 01→00` | `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7` | r35 `c8003800f4010001`; r31 unchanged; H1 unchanged |
| W4 A2→S4 | final baseline restore raw 200→420 | `a4 01 38 00 f4 01 00 01` | `0x118 C8→A4`, `0x119 00→01` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | exact S0 baseline block; H1 unchanged |

Exact USB A1 request frames (host `SYNC 77 77 77 EE`, body, XOR8, `AA`):

- **W1:** `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 C8 00 38 00 F4 01 00 01 89 AA`
- **W2:** `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`
- **W3:** same frame as W1 (`... C8 ... 89 AA`)
- **W4:** same frame as W2 (`... A4 ... E4 AA`)

Expected ACK frame for all four (verify type/address/slot/group/opcode/block/
record and echo `0000`):
`77 77 77 EE 51 01 00 04 02 23 00 00 00 00 75 AA` — type `0x51` (81),
address `1`, slot `0`, group `4`, opcode `2`, block `2`, selector/record
`0x23`, echo `0000`. ACK is only transport acceptance; a valid readback of the
full 296-byte block matching the expected SHA is required. `persisted_verified`
remains `false`; no power-cycle/EEPROM claim is made.

Prepared tool: `/home/xdien/workspaces/dsp-zac009/phase2-readonly/test-014-limiter-threshold.py`
(local copy `/home/xdien/workspaces/zac009-eq-runtime-20261226/test-014-limiter-threshold.py`).
Dry-run reads live state, loads a baseline backup, checks stage-specific
predecessor SHA/payload/diff/frame invariants, and sends nothing. Execute
requires `--execute` plus the exact phrase on stdin.

## 5. Separate confirmation phrases

- **W1:** `CONFIRM TEST-014 W1 block=2 record=0x23 r35_w0=200`
- **W2 (restore baseline):** `CONFIRM TEST-014 W2 block=2 record=0x23 r35_w0=420`
- **W3 (repeat lowered):** `CONFIRM TEST-014 W3 block=2 record=0x23 r35_w0=200`
- **W4 (final baseline restore):** `CONFIRM TEST-014 W4 block=2 record=0x23 r35_w0=420`

No phrase authorizes more than its named stage. No automatic batch, scan,
retry, power cycle or unrelated mutation.

## 6. Measurement and restore/stop procedure

1. Baseline S0 is the operator table above; do not increase source volume
   beyond 80%. If desired, measure S0 repeat only at the same 40–80% points.
2. After W1 is verified at A1, measure H1/H3 at 40, 50, 60, 70, 80%.
3. After W2 verifies baseline B, measure the same points to confirm baseline
   recovery (and preserve repeat baseline).
4. After W3 is verified at A2, measure the same points to test repeatability.
5. After W4 verifies exact S4 baseline SHA, measure the same points for final
   restore confirmation.
6. Verify every ACK, payload, predecessor/target SHA, byte diff and H1
   invariant before moving to the next step. If any readback/diff/SHA check
   fails, stop; do not retry, batch, or silently proceed. Preserve all original
   observations (including any anomaly) and report them for review.
7. Emergency recovery uses the untouched baseline backup
   `test014-prep-b02-20261227T002704Z` (SHA `b5bd743a…a9165f`); if the live
   state is uncertain after an I/O error, take a read-only backup first and
   seek a separate operator decision before any recovery write. No automatic
   rollback is embedded.

`persisted_verified=false`; all writes require explicit stage phrase.
W1–W4 were executed only after their separate operator phrases; final S4
baseline restored byte-exact.

## 7. Execution log

### W1 — S0→A1 verified (2026-12-27 ~00:43Z)

- Exact phrase: `CONFIRM TEST-014 W1 block=2 record=0x23 r35_w0=200`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 C8 00 38 00 F4 01 00 01 89 AA`.
- Diff: `0x118 A4→C8`, `0x119 01→00`; only r35 word0 changed.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  record/selector `35` (`0x23`), echo `0000`, `ack_ok=true`.
- Readback r35 `c8003800f4010001`; r31 `0100580200000006`; full-block SHA
  `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7`;
  `readback_verified=true`; `writes_sent=1`; `h1_unchanged=true`;
  `persisted_verified=false`.
- Post-write backups: `runs/post-t014-w1-b02-20261227T004351Z`,
  `runs/post-t014-w1-b00-20261227T004351Z` (copied local).
- Bench is now A1 (raw 200). Next action: measure H1/H3 at 40/50/60/70/80%
  before requesting W2 restore to baseline.

### W2 — A1→B verified (2026-12-27 ~00:48Z)

- Exact phrase: `CONFIRM TEST-014 W2 block=2 record=0x23 r35_w0=420`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`.
- Diff: `0x118 C8→A4`, `0x119 00→01`; only r35 word0 restored.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  record/selector `35` (`0x23`), echo `0000`, `ack_ok=true`.
- Readback r35 `a4013800f4010001`; r31 unchanged; full-block SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
  (exact S0 baseline); `readback_verified=true`; `writes_sent=1`;
  `h1_unchanged=true`; `persisted_verified=false`.
- Post-write backups: `runs/post-t014-w2-b02-20261227T004834Z`,
  `runs/post-t014-w2-b00-20261227T004834Z` (copied local).
- Bench is now B baseline (raw 420). A1 measurements were not reported before
  W2; preserve that limitation. If further A/B comparison is needed, W3 is the
  prepared repeat-lower stage and requires its own phrase.

### W3 — B→A2 verified (2026-12-27 ~01:03Z)

- First attempt failed read-only before any write: no exact ZAC009 hidraw
  match (`found 0`), `writes_sent=0`; after operator powered the amplifier,
  fresh dry-run matched B baseline and W3 proceeded.
- Exact phrase: `CONFIRM TEST-014 W3 block=2 record=0x23 r35_w0=200`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 C8 00 38 00 F4 01 00 01 89 AA`.
- Diff: `0x118 A4→C8`, `0x119 01→00`.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  record/selector `35` (`0x23`), echo `0000`, `ack_ok=true`.
- Readback r35 `c8003800f4010001`; r31 `0100580200000006`; full-block SHA
  `fb8310b1578eea9d6ecece30681befc38d7a7c91a40d13252b94a36be10a7eb7`;
  `readback_verified=true`; `writes_sent=1`; `h1_unchanged=true`;
  `persisted_verified=false`.
- Post-write backups: `runs/post-t014-w3-b02-20261227T010315Z`,
  `runs/post-t014-w3-b00-20261227T010315Z` (copied local).
- Bench is now A2 (raw 200); final W4 baseline restore requires separate
  phrase. No A1/A2/B measurements have been reported in chat yet.

### W4 — A2→S4 verified (2026-12-27 ~01:06Z)

- Exact phrase: `CONFIRM TEST-014 W4 block=2 record=0x23 r35_w0=420`.
- TX frame: `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 A4 01 38 00 F4 01 00 01 E4 AA`.
- Diff: `0x118 C8→A4`, `0x119 00→01`; only r35 word0 restored.
- ACK: type `81`, address `1`, slot `0`, group `4`, opcode `2`, block `2`,
  record/selector `35` (`0x23`), echo `0000`, `ack_ok=true`.
- Readback r35 `a4013800f4010001`; r31 `0100580200000006`; full-block SHA
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` —
  byte-exact S0 baseline; `readback_verified=true`; `writes_sent=1`;
  `h1_unchanged=true`; `persisted_verified=false`.
- Post-write backups: `runs/post-t014-w4-b02-20261227T010607Z`,
  `runs/post-t014-w4-b00-20261227T010607Z` (copied local).
- W1–W4 write protocol audit complete; measurements were later supplied by
  the operator and are archived in `test-014-measurements.csv` / classified in
  `test-014-runtime-evidence.md`. **Closed: conditional negative** — no
  observable independent H3 limiting for r35 word0 raw200 vs raw420 at 40–80%
  volume; normalized A1 +0.0394 dB and A2 −0.0393 dB at 80% versus S0, not the
  predicted −2.07 dB. A2 repeats the null result, S4 restores byte-exact S0.
  Classification is scope-limited; threshold field is **not** universally
  disproven, semantics remain `UNKNOWN`.
