# ZAC-009 MLPH-EV1.03 — Polarity runtime preparation (H3)

Status: **A/B/A VALIDATION COMPLETE — `output.polarity` `VERIFIED_RUNTIME` on
H3 for raw 0/1; baseline restored.** Runtime evidence is consolidated in
`polarity-runtime-evidence.md`. No quantitative phase/amplitude/delay
measurement is claimed; other values/outputs remain `UNKNOWN`.

## 1. Evidence classification

| Statement | Classification |
|---|---|
| DCP680 GUI/dialog 522 controls 3070..3077 -> `FUN_004c4e30` toggle -> `FUN_004afa80` -> `FUN_004b38e0` writes record 0x1F payload byte 1 -> Bank296 +0xF9; formatter prints `Pol+`/`Pol-` (0 = Pol+, non-zero = Pol-) | `VERIFIED_STATIC` — **DCP680_HOST_APP only** |
| ZAC-009 Bank04 block +0xF9 is stored/read raw and serialized as record 0x1F byte 1 with no MCU interpretation | `VERIFIED_STATIC` |
| ZAC-009 treats r31[1] as binary audio polarity on H3 | `VERIFIED_RUNTIME` for H3 raw 0/1 after §9 A/B/A; this preparation began as `HYPOTHESIS` (PP-CAND-01, rank 1) |
| ZAC-009 has continuous phase/degree control | `UNKNOWN`; no DCP680 strings/control and no ZAC consumer found |
| r31[6] (`+0xFE`) or r31[7] (`+0xFF`) is polarity | `UNKNOWN`, low-rank alternatives only; DCP680 maps them to different object fields |

The complete DCP680 static chain, GUI message map, record/offset map, ZAC
transport path and citation IDs are in `polarity-phase-analysis.md` and
`polarity-phase-candidates.csv`.

## 2. Candidate fields (no candidate assumed correct)

| Byte | Block offset | Current | DCP680 object mapping | ZAC fixed-offset consumer | Assessment |
|---|---:|---:|---|---|---|
| r31[0] | 0xF8 | 0x01 | `+0x1e61`, On/Off enable | none | excluded from polarity |
| **r31[1]** | **0xF9** | **0x00** | **`+0x1e60`: 0=Pol+/normal, non-zero=Pol-/inverted** | **none; raw pass-through** | **selected PP-CAND-01 (prep HYPOTHESIS; §9 H3 VERIFIED_RUNTIME 0/1)** |
| r31[2:4] | 0xFA..0xFB | 58 02 | `+0x1e62`, u16 gain/level | UART1 panel level, clamp 0..600 | exclude; matches existing observed 600/0x0258 |
| r31[4:6] | 0xFC..0xFD | 00 00 | `+0x1e68`, u16 time/delay | none | restored raw 0; separate field |
| **r31[6]** | **0xFE** | **0x00** | **`+0x1e6a`: setter `FUN_004afaf0` propagates over 0x1F EQ bands; default 1; getter `FUN_004afbb0`** | **none; raw pass-through** | **not selected; low-rank alternative, semantics UNKNOWN on ZAC** |
| r31[7] | 0xFF | 0x06 | `+0x1e6b`: getter `FUN_004b17e0`, default 0, preset-like | none; raw pass-through | not selected; observed constant 0x06 |

**Offset 0xFE specifically:** it is r31 byte 6, not byte 1 or the polarity
object `+0x1e60`. Its DCP680 setter has a 31-band propagation loop; the only
caller found in the disassembly is the GUI/state function at `0x4f19b0` via
`0x4012bc`, and there is no `Pol+`/`Pol-` formatter or polarity toggle chain
for it. ZAC has zero fixed-offset effective-address references for it, just
raw store/read/serialization. This does not prove what the absent DSP
firmware does with the byte, so its ZAC meaning remains `UNKNOWN`; it is not
assumed to be polarity.

**r31[1] is selected because it is the only candidate with a complete DCP680
binary-polarity GUI-to-record chain, not because ZAC polarity is assumed.**
The experiment below can falsify it.

### Bit masks and valid values

- r31[1]: whole `u8` flag, no bit mask. DCP680 writes/test `0` vs non-zero;
  experimental value is strictly `0x01` (one byte).
- r31[6]: whole `u8` flag, no bit mask; DCP680 default 1; ZAC baseline 0.
- r31[7]: whole `u8` value, no bit mask; DCP680 default 0; ZAC baseline 6.
- Mapping for target: USB A1 group **4**, block **2**, record **0x1F** payload
  byte **1** -> RAM `0x20000DA6 + 2*0x128 + 0xF9 = 0x200010EF`; slot-0 EEPROM
  `0x9A0 + 2*0x128 + 0xF9 = 0x0CE9`; DCP680 host bank
  `0x81DAE1 + 2*0x128 = 0x81DD31`.

## 3. Read-only backup performed on the bench

Remote bench host: `xdien@100.120.39.16`, firmware `MLPH-EV1.03`, USB HID
`0483:5750` (`/dev/hidraw4`), A2 readback only.

- H3 target backup: remote
  `runs/polarity-prep-b02-20261226T124501Z` (local copy
  `/home/xdien/workspaces/zac009-polarity-runtime-20261226/polarity-prep-b02-20261226T124501Z`),
  created `2026-12-26T12:45:01.620Z`.
  - 296 bytes SHA-256: `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`
  - r31 bytes: `0100580200000006`; SHA-256:
    `40d5c03facb64bd38cb33454a0dd55bf97d7e1981d53c946a8c4bd0b0ef001b0`
  - byte `0xF9` = `0x00`; byte `0xFE` = `0x00`; byte `0xFF` = `0x06`
- H1 reference backup (read-only, monitoring): remote
  `runs/polarity-prep-b00-20261226T124507Z` (local copy alongside above),
  created `2026-12-26T12:45:07.474Z`; SHA-256:
  `df8fc0fdccdec5e3887fafd8f49664c718e9ca1be6747562296397a255df9afa`;
  r31 `0100580200000006`.
- Time Alignment remains raw 0. No live block byte differs from the backup.

## 4. Prepared single-byte experiment — H3 block 2 only

Only `r31[1]` changes `0x00 -> 0x01`; every other byte must remain identical.
No scan loop, no other block, no other record.

- Target r31 after: `0101580200000006`
- Expected r31 SHA-256:
  `2329a92ef875a6e5635676ffcbf16c6e6ece7976c7b95ea35414afa73dce12fa`
- Exact 8-byte A1 payload: `0101580200000006`
- Changed block offset: **`249` (`0xF9`) only**
- Expected post-write full 296-byte block SHA-256:
  **`3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a`**
- Exact USB-HID A1 frame (24 bytes):
  `77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 01 58 02 00 00 00 06 ed aa`

### Dry-run command (already run read-only on the bench)

```bash
cd /home/xdien/workspaces/dsp-zac009/phase2-readonly
python3 polarity_phase1.py write \
  --backup runs/polarity-prep-b02-20261226T124501Z
```

Result: `status=dry_run`, `writes_sent=0`, `write_attempted=false`, expected
block SHA `3b0499a7...6d3a2a`, confirmation phrase:

```text
CONFIRM POLARITY WRITE block=2 record=0x1F r31[1]=1
```

### Write command — NOT EXECUTED; requires operator approval

After the operator confirms the bench and supplies that exact phrase at the
TTY prompt:

```bash
python3 polarity_phase1.py write \
  --backup runs/polarity-prep-b02-20261226T124501Z --execute
```

The tool sends exactly one A1 frame, then reads back the complete 296-byte
block and requires SHA-256 `3b0499a7...6d3a2a` and byte-identical match except
offset `0xF9`. Any mismatch stops; there is no retry or automatic rollback.
`persisted_verified=false` always.

### Restore command — prepared, NOT EXECUTED

Expected restored full block SHA-256: `b5bd743a...a9165f`; expected r31:
`0100580200000006`; only offset `0xF9` changes `01 -> 00`.

Restore frame:
`77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 00 58 02 00 00 00 06 ec aa`

Dry-run check now (bench is already original; currently reports
`ALREADY_ORIGINAL`, `writes_sent=0`):

```bash
python3 polarity_phase1.py restore \
  --backup runs/polarity-prep-b02-20261226T124501Z
```

After the experiment, execute restore with the typed phrase:

```bash
python3 polarity_phase1.py restore \
  --backup runs/polarity-prep-b02-20261226T124501Z --execute
```

Required exact phrase:

```text
CONFIRM POLARITY RESTORE block=2 record=0x1F r31=0100580200000006
```

Restore success requires `RESTORED_VERIFIED`, block SHA
`b5bd743a...a9165f`, H1 block 0 still `df8fc0fd...9afa`, and only offset 249
changed. `persisted_verified=false`; EEPROM persistence is not claimed.

## 5. Measurement plan (before and after approved write)

Bench constraints: scope probes on verified RCA line-level pre-outs only
(CH1 H1 reference, CH2 H3 target); speakers/power outputs disconnected; do not
connect scope ground to BTL speaker terminals. Optical input Left only.
Both channels measured from the same source; record baseline before the write
and repeat the same captures after it.

1. **Pre-write baseline:** sine at 1 kHz, 2 kHz, 5 kHz (and optionally 10 kHz),
   plus the prepared 1 kHz sine burst (`ta_bursts_500ms.wav`). Record relative
   phase and amplitude H3/H1. Baseline from prior bench state: H1 ~340 mVpp,
   H3 ~373 mVpp; keep amplitude comparison relative to that baseline.
2. **Post-write, 1 kHz steady-state:** expect H3 waveform inverted relative to
   H1: ~180 deg phase difference; no significant amplitude change; no time
   offset in waveform peaks/envelope. A time delay is not sufficient evidence
   of polarity.
3. **Multi-frequency check:** repeat steady-state at 2 kHz and 5 kHz. Binary
   polarity should remain an inversion (~180 deg modulo 360 deg) at every
   frequency. A residual time delay would vary as `360 * f * delay` (e.g.
   ~0.5 ms gives 180 deg at 1 kHz but 360 deg at 2 kHz and 900 deg at 5 kHz);
   this separates polarity from Time Alignment/other delay.
4. **Burst check:** use 1 kHz sine burst. Expect inverted carrier and aligned
   burst envelope/leading edge, no extra delay, no burst stretching/truncation.
5. **Falsifier:** if writing r31[1]=1 produces no inversion, only a delay,
   a level/amplitude change, mute, or an unrelated effect, PP-CAND-01 is
   falsified for ZAC H3. Restore immediately and do not promote it. Do not
   auto-try r31[6]/r31[7].

If the measured behavior matches inversion at all tested frequencies and the
burst check, record observations separately from predictions and keep any
promotion scoped to H3 and the tested raw value. Independent repeatability
remains a separate evidence question.

## 6. State at preparation time (before the approved write)

- H3 block SHA was `b5bd743a...a9165f` (original, Time Alignment raw 0).
- r31 was `0100580200000006`; byte `0xF9=00`, `0xFE=00`, `0xFF=06`.
- No A1 frame had been sent at that stage. No EEPROM/flash write.
- Tool staged on bench at
  `/home/xdien/workspaces/dsp-zac009/phase2-readonly/polarity_phase1.py`;
  offline tests: 7 OK. Live dry-run had `writes_sent=0`.

## 7. Executed write — operator approved the exact phrase

The operator sent the exact phrase
`CONFIRM POLARITY WRITE block=2 record=0x1F r31[1]=1`. Exactly one A1 frame
was then sent; no retry, no automatic scan, no flash/EEPROM operation.

- Result: `status=verified`, `writes_sent=1`, `write_attempted=true`,
  `written=true`, `readback_verified=true`.
- ACK type `81` (0x51), address 1, group 4, opcode 2, block 2, slot 0,
  record/selector 31 (0x1F), echo `0000`.
- Written frame:
  `77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 01 58 02 00 00 00 06 ed aa`
- Readback r31: `0101580200000006`; r31 SHA:
  `2329a92ef875a6e5635676ffcbf16c6e6ece7976c7b95ea35414afa73dce12fa`.
- Readback full block SHA:
  `3b0499a7edfdb96de9a9848b1a55d7eb181e53be363e3f3a20230ef8516d3a2a`.
- Independent read-only post-write backup
  `runs/post-polarity-r31-1-b02-20261226T125656Z` (created
  `2026-12-26T12:56:56.403Z`) confirms exactly one byte diff versus baseline:
  offset `249` (`0xF9`) `00 -> 01`; `0xFE` stays `00`, `0xFF` stays `06`.
- H1 reference block 0 post-write backup
  `runs/post-polarity-r31-1-b00-20261226T125701Z` is byte-identical to the
  pre-write H1 backup (SHA `df8fc0fd...9afa`).
- `persisted_verified=false`; EEPROM persistence is not claimed.

State after the write (superseded by §8): H3 r31[1]=1 active; Time Alignment
raw 0; restore not yet executed at that time.

## 8. Executed restore — operator approved the exact phrase

The operator sent the exact phrase
`CONFIRM POLARITY RESTORE block=2 record=0x1F r31=0100580200000006`.
Exactly one restore A1 frame was sent; no retry, no additional candidate.

- Result: `status=RESTORED_VERIFIED`, `writes_sent=1`,
  `write_attempted=true`, `written=true`, `readback_verified=true`.
- ACK type `81` (0x51), address 1, group 4, opcode 2, block 2, slot 0,
  record/selector 31 (0x1F), echo `0000`.
- Restore frame:
  `77 77 77 ee a1 01 00 04 02 1f 00 00 08 00 01 00 58 02 00 00 00 06 ec aa`
- Readback r31: `0100580200000006`; block SHA:
  `b5bd743a1b51eeee37882720c7eadf09408260ee5f02069a5e6b008bb8a9165f`.
- Independent read-only post-restore backup
  `runs/post-polarity-restore-b02-20261226T130010Z` (created
  `2026-12-26T13:00:10.477Z`) is byte-identical to the pre-write baseline;
  the only diff from the written state is offset `249` (`0xF9`) `01 -> 00`.
- H1 block 0 post-restore backup
  `runs/post-polarity-restore-b00-20261226T130018Z` remains byte-identical
  (`df8fc0fd...9afa`).
- Time Alignment remains raw 0. `persisted_verified=false`.

Current hardware state: **original baseline; r31 `0100580200000006`; no
polarity candidate active.** The later operator waveform report is recorded in
§9; no further write is authorized without operator approval.

## 9. Operator waveform report and final classification

The operator subsequently reported (user-reported; no numeric values
supplied):

- "r31[1] = 1 produces waveform inversion matching the predicted simulation."
- "Sine burst: H1 and H3 appear simultaneously but with opposite polarity."
- "No additional delay is observable at the current oscilloscope resolution."

Combined with the verified A/B/A readback sequence above (baseline 0 → write 1
→ observe inversion → restore 0), `output.polarity` is classified
**`VERIFIED_RUNTIME` for H3, `r31[1]` raw `0` = Normal / `1` = Reverse**.
Other raw values, other output channels, continuous phase/degrees and EEPROM
persistence remain `UNKNOWN`. No quantitative phase/amplitude/delay figures
are claimed. Full transaction log and scope limits:
`polarity-runtime-evidence.md`.

Current hardware state remains original baseline; no additional write was
performed for this evidence task.
