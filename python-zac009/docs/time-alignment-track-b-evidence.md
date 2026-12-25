# ZAC-009 (MLPH-EV1.03) — Track B static closure: Bank04 r31–r35, Bank03, USB/EEPROM/USART2

- **Task:** `t_af0d69f8` (tenant `agora-zac009-time-alignment`).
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
| [P-01] | `verified-run/evidence/listing.tsv` | authoritative instruction listing |
| [P-02] | `verified-run/input/flash_64k.bin` | 64 KiB ZAC-009 dump |
| [P-03] | `verified-run/evidence/ghidra_functions.csv` | function inventory |
| [P-04] | `decompiled/080098ec.c` | USART2 serializer context |
| [P-05] | `decompiled/0800802c.c` | USB A2 handler context |
| [P-06] | `decompiled/0800a1a0.c` | USB A1 handler context |
| [P-07] | `decompiled/0800aaa4.c` | UART1 panel handler context |
| [P-08] | `decompiled/080089e0.c` | full Bank04 push context |
| [P-09] | `decompiled/080073f8.c` | EEPROM/template context |
| [P-10] | `decompiled/0800c1ec.c` | main-loop retry context |
| [P-11] | `python-zac009/export-01/bank-04.bin` | mode02 Bank04 export |
| [P-12] | `python-zac009/export-01/bank-03.bin` | mode02 Bank03 export |
| [P-13] | `preset-mode4/bank-04.bin` | mode04 Bank04 preset |

The verifier re-hashes all 13 pins before checking any citation.

## 2. Verdict (answers to the Track B questions)

| Question | Answer | Confidence |
|---|---|---|
| Is any ZAC MCU field proven to be a delay / time-alignment carrier? | **No.** No MCU instruction reads, writes by offset, scales, clamps, compares or formats a delay/time value; no `delay/phase/distance/time` strings or `420/343/344/340/48000` constants occur in code. | `VERIFIED_STATIC` for the absence; DSP interpretation is `UNKNOWN` |
| Does `r31[4:6]` (`+0xFC..+0xFE`) have a ZAC firmware formatter, clamp or consumer? | **No.** Only generic record copy/serialization; zero memory operands use `+0xFC` or `+0xFE`; the only `#0xfc` immediate is a UART1 XOR checksum constant, not a field consumer. | `VERIFIED_STATIC` |
| Which Bank04 field has an actual MCU scalar consumer? | Only `r31+2..3` (`B+0xFA`): UART1 panel ±, direct-set and readback paths; clamp `0..600` on ± only, display `raw/10`; direct-set is `byte*10` without clamp. | `VERIFIED_STATIC` for instructions; unit/physical meaning `INFERRED-HYPOTHESIS` / `UNKNOWN` |
| Are `r32..r35` parsed or constrained by ZAC firmware? | **No.** They are passed through in the 8-byte record path; no Bank04-handler memory operand addresses their byte offsets. | `VERIFIED_STATIC` |
| Is Bank03 a time-alignment carrier or a USART2 output source? | **No USART2 output:** group3 serializer path is a no-op return. Bank03 is still copied between live RAM, EEPROM and reply buffers; its only live effect at this seam is a dirty-bit OR side effect. | `VERIFIED_STATIC` |
| Are `r34/r35` delay/compressor labels admissible? | **No.** Data variation exists, but no MCU consumer; DCP680 peer similarity is schema only, not ZAC proof. | `UNKNOWN` |

## 3. Address maps and EEPROM geometry

### 3.1 Bank04 live RAM and record offsets

- Live Bank04 base is `0x20000DA6`: the literal at `0x08008450` (A2 path) is
  `0x20000DA6` [TB-001], the serializer base literal at `0x080099FC` is
  `0x20000DA6` [TB-002], and the A1 base literal at `0x0800A5F4` is `0x20000DA6`
  [TB-003].
- A2 computes block address as `base + block*0x128`: base load [TB-009], block
  stride shift [TB-010], block length `0x128` [TB-011].
- A1 computes the same: base load [TB-085], `block*0x128` add [TB-086],
  `record*8` add [TB-087].
- Therefore block `i` is `B(i) = 0x20000DA6 + i*0x128`; record `r` is
  `B(i) + r*8`. Records: `r00` at `+0x000` … `r31` at `+0x0F8`, `r32` at
  `+0x100`, `r33` at `+0x108`, `r34` at `+0x110`, `r35` at `+0x118`, `r36` at
  `+0x120`. The field data below is read at those displacements.

### 3.2 Bank03 live RAM, templates and EEPROM

- Bank03 live base is `0x20000806` [TB-004] [TB-005]; A2 loads it [TB-121],
  computes `block*0x120` [TB-122] with block length `0x120` [TB-123]; A1 does
  the same [TB-136] [TB-137] [TB-138] [TB-164].
- Bank03 block0 template pointer is `0x0800D23E` [TB-006], block1..4 template
  pointer is `0x0800D11E` [TB-007]. The template bytes are pinned at
  `0x0800D336` (block0 r31) [TB-035], `0x0800D216` (block1 r31) [TB-036],
  `0x0800D33E` (block0 r32) [TB-037], `0x0800D346` (block0 r33) [TB-038],
  `0x0800D34E` (block0 r34) [TB-039], `0x0800D356` (block0 r35) [TB-040].
- Bank03 block0 template `r00..r30` (first `0xF8` bytes) equals Bank04
  template `r00..r30` [TB-041]; the two Bank03 template variants differ only at
  `r31+6..7` (`0xC2 0x01` vs `0x58 0x02`) [TB-042]. Mode02 Bank03 export is all
  zero [TB-043].
- Bank04 slot EEPROM geometry:
  `0x9A0 + slot*0x1120 + block*0x128 + record_offset`. A1 group4 uses base
  `0x9A0` [TB-103], writes `0x128` bytes [TB-104], multiplies slot by `0x1120`
  [TB-162] [TB-163]. A2 slot path uses `0x9A0` mirror base [TB-107],
  `block*0x128` add [TB-108], mirror write [TB-109], EEPROM→live load [TB-113],
  slot base `0x9A0` [TB-114], stride `0x1120` [TB-160] [TB-161].
- Bank03 slot EEPROM geometry:
  `0x400 + slot*0x1120 + block*0x120`. A1 writes to `0x400` [TB-146] with
  length `0x120` [TB-164] via `0x08006B48` [TB-147]; A2 group3 writes to
  `0x400` [TB-148] using stride `0x1120` [TB-165] [TB-166] and base add
  `0x400` [TB-167].
- Bank04 template byte images for `r31..r36` are pinned in flash [TB-022]
  [TB-023] [TB-024] [TB-025] [TB-026] [TB-027]; Bank03 template byte images are
  pinned [TB-035]–[TB-040].

## 4. Bank04 `r31..r35` per-field findings

### 4.1 `r31` (`B(i)+0xF8..0xFF`, record `0x1F`)

Observed bytes:
- Bank04 template block0: `01 00 58 02 00 00 00 06` [TB-022].
- Mode02 export all 10 blocks [TB-028]: byte0 varies `0/1`, byte1 `00`,
  `byte2..3 = 58 02` (= 0x0258 = 600), `byte4..5 = 00 00`, byte6 varies
  `01/00`, byte7 `06`.
- Mode04 export all 10 blocks: `01 00 58 02 00 00 00 06` [TB-031].
- Bank03 template block0/block1 r31 values (`.. C2 01` / `.. 58 02`) show
  the same 8-byte record shape with only bytes6..7 differing [TB-035] [TB-036].

MCU consumer:
- UART1 base literals are pinned at `0x0800AC38` [TB-044] and `0x0800ADF4`
  [TB-045]. `FUN_0800aaa4` reads `r31+2` at `[r2,#0xfa]` [TB-046], clamps an
  increment at `0x258` (600) [TB-047], writes it back [TB-048]; decrement path
  skips at zero [TB-049], subtracts one [TB-050], stores [TB-051].
- Direct-set path computes `byte*5` [TB-052] then `(byte*5)*2 & 0xffff` [TB-053]
  and stores to `r31+2` [TB-054] with no 600 clamp; readback divides by `0xA`
  [TB-055] [TB-056] [TB-057].
- Both panel paths send record `0x1F` through the group4 serializer [TB-058]
  [TB-059] [TB-060] [TB-061]. The only `#0xfc` immediate in the listing is the
  UART1 checksum XOR constant [TB-062].
- `r31+2..3` is the only Bank04 field displacement `0xFA` in the whole listing:
  exactly five memory operands [TB-063]. By contrast, no memory operand uses
  `#0xFC` [TB-064], and none uses `+0xF8/+0xF9/+0xFB/+0xFD/+0xFE/+0xFF`
  [TB-065].
- A1/A2 handlers have no per-field operation on `r31`; they copy whole 8-byte
  records/whole blocks and the serializer reads each record byte-by-byte at
  runtime (`ldrb r7,[r0,r5]`, loop 8) [TB-017] [TB-019].

**Interpretation:**
- `VERIFIED_STATIC`: `r31+2..3` is a 16-bit scalar managed by the panel as
  integer `0..600`, displayed as `raw/10`; direct-set lacks validation.
- `INFERRED-HYPOTHESIS`: the display domain corresponds to a user-facing
  gain/volume-like scalar in 0.1 steps; the protocol label alone does not prove
  dB or any acoustic unit.
- `VERIFIED_STATIC`: `r31[4:6]` (`+0xFC..+0xFE`) has **no** ZAC formatter,
  clamp, compare, table lookup or field consumer; it is pass-through/opaque.
  If the peer DSP treats it as delay/time, that is `UNKNOWN` and not in
  `flash_64k.bin`.

### 4.2 `r32` (`B(i)+0x100..0x107`, record `0x20`)

- Template block0: `14 00 00 01 20 4e 00 01` [TB-023].
- Mode04 block8 differs: `14 00 00 03 20 4e 00 03` [TB-033].
- No Bank04-handler memory operand addresses `+0x100..+0x107` [TB-066].
- No formatter/clamp/table consumer is reached from USB/panel paths; transport
  is raw record bytes. The apparent `u16`/`u8` layout is data-only:
  `INFERRED-HYPOTHESIS`; ZAC semantic meaning is `UNKNOWN`.

### 4.3 `r33` (`B(i)+0x108..0x10F`, record `0x21`)

- Template block0: all zero [TB-024]; mode02 export has sparse `0x64` lane-byte
  patterns across blocks [TB-034].
- No memory operand uses `+0x108..+0x10F` [TB-067].
- Raw pass-through only; lane/mix semantics are `UNKNOWN`.

### 4.4 `r34` (`B(i)+0x110..0x117`, record `0x22`)

- Template block0: `01 00 38 00 F4 01 01 00` [TB-025].
- Mode02 export all blocks: byte0 varies (1,2,3,4,1,2,3,4,6,5); bytes2..3
  `38 00`, bytes4..5 `F4 01`, byte6 `01`, byte7 `00` [TB-029]; Bank03 template
  has a different value `20 03 38 00 F4 01 00 00` [TB-039].
- No memory operand uses `+0x110..+0x117` [TB-068]. No MCU conversion, bound or
  consumer exists; semantic identity (including any proposed compressor/time
  label) is `UNKNOWN`.

### 4.5 `r35` (`B(i)+0x118..0x11F`, record `0x23`)

- Template block0: `A4 01 38 00 F4 01 00 00` [TB-026].
- Mode02 export: blocks0..7 have form A `A4 01 38 00 F4 01 00 00`; blocks8..9
  have form B `00 00 01 00 00 00 00 01` [TB-030].
- Mode04 export: all blocks form A, byte7=1 except block8 byte7=0 [TB-032];
  Bank03 template is seven ASCII spaces plus NUL `20 20 20 20 20 20 20 00`
  [TB-040].
- No memory operand uses `+0x118..+0x11F` [TB-069]. Raw pass-through only;
  proposed delay/distance/phase meanings are `UNKNOWN` / `INFERRED-HYPOTHESIS`
  at best.

### 4.6 `r36` trailer (`B(i)+0x120..0x127`, record `0x24`)

- Bank04 template `r36` is `20 20 20 20 20 20 20 00` [TB-027].
- A1 group4 explicitly skips record `0x24` after the copy [TB-089] [TB-090];
  A2 group4 push loop is bounded at `0x23` [TB-112]. Thus `r36` is not sent in
  the 36-record stream and cannot be a time-alignment output carrier.

### 4.7 Semantic constants and strings are absent

- `#0x1a4` (420): 0 immediate hits [TB-070].
- `#0x157` (343): 0 hits [TB-071]; `#0x158` (344): 0 [TB-072]; `#0x154` (340): 0
  [TB-073]; `#0xbb80` (48000): 0 [TB-074].
- `#0x1f4` (500) occurs twice [TB-075]; one is the main-loop timeout threshold
  `mov.w r5,#0x1f4` in `FUN_0800c1ec` [TB-076], not a Bank04 field limit.
- `#0x320` (800) occurs twice [TB-077]; one is the factory-reset helper
  `mov.w r0,#0x320` [TB-078], not a Bank03 consumer.
- Flash printable-string scan finds no
  `delay|phase|distance|compressor|limiter|threshold|attack|release|ratio|time`
  [TB-079] and no `cm|ms|db` unit strings [TB-080].

## 5. Transport: serializer, USB A1/A2, EEPROM and dirty/resend

### 5.1 `FUN_080098ec` serializer

- It loads USART2 base `0x40004400` [TB-008], and its byte helper receives
  USART2 base as parameter [TB-021].
- Group gate: group1 compare [TB-012], group3 compare [TB-013], branch to early
  return for groups 1..3 [TB-014], early return [TB-015]. Therefore **group3
  sends nothing** and groups 1/2 likewise.
- Group4 path branches into the raw record loop [TB-016]; it loads bytes from
  the selected Bank04 record (`ldrb r7,[r0,r5]`) [TB-017], writes each byte via
  `FUN_08009a4c` [TB-018], loops over 8 bytes [TB-019], and computes a checksum
  with XOR [TB-020]. No scaling/clamp/format is applied to any byte.
- The checksum constant evidence for UART1 (`#0xfc`) is separate [TB-062].

### 5.2 USB A1 handler (`FUN_0800a1a0`)

- Dispatch: group3 compare/branch [TB-156] [TB-157], group4 compare/branch
  [TB-154] [TB-155]; slot >6 is normalized to 0 [TB-081] [TB-082].
- Group4 bounds: block `<=0x0A` [TB-083] (wider than the 10 blocks in RAM),
  record `<=0x24` [TB-084]; base load [TB-085]; block add [TB-086]; record add
  [TB-087].
- Write/copy: copies frame payload bytes into live RAM with loop bound from N
  [TB-088]; record `0x24` is checked [TB-089] and skipped before serializer
  [TB-090]; N `<=8` branch [TB-091] [TB-092] invokes group4 push [TB-093]; the
  gated alternate single push [TB-094]; N>8 loop invokes group4 push [TB-095]
  with bound `0x24` [TB-096].
- Dirty/queue: gates push [TB-097], ORs `1<<block` into `0x20000238` [TB-098]
  [TB-099], stores deferred block in `0x200001E5` [TB-100].
- Slot EEPROM write: base `0x9A0` [TB-103], write `0x08006B48` [TB-104], with
  slot stride multiplication [TB-162] [TB-163] and length `0x120` for Bank03
  [TB-164].
- Main-loop retry path tests deferred counter `>3` [TB-101] and re-invokes the
  serializer for deferred group/block/record [TB-102].

### 5.3 USB A2 handler (`FUN_0800802c`)

- Slot >6 normalised to 0 [TB-158] [TB-159]; dispatch group3 [TB-152] [TB-153],
  group4 [TB-150] [TB-151].
- Group4 geometry: base literal [TB-001], base load [TB-009], stride [TB-010],
  block length `0x128` [TB-011]; **no block upper bound compare** before address
  arithmetic [TB-105].
- Selector `0x77` read branch [TB-106]; non-read mirror path writes live block
  to slot0 EEPROM at `0x9A0+block*0x128` [TB-107] [TB-108] [TB-109], with slot
  EEPROM stride `0x1120` [TB-160] [TB-161].
- Push gate [TB-110], group4 push loop [TB-111], loop bound `0x23` [TB-112].
- Slot EEPROM→live path [TB-113] uses `0x9A0` [TB-114]; empty-slot template
  reply/live copies are raw byte copies [TB-115] [TB-116].
- Bank03 group3 EEPROM write uses `0x400` base [TB-167], slot stride
  `0x1120` [TB-165] [TB-166], and write call [TB-148]; Bank03 group3 selector
  read is [TB-124] [TB-125], copy [TB-126], template pointer/copies
  [TB-127] [TB-128] [TB-129].

### 5.4 Full push and preset resend

- `FUN_080089e0` is a full 10×36 raw push: it calls the serializer for group4
  [TB-117], loops records `0..0x23` [TB-118], and blocks `0..9` [TB-119].
- Preset/apply path calls full push [TB-120].
- Because the serializer group4 path reads raw bytes and only XORs a checksum
  [TB-017] [TB-018] [TB-019] [TB-020], resends cannot introduce a hidden
  time-alignment conversion.

## 6. Bank03 records and consumers

- Geometry/templates: base [TB-004] [TB-005], pointers [TB-006] [TB-007],
  live base load [TB-121], stride `0x120` [TB-122] [TB-123], A1 base
  [TB-136], add [TB-137] [TB-138], block length `0x120` [TB-164].
- Dispatch: A2 group3 [TB-152] [TB-153]; A1 group3 [TB-156] [TB-157].
- A2 group3 path: template pointer [TB-127], template copies [TB-128]
  [TB-129]; `block == G0[0]` check [TB-130], push gate [TB-131], serializer
  call [TB-132] with record bound `0x23` [TB-133].
- A1 group3 path: block bound `0x5` [TB-134], record bound `0x23` [TB-135],
  base [TB-136] [TB-137] [TB-138], record `0x23` skip [TB-139], G0[0] read
  [TB-140] and compare [TB-141], serializer call [TB-142] with bound `0x23`
  [TB-143], dirty bit [TB-144] and OR into `0x20000238` [TB-145].
- All direct base references `0x20000806` occur only inside A2/A1 handlers
  [TB-149].
- **Key conclusion:** Both A1 and A2 Bank03 send calls target serializer
  group3; group3 returns at [TB-014] [TB-015], so no Bank03 bytes reach
  USART2. The live state effect of that path is the dirty mask side effect
  [TB-145] or gate side effect [TB-131]. Bank03 is therefore **not** a
  time-alignment output carrier; it is persisted/copied state with a
  dirty/ack-only effect at this seam [TB-146] [TB-147] [TB-148] [TB-043].

## 7. What remains `UNKNOWN` / `INFERRED-HYPOTHESIS`

1. **Peer DSP semantics** of Bank04 `r31..r35` (especially `r31[4:6]`,
   `r34`, `r35`) are outside `flash_64k.bin`; no ZAC MCU formatter exists
   [TB-063]–[TB-069]. Any delay/phase/compressor labels are `UNKNOWN` for ZAC;
   DCP680 similarity is only a schema hint.
2. **Physical unit of `r31+2`** is `INFERRED-HYPOTHESIS`: the panel protocol
   gives 0..600 with ×10/÷10 display [TB-046]–[TB-057], but no ZAC label proves
   dB/gain/volume; direct-set can inject >600 because it uses `byte*10`
   without a clamp [TB-052] [TB-053] [TB-054].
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
