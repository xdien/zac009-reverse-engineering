# ZAC-009 Time Alignment Phase 2 preparation — safe r31[4:6] hardware validation

Status: **NOT EXECUTED — PENDING OPERATOR APPROVAL**

Scope: preparation only. No hardware, USB/HID device, UART/GPIO, EEPROM or
flash write, preset modification, or live `backup`/`run`/`restore` was
performed while producing this document, the tool, the WAV, the worksheet or
the tests. All verification was offline with mock/fake transports.

Runtime candidate: Bank04 `r31[4:6]` (record selector `0x1F`, record bytes
4–5 at block offset `0xFC..0xFD`, i.e. `0xF8 + 4..5`, little-endian u16).
`r31[4:6]` remains **HYPOTHESIS/UNKNOWN** until physical measurement; this
preparation never promotes it to `VERIFIED_RUNTIME` in code, docs or tests.
No host unit is asserted equal to the DSP unit.

## Deliverables

| File | Role |
|---|---|
| `time_alignment_phase2.py` | stdlib-only CLI: `prepare`, `backup`, `write`, `restore`, `analyze` |
| `python-zac009/tests/test_time_alignment_phase2.py` | offline mock/fake-transport tests |
| `python-zac009/docs/time-alignment-measurement-worksheet.csv` | 9-row measurement worksheet (6 raw values + baseline/restore rows) |
| `python-zac009/docs/examples/time-alignment/ta_bursts_500ms.wav` | deterministic 500 ms burst-interval test signal |
| `python-zac009/docs/time-alignment-phase2-preparation.md` | this document |

Base commit: `a0f6342` (Phase 1). Phase 1 docs and verifiers were not edited.

## Tool behavior and safety gates

Tool commands:

- `prepare` — offline; generates the WAV and worksheet deterministically
  (both committed files are byte-identical to the generator output).
- `backup` — read-only; verifies `MLPH-EV1.03` (A2/09/04) before reading,
  double-reads the complete 296-byte Bank04 block, saves the full block binary,
  the 8-byte r31 record binary, and a JSON manifest with block index, record
  `0x1F`, raw r31 bytes, SHA-256 of both binaries, UTC timestamp, version and
  `readback_verified`. It refuses to overwrite an existing backup directory.
  `load_backup` re-verifies schema, version, lengths, hashes, manifest hex and
  that r31 equals bytes `0xF8..0xFF` of the block.
- `write` — **dry-run is the default**. `--execute` alone is not sufficient:
  every single write additionally requires an interactive prompt that prints
  block, old/new r31 bytes, the exact 8-byte payload, the raw value and its LE
  bytes, changed block offsets, and the exact phrase
  `CONFIRM WRITE block=<b> record=0x1F raw=<raw>`; any mismatch or EOF sends
  nothing. There is no `--yes`/`--force`/non-interactive bypass. A declined
  prompt stops the sequence; there is no auto-continue.
- `restore` — explicit restoration command only; writes the saved original
  8-byte r31 record back. Dry-run default, `--execute` plus the exact typed
  phrase `CONFIRM RESTORE block=<b> record=0x1F r31=<hex>` required for a real
  write. It refuses if any byte outside `r31[4:6]` differs from the backup,
  then verifies the complete 296-byte block equals the original backup
  (`restoration_status=RESTORED_VERIFIED`). There is no automatic restore
  after the test sequence.
- `analyze` — offline; reads measured values from the worksheet CSV, applies
  the formula `baseline_corrected_delay_ms = measured_relative_delay_ms - baseline_channel_delay_ms`
  (baseline-corrected delay = measured relative delay minus the pre-write
  baseline channel delay), fits linear and quadratic models, and reports
  per-point residuals/RMSE/max-abs residuals against H1 and H2 plus
  `FIT_REQUIRED` for H3.

Each write path:

1. Re-verifies the firmware version (`MLPH-EV1.03`) through the SDK client.
2. Takes a **fresh whole-block read** just before building the payload.
3. Refuses if the fresh block differs from the expected state derived from
   the verified backup (baseline for the first write; baseline with only
   `r31[4:6]` set to the previous verified raw thereafter).
4. Builds the 8-byte payload from the fresh r31 record with the tested pure
   helper `patch_r31_time`, changing only bytes 4–5; bytes 0–3 and 6–7 and
   every other block byte are preserved.
5. Sends the exact wire write `A1/04/<block>/0x1F`, slot 0, N=8, 8-byte
   payload through `zac009.client.Client.write_record` (ACK `0x51` echo/
   checksum validated by the client). Live discovery uses the SDK
   (`ZAC009.connect` → dynamic hidraw discovery/serial); no hidraw device node
   path is hardcoded.
6. Reads back the **entire 296-byte block** and verifies every byte equals
   the pre-write block except r31 bytes 4–5, which must equal the target.
   Records ACK, full 8-byte r31 readback and block SHA-256. If any byte
   differs: STOP, report exact byte diffs, keep step artifacts, no retry, no
   automatic rollback write; the operator must run `restore`.
7. Always records `persisted_verified: False` and the asynchronous EEPROM
   flush caveat.

Run artifacts: `step-NN.json`, `sequence.json`, `writes.jsonl` (and
`restore.json` when `--run-dir` is given), preserved even on mismatch.

Relationship to `SafetyLayer`: this tool deliberately calls
`zac009.client.Client` directly instead of `SafetyLayer.write_record` because
`SafetyLayer.write_record` performs an automatic rollback write on an
unexpected diff, while this Phase 2 brief requires STOP + explicit operator
`restore`. Target validation matches the existing constants (`group 4`,
block 0..9, record `0x1F`, 8-byte payload, slot 0).

## Raw values and measurement hypotheses

Exact test raw values (r31[4:6], little-endian u16): `0, 10, 20, 50, 100,
110` (LE payload bytes `00 00`, `0a 00`, `14 00`, `32 00`, `64 00`, `6e 00`).

| raw | r31[4:6] LE | H1 (DCP680 formatter) | H2 (raw/48000 s) | H3 |
|---|---|---|---|---|
| 0 | `00 00` | 0.0 ms | 0.0 ms | FIT_REQUIRED |
| 10 | `0a 00` | 1.0 ms | 0.2083 ms | FIT_REQUIRED |
| 20 | `14 00` | 2.0 ms | 0.4167 ms | FIT_REQUIRED |
| 50 | `32 00` | 5.0 ms | 1.0417 ms | FIT_REQUIRED |
| 100 | `64 00` | 10.0 ms | 2.0833 ms | FIT_REQUIRED |
| 110 | `6e 00` | 20.0 ms | 2.2917 ms | FIT_REQUIRED |

- **H1 — DCP680 host display formatter**: `raw < 100 → raw * 0.1 ms`;
  `raw ≥ 100 → (raw - 100) + 10.0 ms = raw - 90 ms`. This is a **host-app
  hypothesis** derived from DCP680 static evidence [A-R31-07]–[A-R31-14]
  (threshold `0x64` [A-R31-08], `*0.1` [A-R31-09], `-100` + `10.0`
  [A-R31-11] [A-R31-12]). It is not a ZAC-009 MCU or peer-DSP proof.
- **H2 — raw/48000 seconds expressed in ms**: `raw / 48` ms. DCP680 host
  step-search code multiplies raw by 1/48 [A-R31-22] [A-R31-26]; again only a
  host-app hypothesis, not asserted as the DSP time unit.
- **H3 — other linear/nonlinear encoding**: the worksheet prediction column
  holds `FIT_REQUIRED` until measured data is fitted; `analyze` fits linear
  and quadratic models and reports residuals against H1 and H2. The measured
  relative delay (not the predicted value) is the evidence.

## WAV test signal

Generated deterministically by `prepare` and committed at
`python-zac009/docs/examples/time-alignment/ta_bursts_500ms.wav`
(SHA-256 `cfa8dec1281f4c17ec69efcec93226d83a62a7ce87e967379d1042b0b935c767`):

- 48 kHz, mono, 16-bit PCM signed little-endian (`48000` Hz, `16-bit`).
- Tone frequency `1000 Hz`; burst duration `20 ms` (20 cycles).
- Exact `500 ms` start-to-start repetition interval (24000 samples), 12 bursts
  (≥10 required).
- Lead-in `100 ms`, tail `100 ms`, 1 ms raised-cosine fade at burst edges.
- Peak amplitude `0.25` full scale = `-12.04 dBFS`; peak sample ±8192, no
  clipping; lead-in/gaps/tail silent.

Regenerate with `python3 time_alignment_phase2.py prepare`; output bytes and
SHA-256 are deterministic.

## Measurement worksheet

`python-zac009/docs/time-alignment-measurement-worksheet.csv` has 9 rows:
`baseline_pre`, six `test` rows for raw `0, 10, 20, 50, 100, 110`, explicit
`restore`, and `baseline_post`. Columns include raw value, payload bytes
(r31[4:6] LE plus the preserved from-backup bytes), predicted H1/H2/H3,
baseline channel delay, measured relative delay, baseline-corrected delay,
readback verification, restoration status, notes, the formula
`baseline_corrected_delay_ms = measured_relative_delay_ms -
baseline_channel_delay_ms`, and measurement instructions. Rows are
`PENDING (NOT EXECUTED)` until the approved operator run.

Measurement instructions: use two verified full-range RCA line-level outputs
receiving identical audio (one reference channel, one modified channel);
match EQ, crossover and polarity; verify the probe/second-probe setup (the
earlier plan noted only one probe was available — a second probe and ground
lead are required); trigger on the reference burst leading edge; capture
repeated 500 ms bursts (≥3 per setting); measure the relative delay and fill
the worksheet; compare the baseline-corrected measured relative delay against
H1/H2/H3, not the prediction. Effective run procedure follows the Phase 1
plan (`time-alignment-hardware-validation-plan.md`) and this document is
**NOT EXECUTED — PENDING OPERATOR APPROVAL**.

## Static verification (reusing Phase 1 Track B citations)

No hardware was rerun. Addresses and citation IDs below are reused from the
Phase 1 evidence (`python-zac009/docs/time-alignment-track-b-citations.csv`,
`time-alignment-track-b-evidence.md`, `time-alignment-address-evidence.md`).
`r31[4:6]` is opaque through the MCU; the host formatter is only a hypothesis.

### Exact USB A1/04 write handler — `FUN_0800A1A0`

- Dispatch: group 4 compare/branch [B-154] [B-155]; block bound `cmp
  r6,#0xa` (wider than the 10 blocks in RAM) [B-083]; record bound `cmp
  r7,#0x24` [B-084]; base load [B-085]; `block*0x128` add [B-086];
  `record*8` add [B-087].
- Payload copy into live RAM is a raw `N`-byte loop from the USB payload
  [B-088]; no clamp/scale/compare/formatter is applied to any r31 byte in
  this handler. The N≤8 single path [B-091] [B-092] invokes the group4 push
  [B-093]; the bulk N>8 path loops records `0..0x23` [B-095] [B-096].
- Record `0x24` (r36) is checked [B-089] and skipped before the serializer
  [B-090]; the A2/full push loops are likewise bounded at `0x23`
  [B-112] [B-118].
- Dirty/queue side effect: Bank04 dirty base `0x20` [B-262] shifted by block
  [B-263] gives `0x20 << block` (bits 5..14, blocks 0..9), ORed and stored
  into `0x20000238` in the bulk path [B-264] [B-098] and single path [B-265]
  [B-099]. This is **not** `1 << block` (that is Bank03 group3
  [B-144] [B-270]). Deferred block stored in `0x200001E5` [B-100]; main-loop
  retry after counter `>3` [B-101] [B-102].
- EEPROM side effects: slot EEPROM Bank04 base `0x9A0` [B-103] with explicit
  whole-block length `0x128` [B-272], write call at `0x08006B48` [B-104],
  slot stride `0x1120` [B-162] [B-163]. Geometry is `0x9A0 + slot*0x1120 +
  block*0x128 + 0xF8` for record `0x1F`; the write is the full block, not a
  single record. `FUN_080073F8` whole-block persistence copies 0x128-byte
  blocks with slot stride `0x1120` and block stride `0x128` [B-224]–[B-233]
  ([B-230] [B-231]). The EEPROM flush is **asynchronous**: RAM readback does
  not prove persistence, so `persisted_verified` is always False and the
  tool records the caveat.
- Expected wire write `A1/04/<block>/0x1F` slot 0, N=8, 8-byte payload. The
  serializing path sends record `0x1F` for blocks 0/4/5 from UART1
  [B-058]–[B-061]; the USB A1 handler stores the same raw 8 bytes.

### USART2 serializer — `FUN_080098EC(4, block, 0x1F)`

- USART2 base `0x40004400` [B-008]; group4 branch [B-016]; raw record byte
  load `ldrb r7,[r0,r5]` [B-017]; byte sent through `0x08009A4C` [B-018];
  loop bound 8 [B-019]; XOR checksum accumulation with no value compare
  [B-020]; helper resolves to USART2 base [B-021].
- Therefore the 8-byte r31 record is serialized **raw**, with no transform on
  any byte, no clamp/scale and no delay/time formatting.

### Why `r31[4:6]` stays opaque / HYPOTHESIS

- Alias-aware fixed-displacement scans over all 10 live Bank04 blocks
  (`0x20000DA6 + block*0x128 + offset`) find **zero** MCU memory references to
  `r31[4:6]` (`+0xFC..+0xFE`) [B-064]; whole-block copies are raw
  [B-243]–[B-260] and persistence is raw [B-224]–[B-233].
- Raw whole-image search finds no delay/time/unit strings in `flash_64k.bin`
  [B-079] [B-080].
- Conclusion: `r31[4:6]` is **opaque through the MCU**; the host formatter H1
  and the 48 kHz-sample hypothesis H2 are hypotheses only, and the peer-DSP
  interpretation is `UNKNOWN`. Only an approved physical measurement can
  resolve H1/H2/H3.

## Operator run outline (future only)

1. With explicit operator approval, run `backup --block <b> --out <dir>`
   (read-only) to save r31 + the full 296-byte block and manifest.
2. Measure the pre-write baseline channel delay (two probes, identical
   source, matching EQ/crossover/polarity) and record it in `baseline_pre`.
3. Run `write --backup <dir>` (dry-run) to inspect payloads, then
   `write --backup <dir> --execute` and type the exact per-write phrase for
   each of the six raw values.
4. For each setting, measure repeated 500 ms bursts, fill the worksheet, and
   use `analyze --csv <filled.csv>` to compare baseline-corrected measured
   delay against H1/H2/H3.
5. Run `restore --backup <dir>` (dry-run), then `restore --backup <dir>
   --execute` with the exact phrase; verify full-block equality with the
   backup and re-measure `baseline_post`.

Stop conditions: any unexpected diff/readback mismatch (STOP, keep artifacts,
run explicit restore), device reboot/hang/loss of communication, unexpected
preset/EEPROM change, or any step requiring flash/GPIO/UART injection.

No hardware execution until the operator returns and explicitly approves.
