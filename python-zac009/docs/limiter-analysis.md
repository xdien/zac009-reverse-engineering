# ZAC-009 / DCP680 Limiter & Compressor — Track B Static Analysis

**Task:** Kanban `t_07a1426c` — Track B: Limiter — DCP680 CH1–CH8 limiter handlers +
ZAC DSP/USART2/EEPROM
**Mode:** strict static / offline preparation only. No hardware, no A1/EEPROM/flash
writes, no injection, no preset mutation, no Wine/application execution.
**Deliverables:** this file, `python-zac009/docs/limiter-candidates.csv`,
`python-zac009/docs/limiter-citations.csv`, offline checker
`python-zac009/tools/verify_limiter_citations.py`.
**Verification command:**
`python3 python-zac009/tools/verify_limiter_citations.py --check`

## 0. Status vocabulary and evidence rules

| tag | meaning |
|---|---|
| `VERIFIED_STATIC` | instruction, byte, layout, string, handler link or data dump directly read from pinned artifacts and re-derived by the checker. |
| `HYPOTHESIS` | interpretation supported by schema similarity or partial static evidence but not proven; carries a falsifier. |
| `UNKNOWN` | no static evidence in the workspace; not testable without peer firmware, documentation or measurement. |

`VERIFIED_RUNTIME` is deliberately **absent** from this report: every statement below
is static or offline-data evidence. Runtime measurement (hardware A1 traffic, DSP
analysis, audio capture) is out of scope for Track B and no claim here may be promoted
without it. Evidence row IDs (`L-DCP-*`, `L-MAP-*`, `L-ZAC-*`, `L-TERM-*`) refer to
`limiter-citations.csv`; 162 rows are re-derived by the offline checker against the
pinned SHA-256 artifacts below.

**Pinned artifacts** (hashes enforced in `PINS` in the verifier):

| artifact | sha256 (prefix) |
|---|---|
| `DCP680.exe` | `b5aead0e…2f29` |
| `out/full_disasm.txt` | `80da44cb…ac2b` |
| `verified-run/input/flash_64k.bin` | `97a5085c…2386` |
| `verified-run/evidence/listing.tsv` | `1deaab52…6819` |
| `verified-run/evidence/ghidra_functions.csv` | `3745a371…3297` |
| `python-zac009/export-01/bank-04.bin` | `f11f8713…ad72` |
| `python-zac009/export-01/bank-03.bin` | `52dbd436…0517` |
| `preset-mode4/bank-04.bin` | `7f615bd0…1a0e` |
| `decompiled/080098ec.c` | `3584d07a…bc5d` |
| `decompiled/0800a1a0.c` | `20dc340f…a6a` |

## 1. DCP680 — PC control application findings

DCP680.exe is an MFC PE32 i386 control application (`F:\M680_3\Audio\Debug\DCP680.pdb`).
It is **the host/PC side only**; the DCP680 target device firmware and DSP firmware
are not present in the workspace. Consequently the DCP680 device-side STM32 handler
and DSP serialization remain `UNKNOWN` (candidate `DCP-DEVICE-DSP-SERIALIZATION`).

### 1.1 Dialog 108 inventory (candidate `DCP-DLG108-INVENTORY`)

RT_DIALOG 108 is a DIALOGEX template (`cdit=153`, 153 parsed items, L-DCP-03):
- 8 group boxes `5610..5617`, captions `CH1..CH8  Limiter && Compression`
  (L-DCP-01; caption spacing differs on CH1 only: `CH1  Limiter &&Compression`).
- 57 edits (`5620..5627`, `5630..5637`, `5640..5645`? no — 57 edits =
  56 channel edits `5620..5627`, `5630..5637`, `5640..5645` are combos; the 57th
  edit is `2059` NoiseGate) and 57 spin controls (`5650..5657`, `5660..5667`,
  `5700..5707`, `5710..5717`, `9540..9547`, `9550..9557`, `9560..9567`,
  `9570..9577`, plus `2060`).
- 13 combos: `5640..5645` (6), `9130..9135` (6), `2063` Source.
- 18 static controls: row labels `Level`, `At.Time`, `Re.Time` (twice, for the two
  rows of channel boxes, x=8) and two `Ratio` labels `9136/9137`, plus `2061`
  `NoiseGate` and `2062` `Source` (L-DCP-02). Empty tall statics `2513..2520`
  sit between the two edit columns of each channel box.
- **Zero checkbox controls** (L-DCP-03): there is no enable/disable checkbox in the
  dialog resource. `DCP-ENABLE-DISABLE` is therefore `UNKNOWN` at UI and payload level.

Each channel box holds two edit columns:
- **left column** (3 rows): `Level` y48 (`5620+ch` edit / `5650+ch` spin), `At.Time`
  y100 (`5630+ch` / `5660+ch`), `Re.Time` y126 (`5700+ch` / `5710+ch`).
- **right column** (4 rows): y48 `9500+ch`/`9540+ch` (no own static label; clamped
  against left-column `Level`), y74 `9510+ch`/`9550+ch` (`Ratio` label at y74),
  y100 `9520+ch`/`9560+ch` (`At.Time` row label), y126 `9530+ch`/`9570+ch`
  (`Re.Time` row label).

Two stray control groups are wired to handlers but have no obvious visible role:
combos `5640..5645` call the same leaf as `5700..5707` (Re.Time, `0x43ac80`) and
combos `9130..9135` call `0x43b5b0` with channel 0..5 (sets object flags
`+0x1e88`/`+0x1e8c` and inverse bytes `+0x1e7f`/`+0x1e80` via setters
`0x4b0df0`/`0x4b0e70`). Their semantics are not resolved (`UNKNOWN`); see
candidate `DCP-32BANK-OTHER-FAMILY`.

### 1.2 Handler → object field → 296B bank mapping

Message map at `0x7BE970` has 127 entries (all `msg=0x111`, 114 code-0, 13 code-1,
single id ranges, `2059..9577`) — L-MAP-01. Resolution of every control id through
the thunk/wrapper (`E9` chain) to its leaf handler is pinned by `L-MAP-02..L-MAP-36`
and sampled in the table below:

| control ids | leaf handler | object field | setter | 296B record / bank offset |
|---|---|---|---|---|
| `5620..5627`, `5650..5657` (Level) | `0x43a500` | word `+0x1e6e` | `0x4b0540` | r35 `0x23`, `+0x118..+0x119` |
| `5630..5637`, `5660..5667` (At.Time) | `0x43a910` | word `+0x1e70` | `0x4b05c0` | r35 `0x23`, `+0x11A..+0x11B` |
| `5700..5707`, `5710..5717` (Re.Time) | `0x43ac80` | word `+0x1e72` (`spin-50`) | `0x4b0640` | r35 `0x23`, `+0x11C..+0x11D` |
| `9500..9507`, `9540..9547` (top-right, unlabeled) | `0x43b8c0` | word `+0x1e76`; input clamped ≤ Level getter `0x4b19a0` | `0x4b0370` | r34 `0x22`, `+0x110..+0x111` |
| `9520..9527`, `9560..9567` (At.Time row) | `0x43be40` | word `+0x1e78` | `0x4b03f0` | r34 `0x22`, `+0x112..+0x113` |
| `9530..9537`, `9570..9577` (Re.Time row) | `0x43c2e0` | word `+0x1e7a` (`spin-50`) | `0x4b0460` | r34 `0x22`, `+0x114..+0x115` |
| `9510..9517`, `9550..9557` (**Ratio** row y74) | `0x43c790` | **byte** `+0x1e7c` | `0x4b04d0` | r34 `0x22`, `+0x116` |
| `9130..9135` combos | `0x43b5b0` | flags `+0x1e88`/`+0x1e8c` | `0x4b0df0`/`0x4b0e70` | not in r31..r36 (r33 `+0x108` has only zero-init) |
| `2063` Source | `0x43a420` | **none** (body has zero `0x1e`/`0x81d` operands) | — | — |
| `2059`/`2060` NoiseGate | `0x43a450` | via `0x4d3d60` NoiseGate writer (288B family) | — | 288B `+0x108` only (existing report) |

Evidence for the mapping chain is `L-MAP-02..36` (wrapper push/call→leaf),
`L-DCP-16..36` (control offset arithmetic, clamp, `sub 50`, setter calls),
`L-DCP-37..43` (setter stores) and `L-DCP-15` (Source no-op).

Recording/writing path (all in the 296B bank `0x81D9E8`, stride `0x128`, 8 blocks):
- `FUN_004b3ec0` (r34 writer) reads dwords at `[obj+0x1e76]` and `[obj+0x1e7a]`
  (i.e. bytes `+0x110..+0x117` = word0, word1? careful: dword at +0x1e76 covers
  +0x1e76..+0x1e79 = Threshold word and +0x1e78 word; dword at +0x1e7a covers
  +0x1e7a..+0x1e7d = Re.Time word and Ratio byte + padding), stores them at
  `0x81daf8 + ch*0x128`, then calls `0x43fc80(4, ch, 0x22)` — L-DCP-44..47.
- `FUN_004b3f60` (r35 writer) reads words at `[obj+0x1e6e/+0x1e70/+0x1e72]` and
  stores them at `0x81db00/02/04 + ch*0x128`, then calls `0x43fc80(4, ch, 0x23)`
  — L-DCP-48..53. Bytes `+0x11E..+0x11F` are not written by this routine (remain
  zero after init).
- Full-block save `FUN_004b4100`/`FUN_004b4250` computes `ch*0x128`, invokes both
  writers (no per-record notify for the bulk case), then calls
  `0x440060(slot, 4, ch, 1, 1)` to emit the full 296-byte block — L-DCP-54..57.
- Constructor defaults (`0x4af390`): r34 `[300,56,100,1]` (`0x12c,0x38,0x64,1`),
  r35 `[420,56,100]` (`0x1a4,0x38,0x64`) — L-DCP-58..64 (`DCP-DEFAULTS`).

### 1.3 Formatting, units and scaling (limiter/r35 column)

Only the r35 (limiter) fields have formatters located in the analysis:
- **Level** `0x4b4990`: `raw * 0.1 − 30.0` formatted `"%0.1fdBu"`; default 420 →
  `12.0 dBu` (L-DCP-06, L-DCP-65..68; doubles at `0x7c2c78` and `0x7c6708`).
  `DCP-LEVEL-SCALING` = `VERIFIED_STATIC`.
- **At.Time** `0x4b4a80`: `raw <= 6 → (raw+3)*0.1` ms with `"%0.1fms"`;
  `raw > 6 → raw−6` ms with `"%dms"`; default 56 → `50 ms` (L-DCP-07/08,
  L-DCP-69..73). `DCP-ATT-SCALING` = `VERIFIED_STATIC`.
- **Re.Time** `0x4b4bc0`: values 0..5 jump to strings `Atk * 2`, `Atk * 4`,
  `Atk * 6`, `Atk * 8`, `Atk * 16`, `Atk * 32`; values >5 produce an **empty**
  string; default 100 is blank (L-DCP-09/10, L-DCP-74..78).
  `DCP-RETIME-FORMAT` = `VERIFIED_STATIC`; the semantic conflict between the label
  `Re.Time` and the `Atk * N` display is unresolved (`UNKNOWN`).
- **Right column r34**: no formatter was found reading `+0x1e76..+0x1e7b`. The
  byte at `+0x1e7c` is bound to the control row labelled `Ratio` (9510..9517) and
  defaults to 1 (`DCP-RATIO-CONTROL-LINK` = `VERIFIED_STATIC`, scaling `UNKNOWN`).
  The y48 right-column row is clamped against the limiter Level getter
  (`0x43b8c0` calls `0x4013fc` → `0x4b19a0`), which is consistent with a compressor
  threshold, but RT_DIALOG 108 has **no** static label for that control. The ASCII
  string `Threshold` exists at `0x7bfe64` (L-DCP-04) and `Release` at `0x7bfe50`
  (L-DCP-05) inside a separate CStringArray builder near `0x4455b0`, not in the
  dialog 108 template — so `DCP-TOP-RIGHT-SEMANTICS` is `HYPOTHESIS` (medium).

Additional parameter names `knee`, `lookahead`, `compressor`, `attack`, `peak` do
not appear as ASCII or UTF-16 strings in DCP680.exe; `limiter`/`compression` occur
only in the 8 channel captions, `ratio` in the two labels, `noisegate` in one label
(term counts: L-DCP-11/12). No knee/lookahead/ratio-curve field is visible:
`DCP-KNEE-LOOKAHEAD-EMPHASIS` = `UNKNOWN`.

### 1.4 Wire format, channel independence and linking

- Record frame builder `0x43fc80` (thunk `0x404a70`) and emitter `0x43fb30`:
  prefix bytes `68 68 68 EE`, header word at `0x81ce0c` = 8 payload bytes, header
  bytes `0x81ce04=A1`, `0x81ce05=[0x8047ac]`, group at `0x81ce07`, channel,
  record at `0x81ce09`, payload at `0x81ce0e`, XOR checksum over the 14-byte
  header+payload range, terminator `0xAA` at `0x81cf3b` and at payload end
  (L-DCP-87..101, `DCP-PACKET-FRAME` = `VERIFIED_STATIC`). Group 4 selects the
  296B bank `0x81d9e8` (L-DCP-93); record `0x22` = r34, `0x23` = r35.
  This is a **different framing family** from ZAC-009's `55 55 55 DD … A5`
  host/A1 frames; the two must not be conflated.
- **Per-channel vs global**: 8 independent channel objects (`ch` index byte at
  `[obj+0x1eb0]`) and 8 independent 296B blocks. A link/group table at
  `0x81e348` (group id per channel) and `0x81e368` (pointer/offset per channel) is
  initialised to identity (`0x4ad2db`: `[ecx*4+0x81e348] = ecx`), so channels are
  unlinked by default (L-DCP-86). Each setter's sync routine scans 8 channels and
  copies the 8-byte r34 or r35 field block into channels whose group id equals the
  source's (`0x4b0700` for r34, `0x4b0820` for r35; L-DCP-79..85). This is
  per-channel with optional group linking, not a global limiter (`DCP-GROUP-SYNC`
  = `VERIFIED_STATIC`; link feature UX not explored).
- DCP680 has CH1..CH8 only; there is no H9/H10 analogue.

### 1.5 DCP680 unresolved

- No enable/disable field, checkbox, or bypass bit found (`DCP-ENABLE-DISABLE` = `UNKNOWN`).
- Device-side STM32 handler and DSP serialization are not observable in the
  workspace (`DCP-DEVICE-DSP-SERIALIZATION` = `UNKNOWN`).
- 288B-bank family r34 (`0x4d5940`: word `+0x1e84`, bytes `+0x1e88/+0x1e8c`,
  base `0x81d438`, stride `0x120`, object index `+0x1ea4`) and combos
  `9130..9135`/`5640..5645` remain a separate object family (`DCP-32BANK-OTHER-FAMILY`
  = `UNKNOWN`); do not merge with the 296B output limiter fields without more proof.

## 2. ZAC-009 — MCU (MLPH-EV1.03) static findings

### 2.1 Bank04 r34/r35 layout and observed data

RAM `B(i) = 0x20000DA6 + i*0x128`, i=0..9 (H1..H10). Record `r` sits at
`B(i)+r*8`; r34 (`0x22`) at `+0x110..+0x117`; r35 (`0x23`) at `+0x118..+0x11F`
(candidate `ZAC-B4-PER-BLOCK-STORAGE` = `VERIFIED_STATIC`).

Observed bytes (all pinned by `L-ZAC-01..L-ZAC-12`):

| source | r34 `[u16,u16,u16,u8,u8]` | r35 `[u16,u16,u16,u8,u8]` |
|---|---|---|
| flash template Bank04 base `0x0800C58E`, blocks 0..9 | `[1,56,500,1,0]`, `[2,56,500,1,0]`, `[3,…]`, `[4,…]`, `[5,…]`, `[6,…]`, `[1,…]`, `[2,…]`, `[3,…]`, `[4,…]` | all `[420,56,500,0,0]` |
| mode02 `export-01/bank-04.bin` H1..H10 | u16[0] = `1,2,3,4,1,2,3,4,6,5`; rest `56,500,1,0` | H1..H8 `[420,56,500,0,0]`; H9/H10 `00 00 01 00 00 00 00 01` |
| mode04 `preset-mode4/bank-04.bin` H1..H10 | same as mode02 (`1..6,1..4,6,5`, `56,500,1,0`) | all `[420,56,500,0,dd]` with `dd=1` for H1..H8,H10 and `dd=0` for H9 |
| flash template Bank03 `r34` @ `0x0800D22E`, `0x0800D34E` | `20 03 38 00 F4 01 00 00` = `[800,56,500,0,0]` | @ `0x0800D236`: `20×7 00` (7 spaces + NUL name string) |
| mode02 `export-01/bank-03.bin` (5 blocks stored) | all zero | all zero |

### 2.2 USART2, host A1/A2 and EEPROM path — raw pass-through

- Host A1 handler `0x0800A1A0`: group 4 is written raw to the Bank04 RAM bank
  after gating block `<= 0x0A` (`0..10`; block 10 is outside the 10-block
  Bank04 `0..9` geometry) and record `<= 0x24` (`0..0x24`) (`L-ZAC-23`,
  `L-ZAC-26`). Record `0x24` is stored and EEPROM-persisted but its serializer
  send is skipped (`L-ZAC-27`); r34/r35 (`0x22`/`0x23`) are accepted and
  serialized. Future write tooling must restrict writes to blocks `0..9` and
  intended records and must not fuzz out-of-range indices.
- USART2 serializer `0x080098EC` and byte writer `0x08009A4C`:
  - groups 1/2 early-return before touching `0x200001D9`; group 3 also returns
    **before** the zero store at `0x08009908–0x0800990C` and sends **no bank
    payload** (`0x080098FC–0x08009906`, `L-ZAC-12`, `ZAC-SER-G3-NOOP`);
  - group 4 path computes `0x20000DA6 + block*0x128 + record*8` (`L-ZAC-15..17`),
    reads 8 raw bytes and emits them with header/XOR parity/terminator via the
    USART2 byte-out at `0x08009E64` (`L-ZAC-19..20`). The DSP-bound USART2
    frame is `5A 5A 5A EE 51 01 03 <group> <block> <record> <flag> 08 <8 payload
    bytes> <block> <record> <xor> AA` (`L-ZAC-28..L-ZAC-35`; same serializer
    family as Track A §4.4), **not** the host/USART1 request framing
    `55 55 55 DD ... A5`;
  - group 9 path reads Bank03 `0x200019D8 + record*8` (the branch at
    `0x0800999C`); serial semantics for group 9 remain Track C's scope.
  Therefore the only path carrying Bank04 r34/r35 bytes to the DSP is group 4
  records `0x22`/`0x23`, **raw, untransformed** (`ZAC-B4-SER-G4-RAW` =
  `VERIFIED_STATIC`).
- EEPROM persistence: Bank04 blocks are persisted raw in the slot layout
  (`0x9A0 + i*0x128` for slot 0 and `0x400 + slot*0x1120 + 0x5A0 + i*0x128`
  for A2 slot copies), and the template at `0x0800C58E` is the power-on default.
  The MCU does not interpret r34/r35 on these paths (`ZAC-B4-A1-G4-WRITE` and
  persistence supported by Track C evidence rows B-025..B-043/B-083..B-098 and
  the same template/EEPROM layout; no Track A/C file was modified).
- **No fixed-address consumer**: scanning all 15,706 listing rows for any of the
  80 byte addresses `0x20000DA6 + i*0x128 + 0x110..0x117` (r34) or
  `+0x118..0x11F` (r35) yields **0 hits** (`L-ZAC-24`, `L-ZAC-25`,
  `ZAC-NO-MCU-CONSUMER` = `VERIFIED_STATIC`, medium: alias-only pointer reads
  cannot be excluded statically). No printable strings for limiter/compressor/
  threshold/attack/release/ratio/knee/lookahead/peak/RMS/protect or Chinese terms
  `限幅/限制器/压缩/阈值/启动时间/释放时间` exist in `flash_64k.bin`
  (`L-TERM-Z1`, `L-TERM-Z2`; all counts 0). No `48000/0xBB80`, `343/344/340`
  constants; `0x1A4`, `0x1F4`, `0x320` hits are unrelated stack/busyloop/EEPROM
  addresses (existing Track A/C reports).
- **H9/H10 independence (storage only)**: every block H1..H10 has its own
  0x128-byte slot in RAM, template and EEPROM, and no static MCU branch special-
  cases blocks 8/9 for r34/r35 (`ZAC-B4-H9H10-INDEPENDENCE` = `VERIFIED_STATIC`,
  high for storage; the audible H9 difference correlation is only `HYPOTHESIS`).
- **DSP stage is blocked**: `PXE-DSP APP AV1.08` is absent from the workspace
  (`python-zac009/docs/time-alignment-analysis.md`: PENDING/BLOCKED). Therefore
  whether the DSP interprets r34/r35 as limiter/compressor settings, its units,
  attack/release curve, ratio/knee/lookahead, enable bit, and any H9/H10 gain
  rule are `UNKNOWN` (`ZAC-DSP-LIMITER-SEMANTICS`, `ZAC-LIMITER-ENABLE`).

## 3. DCP680 → ZAC-009 cross-mapping

Schema (8-byte record shape) matches, **semantics do not follow**. `ZAC-NO-DCP-LABEL-TRANSFER`
is `HYPOTHESIS` (high confidence in the negative):

| field | DCP680 296B default | ZAC-009 default | assessment |
|---|---|---|---|
| r34 word0 | 300 | 1..6 (presets), 800 (Bank03), 300 never seen | mismatch → do NOT call it Threshold |
| r34 word1 | 56 | 56 | numeric match only |
| r34 word2 | 100 | 500 | mismatch → do NOT call it Re.Time |
| r34 byte6 | 1 | 1 (r34), 0 (Bank03) | numeric match only |
| r34 byte7 | 0 | 0 | padding/unknown |
| r35 word0 | 420 | 420 | numeric match (Level dBu unproven) |
| r35 word1 | 56 | 56 | numeric match (attack ms unproven) |
| r35 word2 | 100 | 500 | mismatch → do NOT call it Re.Time |
| r35 bytes6..7 | 0,0 | 0,0 (H1..H8), varied H9/H10 | unknown |

DCP680's r34/r35 layout is proven only for the DCP680 PC app's 296B bank and its
own wire frame; ZAC-009's Bank04 r34/r35 are opaque DSP payload bytes at the MCU
level. Track A/C already rejected `ZAC r34/r35 → Threshold/Ratio/At.Time/Re.Time`
mapping; Track B adds the DCP680 side of the comparison and reaches the same
negative conclusion. No DCP680 enable/disable, ratio scale, knee, lookahead, or
EEPROM rule can be carried over to ZAC-009.

## 4. Ranked candidate list (full detail in `limiter-candidates.csv`)

36 rows; ranks 1..36; `status` ∈ {`VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`}.
Every row carries units, scaling, falsifier, evidence IDs and alternatives.

| rank | candidate_id | status | confidence | one-line |
|---|---|---|---|---|
| 1 | `ZAC-B4-R34-RECORD` | HYPOTHESIS | medium | r34 record = opaque candidate limiter block |
| 2 | `ZAC-B4-R34-W0-THRESHOLD` | HYPOTHESIS | low | u16[0] threshold candidate (1..6 vs 300 mismatch) |
| 3 | `ZAC-B4-R34-W1-ATTACK` | HYPOTHESIS | medium | u16[1]=56 attack-time candidate |
| 4 | `ZAC-B4-R34-W2-VALUE500` | HYPOTHESIS | low | u16[2]=500 time/ratio candidate |
| 5 | `ZAC-B4-R34-B6-RATIO` | HYPOTHESIS | low | byte6 flag/ratio candidate |
| 6 | `ZAC-B4-R34-B7` | UNKNOWN | low | trailing byte |
| 7 | `ZAC-B4-R35-RECORD` | HYPOTHESIS | medium | r35 record = opaque candidate limiter block |
| 8 | `ZAC-B4-R35-W0-LEVEL` | HYPOTHESIS | medium | u16[0]=420 Level candidate |
| 9 | `ZAC-B4-R35-W1-ATTACK` | HYPOTHESIS | medium | u16[1]=56 attack candidate |
| 10 | `ZAC-B4-R35-W2-VALUE500` | HYPOTHESIS | low | u16[2]=500 release/time candidate |
| 11 | `ZAC-B4-R35-TRAILING` | UNKNOWN | low | bytes6..7 mode/H9 flags |
| 12 | `ZAC-B4-PER-BLOCK-STORAGE` | VERIFIED_STATIC | high | 10 independent blocks |
| 13 | `ZAC-B4-H9H10-INDEPENDENCE` | VERIFIED_STATIC | high | storage/MCU per-block, no H9/H10 special case |
| 14 | `ZAC-B4-A1-G4-WRITE` | VERIFIED_STATIC | high | A1 group4 raw: block gate `0..10`, record gate `0..0x24`; record `0x24` persisted but skip-send; r34/r35 accepted |
| 15 | `ZAC-B4-SER-G4-RAW` | VERIFIED_STATIC | high | USART2 group4 sends 8 raw bytes |
| 16 | `ZAC-B3-R34-R35-DEAD` | VERIFIED_STATIC | medium | Bank03 r34/r35 exist but group3 sends no payload |
| 17 | `ZAC-NO-MCU-CONSUMER` | VERIFIED_STATIC | medium | 0 fixed-address refs to r34/r35 bytes |
| 18 | `ZAC-DSP-LIMITER-SEMANTICS` | UNKNOWN | low | DSP interpretation blocked on missing firmware |
| 19 | `ZAC-LIMITER-ENABLE` | UNKNOWN | low | no enable bit identified |
| 20 | `DCP-DLG108-INVENTORY` | VERIFIED_STATIC | high | 153 items, 8 CH boxes, 0 checkbox |
| 21 | `DCP-LIMITER-CHAIN-R35` | VERIFIED_STATIC | high | Level/At/Re → +0x1e6e..72 → 296B r35 |
| 22 | `DCP-COMPRESSOR-CHAIN-R34` | VERIFIED_STATIC | high | 9500/9510/9520/9530 → +0x1e76..7c → r34 |
| 23 | `DCP-LEVEL-SCALING` | VERIFIED_STATIC | high | raw*0.1−30.0 dBu |
| 24 | `DCP-ATT-SCALING` | VERIFIED_STATIC | high | (raw+3)*0.1 ms / raw−6 ms |
| 25 | `DCP-RETIME-FORMAT` | VERIFIED_STATIC | high | 0..5 → Atk*2..32, >5 blank |
| 26 | `DCP-RATIO-CONTROL-LINK` | VERIFIED_STATIC | medium | Ratio row → byte +0x1e7c |
| 27 | `DCP-TOP-RIGHT-SEMANTICS` | HYPOTHESIS | medium | 9500 row = threshold candidate (clamped ≤ Level) |
| 28 | `DCP-DEFAULTS` | VERIFIED_STATIC | high | ctor defaults [300,56,100,1]/[420,56,100] |
| 29 | `DCP-296B-BANK-LAYOUT` | VERIFIED_STATIC | high | base 0x81d9e8, stride 0x128, 8 blocks |
| 30 | `DCP-PACKET-FRAME` | VERIFIED_STATIC | high | 68 68 68 EE A1 … XOR … AA |
| 31 | `DCP-GROUP-SYNC` | VERIFIED_STATIC | high | identity link table, same-group copy |
| 32 | `DCP-ENABLE-DISABLE` | UNKNOWN | low | no checkbox/flag found |
| 33 | `DCP-KNEE-LOOKAHEAD-EMPHASIS` | UNKNOWN | low | no such strings/fields |
| 34 | `DCP-32BANK-OTHER-FAMILY` | UNKNOWN | low | 288B writer + combos 9130 flags, unexplained |
| 35 | `ZAC-NO-DCP-LABEL-TRANSFER` | HYPOTHESIS | high | schema ≠ semantics; values differ |
| 36 | `DCP-DEVICE-DSP-SERIALIZATION` | UNKNOWN | low | DCP target firmware absent |

## 5. Search term coverage (English + Chinese)

Terms searched as ASCII and UTF-16LE in both `DCP680.exe` and `flash_64k.bin`:
`compressor, compression, limiter, limit, threshold, attack, release, ratio, knee,
lookahead, peak, rms, protect, noisegate, level, gain, 限幅, 限制器, 压缩, 阈值,
启动时间, 释放时间`.
- DCP680: nonzero only for `limiter`/`compression` (8 UTF-16 captions), `ratio`
  (labels), `threshold`/`release` (ASCII elsewhere), `noisegate` (label),
  `limit/level/gain/rms/protect` incidental ASCII; no attack/knee/lookahead/
  compressor/peak strings; Chinese terms absent (L-DCP-11, L-DCP-12).
- ZAC-009 `flash_64k.bin`: **all terms 0** ASCII and UTF-16LE (L-TERM-Z1, L-TERM-Z2).

## 6. Unresolved ambiguities / next static-or-measured steps

1. **DSP firmware absent** (`PXE-DSP APP AV1.08` PENDING/BLOCKED): the only way to
   promote r34/r35 candidates from `HYPOTHESIS` to `VERIFIED_STATIC` is obtaining
   the DSP firmware or decompiling it; to `VERIFIED_RUNTIME` requires measured
   hardware traffic/audio (outside Track B).
2. **DCP680 `Re.Time` display conflict**: label says Re.Time, formatter emits
   `Atk * N` (0..5) and blank (>5), default raw 100 is blank; spin adds 50 when
   storing. Its real meaning is `UNKNOWN`.
3. **DCP680 right-column formatter/units**: none found for `+0x1e76..0x1e7b`;
   Ratio byte scaling unknown; top-right row lacks a static label.
4. **DCP680 combos 9130..9135 / 5640..5645 and 288B writer 4d5940**: flags
   `+0x1e88/+0x1e8c/+0x1e7f/+0x1e80` and the 288B r34 writer are isolated in a
   different object family; semantics `UNKNOWN`, no evidence they serialize into
   the 296B output limiter.
5. **ZAC H9/H10 correlation**: storage is independent, but the audible H9 bass note is
   not causally linked to r34 u16[0] values or r35 trailing bytes; requires
   measurement or DSP code.
6. **Alias-only MCU reads**: the zero-reference scan covers fixed addresses only;
   a pointer-arithmetic reader would not appear. Existing Track C alias-aware
   analysis also found none, but this remains a static-absence claim.

## 7. How to reproduce

```
cd /home/xdien/workspaces/zac009-core-sdk
python3 python-zac009/tools/verify_limiter_citations.py --check
python3 -m unittest python-zac009/tests/test_limiter_verifier.py -v
```

The checker pins the artifacts listed in §0, re-derives all 162 citation rows
(DCP680 PE disassembly/dialog/message-map, ZAC listing/flash/dumps, byte surveys
and absence scans), validates the 36 candidate rows (schema, status vocabulary,
rank uniqueness, evidence references) and confirms this document mentions every
candidate and does not reference unknown citation IDs. The test module additionally
checks tamper resistance (a mutated citation/candidate/document must fail).
