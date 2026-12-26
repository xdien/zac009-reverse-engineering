# ZAC-009 MLPH-EV1.03 — Polarity runtime evidence (H3, r31[1])

Classification: **`output.polarity` = `VERIFIED_RUNTIME` on H3 only, for
`r31[1]` raw values `0x00` and `0x01`.** Encoding: `0x00` = Normal, `0x01` =
Reverse (waveform inversion). Other values and other output channels remain
`UNKNOWN`. No additional hardware write was performed for this evidence task.

Static provenance for the candidate is in `polarity-phase-analysis.md` and
`polarity-phase-candidates.csv` (DCP680 GUI polarity chain + ZAC raw storage /
serialization). This document records the runtime bench evidence that promotes
the field for H3.

## 1. A/B/A bench sequence

Target: Bank04 **block 2 (H3)**, record **`0x1F` (r31)**, byte **`r31[1]`**
at block offset **`0xF9` (249)**. Only this byte changed in each transaction.

| Step | r31 | Block 2 SHA-256 | Verification |
|---|---|---|---|
| A1 baseline | `0100580200000006` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | Backup `runs/polarity-prep-b02-20261226T124501Z`, created `2026-12-26T12:45:01.620Z`; readback verified |
| B write (`r31[1] 0→1`) | `0101580200000006` | `3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a` | ACK `0x51`; full-block readback verified; only offset `0xF9` diff `00→01`; independent backup created `2026-12-26T12:56:56.403Z` |
| A2 restore (`r31[1] 1→0`) | `0100580200000006` | `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f` | ACK `0x51`; `RESTORED_VERIFIED`; only offset `0xF9` diff `01→00`; independent backup created `2026-12-26T13:00:10.477Z` |

Current hardware state: **original baseline restored** (`r31 =
0100580200000006`; block SHA `b5bd743a…a9165f`).

## 2. Collected write transaction data

- Candidate: `Bank04` group `4`, block `2`, record `0x1F` (index `31`),
  slot `0`, payload byte index `1`, absolute offset `249` (`0xF9`).
- Exact write frame (24 bytes):
  `77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 01 58 02 00 00 00 06 ed aa`
- Payload: `0101580200000006`.
- ACK: type `81` (`0x51`), address `1`, slot `0`, group `4`, opcode `2`,
  selector `31`, block `2`, record `31`, echo `0000`.
- Result: `status=verified`, `writes_sent=1`, `write_attempted=true`,
  `written=true`, `readback_verified=true`.
- r31 after write: `0101580200000006`; r31 SHA-256:
  `2329a92ef875a6e5635676ffcbf16c6e6ece7976c7b95ea35414afa73dce12fa`.
- Expected/readback full block SHA-256:
  `3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a`.
- Independent read-only post-write backup:
  remote `runs/post-polarity-r31-1-b02-20261226T125656Z`, created
  `2026-12-26T12:56:56.403Z`; local copy under
  `/home/xdien/workspaces/zac009-polarity-runtime-20261226/`.
  Comparison with A1 baseline shows **one byte changed**, offset `249`
  (`0xF9`): `0x00→0x01`; `r31[6]` (`0xFE`) stayed `0x00`, `r31[7]` (`0xFF`)
  stayed `0x06`.
- `persisted_verified=false`: ACK + RAM readback do not prove EEPROM
  persistence.

### H1 reference integrity

- H1 / block 0 before write: SHA-256
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`
  (`runs/polarity-prep-b00-20261226T124507Z`, `12:45:07.474Z`).
- H1 / block 0 after write: byte-identical, same SHA
  (`runs/post-polarity-r31-1-b00-20261226T125701Z`, `12:57:01.694Z`).
- H1 / block 0 after restore: still byte-identical, same SHA
  (`runs/post-polarity-restore-b00-20261226T130018Z`, `13:00:18.814Z`).

## 3. Collected restore transaction data

- Exact restore frame (24 bytes):
  `77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 00 58 02 00 00 00 06 ec aa`
- Payload: `0100580200000006`.
- ACK: type `81` (`0x51`), address `1`, slot `0`, group `4`, opcode `2`,
  selector `31`, block `2`, record `31`, echo `0000`.
- Result: `status=RESTORED_VERIFIED`, `writes_sent=1`,
  `write_attempted=true`, `written=true`, `readback_verified=true`.
- r31 after restore: `0100580200000006`; r31 SHA-256:
  `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`.
- Readback full block SHA-256:
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`,
  byte-identical to the pre-write backup.
- Independent read-only post-restore backup:
  remote `runs/post-polarity-restore-b02-20261226T130010Z`, created
  `2026-12-26T13:00:10.477Z`; diff versus written block is only offset `249`
  (`0xF9`) `0x01→0x00`.
- `persisted_verified=false`.
- Transaction result files (local audit copies):
  `polarity-write-r31-1-result.json`,
  `polarity-restore-r31-0-result.json` in
  `/home/xdien/workspaces/zac009-polarity-runtime-20261226/`.

## 4. Operator waveform observations (user-reported)

Recorded verbatim from the operator report:

- "r31[1] = 1 produces waveform inversion matching the predicted simulation."
- "Sine burst: H1 and H3 appear simultaneously but with opposite polarity."
- "No additional delay is observable at the current oscilloscope resolution."

Scope of these observations: the operator did not supply quantitative phase
angle, amplitude-delta or delay figures, nor a multi-frequency numeric dataset.
No quantitative measurement is invented here, and no result is generalized to
other outputs or other polarity raw values.

## 5. Classification and limits

- `VERIFIED_RUNTIME`: `r31[1]` (`0xF9`) functional polarity inversion on
  **H3** (Bank04 block 2), encoding `0x00` = Normal, `0x01` = Reverse. Basis:
  verified A1 baseline → B write `1` with ACK/readback → operator observed
  waveform inversion and simultaneous opposite-polarity 1 kHz sine burst with
  no observable additional delay → A2 restore `0` readback-verified, H1
  unchanged.
- `UNKNOWN` / unverified: raw values other than `0x00`/`0x01`; every output
  other than H3; continuous phase / degrees control (no such host control or
  runtime test); EEPROM persistence; quantitative phase/amplitude/delay
  values; independent multi-frequency repeat dataset beyond the reported burst.
- `r31[6]` (`0xFE`) and `r31[7]` (`0xFF`) are **not** polarity and were not
  changed or scanned.
- ACK and RAM readback verified the write path; they are not by themselves
  polarity evidence — the operator waveform observation is the functional
  runtime evidence.

## 6. SDK integration

- `Channel.get_polarity()` decodes `raw`, `inverted`, `label` (`Normal` /
  `Reverse` / `UNKNOWN`), encoding, evidence and explicit scope flags.
- `Channel.set_polarity(inverted: bool)` maps `False→0x00`, `True→0x01`;
  rejects non-bool; read-modify-write preserves every unrelated byte; dry-run
  by default; real writes require `dry_run=False, confirm=True` plus
  `SafetyLayer` Experimental Mode gates.
- `Channel.read()` includes the `polarity` view; `FIELD_EVIDENCE['output.polarity']`
  is `VERIFIED_RUNTIME` with H3/0/1 scope; tests are offline MockDsp only.
