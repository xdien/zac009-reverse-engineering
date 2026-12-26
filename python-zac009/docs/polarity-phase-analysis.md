# ZAC-009 (MLPH-EV1.03) — Track A: Polarity and Phase

> **Runtime addendum (2026-12-26):** the static hypothesis for `r31[1]`
> (`block+0xF9`, record `0x1F` byte 1) was subsequently validated by an H3
> A/B/A write/readback/restore run and operator waveform observations. Field
> classification is now **`VERIFIED_RUNTIME` on H3 for raw `0x00` (Normal) /
> `0x01` (Reverse)**; other values, other outputs, continuous phase/degrees
> and EEPROM persistence remain `UNKNOWN`. Evidence:
> `polarity-runtime-evidence.md`. The static-only narrative below is retained
> as the original derivation.

- **Task:** `t_d4ff53a0` (Track A only, tenant `agora-zac009-polarity-limiter`).
- **Scope:** STRICT STATIC/OFFLINE preparation. No hardware connection, no A1/A2
  command execution, no EEPROM write, no firmware flash, no GPIO/UART/injection,
  no preset change, no network, and no PXE-DSP claim beyond recording absence.
  Every hardware question is a `PENDING` item, not an experiment;
  **NOT EXECUTED — PENDING OPERATOR APPROVAL**.
- **Peer-semantics scope:** DCP680 findings are scoped to `DCP680_HOST_APP`; ZAC
  firmware findings are scoped to the pinned MLPH-EV1.03 image. Neither proves
  the DSP peer's interpretation.
- **Citations:** every bracket id `[PP-…]` maps 1:1 to
  `python-zac009/docs/polarity-phase-citations.csv` and is re-derived from pinned
  raw artifacts by `python-zac009/tools/verify_polarity_phase_citations.py`.
  Candidate rows are `PP-CAND-01`..`PP-CAND-11` in
  `python-zac009/docs/polarity-phase-candidates.csv`.
- **Boundaries respected:** no edits to `python-zac009/zac009_sdk/`, existing
  time-alignment files, or Track B/C files. Only new Track A deliverables plus
  the offline verifier and citation index are committed.

## 1. Answer at a glance

| Question | Track A answer | Confidence | Citations |
|---|---|---|---|
| Does DCP680 have binary polarity? | **Yes.** r31[1] (`0x81dae1`), object `this+0x1e60`: `0` = Pol+/正相, `1` = Pol-/反相; GUI dialog 522 buttons 3070..3077 -> handler `FUN_004c4e30` -> setter `FUN_004afa80` -> writer `FUN_004b38e0` -> frame sub-id `0x1F` payload byte 1. | `VERIFIED_STATIC` for the host path | [PP-DCP-STR-POLP] [PP-DCP-STR-POLM] [PP-DCP-STR-ZHENG] [PP-DCP-STR-FAN] [PP-DCP-INIT-01] [PP-DCP-GET-01] [PP-DCP-SET-01] [PP-DCP-FMT-01] [PP-DCP-FMT-02] [PP-DCP-FMT-03] [PP-DCP-FMT-04] [PP-DCP-FMT-05] [PP-DCP-FMT-06] [PP-DCP-DIALOG-01] [PP-DCP-MSGMAP-01] [PP-DCP-UI-01] [PP-DCP-UI-05] [PP-DCP-WR-01] [PP-DCP-WR-02] [PP-DCP-WR-03] [PP-DCP-WR-05] [PP-DCP-PKT-06] |
| Does DCP680 have continuous phase (degrees)? | **No host evidence.** Raw PE searches return 0 hits for `Phase`/`相位`/`degree`/`0°`/`180°`/`360°`; the only `Invert` hits are GDI import names (`InvertRect`/`InvertRgn`); only binary `Pol+`/`Pol-` exist. | `VERIFIED_STATIC` for absence of host strings/controls; DSP `UNKNOWN` | [PP-DCP-ABS-PHASE-A] [PP-DCP-ABS-PHASE-U] [PP-DCP-ABS-DEG-A] [PP-DCP-ABS-DEG-U] [PP-DCP-ABS-DEGSYM-A] [PP-DCP-ABS-DEGSYM-U] [PP-DCP-ABS-ZH-G] [PP-DCP-ABS-ZH-U] [PP-DCP-GDI-01] [PP-DCP-GDI-02] |
| Does ZAC-009 expose a host-accessible polarity field? | **`VERIFIED_RUNTIME` on H3 for raw `0x00`/`0x01` (A/B/A 2026-12-26):** Bank04 r31[1] (`block+0xF9`, record `0x1F` byte 1): `0x00` = Normal, `0x01` = Reverse (waveform inversion); other values/outputs `UNKNOWN`. ZAC MCU serializes the raw byte; operator observed waveform inversion and simultaneous opposite-polarity 1 kHz sine burst with no observable additional delay; restore readback-verified. | `VERIFIED_RUNTIME` (H3 only; dynamic addendum to static candidate) | [PP-ZAC-LIT-04] [PP-ZAC-LIT-05] [PP-ZAC-LIT-06] [PP-ZAC-B4TPL-OFF1] [PP-ZAC-EXP-R31-O1] [PP-ZAC-M4-R31-O1] [PP-ZAC-REF-03] [PP-ZAC-A1-06] [PP-ZAC-A2-07] [PP-ZAC-SER-12] |
| Does ZAC-009 support continuous phase? | **No static evidence in host protocol or ZAC firmware.** No phase/degree strings, no scaling/formatter, no MCU field consumer; DSP-side semantics remain `UNKNOWN` because peer firmware is absent. | `UNKNOWN` (rank 2/11 candidate rows) | [PP-DCP-ABS-PHASE-A] [PP-DCP-ABS-DEG-A] [PP-DCP-WR-09] [PP-DCP-WR-10] [PP-ZAC-REF-05] [PP-ZAC-B4TPL-OFF1] |
| What are Bank04 r31 bytes 6 and 7? | Pass-through flags only: DCP680 maps byte 6 to object `+0x1e6a` (31-band EQ propagation, default 1) and byte 7 to `+0x1e6b` (getter `FUN_004b17e0`, default 0); ZAC has zero fixed-offset consumers for both; observed ZAC data: byte 6 = `00` in 29/30 blocks (1 only mode02 H1), byte 7 = `06` in all 30 + template blocks. | `VERIFIED_STATIC` for DCP680 mapping and ZAC zero consumers; ZAC semantics `UNKNOWN` | [PP-DCP-WR-07] [PP-DCP-WR-08] [PP-DCP-INIT-02] [PP-DCP-INIT-03] [PP-DCP-EQ-01] [PP-DCP-EQ-02] [PP-DCP-EQ-03] [PP-DCP-EQ-04] [PP-DCP-PRESET-01] [PP-ZAC-REF-07] [PP-ZAC-REF-08] [PP-ZAC-B4TPL-OFF6] [PP-ZAC-B4TPL-OFF7] [PP-ZAC-EXP-R31-O6] [PP-ZAC-M4-R31-O6] |
| Does Bank03 carry polarity/phase? | **No static DSP carrier.** Bank03 r31[6:8] are bytes `c2 01` = u16 450 (block 0) or `58 02` = u16 600 (blocks 1..4) in templates; Bank03 is copied raw only, and serializer group 3 returns before TX. | `VERIFIED_STATIC` (no USART2 output); semantic identity `UNKNOWN` | [PP-ZAC-B3TPL-R31-B0] [PP-ZAC-B3TPL-R31-B1] [PP-ZAC-A1-30] [PP-ZAC-A1-31] [PP-ZAC-A2-16] [PP-ZAC-SER-05] [PP-ZAC-SER-06] [PP-ZAC-SER-07] |
| Is PXE-DSP APP AV1.08 analyzed? | **No — PENDING/BLOCKED:** the binary is absent on this host; no PXE analysis is fabricated. | `BLOCKED` | see §6 |

**Verdict for Track A:** DCP680 supports **binary polarity only** (no continuous
phase). ZAC-009's host protocol carries the same raw record byte `r31[1]`;
subsequent runtime A/B/A validation on H3 confirmed binary polarity inversion
for raw `0x00` (Normal) / `0x01` (Reverse), **`VERIFIED_RUNTIME` on H3 only**.
Other outputs/values remain `UNKNOWN`. Continuous phase is **not supported by
any static host/ZAC evidence**; if it exists it would be inside the unseen DSP
peer and remains `UNKNOWN`.

## 2. Artifact pins and method

All derivation is offline from the pinned artifacts below; the verifier re-hashes
each pin before checking citations.

| Pin | Artifact | Pinned value |
|---|---|---|
| [PP-PIN-01] | `/home/xdien/zac-chs-re-ghidra/DCP680.exe` | sha256 `b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29` |
| [PP-PIN-02] | `/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt` | sha256 `80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b` (1,333,073 lines) |
| [PP-PIN-03] | `verified-run/evidence/listing.tsv` | sha256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` |
| [PP-PIN-04] | `verified-run/input/flash_64k.bin` | sha256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| [PP-PIN-05] | `verified-run/evidence/ghidra_functions.csv` | sha256 `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` |
| [PP-PIN-06] | `python-zac009/export-01/bank-04.bin` | sha256 `f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72` |
| [PP-PIN-07] | `python-zac009/export-01/bank-03.bin` | sha256 `52dbd4365b026555e3382c056240376d3aa319c7e46c1aa7c38caa4883570517` |
| [PP-PIN-08] | `preset-mode4/bank-04.bin` | sha256 `7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e` |
| [PP-PIN-09] | `dcp_bank296.txt` | sha256 `f75e461e01cbe7052b95f7d1aadd1835729140c7f779f1dfd4c204d2e67cc7e2` |
| [PP-PIN-10] | `dcp_296fields_writers.txt` | sha256 `c9a3cc7cc3c8fdec6a91687359b83ec098a5fc33956bd6d29b8646e869514207` |
| [PP-PIN-11] | `verified-run/evidence/decompiled/080098ec.c` | sha256 `3584d07ac088a0d30158c722c271a087667e79ba1e69f4c786ec36069254bc5d` |
| [PP-PIN-12] | `verified-run/evidence/decompiled/0800a1a0.c` | sha256 `20dc340fead410a484db78c8887d8b9f63482ab709fc5cf57e3601877dfcea6a` |
| [PP-PIN-13] | `verified-run/evidence/decompiled/0800802c.c` | sha256 `7b15fc63f85cab150d66db962461df7d0bf21583088d7638adeba1922f42e2b0` |
| [PP-PIN-14] | `verified-run/evidence/decompiled/0800aaa4.c` | sha256 `bc7aa1075c09ca5ed0a782900e21b38e5801df410f745d64271be538579d79d5` |

DCP680 `pe` rows are re-derived from PE32 section mapping and exact bytes at
the VA, cross-checked against the single `full_disasm.txt` line (bytes and
normalized instruction). `pebytes` rows read raw PE data at the VA; `pe_absent`
rows count raw bytes across the entire executable in ASCII/UTF-8/UTF-16LE/GBK.
ZAC `instr` rows are checked against `listing.tsv` line/address/function/
instruction/references; `lit`/`bytes`/`survey` rows read `flash_64k.bin` or
bank exports; `refscan` rows scan every `address:type` token in the listing
`references` column for effective addresses in Bank04/Bank03 blocks.

## 3. DCP680 v2.04 host application (`DCP680_HOST_APP`)

### 3.1 Resource/string search — binary polarity present, continuous phase absent

- **Positive strings:** `Pol+` at `0x7c66c8`, `Pol-` at `0x7c66d0`, GBK `正相`
  at `0x7c66d8`, GBK `反相` at `0x7c66e0` [PP-DCP-STR-POLP] [PP-DCP-STR-POLM]
  [PP-DCP-STR-ZHENG] [PP-DCP-STR-FAN]. A report header `POL` also exists at
  `0x7bfe98` [PP-DCP-STR-POLHDR].
- **Negative results (whole-file raw byte counts = 0):** `Phase`/`phase`/`PHASE`
  in ASCII and UTF-16LE [PP-DCP-ABS-PHASE-A] [PP-DCP-ABS-PHASE-U];
  `Polarity`/`polarity`/`POLARITY` [PP-DCP-ABS-POLAR-A] [PP-DCP-ABS-POLAR-U];
  `Reverse`/`reverse` [PP-DCP-ABS-REV-A] [PP-DCP-ABS-REV-U];
  `degree`/`Degree`/`Deg` [PP-DCP-ABS-DEG-A] [PP-DCP-ABS-DEG-U];
  `0°`/`180°`/`360°` [PP-DCP-ABS-DEGSYM-A] [PP-DCP-ABS-DEGSYM-U];
  Chinese `相位|极性|倒相|相位角|相位调整|反相器` in GBK and UTF-16LE
  [PP-DCP-ABS-ZH-G] [PP-DCP-ABS-ZH-U].
- **`Invert` false positive:** only two ASCII hits, both GDI import names:
  `InvertRect` at `0x83257a` and `InvertRgn` at `0x832f4e`
  [PP-DCP-GDI-01] [PP-DCP-GDI-02]; no UTF-16LE `Invert` [PP-DCP-ABS-INVERT-U].
  No invert/phase UI label exists in DCP680.

### 3.2 Storage and accessors — r31[1] is binary polarity

- Bank 296 (`0x81d9e8`, block stride `0x128`), record `r31` at block `+0xF8`;
  byte `r31[1]` is at absolute `0x81dae1 + ch*0x128`.
- **Object source:** `this+0x1e60` (byte). Constructor default writes `0`
  (`Pol+`) [PP-DCP-INIT-01]; getter `FUN_004b17a0` reads it [PP-DCP-GET-01];
  setter `FUN_004afa80` writes it with no validation/clamp [PP-DCP-SET-01].
- **Formatter `FUN_004b4620`:** reads `+0x1e60`; non-zero selects `Pol-`/`反相`
  [PP-DCP-FMT-02] [PP-DCP-FMT-03] [PP-DCP-FMT-05]; zero selects `Pol+`/`正相`
  [PP-DCP-FMT-01] [PP-DCP-FMT-04] [PP-DCP-FMT-06]. (Chinese branch reads the
  field first at `0x4b4676`; English branch reads it at `0x4b46a3`.)
- **Bank writer `FUN_004b38e0`:** loads channel from `this+0x1eb0`, loads
  `this+0x1e60` at `0x4b3931`, stores it to `0x81dae1` at `0x4b3937`
  [PP-DCP-WR-01] [PP-DCP-WR-02]; with send flag nonzero pushes `0x1F`, channel,
  and `4`, then calls `FUN_0043fc80` via thunk `0x404a70`
  [PP-DCP-WR-03] [PP-DCP-WR-04] [PP-DCP-WR-05]. Decompiled extract confirms
  `&DAT_0081dae1.[ch*0x128] = *(param_1+0x1e60)` and the `(4, ch, 0x1f)` call
  [PP-DCP-DEC-04] [PP-DCP-DEC-05].
- **Other r31 bytes are distinct fields** (do not conflate):
  - byte 0 (`+0xF8`, `this+0x1e61`): enable/On-Off; writer stores it to
    `0x81dae0` [PP-DCP-WR-06]; formatter `FUN_004b4750` prints `"On"`/`"OFF"`
    from `+0x1e61` [PP-DCP-EN-01] [PP-DCP-EN-02] [PP-DCP-EN-03].
  - bytes 2..3 (`+0xFA`, `this+0x1e62` u16): gain; writer stores to `0x81dae2`
    [PP-DCP-WR-11] [PP-DCP-WR-12].
  - bytes 4..5 (`+0xFC`, `this+0x1e68` u16): time/delay; writer loads and
    stores to `0x81dae4` [PP-DCP-WR-09] [PP-DCP-WR-10]; not a phase-degree
    field and formatter is `%0.1fms` (prior time-alignment Track A evidence).
  - byte 6 (`+0xFE`, `this+0x1e6a`): setter `FUN_004afaf0` writes it and
    loops over `0x1f` EQ bands propagating the value [PP-DCP-EQ-01]
    [PP-DCP-EQ-02] [PP-DCP-EQ-03]; getter `FUN_004afbb0` reads it
    [PP-DCP-EQ-04]; constructor default is 1 [PP-DCP-INIT-02]; writer stores
    it to `0x81dae6` [PP-DCP-WR-07]. (Prior DCP680 notes call this EQ on/off;
    regardless, it is not the polarity object field.)
  - byte 7 (`+0xFF`, `this+0x1e6b`): getter `FUN_004b17e0` reads it
    [PP-DCP-PRESET-01]; writer stores it to `0x81dae7` [PP-DCP-WR-08];
    constructor default 0 [PP-DCP-INIT-03]. Prior DCP680 notes call this EQ
    preset index; it is not polarity.

### 3.3 GUI trace — dialog 522, controls 3070..3077

- **Dialog scope:** RT_DIALOG resource **522** (title empty, 163 items) is the
  only dialog containing control ids **3070..3077** (`0xBFE..0xC05`), eight
  `Button` (`cls=ORD:128`) controls in one row at `y=297`, x =
  `321,384,447,510,572,635,697,760`, style `0x50010000`, empty static resource
  text [PP-DCP-DIALOG-01]. No other dialog (including dialog 108) contains
  these ids; dialog 108 is the `CHn Limiter && Compression` dialog.
- **Message map:** table at `0x7c6d40` has 106 entries; the eight entries with
  ids 3070..3077 are `msg=0x111`, `code=0`, `idLo=idHi=3070+i`,
  `sig=0xc`, each pfn resolving through a thunk and a per-channel wrapper
  (`push 0..7`; `call 0x405367` -> `jmp 0x4c4e30`) [PP-DCP-MSGMAP-01].
  Example channel-0 chain: map pfn `0x4014bf` -> `0x4c4fa0` (pushes 0, calls
  `0x405367`) [PP-DCP-UI-07] [PP-DCP-UI-08] [PP-DCP-UI-09] [PP-DCP-UI-10].
- **Handler `FUN_004c4e30(ch)`:** fetches control `ch+0xbfe`
  [PP-DCP-UI-01]; calls boolean getter helper `0x4022c0 -> 0x411330`
  [PP-DCP-UI-02]; computes `new = (old == 0)` (toggle)
  [PP-DCP-UI-03] [PP-DCP-UI-04]; calls polarity setter via
  `0x403ec7 -> FUN_004afa80` [PP-DCP-UI-05]; updates the control state via
  `0x402833 -> 0x411260` [PP-DCP-UI-06]. This is the complete GUI-to-setter
  path for a user toggling binary polarity.

### 3.4 GUI-to-packet trace (last statically verified stage)

`FUN_0043fc80(param_1=group, param_2=channel, param_3=record)` builds the
24-byte `A1` frame at `0x81ce00` [PP-DCP-DEC-01]..[PP-DCP-DEC-03]:

| Frame byte(s) | Value / source | Citations |
|---:|---|---|
| 0..3 | `68 68 68 EE` (prefix) | [PP-DCP-PKT-08] [PP-DCP-PKT-09] [PP-DCP-PKT-10] [PP-DCP-PKT-11] |
| 4 | `A1` | [PP-DCP-PKT-01] |
| 5 | byte at `0x8047ac` = `0x01` | [PP-DCP-PKT-02] [PP-DCP-PKT-19] |
| 6 | `00` | (builder zero; decompile context) |
| 7 | group = `4` (296-byte Bank04 path) | [PP-DCP-PKT-03] |
| 8 | channel `0..7` | [PP-DCP-PKT-04] |
| 9 | record/sub-id `0x1F` (r31) | [PP-DCP-PKT-05] |
| 10 | flag computed for record-4 path | (not needed for this trace) |
| 12..13 | payload length `08 00` (8) | [PP-DCP-DEC-02] |
| 14..21 | r31 block bytes 0..7 from `0x81d9e8 + ch*0x128 + 0x1F*8 + i` (payload starts at frame byte 14) | [PP-DCP-PKT-06] [PP-DCP-PKT-07] [PP-DCP-PKT-20] [PP-DCP-PKT-21] |
| 22 | XOR of frame bytes 4..21 | [PP-DCP-PKT-12] [PP-DCP-PKT-13] [PP-DCP-PKT-14] [PP-DCP-PKT-15] |
| 23 | `AA` | [PP-DCP-PKT-16] |

- Size argument is `0x18` (24) pushed at `0x43ff01`, then finalizer thunk
  `0x403896` -> `0x43fb30` is called [PP-DCP-PKT-17] [PP-DCP-PKT-18].
  Group-4 payload loop reads the 296-byte bank at
  `[ch*0x128 + record*8 + i + 0x81d9e8]` [PP-DCP-PKT-06] [PP-DCP-DEC-03].
- **Polarity byte position for the DCP680 host frame:** r31[1] is payload byte
  **1**, i.e. **frame byte 15** (frame payload starts at byte 14). The record
  is group/record **4 / 0x1F**, channel 0..7. The same byte is written to the
  296-bank at `0x81dae1 + ch*0x128`. The lower COM/HID transport send layer
  is not re-traced in this track; the frame buffer content and finalizer are
  the last verified static stage.

### 3.5 DCP680 alternatives excluded

- `r31[0]` enable/On-Off has its own formatter and field (`+0x1e61`), not
  polarity [PP-DCP-EN-01] [PP-DCP-EN-02] [PP-DCP-EN-03] [PP-DCP-WR-06].
- `r31[2:4]` gain (`+0x1e62`) and `r31[4:6]` time (`+0x1e68`) are separate
  fields [PP-DCP-WR-11] [PP-DCP-WR-12] [PP-DCP-WR-09] [PP-DCP-WR-10].
- `r31[6]` (31-band EQ propagation field `+0x1e6a`) and `r31[7]`
  (`+0x1e6b`, preset-like field) are not polarity [PP-DCP-EQ-01]..[PP-DCP-EQ-04]
  [PP-DCP-PRESET-01] [PP-DCP-WR-07] [PP-DCP-WR-08].
- No continuous-phase GUI control/degree scaling exists in DCP680; only
  binary `Pol+`/`Pol-` labels and the time/delay (`ms`) formatter.
- **DCP680 conclusion:** binary polarity **yes** (`r31[1]`); continuous phase
  **no host feature**. All DCP680 statements are host-application only.

## 4. ZAC-009 MLPH-EV1.03 static firmware

### 4.1 Bank04 geometry, templates, and r31 layout

- Live Bank04 base `0x20000DA6` is loaded from literals at `0x08008450`
  [PP-ZAC-LIT-04], `0x080099FC` [PP-ZAC-LIT-05], and `0x0800A5F4`
  [PP-ZAC-LIT-06]; source instruction refs `20000da6:PARAM` total 5
  occurrences [PP-ZAC-REF-11]. `FUN_0800a1a0`/`FUN_0800802c` use block stride
  `0x128`; serializer uses `block*0x128 + record*8` [PP-ZAC-SER-08]..[PP-ZAC-SER-12].
- Bank04 template blocks are at flash `0x0800C58E + i*0x128`; block-0 r31 is
  `01 00 58 02 00 00 00 06` [PP-ZAC-B4TPL-R31], with per-byte surveys over all
  10 template blocks: r31[0]=`0x01` ×10 [PP-ZAC-B4TPL-OFF0], r31[1]=`0x00` ×10
  [PP-ZAC-B4TPL-OFF1], r31[6]=`0x00` ×10 [PP-ZAC-B4TPL-OFF6], r31[7]=`0x06`
  ×10 [PP-ZAC-B4TPL-OFF7]. Bank03 templates are at `0x0800D23E` (block 0) and
  `0x0800D11E` (blocks 1..4) [PP-ZAC-LIT-02] [PP-ZAC-LIT-03].
- Record r31 is record `0x1F` at block offset `+0xF8`..`+0xFF`:
  - byte 0 `+0xF8` enable/On-Off-like (DCP680 `+0x1e61`),
  - byte 1 `+0xF9` **binary polarity candidate** (DCP680 `+0x1e60`),
  - bytes 2..3 `+0xFA` u16 level (only ZAC field-level consumer path),
  - bytes 4..5 `+0xFC` u16 time/delay (no ZAC consumer),
  - byte 6 `+0xFE` flag (DCP680 `+0x1e6a` EQ propagation field),
  - byte 7 `+0xFF` flag (DCP680 `+0x1e6b` preset-like field).

### 4.2 Fixed-offset consumer scan (effective-address evidence)

The citation scan counts every `address:type` token in the `references` column
of `listing.tsv` for the 10 Bank04 blocks (`base 0x20000DA6`, stride `0x128`):

- **`r31[2:4]` (`+0xFA`): 8 references** [PP-ZAC-REF-01], all in
  `FUN_0800aaa4` UART1 panel paths: e.g. read `[r2,#0xfa]` refs `20000ea0:DATA`
  [PP-ZAC-U1-01], clamp compare `#0x258` (600) [PP-ZAC-U1-02], writes
  [PP-ZAC-U1-03] [PP-ZAC-U1-04] [PP-ZAC-U1-05], display readback
  [PP-ZAC-U1-06]; blocks 4/5 use `+0x59A` and `+0x6C2` refs `20001340`
  [PP-ZAC-U1-07] [PP-ZAC-U1-08]. The `#0xfc` immediate appears only as an
  `eor` checksum constant at `0x0800ad8a` [PP-ZAC-IMM-FC]; `#0xf9`/`#0xfe`
  eor checksum constants are at `0x0800af54`/`0x0800b4c8`
  [PP-ZAC-IMM-F9] [PP-ZAC-IMM-FE].
- **All other tested r31 bytes have 0 effective-address refs across all 10
  blocks:** `+0xF8` [PP-ZAC-REF-02], `+0xF9` [PP-ZAC-REF-03], `+0xFB`
  [PP-ZAC-REF-04], `+0xFC` [PP-ZAC-REF-05], `+0xFD` [PP-ZAC-REF-06],
  `+0xFE` [PP-ZAC-REF-07], `+0xFF` [PP-ZAC-REF-08].
- **Caveat / alias-aware interpretation:** indexed copy loops read arbitrary
  bytes (`ldrb r7,[r0,r5]` in the serializer [PP-ZAC-SER-12];
  `ldrb r1,[r7,r0]`/`strb r1,[r2,#0xe]` in A2 group4 [PP-ZAC-A2-07]
  [PP-ZAC-A2-08]; `ldrb r2,[r2,#0xe]`/`strb r2,[r1,r0]` in A1 group4
  [PP-ZAC-A1-05] [PP-ZAC-A1-06]). Those loops transport every byte verbatim;
  they are not field-level consumers and do not contradict zero fixed-offset
  hits for bytes 1/6/7.
- Therefore ZAC firmware **does not interpret** r31[1], r31[6] or r31[7];
  they are opaque payload bytes. The only MCU-interpreted Bank04 r31 field is
  the level at `+0xFA` (which is not polarity/phase).

### 4.3 USB A1/A2 (host frame) paths — raw write/read and persistence

- **A1 group 4 (`FUN_0800a1a0`):** base literal `0x0800A5F4` = `0x20000DA6`
  [PP-ZAC-LIT-06] [PP-ZAC-A1-01]; destination is
  `base + block*0x128 + record*8` [PP-ZAC-A1-02] [PP-ZAC-A1-03]; loop copies
  `param_5` bytes from frame payload at `frame+0xe` to destination with no
  transform [PP-ZAC-A1-04] [PP-ZAC-A1-05] [PP-ZAC-A1-06] [PP-ZAC-A1-07]
  [PP-ZAC-A1-08]. Record `0x24` is skipped before send [PP-ZAC-A1-09]
  [PP-ZAC-A1-10]; dirty mask is `0x20 << block` [PP-ZAC-A1-11] [PP-ZAC-A1-12];
  serializer call is `FUN_080098ec(4, block, record)` for length < 9
  [PP-ZAC-A1-13] [PP-ZAC-A1-14] [PP-ZAC-A1-15] [PP-ZAC-A1-16]. For a nonzero
  slot, it writes the same raw block to EEPROM at
  `slot*0x1120 + block*0x128 + 0x9A0`, length `0x128`
  [PP-ZAC-A1-17]..[PP-ZAC-A1-22].
- **A1 group 3 (`FUN_0800a1a0`):** block bound `<=5`, record `<=0x23`
  [PP-ZAC-A1-23] [PP-ZAC-A1-24]; raw live write at Bank03
  `0x20000806 + block*0x120 + record*8` [PP-ZAC-A1-25]; EEPROM at
  `slot*0x1120 + block*0x120 + 0x400`, length `0x120`
  [PP-ZAC-A1-26]..[PP-ZAC-A1-29]; serializer call passes group 3
  [PP-ZAC-A1-30] [PP-ZAC-A1-31] (which returns immediately; §4.4).
- **A2 group 4 (`FUN_0800802c`):** selector `0x77` reads the full `0x128`
  block raw from `0x20000DA6 + block*0x128` into the reply buffer
  [PP-ZAC-A2-01] [PP-ZAC-A2-03] [PP-ZAC-A2-07] [PP-ZAC-A2-08] [PP-ZAC-A2-09]
  [PP-ZAC-A2-10]; slot EEPROM read uses `slot*0x1120 + block*0x128 + 0x9A0`
  [PP-ZAC-A2-04] [PP-ZAC-A2-05] [PP-ZAC-A2-06]. No byte transform; reply
  contains the same opaque bytes including r31[1] at block offset `0xF9`
  within the 0x128 payload.
- **A2 group 3 (`FUN_0800802c`):** raw Bank03 read/template fill
  [PP-ZAC-A2-11] [PP-ZAC-A2-12] [PP-ZAC-A2-13] [PP-ZAC-A2-14] [PP-ZAC-A2-15];
  it calls serializer group 3 [PP-ZAC-A2-16], which is a no-op for DSP output.
- **Frame mapping to the DCP680 host candidate:** the DCP680 24-byte frame
  payload starts at frame byte 14 (`frame+0xe`); A1 copies payload byte 1 ->
  record byte 1 -> Bank04 block `+0xF9`. For group 4 record `0x1F`, that is
  the `r31[1]` candidate address `0x20000DA6 + b*0x128 + 0xF9`.
- **Caveat:** the A1 group-4 path accepts block values `0..10` (10 is outside
  the 10-block Bank04 geometry) and records `0..0x24`; record `0x24` is
  stored/EEPROM-persisted but skip-send, and the inspected A2 group-4
  selector `0x77` path has no explicit block/record bound. This track did not
  send any frame; future validation tooling must restrict writes to blocks
  `0..9` and the intended records and must never fuzz out-of-range indices.

### 4.4 USART2 serializer `FUN_080098ec`

- Entry gate: `cmp r4,#0x1` -> `beq 0x080099ec`; `cmp r4,#0x2` -> beq;
  `cmp r4,#0x3` -> beq [PP-ZAC-SER-01]..[PP-ZAC-SER-06]; `0x080099ec` is the
  function epilogue return [PP-ZAC-SER-07]. Groups 1/2/3 emit no USART2 TX.
- Group 4 path computes Bank04 address: `block*37` precompute, load base
  `0x20000DA6`, `+block*0x128`, `+record*8` [PP-ZAC-SER-08] [PP-ZAC-SER-09]
  [PP-ZAC-SER-10] [PP-ZAC-SER-11]; loops `i=0..7` reading one raw byte
  `ldrb r7,[r0,r5]` [PP-ZAC-SER-12], XORs it [PP-ZAC-SER-16], transmits via
  helper `0x08009a4c` [PP-ZAC-SER-13], loop bound 8 [PP-ZAC-SER-14]
  [PP-ZAC-SER-15]. No mask, sign, clamp, scale or table lookup is applied to
  any byte. The header bytes (`5A 5A 5A EE 51 01 03 ...`, length 8, record
  echo, checksum, `AA`) are emitted around the raw payload; the 8 bytes are
  unchanged [PP-ZAC-SER-16].
- **Consequence:** if the DSP peer treats r31[1] as polarity, the host can
  reach it via the raw A1 group-4 record `0x1F` payload byte 1; ZAC MCU adds
  no semantics. If the DSP ignores it, nothing in ZAC MCU will change audio.

### 4.5 Bank03 consumers and r31[6:8]

- Bank03 geometry: live base `0x20000806` [PP-ZAC-LIT-01], 5 blocks stride
  `0x120` (block0 template `0x0800D23E`, blocks 1..4 template `0x0800D11E`
  [PP-ZAC-LIT-02] [PP-ZAC-LIT-03]).
- Bank03 template r31 bytes: block0 `00 00 01 01 00 00 c2 01`
  [PP-ZAC-B3TPL-R31-B0]; blocks 1..4 `00 00 01 01 00 00 58 02`
  [PP-ZAC-B3TPL-R31-B1]. As little-endian u16 at bytes 6..7 these are **450**
  and **600** (not a 0/1 flag; compare Bank03 r34 `[800,56,500,0]`
  [PP-ZAC-B3TPL-R34-B0] [PP-ZAC-B3TPL-R34-B1]).
- Bank03 fixed-offset refs across all 5 blocks for r31 bytes `0xF8..0xFF`
  = **0** [PP-ZAC-REF-09]. Base literal token `20000806:PARAM` appears in only
  two rows [PP-ZAC-REF-10], inside A1/A2 group-3 paths. Group 3 serializer
  returns [PP-ZAC-SER-05] [PP-ZAC-SER-06] [PP-ZAC-SER-07]; therefore Bank03
  r31[6:8] cannot reach USART2/DSP in this image. Export-01 Bank03 is all
  zero (1440 bytes) [PP-ZAC-B3EXP-ZERO]. Bank03 is raw USB/EEPROM state, not
  an audio polarity/phase carrier.

### 4.6 Observed data for r31 bytes (templates, mode02, mode04)

- **r31[1] (`+0xF9`) is `0x00` in every observed sample:**
  template 10/10 [PP-ZAC-B4TPL-OFF1]; mode02 export 10/10
  [PP-ZAC-EXP-R31-O1]; mode04 export 10/10 [PP-ZAC-M4-R31-O1]. No observed
  `0x01` polarity state exists to correlate with audio.
- **r31[0] (`+0xF8`):** template `0x01` ×10 [PP-ZAC-B4TPL-OFF0]; mode02
  counts `0x00:5,0x01:5` [PP-ZAC-EXP-R31-O0]; mode04 `0x01:10`
  [PP-ZAC-M4-R31-O0].
- **r31[6] (`+0xFE`):** template `0x00` ×10 [PP-ZAC-B4TPL-OFF6]; mode02
  counts `0x00:9,0x01:1` (only H1) [PP-ZAC-EXP-R31-O6]; mode04 `0x00:10`
  [PP-ZAC-M4-R31-O6]. This distribution does not match DCP680's default
  EQ-on value 1 and does not establish polarity.
- **r31[7] (`+0xFF`):** template/mode02/mode04 all `0x06:10`
  [PP-ZAC-B4TPL-OFF7] [PP-ZAC-EXP-R31-O7] [PP-ZAC-M4-R31-O7].
- **r33 routing lanes:** template block0 `64 00 00 00 00 00 00 00`
  [PP-ZAC-B4TPL-R33]; mode02 block0 `00 00 00 00 64 64 64 64`
  [PP-ZAC-EXP-R33-B0]; mode04 block0 `64 00 00 00 00 00 00 00`
  [PP-ZAC-M4-R33-B0]. Routing lane patterns explain Left/Right observations
  better than polarity; no MCU consumer refs r33 (only generic copies).
- **r34/r35:** Bank03 templates r34 `[800,56,500,0]`
  [PP-ZAC-B3TPL-R34-B0] [PP-ZAC-B3TPL-R34-B1]; Bank04 r34/r35 data are
  limiter/compressor-like values and never form a degree scale; no ZAC
  consumer.

### 4.7 RAM/EEPROM persistence

- Bank04 RAM block `b` is `0x20000DA6 + b*0x128`; EEPROM slot `s` block `b`
  is `0x9A0 + s*0x1120 + b*0x128` (0x128 bytes per block), as used by A1
  write [PP-ZAC-A1-17]..[PP-ZAC-A1-22] and A2 read [PP-ZAC-A2-04]..[PP-ZAC-A2-06].
- Bank03 RAM block `b` is `0x20000806 + b*0x120`; EEPROM slot `s` block `b`
  is `0x400 + s*0x1120 + b*0x120` (0x120 bytes per block)
  [PP-ZAC-A1-26]..[PP-ZAC-A1-29] [PP-ZAC-A2-11]..[PP-ZAC-A2-16].
- Both paths copy raw bytes; no field transform exists on persistence or
  restore. Therefore a byte written to Bank04 r31[1] (`+0xF9`) persists
  byte-identically at EEPROM `0x9A0 + s*0x1120 + b*0x128 + 0xF9` if the slot
  write path is used; this was **not** executed in this track.
- ZAC main loop (`FUN_0800c1ec`) calls the USB dispatcher and UART1 panel
  handler; no phase/polarity processing is present there (verified function
  inventory [PP-ZAC-GH-01]..[PP-ZAC-GH-04]).

## 5. Ranked interpretation and alternatives

See `python-zac009/docs/polarity-phase-candidates.csv` for the machine-readable
rows (`rank`, `candidate_id`, `mechanism`, `location`, `host_command`, `record`,
`offset`, `bitmask`, `valid_values`, `units`, `scaling`, `status`, `confidence`,
`falsifier`, `evidence`, `alternative_interpretations`).

1. **PP-CAND-01 — Bank04 r31[1] (`+0xF9`) binary polarity — static
   `HYPOTHESIS` (rank 1, medium); later runtime `VERIFIED_RUNTIME` on H3 for
   raw 0x00/0x01 (see top addendum and `polarity-runtime-evidence.md`).** Only
   candidate with a complete DCP680 static polarity chain
   (GUI -> setter -> writer -> frame byte 15 -> sub-id `0x1F`) and a matching
   ZAC raw path (A1 group4 record `0x1F` byte 1 -> Bank04 `+0xF9` -> USART2
   serializer group4 8-byte raw record; A2 selector `0x77` reads it back).
   It is not `VERIFIED_STATIC` as a ZAC audio behavior because ZAC MCU never
   interprets it, all observed samples are 0, and DSP peer is absent.
   Falsifier: toggling payload byte 1 to 1 and persisting/readback does not
   produce ~180° output inversion, or affects an unrelated parameter.
2. **PP-CAND-02 — continuous phase via opaque numeric fields (r31[4:6] or
   r34/r35) — `UNKNOWN` (rank 2, low).** No DCP680 phase/degree strings or
   controls; no ZAC formatter/scaling; no MCU consumer; observed r31[4:6]=0.
   Falsifier: finding a host field that maps continuously to 0..360° or DSP
   peer phase shifter; none is in DCP680 or ZAC image.
3. **PP-CAND-03 — r31[6] (`+0xFE`) — `UNKNOWN` (rank 3, low).** DCP680 maps byte
   6 to `+0x1e6a` with 31-band EQ propagation, not `+0x1e60` polarity; ZAC has
   zero fixed-offset refs; observed 0 in 29/30 blocks. Falsifier: writing byte
   6 toggles polarity while EQ is unaffected.
4. **PP-CAND-04 — r31[7] (`+0xFF`) — `UNKNOWN` (rank 4, none).** Constant 6
   in all observed samples; DCP680 getter/writer maps it to preset-like
   `+0x1e6b`; not a varying polarity bit. Falsifier: byte 7 toggle inverts
   output.
5. **PP-CAND-05 — r31[0] (`+0xF8`) — `UNKNOWN` (rank 5, none as polarity).**
   DCP680 enable/On-Off field (`+0x1e61`, On/OFF strings); distinct from
   polarity. Falsifier: byte 0 toggles inversion instead of enable.
6. **PP-CAND-06 — r31[2:4] (`+0xFA`) — `UNKNOWN` (rank 6, none as polarity).**
   The only ZAC-consumed Bank04 r31 field (8 refs; UART1 panel level ×10/÷10
   clamp 0..600); level/gain-like, not degrees. Falsifier: level change flips
   polarity.
7. **PP-CAND-07 — r33 routing lanes (`+0x108`) — `UNKNOWN` (rank 7, none).**
   Lane values correlate with L/R routing in prior observations; no MCU
   consumer; not polarity/phase. Falsifier: lane toggle flips polarity.
8. **PP-CAND-08 — r34 (`+0x110`) — `UNKNOWN` (rank 8, none).** DCP680
   limiter/compressor-like record; no ZAC consumer; values not degree-like.
9. **PP-CAND-09 — r35 (`+0x118`) — `UNKNOWN` (rank 9, none).** DCP680
   limiter-like three-value record; no ZAC consumer; byte 7 variation does
   not separate polarity from routing.
10. **PP-CAND-10 — Bank03 r31[6:8] (`+0xFE..+0xFF`) — `UNKNOWN` (rank 10,
    none).** Template u16 450/600; group-3 serializer returns early; no
    USART2/DSP path; only raw USB/EEPROM storage.
11. **PP-CAND-11 — continuous phase outside host protocol — `UNKNOWN` (rank
    11, none).** PXE-DSP AV1.08 absent; no static evidence in available
    images. Falsifier: peer firmware/measurement demonstrates a phase shifter.

**Direct answer to “binary polarity vs continuous phase vs both vs neither”:**
- DCP680 host: **binary polarity yes (r31[1]), continuous phase no**.
- ZAC-009 MLPH-EV1.03 visible host/firmware: **binary polarity candidate only
  as an opaque pass-through byte (PP-CAND-01, HYPOTHESIS); no continuous phase
  evidence (neither operation is `VERIFIED_RUNTIME`; this track is strictly
  static)**.

## 6. PENDING / unresolved ambiguities

- **PENDING/BLOCKED — PXE-DSP APP AV1.08 binary absent.** Re-check commands
  executed on this host:
  - `find /home/xdien -maxdepth 7 \( -iname '*pxe*' -o -iname '*av1.08*' -o -iname '*av108*' \) 2>/dev/null`
    returned only unrelated false positives (`...cache/scratch/pxe_absence.log`
    and a `uv` cache directory containing `PxE` in its name) and no PXE
    executable/binary.
  - `find /home/xdien -maxdepth 6 -type f -iname '*.exe'` listed no PXE/DSP
    binary (only DCP680.exe and unrelated tools). No PXE analysis is claimed.
- **No runtime or hardware verification:** no USB/COM/USART2 traffic, no A1/A2
  frame was sent, no EEPROM/flash was written, and no speaker/oscilloscope/RCA
  measurement was performed. All candidate statuses stay `HYPOTHESIS` or
  `UNKNOWN`; nothing is `VERIFIED_RUNTIME`.
- **The ZAC DSP peer is outside `flash_64k.bin`:** the meaning of Bank04
  r31[1], r31[6], r31[7] and the existence of any continuous phase processing
  inside the DSP require the missing peer firmware or physical measurement.
- **DCP680 schema similarity is not ZAC proof:** DCP680 proves `+0x1e60` /
  `r31[1]` is its polarity field; it does not prove ZAC's DSP consumes the
  same byte as polarity. All available ZAC samples have `r31[1]=0`, so there
  is no positive data correlation.
- **Internal mismatches to keep visible:** ZAC r31[6] is `00` in 29/30 samples
  while DCP680 constructor default is `1` for its EQ-related `+0x1e6a`; ZAC
  r31[7] is constant `06` while DCP680 default is `0` for `+0x1e6b`; this may
  reflect different schema/preset state, so do not promote byte 6/7 meanings.
  Bank03 r31[6:8] u16 450/600 has no ZAC consumer and no DSP carrier.
- **Lower transport:** DCP680 host frame content is verified at the finalizer
  output buffer; the actual COM/HID send path was not re-traced in Track A
  (existing transport notes remain the reference).
- **No EEPROM dump** was present in the workspace; EEPROM geometry is derived
  statically, not observed by readback.
- **All hardware items are NOT EXECUTED — PENDING OPERATOR APPROVAL.**

## 7. Offline verification performed

Run from the repository root
`/home/xdien/workspaces/zac009-core-sdk`:

```bash
python3 python-zac009/tools/verify_polarity_phase_citations.py
```

Expected result: `OK: 223 citation rows verified from pinned artifacts`,
`OK: 11 candidate rows valid (schema + ranks + status)` and `OK: analysis doc
citation/candidate reference & guard checks`. The verifier also validates the
candidate CSV header and row invariants (rank uniqueness 1..N, status in
`VERIFIED_STATIC`/`HYPOTHESIS`/`UNKNOWN`, non-empty falsifier for non-verified
rows, evidence/units/scaling present). It refuses to pass if a citation source
is unpinned, a byte/instruction/ref count differs, a candidate id is missing
from this report, or any citation row is unreferenced here.

No existing shared SDK code, time-alignment deliverable, or Track B/C file was
modified. The Track A commits are local only (no push).

## Appendix A — Citation register (auto-listed; full derivation in CSV)

- [PP-PIN-01] `sha` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `sha256` — artifact pin
- [PP-PIN-02] `sha` `/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt` — `sha256; lines` — artifact pin
- [PP-PIN-03] `sha` `verified-run/evidence/listing.tsv` — `sha256` — artifact pin
- [PP-PIN-04] `sha` `verified-run/input/flash_64k.bin` — `sha256` — artifact pin
- [PP-PIN-05] `sha` `verified-run/evidence/ghidra_functions.csv` — `sha256` — artifact pin
- [PP-PIN-06] `sha` `python-zac009/export-01/bank-04.bin` — `sha256` — artifact pin
- [PP-PIN-07] `sha` `python-zac009/export-01/bank-03.bin` — `sha256` — artifact pin
- [PP-PIN-08] `sha` `preset-mode4/bank-04.bin` — `sha256` — artifact pin
- [PP-PIN-09] `sha` `dcp_bank296.txt` — `sha256` — artifact pin
- [PP-PIN-10] `sha` `dcp_296fields_writers.txt` — `sha256` — artifact pin
- [PP-PIN-11] `sha` `verified-run/evidence/decompiled/080098ec.c` — `sha256` — artifact pin
- [PP-PIN-12] `sha` `verified-run/evidence/decompiled/0800a1a0.c` — `sha256` — artifact pin
- [PP-PIN-13] `sha` `verified-run/evidence/decompiled/0800802c.c` — `sha256` — artifact pin
- [PP-PIN-14] `sha` `verified-run/evidence/decompiled/0800aaa4.c` — `sha256` — artifact pin
- [PP-DCP-STR-POLP] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007c66c8; len 5` — ASCII Pol+ NUL
- [PP-DCP-STR-POLM] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007c66d0; len 5` — ASCII Pol- NUL
- [PP-DCP-STR-ZHENG] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007c66d8; len 5` — GBK 正相 NUL
- [PP-DCP-STR-FAN] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007c66e0; len 5` — GBK 反相 NUL
- [PP-DCP-STR-ON] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007c66e8; len 3` — ASCII On NUL
- [PP-DCP-STR-OFF] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007bc81c; len 4` — ASCII OFF NUL
- [PP-DCP-STR-POLHDR] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x007bfe98; len 4` — report header POL
- [PP-DCP-ABS-PHASE-A] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Phase|phase|PHASE; enc=ascii` — no match in raw PE bytes
- [PP-DCP-ABS-PHASE-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Phase|phase|PHASE; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-POLAR-A] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Polarity|polarity|POLARITY; enc=ascii` — no match in raw PE bytes
- [PP-DCP-ABS-POLAR-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Polarity|polarity|POLARITY; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-REV-A] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Reverse|reverse; enc=ascii` — no match in raw PE bytes
- [PP-DCP-ABS-REV-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Reverse|reverse; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-DEG-A] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=degree|Degree|Deg; enc=ascii` — no match in raw PE bytes
- [PP-DCP-ABS-DEG-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=degree|Degree|Deg; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-DEGSYM-A] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=0°|180°|360°; enc=utf-8` — no match in raw PE bytes
- [PP-DCP-ABS-DEGSYM-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=0°|180°|360°; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-ZH-G] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=相位|极性|倒相|相位角|相位调整|反相器; enc=gbk` — no match in raw PE bytes
- [PP-DCP-ABS-ZH-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=相位|极性|倒相|相位角|相位调整|反相器; enc=utf-16le` — no match in raw PE bytes
- [PP-DCP-ABS-INVERT] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Invert; enc=ascii` — only GDI name fragments InvertRect/InvertRgn (see PP-DCP-GDI-*)
- [PP-DCP-ABS-INVERT-U] `pe_absent` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `terms=Invert; enc=utf-16le` — no UTF-16LE match
- [PP-DCP-GDI-01] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0083257a; len 11` — GDI import name InvertRect NUL
- [PP-DCP-GDI-02] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x00832f4e; len 10` — GDI import name InvertRgn NUL
- [PP-DCP-INIT-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004af44c` — constructor default object+0x1e60 = 0 (Pol+)
- [PP-DCP-INIT-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004af5d4` — constructor default object+0x1e6a = 1 (EQ on)
- [PP-DCP-INIT-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004af46e` — constructor default object+0x1e6b = 0 (EQ preset)
- [PP-DCP-EQ-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004afb13` — setter FUN_004afaf0 writes object+0x1e6a
- [PP-DCP-EQ-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004afb2b` — setter loops 0x1f EQ bands
- [PP-DCP-EQ-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004afb4b` — band propagation reloads object+0x1e6a
- [PP-DCP-EQ-04] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004afbd2` — getter FUN_004afbb0 reads object+0x1e6a
- [PP-DCP-PRESET-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b1800` — getter FUN_004b17e0 reads object+0x1e6b
- [PP-DCP-GET-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b17c2` — getter FUN_004b17a0 reads object+0x1e60
- [PP-DCP-SET-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004afaa3` — setter FUN_004afa80 writes object+0x1e60
- [PP-DCP-FMT-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b4676` — formatter FUN_004b4620 reads +0x1e60 on Chinese branch
- [PP-DCP-FMT-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b46a3` — formatter reads +0x1e60 on English branch
- [PP-DCP-FMT-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b46ad` — selects Pol- string
- [PP-DCP-FMT-04] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b46bc` — selects Pol+ string
- [PP-DCP-FMT-05] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b4680` — selects GBK 反相 string
- [PP-DCP-FMT-06] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b468f` — selects GBK 正相 string
- [PP-DCP-EN-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b479d` — enable formatter FUN_004b4750 reads +0x1e61
- [PP-DCP-EN-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b47a7` — enable=1 -> On string
- [PP-DCP-EN-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b47b6` — enable=0 -> OFF string
- [PP-DCP-UI-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4e50` — handler FUN_004c4e30 control id = ch + 0xbfe
- [PP-DCP-UI-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4e70` — calls check-state getter thunk 0x4022c0 -> 0x411330
- [PP-DCP-UI-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4e83` — compares getter result with 0
- [PP-DCP-UI-04] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4e8a` — sete al -> toggled boolean
- [PP-DCP-UI-05] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4ec4` — calls polarity setter thunk 0x403ec7 -> 0x4afa80
- [PP-DCP-UI-06] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4edc` — calls UI set-state helper thunk 0x402833 -> 0x411260
- [PP-DCP-UI-07] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x00405367` — thunk jmp 0x4c4e30
- [PP-DCP-UI-08] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4fbd` — wrapper ch0 pushes channel 0
- [PP-DCP-UI-09] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004c4fc2` — wrapper ch0 calls 0x405367
- [PP-DCP-UI-10] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004014bf` — message-map thunk jmp 0x4c4fa0
- [PP-DCP-MSGMAP-01] `pe_msgmap` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x7c6d40` — dialog 522 command map; entries 3070..3077 -> wrappers -> FUN_004c4e30
- [PP-DCP-DIALOG-01] `pe_dialog` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `id=522; ids=3070..3077; cls=ORD:128; style=0x50010000; y=297` — RT_DIALOG 522 polarity buttons, one per channel
- [PP-DCP-WR-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3931` — bank writer FUN_004b38e0 reads object+0x1e60
- [PP-DCP-WR-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3937` — stores raw byte at 0x81dae1 = block+0xF9 (r31[1])
- [PP-DCP-WR-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b39ef` — pushes sub-id 0x1f
- [PP-DCP-WR-04] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b39fd` — pushes record/group 4
- [PP-DCP-WR-05] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b39ff` — calls thunk 0x404a70 -> FUN_0043fc80
- [PP-DCP-WR-06] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3917` — stores enable +0x1e61 -> 0x81dae0
- [PP-DCP-WR-07] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3979` — stores EQ on +0x1e6a -> 0x81dae6
- [PP-DCP-WR-08] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3999` — stores EQ preset +0x1e6b -> 0x81dae7
- [PP-DCP-WR-09] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3951` — loads time u16 +0x1e68
- [PP-DCP-WR-10] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b3958` — stores time u16 at 0x81dae4
- [PP-DCP-WR-11] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b39db` — loads gain u16 +0x1e62
- [PP-DCP-WR-12] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x004b39e2` — stores gain u16 at 0x81dae2
- [PP-DCP-PKT-01] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fd2a` — sets frame[4] = A1
- [PP-DCP-PKT-02] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fd36` — copies static byte 0x8047ac to frame[5]
- [PP-DCP-PKT-19] `pebytes` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x008047ac; len 1` — static byte copied into frame[5]
- [PP-DCP-PKT-03] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fd45` — sets frame[7] = group (4)
- [PP-DCP-PKT-04] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fd4e` — sets frame[8] = channel
- [PP-DCP-PKT-05] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fd5e` — sets frame[9] = record/sub-id (0x1f)
- [PP-DCP-PKT-06] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fe8c` — group4 payload loop reads 296-bank [ch*0x128 + sub*8 + i]
- [PP-DCP-PKT-07] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fea1` — stores payload byte at 0x81ce0e+i
- [PP-DCP-PKT-08] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043f489` — prefix byte0 = 0x68
- [PP-DCP-PKT-09] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043f490` — prefix byte1 = 0x68
- [PP-DCP-PKT-10] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043f497` — prefix byte2 = 0x68
- [PP-DCP-PKT-11] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043f49e` — prefix byte3 = 0xEE
- [PP-DCP-PKT-12] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fbb2` — finalizer reads signed length word at 0x81ce0c
- [PP-DCP-PKT-20] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fb87` — finalizer header copy loop bound 0xe (14 header bytes)
- [PP-DCP-PKT-21] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fbcd` — finalizer copies payload to frame+0xe (byte 14)
- [PP-DCP-PKT-13] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fc0a` — XOR accumulator over frame[4..size-3]
- [PP-DCP-PKT-14] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fc0c` — stores accumulator to 0x81cdf9
- [PP-DCP-PKT-15] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fc1e` — writes checksum at frame[size-2]
- [PP-DCP-PKT-16] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043fc27` — writes 0xAA at frame[size-1]
- [PP-DCP-PKT-17] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043ff01` — pushes frame size 0x18
- [PP-DCP-PKT-18] `pe` `/home/xdien/zac-chs-re-ghidra/DCP680.exe` — `va 0x0043ff08` — calls finalizer thunk 0x403896 -> 0x43fb30
- [PP-DCP-DEC-01] `decomp` `dcp_bank296.txt` — `line 378` — decompiled FUN_0043fc80 A1 header
- [PP-DCP-DEC-02] `decomp` `dcp_bank296.txt` — `line 385` — decompiled FUN_0043fc80 payload length 8
- [PP-DCP-DEC-03] `decomp` `dcp_bank296.txt` — `line 409` — decompiled group4 296-bank payload loop
- [PP-DCP-DEC-04] `decomp` `dcp_296fields_writers.txt` — `line 17` — r31[1] source object+0x1e60 -> 0x81dae1
- [PP-DCP-DEC-05] `decomp` `dcp_296fields_writers.txt` — `line 32` — writer requests FUN_0043fc80(4, ch, 0x1f)
- [PP-ZAC-LIT-01] `lit` `verified-run/input/flash_64k.bin` — `offset 0x8438; addr 0x08008438` — Bank03 live base literal -> 0x20000806
- [PP-ZAC-LIT-02] `lit` `verified-run/input/flash_64k.bin` — `offset 0x843c; addr 0x0800843c` — Bank03 template block0 literal -> 0x0800D23E
- [PP-ZAC-LIT-03] `lit` `verified-run/input/flash_64k.bin` — `offset 0x8440; addr 0x08008440` — Bank03 template block1..4 literal -> 0x0800D11E
- [PP-ZAC-LIT-04] `lit` `verified-run/input/flash_64k.bin` — `offset 0x8450; addr 0x08008450` — Bank04 live base literal -> 0x20000DA6
- [PP-ZAC-LIT-05] `lit` `verified-run/input/flash_64k.bin` — `offset 0x99fc; addr 0x080099fc` — serializer Bank04 base literal -> 0x20000DA6
- [PP-ZAC-LIT-06] `lit` `verified-run/input/flash_64k.bin` — `offset 0xa5f4; addr 0x0800a5f4` — A1 handler Bank04 base literal -> 0x20000DA6
- [PP-ZAC-LIT-07] `lit` `verified-run/input/flash_64k.bin` — `offset 0xa5c8; addr 0x0800a5c8` — A1 handler Bank03 base literal -> 0x20000806
- [PP-ZAC-B4TPL-R31] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xc686; len 8` — Bank04 template block0 r31 at 0x0800C686
- [PP-ZAC-B4TPL-R33] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xc696; len 8` — Bank04 template block0 r33 routing lanes
- [PP-ZAC-B4TPL-OFF0] `survey` `verified-run/input/flash_64k.bin` — `start=0xc58e; stride=0x128; blocks=10; record=31; off=0; len=1` — r31[0] over 10 Bank04 template blocks
- [PP-ZAC-B4TPL-OFF1] `survey` `verified-run/input/flash_64k.bin` — `start=0xc58e; stride=0x128; blocks=10; record=31; off=1; len=1` — r31[1] over 10 Bank04 template blocks
- [PP-ZAC-B4TPL-OFF6] `survey` `verified-run/input/flash_64k.bin` — `start=0xc58e; stride=0x128; blocks=10; record=31; off=6; len=1` — r31[6] over 10 Bank04 template blocks
- [PP-ZAC-B4TPL-OFF7] `survey` `verified-run/input/flash_64k.bin` — `start=0xc58e; stride=0x128; blocks=10; record=31; off=7; len=1` — r31[7] over 10 Bank04 template blocks
- [PP-ZAC-B3TPL-R31-B0] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xd336; len 8` — Bank03 template block0 r31 at 0x0800D336
- [PP-ZAC-B3TPL-R31-B1] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xd216; len 8` — Bank03 template block1..4 r31 at 0x0800D216
- [PP-ZAC-B3TPL-R34-B0] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xd34e; len 8` — Bank03 template block0 r34 [800,56,500,0]
- [PP-ZAC-B3TPL-R34-B1] `bytes` `verified-run/input/flash_64k.bin` — `offset 0xd22e; len 8` — Bank03 template block1..4 r34 [800,56,500,0]
- [PP-ZAC-EXP-R31-O0] `survey` `python-zac009/export-01/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=0; len=1` — mode02 r31[0] survey
- [PP-ZAC-EXP-R31-O1] `survey` `python-zac009/export-01/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=1; len=1` — mode02 r31[1] survey
- [PP-ZAC-EXP-R31-O6] `survey` `python-zac009/export-01/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=6; len=1` — mode02 r31[6] survey
- [PP-ZAC-EXP-R31-O7] `survey` `python-zac009/export-01/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=7; len=1` — mode02 r31[7] survey
- [PP-ZAC-M4-R31-O0] `survey` `preset-mode4/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=0; len=1` — mode04 r31[0] survey
- [PP-ZAC-M4-R31-O1] `survey` `preset-mode4/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=1; len=1` — mode04 r31[1] survey
- [PP-ZAC-M4-R31-O6] `survey` `preset-mode4/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=6; len=1` — mode04 r31[6] survey
- [PP-ZAC-M4-R31-O7] `survey` `preset-mode4/bank-04.bin` — `start=0x0; stride=0x128; blocks=10; record=31; off=7; len=1` — mode04 r31[7] survey
- [PP-ZAC-EXP-R33-B0] `bytes` `python-zac009/export-01/bank-04.bin` — `offset 0x108; len 8` — mode02 block0 r33 = 00 00 00 00 64 64 64 64
- [PP-ZAC-M4-R33-B0] `bytes` `preset-mode4/bank-04.bin` — `offset 0x108; len 8` — mode04 block0 r33 = 64 00 00 00 00 00 00 00
- [PP-ZAC-B3EXP-ZERO] `allzero` `python-zac009/export-01/bank-03.bin` — `len 1440` — mode02 Bank03 export all zero
- [PP-ZAC-REF-01] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xfa` — Bank04 r31[2:4] level field refs (8)
- [PP-ZAC-REF-02] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xf8` — Bank04 r31 byte+0xf8 refs expected 0
- [PP-ZAC-REF-03] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xf9` — Bank04 r31 byte+0xf9 refs expected 0
- [PP-ZAC-REF-04] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xfb` — Bank04 r31 byte+0xfb refs expected 0
- [PP-ZAC-REF-05] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xfc` — Bank04 r31 byte+0xfc refs expected 0
- [PP-ZAC-REF-06] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xfd` — Bank04 r31 byte+0xfd refs expected 0
- [PP-ZAC-REF-07] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xfe` — Bank04 r31 byte+0xfe refs expected 0
- [PP-ZAC-REF-08] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000da6; stride=0x128; blocks=0..9; bytes=0xff` — Bank04 r31 byte+0xff refs expected 0
- [PP-ZAC-REF-09] `refscan` `verified-run/evidence/listing.tsv` — `base=0x20000806; stride=0x120; blocks=0..4; bytes=0xf8..0xff` — Bank03 r31 bytes 0xF8..0xFF refs expected 0
- [PP-ZAC-REF-10] `reftok` `verified-run/evidence/listing.tsv` — `token=20000806:PARAM` — Bank03 base literal token count
- [PP-ZAC-REF-11] `reftok` `verified-run/evidence/listing.tsv` — `token=20000da6:PARAM` — Bank04 base literal token count
- [PP-ZAC-IMM-FC] `instr` `verified-run/evidence/listing.tsv` — `line 13637; addr 0800ad8a` — UART1 XOR checksum immediate #0xfc, not a field offset
- [PP-ZAC-IMM-F9] `instr` `verified-run/evidence/listing.tsv` — `line 13798; addr 0800af54` — UART1 XOR checksum immediate #0xf9
- [PP-ZAC-IMM-FE] `instr` `verified-run/evidence/listing.tsv` — `line 14261; addr 0800b4c8` — UART1 XOR checksum immediate #0xfe
- [PP-ZAC-SER-01] `instr` `verified-run/evidence/listing.tsv` — `line 11790; addr 080098fc` — group==1
- [PP-ZAC-SER-02] `instr` `verified-run/evidence/listing.tsv` — `line 11791; addr 080098fe` — branch to return 0x080099ec
- [PP-ZAC-SER-03] `instr` `verified-run/evidence/listing.tsv` — `line 11792; addr 08009900` — group==2
- [PP-ZAC-SER-04] `instr` `verified-run/evidence/listing.tsv` — `line 11793; addr 08009902` — branch to return 0x080099ec
- [PP-ZAC-SER-05] `instr` `verified-run/evidence/listing.tsv` — `line 11794; addr 08009904` — group==3
- [PP-ZAC-SER-06] `instr` `verified-run/evidence/listing.tsv` — `line 11795; addr 08009906` — branch to return 0x080099ec
- [PP-ZAC-SER-07] `instr` `verified-run/evidence/listing.tsv` — `line 11879; addr 080099ec` — serializer early return
- [PP-ZAC-SER-08] `instr` `verified-run/evidence/listing.tsv` — `line 11843; addr 08009986` — block*37 precompute
- [PP-ZAC-SER-09] `instr` `verified-run/evidence/listing.tsv` — `line 11844; addr 0800998a` — load Bank04 base 0x20000DA6
- [PP-ZAC-SER-10] `instr` `verified-run/evidence/listing.tsv` — `line 11846; addr 08009990` — base + block*0x128
- [PP-ZAC-SER-11] `instr` `verified-run/evidence/listing.tsv` — `line 11847; addr 08009994` — add record*8
- [PP-ZAC-SER-12] `instr` `verified-run/evidence/listing.tsv` — `line 11848; addr 08009998` — read record byte raw
- [PP-ZAC-SER-13] `instr` `verified-run/evidence/listing.tsv` — `line 11864; addr 080099c0` — send byte via USART2 helper
- [PP-ZAC-SER-14] `instr` `verified-run/evidence/listing.tsv` — `line 11867; addr 080099c8` — loop bound 8
- [PP-ZAC-SER-15] `instr` `verified-run/evidence/listing.tsv` — `line 11868; addr 080099ca` — loop back
- [PP-ZAC-SER-16] `instr` `verified-run/evidence/listing.tsv` — `line 11862; addr 080099ba` — XOR checksum byte
- [PP-ZAC-A1-01] `instr` `verified-run/evidence/listing.tsv` — `line 12790; addr 0800a3f6` — load Bank04 base literal used by A1 group4
- [PP-ZAC-A1-02] `instr` `verified-run/evidence/listing.tsv` — `line 12791; addr 0800a3f8` — add block*0x128 precompute
- [PP-ZAC-A1-03] `instr` `verified-run/evidence/listing.tsv` — `line 12792; addr 0800a3fc` — add record*8
- [PP-ZAC-A1-04] `instr` `verified-run/evidence/listing.tsv` — `line 12794; addr 0800a402` — payload source pointer
- [PP-ZAC-A1-05] `instr` `verified-run/evidence/listing.tsv` — `line 12795; addr 0800a406` — load payload byte at frame+0xe
- [PP-ZAC-A1-06] `instr` `verified-run/evidence/listing.tsv` — `line 12796; addr 0800a408` — store raw payload byte to Bank04 record
- [PP-ZAC-A1-07] `instr` `verified-run/evidence/listing.tsv` — `line 12799; addr 0800a40e` — copy loop bound
- [PP-ZAC-A1-08] `instr` `verified-run/evidence/listing.tsv` — `line 12800; addr 0800a410` — loop while i<len
- [PP-ZAC-A1-09] `instr` `verified-run/evidence/listing.tsv` — `line 12801; addr 0800a412` — record == 0x24 skip
- [PP-ZAC-A1-10] `instr` `verified-run/evidence/listing.tsv` — `line 12802; addr 0800a414` — branch skip send for trailer record
- [PP-ZAC-A1-11] `instr` `verified-run/evidence/listing.tsv` — `line 12803; addr 0800a416` — dirty mask base 0x20
- [PP-ZAC-A1-12] `instr` `verified-run/evidence/listing.tsv` — `line 12804; addr 0800a41a` — dirty mask 0x20 << block
- [PP-ZAC-A1-13] `instr` `verified-run/evidence/listing.tsv` — `line 12812; addr 0800a42e` — group argument 4
- [PP-ZAC-A1-14] `instr` `verified-run/evidence/listing.tsv` — `line 12813; addr 0800a430` — call serializer FUN_080098ec
- [PP-ZAC-A1-15] `instr` `verified-run/evidence/listing.tsv` — `line 12837; addr 0800a46a` — single-record path group 4
- [PP-ZAC-A1-16] `instr` `verified-run/evidence/listing.tsv` — `line 12838; addr 0800a46c` — single-record serializer call
- [PP-ZAC-A1-17] `instr` `verified-run/evidence/listing.tsv` — `line 12744; addr 0800a382` — slot EEPROM stride 0x1120
- [PP-ZAC-A1-18] `instr` `verified-run/evidence/listing.tsv` — `line 12745; addr 0800a386` — slot *0x1120
- [PP-ZAC-A1-19] `instr` `verified-run/evidence/listing.tsv` — `line 12746; addr 0800a388` — add block*0x128
- [PP-ZAC-A1-20] `instr` `verified-run/evidence/listing.tsv` — `line 12747; addr 0800a38c` — add Bank04 slot EEPROM base 0x9a0
- [PP-ZAC-A1-21] `instr` `verified-run/evidence/listing.tsv` — `line 12749; addr 0800a392` — EEPROM write length 0x128
- [PP-ZAC-A1-22] `instr` `verified-run/evidence/listing.tsv` — `line 12751; addr 0800a398` — EEPROM write call FUN_08006b48
- [PP-ZAC-A1-23] `instr` `verified-run/evidence/listing.tsv` — `line 12594; addr 0800a20a` — Bank03 block bound <=5
- [PP-ZAC-A1-24] `instr` `verified-run/evidence/listing.tsv` — `line 12596; addr 0800a20e` — Bank03 record bound <=0x23
- [PP-ZAC-A1-25] `instr` `verified-run/evidence/listing.tsv` — `line 12598; addr 0800a212` — block*9 precompute
- [PP-ZAC-A1-26] `instr` `verified-run/evidence/listing.tsv` — `line 12604; addr 0800a222` — Bank03 slot EEPROM stride 0x1120
- [PP-ZAC-A1-27] `instr` `verified-run/evidence/listing.tsv` — `line 12607; addr 0800a22a` — Bank03 EEPROM write length 0x120
- [PP-ZAC-A1-28] `instr` `verified-run/evidence/listing.tsv` — `line 12609; addr 0800a232` — Bank03 slot EEPROM base +0x400
- [PP-ZAC-A1-29] `instr` `verified-run/evidence/listing.tsv` — `line 12612; addr 0800a23a` — Bank03 EEPROM write call
- [PP-ZAC-A1-30] `instr` `verified-run/evidence/listing.tsv` — `line 12687; addr 0800a2f2` — group argument 3
- [PP-ZAC-A1-31] `instr` `verified-run/evidence/listing.tsv` — `line 12688; addr 0800a2f4` — Bank03 serializer call (early return)
- [PP-ZAC-A2-01] `instr` `verified-run/evidence/listing.tsv` — `line 9735; addr 080081f0` — A2 group4 loads Bank04 base 0x20000DA6
- [PP-ZAC-A2-02] `instr` `verified-run/evidence/listing.tsv` — `line 9736; addr 080081f2` — reply length 0x128
- [PP-ZAC-A2-03] `instr` `verified-run/evidence/listing.tsv` — `line 9739; addr 080081fc` — selector compare 0x77
- [PP-ZAC-A2-04] `instr` `verified-run/evidence/listing.tsv` — `line 9747; addr 0800820e` — slot EEPROM stride 0x1120
- [PP-ZAC-A2-05] `instr` `verified-run/evidence/listing.tsv` — `line 9751; addr 0800821a` — Bank04 EEPROM base 0x9a0
- [PP-ZAC-A2-06] `instr` `verified-run/evidence/listing.tsv` — `line 9755; addr 08008224` — EEPROM read call
- [PP-ZAC-A2-07] `instr` `verified-run/evidence/listing.tsv` — `line 9760; addr 08008230` — read raw Bank04 byte in block copy loop
- [PP-ZAC-A2-08] `instr` `verified-run/evidence/listing.tsv` — `line 9761; addr 08008232` — store raw byte into reply buffer +0xe
- [PP-ZAC-A2-09] `instr` `verified-run/evidence/listing.tsv` — `line 9765; addr 0800823a` — block copy loop bound 0x128
- [PP-ZAC-A2-10] `instr` `verified-run/evidence/listing.tsv` — `line 9766; addr 0800823c` — reply payload length 0x128
- [PP-ZAC-A2-11] `instr` `verified-run/evidence/listing.tsv` — `line 9591; addr 08008086` — A2 group3 loads Bank03 base 0x20000806
- [PP-ZAC-A2-12] `instr` `verified-run/evidence/listing.tsv` — `line 9616; addr 080080c6` — read raw Bank03 byte
- [PP-ZAC-A2-13] `instr` `verified-run/evidence/listing.tsv` — `line 9617; addr 080080c8` — store raw byte into reply buffer +0xe
- [PP-ZAC-A2-14] `instr` `verified-run/evidence/listing.tsv` — `line 9662; addr 08008138` — reload Bank03 base for template fill
- [PP-ZAC-A2-15] `instr` `verified-run/evidence/listing.tsv` — `line 9677; addr 0800815a` — store template byte into Bank03 live RAM
- [PP-ZAC-A2-16] `instr` `verified-run/evidence/listing.tsv` — `line 9719; addr 080081ba` — A2 group3 serializer call (early return)
- [PP-ZAC-U1-01] `instr` `verified-run/evidence/listing.tsv` — `line 13469; addr 0800ab7a` — UART1 reads r31+2 level block0
- [PP-ZAC-U1-02] `instr` `verified-run/evidence/listing.tsv` — `line 13471; addr 0800ab80` — clamp compare 0x258 (600)
- [PP-ZAC-U1-03] `instr` `verified-run/evidence/listing.tsv` — `line 13474; addr 0800ab88` — writes incremented level
- [PP-ZAC-U1-04] `instr` `verified-run/evidence/listing.tsv` — `line 13540; addr 0800ac2e` — writes decremented/raw level
- [PP-ZAC-U1-05] `instr` `verified-run/evidence/listing.tsv` — `line 13555; addr 0800ac86` — writes direct-set level
- [PP-ZAC-U1-06] `instr` `verified-run/evidence/listing.tsv` — `line 13649; addr 0800adac` — reads level for panel display
- [PP-ZAC-U1-07] `instr` `verified-run/evidence/listing.tsv` — `line 13882; addr 0800b04a` — reads block4 level at +0x59a
- [PP-ZAC-U1-08] `instr` `verified-run/evidence/listing.tsv` — `line 14114; addr 0800b342` — writes block4 level at +0x59a
- [PP-ZAC-GH-01] `ghidra` `verified-run/evidence/ghidra_functions.csv` — `entry 080098ec; field body_bytes` — function inventory
- [PP-ZAC-GH-02] `ghidra` `verified-run/evidence/ghidra_functions.csv` — `entry 0800a1a0; field body_bytes` — function inventory
- [PP-ZAC-GH-03] `ghidra` `verified-run/evidence/ghidra_functions.csv` — `entry 0800802c; field body_bytes` — function inventory
- [PP-ZAC-GH-04] `ghidra` `verified-run/evidence/ghidra_functions.csv` — `entry 0800aaa4; field body_bytes` — function inventory
