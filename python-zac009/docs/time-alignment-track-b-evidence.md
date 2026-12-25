# ZAC-009 (MLPH-EV1.03) — Track B static closure: Bank04 r31–r35, Bank03, USB/EEPROM/USART2

- **Task:** `t_af0d69f8` → reworked under `t_c90f3861` (tenant `agora-zac009-time-alignment`).
- **Scope:** STRICT STATIC/OFFLINE ONLY. No hardware, no USB/UART/HID traffic, no
  firmware/EEPROM write, no flashing, no GPIO/preset/fuzzing, no network and no
  PXE assertions. Every assertion below is derived from the pinned artifacts.
- **Evidence priority:** `verified-run/evidence/listing.tsv` is authoritative;
  decompiled sources are corroboration only. If the two disagree, listing wins.
- **Confidence vocabulary:** `VERIFIED_STATIC` (directly visible in the pinned
  MCU bytes/instructions/data), `INFERRED-HYPOTHESIS` (static/data inference
  without a DSP consumer), `UNKNOWN` (requires DSP peer firmware or physical
  measurement; not decidable here).
- **Source/GPIO names are provisional.** Do not promote bench correlation to an
  official source name.

## 1. Artifact pins

| Pin | Artifact | Role |
|---|---|---|
| [B-PIN-01] | `verified-run/evidence/listing.tsv` | authoritative instruction listing |
| [B-PIN-02] | `verified-run/input/flash_64k.bin` | 64 KiB ZAC-009 dump |
| [B-PIN-03] | `verified-run/evidence/ghidra_functions.csv` | function inventory |
| [B-PIN-04] | `decompiled/080098ec.c` | USART2 serializer context |
| [B-PIN-05] | `decompiled/0800802c.c` | USB A2 handler context |
| [B-PIN-06] | `decompiled/0800a1a0.c` | USB A1 handler context |
| [B-PIN-07] | `decompiled/0800aaa4.c` | UART1 panel handler context |
| [B-PIN-08] | `decompiled/080089e0.c` | full Bank04 push context |
| [B-PIN-09] | `decompiled/080073f8.c` | EEPROM/template context |
| [B-PIN-10] | `decompiled/0800c1ec.c` | main-loop retry context |
| [B-PIN-11] | `python-zac009/export-01/bank-04.bin` | mode02 Bank04 export |
| [B-PIN-12] | `python-zac009/export-01/bank-03.bin` | mode02 Bank03 export |
| [B-PIN-13] | `preset-mode4/bank-04.bin` | mode04 Bank04 preset |

The verifier re-hashes all 13 pins before checking any citation.

## 2. Verdict (answers to the Track B questions)

| Question | Answer | Confidence |
|---|---|---|
| Is any ZAC MCU field proven to be a delay / time-alignment carrier? | **No.** No MCU instruction reads, writes by offset, scales, clamps, compares or formats a delay/time value; raw flash bytes contain no `delay/phase/distance/time` strings [B-079]; alias-aware Bank04 field scans find no field consumer [B-063]–[B-069]. | `VERIFIED_STATIC` for the absence; DSP interpretation is `UNKNOWN` |
| Does `r31[4:6]` (`+0xFC..+0xFE`) have a ZAC firmware formatter, clamp or consumer? | **No.** Only generic raw record copy/serialization; alias-aware fixed-displacement scans over all 10 live blocks find zero memory refs to `+0xFC..+0xFE` [B-064]; the only `#0xfc` immediate is a UART1 XOR checksum constant, not a field consumer [B-062]. | `VERIFIED_STATIC` |
| Which Bank04 field has an actual MCU scalar consumer? | Only `r31+2..3` (`B+0xFA`): UART1 panel ±, direct-set and readback paths; clamp `0..600` on ± only, display `raw/10`; direct-set is `byte*10` without clamp. Alias-aware scan finds eight fixed-displacement refs across the 10 live blocks, including block4/5 paths [B-063] [B-201]–[B-221]. | `VERIFIED_STATIC` for instructions; unit/physical meaning `INFERRED-HYPOTHESIS` / `UNKNOWN` |
| Are `r32..r35` parsed or constrained by ZAC firmware? | **No.** They are passed through in the raw 8-byte record path; alias-aware scans over all 10 live blocks find no fixed-displacement memory ref to their byte offsets [B-066]–[B-069]. | `VERIFIED_STATIC` |
| Is Bank03 a time-alignment carrier or a USART2 output source? | **No USART2 output:** group3 serializer path is a no-op return. Bank03 is still copied between live RAM, EEPROM and reply buffers; its only live effect at this seam is a dirty-bit OR side effect. | `VERIFIED_STATIC` |
| Are `r34/r35` delay/compressor labels admissible? | **No.** Data variation exists, but no MCU consumer; DCP680 peer similarity is schema only, not ZAC proof. | `UNKNOWN` |

## 3. Address maps and EEPROM geometry

### 3.1 Bank04 live RAM and record offsets

- Live Bank04 base is `0x20000DA6`: the literal at `0x08008450` (A2 path) is
  `0x20000DA6` [B-001], the serializer base literal at `0x080099FC` is
  `0x20000DA6` [B-002], and the A1 base literal at `0x0800A5F4` is `0x20000DA6`
  [B-003]. Additional Bank04 live-base literals: UART1 `0x0800AD2C` [B-201],
  `0x0800B190` [B-203], `0x0800B5B0` [B-204], `0x0800AC38` [B-044],
  `0x0800ADF4` [B-045]; EEPROM persistence `0x080077FC` [B-222],
  `0x080079C4` [B-223]; A2 per-block literals for blocks 1..9
  `0x0800847C..0x0800849C` [B-234]–[B-242] with block values
  `0x20000ECE,0x20000FF6,0x2000111E,0x20001246,0x2000136E,0x20001496,0x200015BE,0x200016E6,0x2000180E`.
- A2 computes block address as `base + block*0x128`: base load [B-009], block
  stride shift [B-010], block length `0x128` [B-011].
- A1 computes the same: base load [B-085], `block*0x128` add [B-086],
  `record*8` add [B-087]. A2 template fill for blocks 1..9 loads those
  per-block bases and copies bytes by register index [B-243]–[B-260]; this is a
  raw whole-block copy, not a field transform.
- `FUN_080073F8` whole-block persistence loads the live base [B-224] [B-226],
  writes/reads `0x128`-byte blocks [B-225] [B-227], uses reverse copy [B-228]
  [B-229], and its decompiled body shows slot stride `0x1120` [B-230], block
  stride `0x128` [B-231], and whole-block `0x128` read/write calls [B-232]
  [B-233]. This path copies every byte verbatim; no field transform.
- Therefore block `i` is `B(i) = 0x20000DA6 + i*0x128`; record `r` is
  `B(i) + r*8`. Records: `r00` at `+0x000` … `r31` at `+0x0F8`, `r32` at
  `+0x100`, `r33` at `+0x108`, `r34` at `+0x110`, `r35` at `+0x118`, `r36` at
  `+0x120`. The field data below is read at those displacements.

### 3.2 Bank03 live RAM, templates and EEPROM

- Bank03 live base is `0x20000806` [B-004] [B-005]; A2 loads it [B-121],
  computes `block*0x120` [B-122] with block length `0x120` [B-123]; A1 does
  the same [B-136] [B-137] [B-138] [B-164].
- Bank03 block0 template pointer is `0x0800D23E` [B-006], block1..4 template
  pointer is `0x0800D11E` [B-007]. The template bytes are pinned at
  `0x0800D336` (block0 r31) [B-035], `0x0800D216` (block1 r31) [B-036],
  `0x0800D33E` (block0 r32) [B-037], `0x0800D346` (block0 r33) [B-038],
  `0x0800D34E` (block0 r34) [B-039], `0x0800D356` (block0 r35) [B-040].
- Bank03 block0 template `r00..r30` (first `0xF8` bytes) equals Bank04
  template `r00..r30` [B-041-A] [B-041-B]; the two Bank03 template variants differ only at
  `r31+6..7` (`0xC2 0x01` vs `0x58 0x02`) [B-042-A] [B-042-B]. Mode02 Bank03 export is all
  zero [B-043].
- Bank04 slot EEPROM geometry:
  `0x9A0 + slot*0x1120 + block*0x128 + record_offset`. A1 group4 uses base
  `0x9A0` [B-103], writes `0x128` bytes [B-104], multiplies slot by `0x1120`
  [B-162] [B-163]. A2 slot path uses `0x9A0` mirror base [B-107],
  `block*0x128` add [B-108], mirror write [B-109], EEPROM→live load [B-113],
  slot base `0x9A0` [B-114], stride `0x1120` [B-160] [B-161].
- Bank03 slot EEPROM geometry:
  `0x400 + slot*0x1120 + block*0x120`. A1 writes to `0x400` [B-146] with
  length `0x120` [B-164] via `0x08006B48` [B-147]; A2 group3 writes to
  `0x400` [B-148] using stride `0x1120` [B-165] [B-166] and base add
  `0x400` [B-167].
- Bank04 template byte images for `r31..r36` are pinned in flash [B-022]
  [B-023] [B-024] [B-025] [B-026] [B-027]; Bank03 template byte images are
  pinned [B-035]–[B-040].

## 4. Bank04 `r31..r35` per-field findings

### 4.1 `r31` (`B(i)+0xF8..0xFF`, record `0x1F`)

Observed bytes:
- Bank04 template block0: `01 00 58 02 00 00 00 06` [B-022].
- Mode02 export all 10 blocks [B-028-0]–[B-028-9]: byte0 varies `0/1`, byte1 `00`,
  `byte2..3 = 58 02` (= 0x0258 = 600), `byte4..5 = 00 00`, byte6 varies
  `01/00`, byte7 `06`.
- Mode04 export all 10 blocks: `01 00 58 02 00 00 00 06` [B-031-0]–[B-031-9].
- Bank03 template block0/block1 r31 values (`.. C2 01` / `.. 58 02`) show
  the same 8-byte record shape with only bytes6..7 differing [B-035] [B-036].

MCU consumer:
- UART1 base literals are pinned at `0x0800AC38` [B-044] and `0x0800ADF4`
  [B-045], and at `0x0800AD2C` [B-201], `0x0800B190` [B-203], `0x0800B5B0`
  [B-204] for the block0 and block4/5 paths (loads [B-202] [B-205] [B-209]).
  `FUN_0800aaa4` reads `r31+2` at `[r2,#0xfa]` [B-046], clamps an
  increment at `0x258` (600) [B-047], writes it back [B-048]; decrement path
  skips at zero [B-049], subtracts one [B-050], stores [B-051].
  Block4/5 UART1 path: read at `[r0,#0x59A]` (effective `0x20001340`) [B-207]
  with display `raw/10` [B-206] [B-208]; direct-set `byte*10` without clamp
  [B-210] [B-211] stores block4 at `[r1,#0x59A]` [B-212] and block5 at
  `[r1,#0x6C2]` (effective `0x20001468`) [B-213], then sends record `0x1F` for
  blocks 4 and 5 [B-214]–[B-219]. The block4/5 dirty side effect ORs `0x600`
  into `0x20000238` [B-220] [B-221].
- Direct-set path computes `byte*5` [B-052] then `(byte*5)*2 & 0xffff` [B-053]
  and stores to `r31+2` [B-054] with no 600 clamp; readback divides by `0xA`
  [B-055] [B-056] [B-057].
- The block0 panel paths send record `0x1F` through the group4 serializer
  [B-058] [B-059] [B-060] [B-061]; blocks4/5 do the same [B-216] [B-219]. The
  only `#0xfc` immediate in the listing is the UART1 checksum XOR constant
  [B-062].
- Alias-aware fixed-displacement scan across all 10 live blocks
  (`0x20000DA6 + b*0x128 + offset`) finds **exactly eight** memory refs to
  `r31+2..3` (`+0xFA`): five block0 refs [B-046] [B-048] [B-051] [B-054]
  [B-056], block4 read at `+0x59A` [B-207], block4 write at `+0x59A` [B-212],
  and block5 write at `+0x6C2` [B-213]; count row [B-063]. No fixed-displacement
  alias uses `+0xFC..+0xFE` [B-064] or `+0xF8/+0xF9/+0xFB/+0xFF` [B-065].
  Whole-block copies [B-243]–[B-260] and EEPROM persistence [B-224]–[B-233]
  move all bytes verbatim; they imply no field transform.
- A1/A2 handlers have no per-field operation on `r31`; they copy whole 8-byte
  records/whole blocks and the serializer reads each record byte-by-byte at
  runtime (`ldrb r7,[r0,r5]`, loop 8) [B-017] [B-019].

**Interpretation:**
- `VERIFIED_STATIC`: `r31+2..3` is a 16-bit scalar managed by the panel as
  integer `0..600`, displayed as `raw/10`; direct-set lacks validation.
- `INFERRED-HYPOTHESIS`: the display domain corresponds to a user-facing
  gain/volume-like scalar in 0.1 steps; the protocol label alone does not prove
  dB or any acoustic unit.
- `VERIFIED_STATIC`: `r31[4:6]` (`+0xFC..+0xFE`) has **no** ZAC formatter,
  clamp, compare, table lookup or fixed-displacement field consumer across all
  10 blocks [B-064]; it is pass-through/opaque.
  If the peer DSP treats it as delay/time, that is `UNKNOWN` and not in
  `flash_64k.bin`.

### 4.2 `r32` (`B(i)+0x100..0x107`, record `0x20`)

- Template block0: `14 00 00 01 20 4e 00 01` [B-023].
- Mode04 block8 differs: `14 00 00 03 20 4e 00 03` [B-033].
- Alias-aware scan over all 10 live blocks finds no fixed-displacement memory ref to `+0x100..+0x107` [B-066]; whole-block copies are raw [B-243]–[B-260].
- No formatter/clamp/table consumer is reached from USB/panel paths; transport
  is raw record bytes. The apparent `u16`/`u8` layout is data-only:
  `INFERRED-HYPOTHESIS`; ZAC semantic meaning is `UNKNOWN`.

### 4.3 `r33` (`B(i)+0x108..0x10F`, record `0x21`)

- Template block0: all zero [B-024]; mode02 export has sparse `0x64` lane-byte
  patterns across blocks [B-034-0]–[B-034-9].
- Alias-aware scan over all 10 live blocks finds no fixed-displacement memory ref to `+0x108..+0x10F` [B-067].
- Raw pass-through only; lane/mix semantics are `UNKNOWN`.

### 4.4 `r34` (`B(i)+0x110..0x117`, record `0x22`)

- Template block0: `01 00 38 00 F4 01 01 00` [B-025].
- Mode02 export all blocks: byte0 varies (1,2,3,4,1,2,3,4,6,5); bytes2..3
  `38 00`, bytes4..5 `F4 01`, byte6 `01`, byte7 `00` [B-029-0]–[B-029-9]; Bank03 template
  has a different value `20 03 38 00 F4 01 00 00` [B-039].
- Alias-aware scan over all 10 live blocks finds no fixed-displacement memory ref to `+0x110..+0x117` [B-068]. No MCU conversion, bound or
  consumer exists; semantic identity (including any proposed compressor/time
  label) is `UNKNOWN`.

### 4.5 `r35` (`B(i)+0x118..0x11F`, record `0x23`)

- Template block0: `A4 01 38 00 F4 01 00 00` [B-026].
- Mode02 export: blocks0..7 have form A `A4 01 38 00 F4 01 00 00`; blocks8..9
  have form B `00 00 01 00 00 00 00 01` [B-030-0]–[B-030-9].
- Mode04 export: all blocks form A, byte7=1 except block8 byte7=0 [B-032-0]–[B-032-9];
  Bank03 template is seven ASCII spaces plus NUL `20 20 20 20 20 20 20 00`
  [B-040].
- Alias-aware scan over all 10 live blocks finds no fixed-displacement memory ref to `+0x118..+0x11F` [B-069]. Raw pass-through only;
  proposed delay/distance/phase meanings are `UNKNOWN` / `INFERRED-HYPOTHESIS`
  at best.

### 4.6 `r36` trailer (`B(i)+0x120..0x127`, record `0x24`)

- Bank04 template `r36` is `20 20 20 20 20 20 20 00` [B-027].
- A1 group4 explicitly skips record `0x24` after the copy [B-089] [B-090];
  A2 group4 push loop is bounded at `0x23` [B-112]. Thus `r36` is not sent in
  the 36-record stream and cannot be a time-alignment output carrier.

### 4.7 Semantic constants and strings are absent

- `#0x1f4` (500) occurrences: main-loop timeout threshold `mov.w r5,#0x1f4`
  in `FUN_0800c1ec` [B-076] and `FUN_080087fc` [B-273]; neither is a Bank04
  field decode.
- `#0x320` (800) occurrences: factory-reset/helper path [B-078] and
  `FUN_08006bc4` [B-274]; neither is a Bank03 r34 consumer.
- Raw byte-level case-insensitive whole-image search (no printable-run
  threshold) finds 0 hits for
  `delay|phase|distance|compressor|limiter|threshold|attack|release|ratio|time`
  [B-079] and 0 for `cm|ms|db` [B-080].
- **Non-contract-citable absence notes:** listing-wide immediate searches for
  `0x1a4` (420), `0x157` (343), `0x158` (344), `0x154` (340), `0xbb80`
  (48000) returned zero hits during analysis, but the pinned contract has no
  row kind for instruction-text regex counts (former `scan` rows could not be
  carried into the shared contract CSV). They are retained here only as
  residual evidence-narrative notes, not machine-cited claims and not relied on
  for the verdict.

## 5. Transport: serializer, USB A1/A2, EEPROM and dirty/resend

### 5.1 `FUN_080098ec` serializer

- It loads USART2 base `0x40004400` [B-008], and its byte helper receives
  USART2 base as parameter [B-021].
- Group gate: group1 compare [B-012], group3 compare [B-013], branch to early
  return for groups 1..3 [B-014], early return [B-015]. Therefore **group3
  sends nothing** and groups 1/2 likewise.
- Group4 path branches into the raw record loop [B-016]; it loads bytes from
  the selected Bank04 record (`ldrb r7,[r0,r5]`) [B-017], writes each byte via
  `FUN_08009a4c` [B-018], loops over 8 bytes [B-019], and computes a checksum
  with XOR [B-020]. No scaling/clamp/format is applied to any byte.
- The checksum constant evidence for UART1 (`#0xfc`) is separate [B-062].

### 5.2 USB A1 handler (`FUN_0800a1a0`)

- Dispatch: group3 compare/branch [B-156] [B-157], group4 compare/branch
  [B-154] [B-155]; slot >6 is normalized to 0 [B-081] [B-082].
- Group4 bounds: block `<=0x0A` [B-083] (wider than the 10 blocks in RAM),
  record `<=0x24` [B-084]; base load [B-085]; block add [B-086]; record add
  [B-087].
- Write/copy: copies frame payload bytes into live RAM with loop bound from N
  [B-088]; record `0x24` is checked [B-089] and skipped before serializer
  [B-090]; N `<=8` branch [B-091] [B-092] invokes group4 push [B-093]; the
  gated alternate single push [B-094]; N>8 loop invokes group4 push [B-095]
  with bound `0x24` [B-096].
- Dirty/queue: gates push [B-097]; Bank04 dirty mask base is `0x20`
  [B-262], shifted by block [B-263] (`0x20 << block`, bits 5..14), ORed in the
  bulk path [B-264] and stored `0x20000238` [B-098]; the single/N<=8 path ORs
  [B-265] and stores [B-099]. It is **not** `1<<block`. UART1 block0 path uses
  the same base/shift/OR/store [B-266]–[B-269]. Deferred block is stored in
  `0x200001E5` [B-100].
- Slot EEPROM write: base `0x9A0` [B-103], explicit length `0x128` [B-272],
  write `0x08006B48` [B-104], with slot stride multiplication [B-162] [B-163]
  and length `0x120` for Bank03 [B-164].
- Main-loop retry path tests deferred counter `>3` [B-101] and re-invokes the
  serializer for deferred group/block/record [B-102].

### 5.3 USB A2 handler (`FUN_0800802c`)

- Slot >6 normalised to 0 [B-158] [B-159]; dispatch group3 [B-152] [B-153],
  group4 [B-150] [B-151].
- Group4 geometry: base literal [B-001], base load [B-009], stride [B-010],
  block length `0x128` [B-011]; the entry sequence `0x080081E8..0x080081FA`
  [B-105-1] [B-105-2] [B-009] [B-011] [B-010] [B-105-3] contains **no compare on
  block r4** before address arithmetic (former `range_scan` row could not be
  carried as a contract kind; explicit instruction rows preserve the sequence).
- Selector `0x77` read branch [B-106]; non-read mirror path writes live block
  to slot0 EEPROM at `0x9A0+block*0x128` [B-107] [B-108] [B-109], with slot
  EEPROM stride `0x1120` [B-160] [B-161].
- Push gate [B-110], group4 push loop [B-111], loop bound `0x23` [B-112].
- Slot EEPROM→live path [B-113] uses `0x9A0` [B-114]; empty-slot template
  reply/live copies are raw byte copies [B-115] [B-116]; per-block base literals
  and copy stores for blocks 1..9 are [B-234]–[B-260].
- Bank03 group3 EEPROM write uses `0x400` base [B-167], slot stride
  `0x1120` [B-165] [B-166], and write call [B-148]; Bank03 group3 selector
  read is [B-124] [B-125], copy [B-126], template pointer/copies
  [B-127] [B-128] [B-129].

### 5.4 Full push and preset resend

- `FUN_080089e0` is a full 10×36 raw push: it calls the serializer for group4
  [B-117], loops records `0..0x23` [B-118], and blocks `0..9` [B-119].
- Preset/apply path calls full push [B-120].
- Because the serializer group4 path reads raw bytes and only XORs a checksum
  [B-017] [B-018] [B-019] [B-020], resends cannot introduce a hidden
  time-alignment conversion.

## 6. Bank03 records and consumers

- Geometry/templates: base [B-004] [B-005], pointers [B-006] [B-007],
  live base load [B-121], stride `0x120` [B-122] [B-123], A1 base
  [B-136], add [B-137] [B-138], block length `0x120` [B-164].
- Dispatch: A2 group3 [B-152] [B-153]; A1 group3 [B-156] [B-157].
- A2 group3 path: template pointer [B-127], template copies [B-128]
  [B-129]; `block == G0[0]` check [B-130], push gate [B-131], serializer
  call [B-132] with record bound `0x23` [B-133].
- A1 group3 path: block bound `0x5` [B-134], record bound `0x23` [B-135],
  base [B-136] [B-137] [B-138], record `0x23` skip [B-139], G0[0] read
  [B-140] and compare [B-141], serializer call [B-142] with bound `0x23`
  [B-143]; Bank03 dirty mask base `1` [B-270], shift `1<<block` [B-144], OR
  [B-271] and store into `0x20000238` [B-145]. Bank03 uses `1<<block`, unlike
  Bank04 `0x20<<block` [B-262] [B-263].
- All direct base references `0x20000806` occur only inside A2/A1 handlers
  [B-149].
- **Key conclusion:** Both A1 and A2 Bank03 send calls target serializer
  group3; group3 returns at [B-014] [B-015], so no Bank03 bytes reach
  USART2. The live state effect of that path is the dirty mask side effect
  [B-145] or gate side effect [B-131]. Bank03 is therefore **not** a
  time-alignment output carrier; it is persisted/copied state with a
  dirty/ack-only effect at this seam [B-146] [B-147] [B-148] [B-043].

## 7. What remains `UNKNOWN` / `INFERRED-HYPOTHESIS`

1. **Peer DSP semantics** of Bank04 `r31..r35` (especially `r31[4:6]`,
   `r34`, `r35`) are outside `flash_64k.bin`; no ZAC MCU formatter exists
   [B-063]–[B-069]. Any delay/phase/compressor labels are `UNKNOWN` for ZAC;
   DCP680 similarity is only a schema hint.
2. **Physical unit of `r31+2`** is `INFERRED-HYPOTHESIS`: the panel protocol
   gives 0..600 with ×10/÷10 display [B-046]–[B-057] [B-206]–[B-213], but no ZAC label proves
   dB/gain/volume; direct-set can inject >600 because it uses `byte*10`
   without a clamp [B-052] [B-053] [B-054].
3. **Bank03 `block == G0[0]` semantics** are `INFERRED-HYPOTHESIS`: static code
   compares the record block with `G0[0]` and only gates a no-op send path, but
   the meaning of `G0[0]` and whether bank03 is a mode mirror is not proven by
   MCU consumer behavior.
4. **`r32` filter/Q layout, `r33` lane meanings, `r34/r35` field identities**
   are `UNKNOWN`; templates and exports are data evidence only.
5. **No hardware behavior is asserted.** No USB/UART/HID packets were sent, no
   EEPROM/firmware was written, no GPIO/preset was touched, and no PXE claim
   is made. If a live test is separately authorized, prefer readback of the
   cited static paths; do not use destructive `record=0, N=296` or slot
   overwrite as a "restore" shortcut.

## PENDING ITEMS

All items below are open questions for future operator-approved DSP/hardware
work. They are **NOT EXECUTED — PENDING OPERATOR APPROVAL**; no hardware, A1,
EEPROM, UART, GPIO or flashing action was performed in this static phase.

- **PENDING — physical unit of `r31+2..3` (`B+0xFA`)**: the ZAC MCU manages the
  value as `0..600` with `raw/10` display, but no ZAC bytes prove dB/gain/volume
  versus delay/time [B-046]–[B-057] [B-206]–[B-213]; needs an approved operator
  measurement.
- **PENDING — peer DSP interpretation of `r31[4:6]` (`+0xFC..+0xFE`)**: no ZAC
  MCU formatter/clamp/consumer exists [B-064]; whether the DSP treats it as
  delay/time is `UNKNOWN` and outside `flash_64k.bin`.
- **PENDING — peer DSP interpretation of `r32`, `r33`, `r34`, `r35`**: no
  fixed-displacement MCU consumer across all 10 live blocks [B-066]–[B-069];
  delay/phase/compressor/distance labels remain `UNKNOWN`.
- **PENDING — Bank03 `block == G0[0]` meaning**: static code compares the block
  index with `G0[0]` and gates a no-op group3 send path [B-140] [B-141] [B-014]
  [B-015]; the purpose of `G0[0]` and any Bank03 semantics are `UNKNOWN`
  (Bank03 is not assumed to be Time Alignment).
- **PENDING — runtime delay measurement**: the two-channel oscilloscope
  procedure (RCA line-level outputs, pulse/burst source, 0/1/2/5 ms plus
  restore, relative-delay measurement) is documented in
  `time-alignment-hardware-validation-plan.md` and is **NOT EXECUTED —
  PENDING OPERATOR APPROVAL**. The operator currently has only one probe, so a
  second probe is required before any two-channel measurement.
- **PENDING/BLOCKED — PXE-DSP APP AV1.08**: the artifact is absent, so no
  PXE-side comparison can be made until the operator supplies the binary.

## 8. Rework errata (append-only)

- Corrected false exhaustive count: `r31+2..3` (`+0xFA`) has **eight** fixed-displacement refs across the 10 live blocks, not five; added alias-aware count row [B-063], block4/5 path rows [B-201]–[B-221], UART1 literals [B-201] [B-203] [B-204], EEPROM persistence rows [B-222]–[B-233], and A2 block1..9 base literals/copies [B-234]–[B-260].
- Corrected dirty-mask semantics: Bank04 uses `0x20 << block` (bits 5..14) [B-262]–[B-269], with UART1 blocks4/5 OR `0x600` [B-220] [B-221]; Bank03 group3 still uses `1 << block` [B-270] [B-144] [B-271].
- Replaced the vacuous printable-run string scan with raw byte-level whole-image checks [B-079] [B-080].
- Added explicit `0x128` write-length row for A1 group4 EEPROM write [B-272].
- Migrated all row ids from `P-*`/`TB-*` to `B-PIN-*`/`B-*`; contract-unrepresentable legacy `scan`/`range_scan` rows were converted to contract kinds where possible (see §4.7 and the A2 explicit sequence). Former absence-only immediate scans (TB-070..TB-074, TB-075, TB-077) are recorded as non-machine-citable notes in §4.7; their former positive sites are individually cited [B-076] [B-273] [B-078] [B-274].
