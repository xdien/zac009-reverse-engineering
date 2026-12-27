# ZAC-009 (MLPH-EV1.03) — Input-source static analysis (synthesis report)

**Task:** action item 3/4 of Agora motion `t_05b803df` (kanban `t_c9ea2422`, tenant
`agora-ankhanh-qt`). **Inputs:** Track A (`t_70addac3`,
`input-source-track-a-evidence.md`) and Track B (`t_38abbd70`,
`input-source-track-b-evidence.md`).
**Status:** static-only synthesis, committed for independent review (`t_16f6198f`).

**Method constraint (static-only).** No hardware was connected. No USB / UART / HID
frame was sent, nothing was flashed or reset, no EEPROM byte was written, no command
was fuzzed, no preset was changed. Every statement below is re-derived from the pinned
static artefacts in §0; the bench statement quoted in §1.11 is an existing
documented bench observation and is labelled as such.

**Reading rule.** A bracketed id (`[U3-46]`, `[GLOB-41]`, …) indexes
`python-zac009/docs/input-source-analysis-citations.csv` (621 rows) and is
re-derived by the tool in §10. Labels: `VERIFIED_STATIC` (bytes/instructions/paths
exactly as cited), `HYPOTHESIS` (interpretation of verified facts, never fact),
`UNKNOWN-name` (locations known, semantic name not established).

---

## 0. Pinned inputs, citation schema, source-name discipline

### 0.1 Pinned artefacts

| Artefact | sha256 / pin | Cite |
|---|---|---|
| `verified-run/evidence/listing.tsv` (15 706 lines) | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` | [P-01] |
| `verified-run/input/flash_64k.bin` (65 536 B, base `0x08000000`) | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` | [P-02] |
| `verified-run/evidence/ghidra_functions.csv` (341 rows) | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` | [P-03] |
| `verified-run/evidence/decompiled/0800569c.c` | `aaf4f1ea6aa08e4fddb92ffc98938906b136a56e8e328512ea5c224a39241c36` | [P-04] |
| `verified-run/evidence/decompiled/08007d78.c` | `437d52aa57fe1783d089cc938cd70fc4ebcdac18d3d81680c4d8a89704af91a5` | [P-05] |

The register also pins the individual decompiled lines it cites (`kind = decomp`).
`report/evidence/listing.tsv` and `report/evidence2/listing.tsv` are non-authoritative
duplicates and are not used.

### 0.2 Shared citation schema (motion `t_05b803df`, reviewer gate)

The synthesis register uses the same nine columns as both track indexes
(`cite_id, claim_id, kind, source, locator, enclosing_function, expected, refs_or_note,
label`) with a **new, collision-free namespace** so that no id from Track A or Track B
is reused under a different meaning (Track A `I-01` and Track B `I-01`, for example,
are different instructions). Namespaces: `P-` provenance, `GLOB-` global map /
persistence, `BLOB-` 50-byte blob, `DISP-` USB HID dispatch, `SER-` USART2 group-9
serializer and USART2 IRQ, `U1-` USART1 handler / frame collector / panel parser,
`U3-` USART3 slice, `COL-` collector channel map and lock, `MODE-` mode apply / PB8 /
PB9 / local key, `GPIO-` GPIO / EXTI / PC13 / I²C / preset, `AT-` AT-command helper,
`CLOSE-` closures and absence proofs.

* **Instruction claim** → `listing.tsv` row: `address` + enclosing function + verbatim
  `instruction` + the `references` cell tokens ([GLOB-41] etc.). `kind = instr`.
* **Call edge** → the `bl`/`b.w` VA **plus** its enclosing function, e.g.
  `bl 0x080098ec` at `0x0800a98a` in `FUN_0800a1a0` [BLOB-26]. A call edge is never
  cited by callee address alone.
* **Literal / `DAT_`** → flash literal address → little-endian u32 value, e.g.
  `0x08009ab4 → 0x40004800` [U3-52], `0x08006f74 → 0x200019d8` [GLOB-01]. `kind = lit`.
* **Byte run / vector word** → flash offset + length + exact hex, e.g. vector word 55
  at `0x080050dc` = `d99c0008` [U3-36]; 50-byte template [BLOB-12]. `kind = bytes`.
* **Decompiled claim** → `decompiled/<func>.c:<line>` with the verbatim source line,
  e.g. `decompiled/08009cd8.c:13` `FUN_08007d78(uVar2,6);` [U3-49]. `kind = decomp`.
* **Closure claim** → the complete set of listing addresses whose `references` cell
  contains a symbol (set equality, not a sample), e.g. `0x200019a6` = exactly 4 rows
  [CLOSE-01]. `kind = xref` / `absent_refs` / `strings_absent` / `ghidra` /
  `ghidra_absent`.

### 0.3 Labels

`VERIFIED_STATIC` for every register row (address + verbatim line/byte + resolved
literal + re-runnable command). `HYPOTHESIS` for the ranked interpretations in §4 and
for any "means / selects / arbitrates" sentence. `UNKNOWN-name` for every field,
value or device name the static evidence does not establish (§8).

### 0.4 Source-name discipline (name-guard)

**No source name is assigned anywhere in this report.** The image contains no
source-name string at all: a case-insensitive raw byte search of all 65 536 bytes for
`bluetooth`, `rca`, `ats2825`, `esp`, `aux`, `spdif`, `usb`, `bt` (name-guard: search patterns only) returns zero matches
[CLOSE-16], so there is no name table to cite. `G0[0]` values are therefore reported
as **mode values** (`0x01`, `0x02`, `0x03`, `0x04`), never as input names. The only
permitted mention of a commercial source name is the explicitly guarded bench
correlation in §1.11 (bench correlation only — UNKNOWN-name, official value table
UNKNOWN). The checker in §10 fails the report if a source-name token appears outside a
guarded line or in a "0x02 is X" assertion.

---

## 1. Established static facts (VERIFIED_STATIC)

### 1.1 G0 / G1 / G2 address map and the 24-byte EEPROM area

| Block | RAM | EEPROM | Size | Base-pointer literals | Factory bytes (`FUN_08006bc4`) |
|---|---|---|---|---|---|
| G0 | `0x200019D8` | `0x390` | 8 | `0x08006f74`→`0x200019d8` [GLOB-01], `0x0800a5bc` [GLOB-03], `0x080087ac` [GLOB-04], `0x080099f8` [GLOB-05], `0x0800a15c` [GLOB-06], `0x08009cd4` [GLOB-08] | `[0]=0x04` [GLOB-09][GLOB-10], `[1]=0` [GLOB-11], `[3]=0` [GLOB-21]; `[2]` set by the restore tail [GLOB-36][GLOB-37][GLOB-38] |
| G1 | `0x200019E0` | `0x398` | 8 | `0x0800aa1c`→`0x200019e0` [GLOB-02] | `[0..1]=0x003C` [GLOB-12][GLOB-13], `[2]=0x19` [GLOB-14][GLOB-15], `[3]=0` [GLOB-16], `[4]=0` [GLOB-17], `[5]=0x32` [GLOB-18][GLOB-19], `[6]=1` [GLOB-20] |
| G2 | `0x200019E8` | `0x3A0` | 8 | `0x0800aa1c` + 8 [GLOB-49] | `[0]=0x06` [GLOB-22][GLOB-23], … `[5]`/`[7]` stored at `0x08006c78`/`0x08006c7e` [GLOB-24][GLOB-25] |

* **Factory / restore write of the 24 bytes:** `movs r2,#0x18` [GLOB-26], base
  `[0x08006f74]` [GLOB-27], `mov.w r0,#0x390` [GLOB-28], `bl 0x08006b48` at
  `0x08006c8a` in `FUN_08006bc4` [GLOB-29]; decompiled
  `FUN_08006b48(0x390,DAT_08006f74,0x18);` [GLOB-30]. The factory block only runs when
  the EEPROM magic check fails (the restore routine reads bytes 1/2/3 and compares with
  `0xba`/`0xbb`/`0xbc`; see Track A §1.2).
* **Restore read of the 24 bytes (runs on both paths):** `movs r2,#0x18` [GLOB-31], base
  [GLOB-32], `mov.w r0,#0x390` [GLOB-33], `bl 0x08006a10` at `0x08006e7e` [GLOB-34];
  decompiled `FUN_08006a10(0x390,DAT_08006f74,0x18);` [GLOB-35].
* **Restore tail:** both branch targets of the PA15 probe store `r6` (=1) into `G0[2]`
  at `0x08006e90` [GLOB-36] and `0x08006f6c` [GLOB-37], decompiled `puVar2[2] = 1;`
  [GLOB-38]; `G1[6] = 1` at `0x08006f5c` [GLOB-39], decompiled `puVar2[0xe] = 1;`
  [GLOB-40].
* **USB writes (8 bytes each, verbatim copy then EEPROM write):** `A1/09/02` copies 8
  payload bytes into G0 at `0x0800a58e` [GLOB-41] and flushes `0x390` through
  `bl 0x08006b48` at `0x0800a5fe` [GLOB-42][GLOB-43][GLOB-44]; `A1/09/05` copies into
  G1 at `0x0800a642` [GLOB-45] and flushes `0x398` at `0x0800a65e` [GLOB-46][GLOB-47];
  `A1/09/06` copies into G2 at `0x0800a680` [GLOB-48] and flushes `0x3a0` at
  `0x0800a6a4` [GLOB-49][GLOB-50].
* **USB reads:** `A2/09/02` loads the base `[0x080087ac]` [GLOB-51], copies 8 bytes
  with `ldrb r2,[r1,r0]` at `0x0800858c` [GLOB-52] and bounds-checks `cmp r0,#0x8`
  [GLOB-53]; `A2/09/05` reads `+8` [GLOB-54]; `A2/09/06` reads `+0x10` [GLOB-55];
  `A2/09/03` returns `G0[0]` only [GLOB-56].
* **Closures:** G2 `0x200019e8` → exactly 4 rows [CLOSE-02]; `G0[2]` `0x200019da` → 6
  rows [CLOSE-03]; `G0[3]` `0x200019db` → 3 rows [CLOSE-04]; `G0[1]` `0x200019d9` → 5
  rows [CLOSE-05]; `G1[6]` `0x200019e6` → 12 rows [CLOSE-06].

### 1.2 The 50-byte blob at RAM `0x200019A6` / EEPROM `0x355` (not G2)

* **Restore read:** base literal `[0x08006f74]` [BLOB-01], length `0x32` [BLOB-02],
  `subs r1,#0x32` → `0x200019a6` at `0x08006e0e` [BLOB-03], offset `movw r0,#0x355`
  [BLOB-04], and the **read call `bl 0x08006a10` is at `0x08006e14`** [BLOB-05]
  (decompiled `FUN_08006a10(0x355,DAT_08006f74 + -0x32,0x32);` [BLOB-06]).
* **Factory template:** literal `[0x08006f78]`→`0x0800c51c` [BLOB-13], read [BLOB-07],
  `adds r1,#0x40` → `0x0800c55c` [BLOB-08], `movw r0,#0x355` [BLOB-09], `bl 0x08006b48`
  at `0x08006dd6` [BLOB-10], decompiled [BLOB-11]; flash `0x0800c55c` is 50 zero bytes
  [BLOB-12].
* **USB `A1/09/40` write:** dispatch `cmp r6,#0x40` [BLOB-17] → `beq 0x0800a5fc`
  [BLOB-18] → `b 0x0800a95e` [BLOB-19], decompiled [BLOB-20]. Copy loop length `0x32`
  from the USB payload (`ldrb r2,[r2,#0xe]`, `r8` = `0x200003f2` [BLOB-16]) into the
  blob (`strb r2,[r1,r0]` at `0x0800a968` [BLOB-22][BLOB-23]), loop check [BLOB-24]
  [BLOB-25]. Then a 6-iteration resend loop (`cmp r4,#0x6` [BLOB-29]) calling
  `bl 0x080098ec` with (r0,r1,r2) = (4, block, 0x1f) — i.e. group-4 record `0x1f` for
  blocks 0..5 [BLOB-26][BLOB-27][BLOB-28] — sets the dirty triplet
  `0x200001e4=4` [BLOB-30], `0x200001e5=block` [BLOB-31], `0x200001e6=0x1f` [BLOB-32],
  and finally flushes EEPROM `0x355` 50 bytes: `movs r2,#0x32` [BLOB-33],
  `ldr r1,[0x0800aa8c]` (`0x200019a6`) [BLOB-34], `movw r0,#0x355` [BLOB-35],
  `bl 0x08006b48` at **`0x0800a9b4`** [BLOB-36], decompiled
  `FUN_08006b48(0x355,DAT_0800aa8c,0x32);` [BLOB-37].
* **USB `A2/09/40` read:** dispatch `cmp r4,#0x40` [BLOB-38] → `bne 0x0800853a`
  [BLOB-39] → **`b 0x08008774` at `0x08008530`** [BLOB-40], decompiled
  `if (param_3 == 0x40)` [BLOB-41]; read loop loads `[0x080087f8]` = `0x200019a6`
  [BLOB-43] and copies 50 bytes (`ldrb r2,[r1,r0]` [BLOB-44], `cmp r0,#0x32` [BLOB-45],
  `bcc 0x08008778` [BLOB-46]), sets reply length `0x32` [BLOB-47] and returns to the
  common reply tail [BLOB-48]. Entry `0x08008774` [BLOB-42].
* **`A1` sub `0x36` shares the same blob tail:** `cmp r6,#0x36` [BLOB-49] →
  `b 0x0800a936` [BLOB-50] → `ldr r0,[0x0800aa84]` [BLOB-51] →
  `str.w r9,[r0,#0x0]` (`0x20000018=1`) [BLOB-52] → `bl 0x08007a58` at `0x0800a95a`
  [BLOB-53] falls through into `0x0800a95e`, i.e. the same copy/resend/`0x355` flush.
* **Closure:** `0x200019a6` is referenced by exactly 4 listing rows
  (`0x08006e0e`, `0x0800877a`, `0x0800a968`, `0x0800a9ae`) [CLOSE-01] → the blob is
  never parsed, indexed or compared by the MCU; its meaning is UNKNOWN-name.

### 1.3 USB HID `A1` / `A2` dispatch

* Main loop `bl 0x080097a4` at `0x0800c21c` in `FUN_0800c1ec` [DISP-01]; runs when the
  context flag `0x20000162` is set [DISP-02]; command byte `0x200003f6` [DISP-03];
  `0xa1` → `bl 0x0800a1a0` at `0x0800981c` [DISP-04][DISP-06]; `0xa2` →
  `bl 0x0800802c` at `0x0800980e` [DISP-05][DISP-07].
* **`A1` handler `FUN_0800a1a0`:** parameter bound [DISP-08]; group gate
  `cmp.w r12,#0x9` [DISP-09][DISP-10]; group-9 sub-dispatch: sub `0x02` [DISP-11]
  [DISP-12][DISP-13] (G0), sub `0x05` [DISP-14][DISP-15][DISP-18] (G1), sub `0x06`
  [DISP-16][DISP-17][DISP-19] (G2); decompiled anchors [DISP-20][DISP-21][DISP-22];
  sub `0x40` and `0x36` in §1.2.
* **`A2` handler `FUN_0800802c`:** group gate `cmp r1,#0x9` [DISP-23][DISP-24],
  decompiled `if (param_2 != 9)` [DISP-25]; group-9 TBB at `0x08008068` [DISP-26] with
  sub `0x02`→G0 read [DISP-29], `0x05`→G1 read [DISP-28], `0x06`→G2 read [DISP-27];
  sub `0x40`/`0x27` path [DISP-30][DISP-31][DISP-32]; common reply tail `strb.w
  r11,[r5,#0x4]` [DISP-33] and `b.w 0x0800982c` at `0x08008546` [DISP-34].

### 1.4 USART2 group-9 serializer `FUN_080098ec` and the USART2 peer IRQ

* **Groups 1, 2, 3 return immediately:** `cmp r4,#0x1` [SER-01] → `beq 0x080099ec`
  [SER-02] (this is why Bank 03 is never sent to the peer; see protocol-reference §4).
* **Group 9 serves G0/G1/G2 by record index:** entry clears the aux flag
  `0x200001d9` [SER-03][SER-04]; base pointer `[0x080099f8]` = `0x200019d8` [SER-05];
  `cmp r4,#0x9` [SER-06][SER-07]; address `add.w r0,r10,r6, lsl #0x3` [SER-08]; byte
  load `ldrb r7,[r0,r5]` [SER-09]; record-1 gate: `cmp r6,#0x1` [SER-10],
  `ldrb.w r0,[r10,#0xe]` (=`G1[6]`) [SER-11], `cbnz r5,0x080099b0` [SER-12],
  `movs r7,#0x0` [SER-13] — **while `G1[6]==0` the emitted byte 0 of record 1 is
  forced to 0** (decompiled [SER-18]); record 0 copies `G0[0]` to the shadow
  `0x200001d7` [SER-14][SER-15][SER-16][SER-34]; decompiled group-9 branch [SER-17];
  frame header bytes `0xee`/`0x51`/length 8 written by `FUN_08009a4c` [SER-19][SER-20]
  [SER-21]. Full 24-byte frame layout: `startup-clock-dsp.md:253` (existing doc).
* **Group-9 send sites:** `A1/09/02` unchanged branch sends record 0 `(9,0,0)`
  [SER-22][SER-23][SER-24][SER-25]; `A1/09/05` sends record 1 `(9,0,1)`
  [SER-26][SER-27][SER-28][SER-29]; `A1/09/06` sends record 2 `(9,0,2)`
  [SER-30][SER-31][SER-32][SER-33].
* **USART2 IRQ `0x08009C30` (`app_vector_54` → vector word 54 = `0x08009c31`
  [U1-04]):** entry [SER-35], status probe `FUN_08009d2a` [SER-36], DR read
  `FUN_08009e5c` [SER-37], USART2 base literal `0x40004400` [SER-38]. It collects the
  17-byte peer frame (`strb r2,[r3,#0x8]` → `0x200007ea` [SER-39], `cmp r0,#0x11`
  [SER-40]), stores `payload[14]` (`0x200007f8`) to `0x20000802` [SER-41],
  takes `payload[15]` (`0x200007f9`) [SER-42], compares it with cached
  `0x200001c2` [SER-43], and does `tst r0,#0x30` [SER-44]: bit1 of `G0[2]` is
  set via `orr r1,r1,#0x2` → `strb r1,[r0,#0x2]` (`0x200019da`) [SER-45][SER-46]
  [SER-47] or cleared via `bic r1,r1,#0x2` [SER-48][SER-49][SER-50]; a change
  also zeroes the 16-bit counter at `0x200001c4`; decompiled
  [SER-51][SER-52][SER-53]. So `G0[2]` bit1 is a **peer-status flag**, not a source
  selector; `G0[2]` closure [CLOSE-03]. The DSP→MCU frame layout is in
  `startup-clock-dsp.md:269`.

### 1.5 USART1 handler chain, frame collector and panel parser

* **Application vector table at `0x08005000`:** word 0 = `0x20001e10` [U1-01], word 1
  = `0x08005101` [U1-02], word 53 (`0x080050d4`) = `0x08009c05` → handler
  **`0x08009C04`** [U1-03], word 54 → `0x08009C30` [U1-04], word 55 (`0x080050dc`) =
  `0x08009cd9` → handler `0x08009CD8` [U1-05][U3-36]. (Word index = 16 + IRQn; each
  handler loads its own base literal, §1.6.)
* **USART1 IRQ `0x08009C04`** reads one byte and hands it to the collector. Entry
  [U1-07] (Ghidra name `app_vector_53` [U1-08]); base `[0x08009c2c]` = `0x40013800`
  [U1-06][U1-09]; status probe `bl 0x08009d2a` at `0x08009c0e` [U1-10][U1-11][U1-12];
  exit when no byte [U1-13][U1-14]; DR read `bl 0x08009e5c` [U1-15][U1-16]; `uxtb`
  [U1-17]; tag `movs r1,#0x2` [U1-18]; **`b.w 0x08007d78` at `0x08009c24`** [U1-19],
  decompiled `FUN_08007d78(uVar2,2);` [U1-20].
* **Collector `FUN_08007d78(byte, tag)`:** entry [U1-21]; reads the stored tag
  `ldrb r3,[r2,#0x12]` [U1-22] and compares with the incoming tag [U1-23]; payload
  buffer `[0x08007e6c]` = `0x200007d2` [U1-24][U1-38]; per-byte `strb` copy
  [U1-25]; 7-byte DD length check `cmp r1,#0x7` [U1-26]; terminator `cmp r0,#0xa5`
  [U1-27]; sets ready flag `0x2000016f` [U1-28]; sync bytes `0x77` [U1-29], `0x55`
  [U1-30], `0xee` [U1-31] with count `==3` [U1-32], `0xdd` [U1-33] and count `==3`
  [U1-34]; decompiled branches [U1-35][U1-36][U1-37]; state base `0x2000015e`
  [U1-39]; lock/tag fields in §1.7.
* **Panel parser `FUN_0800aaa4` (main-loop consumer):** `bl 0x0800aaa4` at
  `0x0800c220` in `FUN_0800c1ec` [U1-41]; entry [U1-42]; context `[0x0800ab50]` =
  `0x2000015e` [U1-40][U1-43]; ready flag read [U1-44][U1-45][U1-46]; command switch
  `0xa1`/`0xa2` [U1-47][U1-48]; `A2` sub TBB `0x0800ae0a` [U1-49]; `A1` sub TBB
  `0x0800b1cc` [U1-50]; subcommand byte = request + 1 [U1-51]; payload byte = request
  + 3 (`0x200007d5`) [U1-52]; `sub < 0x24` gate [U1-53][U1-54].
* **Panel writes that touch G0 / G1 (all via `bl 0x08006b48` EEPROM write):**
  * `A1` sub `0x02`: G0[0] = request byte [U1-55], shadow `0x20000002` [U1-56],
    EEPROM `0x390` [U1-57], mode apply [U1-58];
  * `A1` sub `0x09`: G0[0] − 1 with floor 1 [U1-59][U1-60][U1-61][U1-62], EEPROM
    [U1-63], mode apply [U1-64];
  * `A1` sub `0x0A`: G0[0] + 1 with ceiling 3 [U1-65][U1-66][U1-67][U1-68], EEPROM
    [U1-69], mode apply [U1-70];
  * `A1` sub `0x23`: G0[3] = request byte [U1-71]; `A2` sub `0x23` reads G0[3]
    [U1-72];
  * `A1` sub `0x03` / `0x07` / `0x08`: G1 word0 writers (store [U1-73], EEPROM
    [U1-74]; ceiling `0x42` [U1-75][U1-76][U1-77]; decrement [U1-78][U1-79] with the
    group-9 record-1 send [U1-80]).

### 1.6 USART3 slice (`0x40004800`): init, RX tag 6, TX primitive, corrected callers

* **Init `FUN_08009ab8`** is called from app init `FUN_08008cc4` at `0x08008e68`
  [U3-01]; entry [U3-02]; bases loaded from literals GPIOA [U3-03], GPIOB [U3-04],
  USART1 `0x40013800` [U3-05], USART2 `0x40004400` [U3-06], USART3 `0x40004800`
  [U3-07]; USART1/2/3 configured through `FUN_08009da0` (base loads [U3-08][U3-10]
  [U3-12]; calls [U3-09][U3-11][U3-13]); the shared divider word `0xe100` [U3-14] and
  the integer/fractional divider math [U3-15][U3-16][U3-17][U3-18]; the USART1 PCLK2
  special case `param_1 == DAT_08009e58` [U3-19] with literal `0x40013800` [U3-20]
  (PCLK1 for USART2/3: `startup-clock-dsp.md:29-31`); UE enable [U3-21][U3-22];
  RXNEIE flag descriptor `0x525` [U3-23] set for USART1/2/3 [U3-24][U3-25][U3-26];
  UE for USART1/2/3 [U3-27][U3-28][U3-29]; NVIC enables IRQ 0x25/0x26/0x27
  [U3-30][U3-31][U3-32][U3-33][U3-34][U3-35]. Vector word 55 = `0x08009cd9`
  [U3-36]. **USART3 is a statically proven third USART instance; its device identity
  is UNKNOWN-name.**
* **RX handler `FUN_08009cd8` (IRQ39):** entry [U3-37]; base `[0x08009d00]` =
  `0x40004800` [U3-38][U3-39]; descriptor `0x525` [U3-40]; probe [U3-41]; no-byte exit
  [U3-42]; DR read [U3-43]; mask [U3-44]; **tag `movs r1,#0x6`** [U3-45];
  **`b.w 0x08007d78` at `0x08009cf8`** [U3-46]; decompiled [U3-47][U3-48][U3-49].
* **TX primitive `FUN_08009a90(byte)`:** entry [U3-50]; loads `DAT_08009ab4` [U3-51]
  which resolves to **`0x40004800`** [U3-52] (decompiled `uVar1 = DAT_08009ab4;`
  [U3-53]); base passed to the DR writer [U3-54]; `bl 0x08009e64` [U3-55]
  (decompiled [U3-56]); the writer masks to 9 bits [U3-57] and stores to `+4` (DR)
  [U3-58][U3-59]; polls TC bit 0x40 through `FUN_08009d1c` [U3-60][U3-61][U3-62]
  (decompiled [U3-63]; SR read [U3-64]; `tst` [U3-65][U3-66]); then a 100-iteration
  delay [U3-67][U3-68] and tail `b.w 0x08006168` [U3-69]. `08006168` has no
  decompiled file and no ghidra row [CLOSE-17], and is referenced only from two delay
  call sites [CLOSE-24] — an evidence gap, not a USART3 claim.
* **Corrected caller edges (bl-site VA + real enclosing function):**

  | call / row | corrected enclosing | listing function col | cites |
  |---|---|---|---|
  | `0x08005750` entry `push {r4..r10,lr}` | `08005750` | (blank) | [U3-70] |
  | `bl 0x08009a90` @ `0x08005792` | `08005750` | `0800569c` | [U3-71] |
  | `bl 0x08009a90` @ `0x080057d0` | `08005750` | `0800569c` | [U3-72] |
  | `b.w 0x0800614e` @ `0x080057e2` | `08005750` | `0800569c` | [U3-73] |
  | `0x080057f0` entry (dead target) | `080057f0` | (blank) | [U3-74] |
  | `bl 0x080058c4` @ `0x08005836`, `0x08005892` | `080057f0` | (blank) | [U3-75][U3-76] |
  | `0x080058c4` entry | `080058c4` | `080058c4` | [U3-77] |
  | `ldrb r2,[r3,#0x12]` @ `0x080058ce` | `080058c4` | `080058c4` | [U3-78] |
  | `bl 0x08009a90` @ `0x080058e2`, `0x08005954` | `080058c4` | `080058c4` | [U3-79][U3-80] |

  Boundary evidence: `decompiled/0800569c.c` carries the bad-instruction warnings
  [U3-83][U3-84][U3-85] and merges the `0x30`-byte send loop of `08005750`
  [U3-81][U3-82]; `ghidra_functions.csv` gives `0800569c` a 152-byte body
  [CLOSE-18], has no rows for `08005750`/`080057f0`/`08006168` [CLOSE-17], lists
  `080058c4` callers as the two bl sites inside the unlisted block [CLOSE-19]; listing
  rows `0x0800569c`/`0x080056bc` belong to the merged Ghidra block [U3-86][U3-87];
  `0x080058c4` is a separately recognised function [U3-88]. Any claim resting on
  `0800569c.c` alone is marked HYPOTHESIS; the USART3 TX claims above rest on listing
  instructions.
* **Reply dispatch `FUN_0800982c` selects USART3 for tag 6:** reads the stored tag
  [U3-89]; tag 3/4/5 checks [U3-90][U3-91][U3-92] → `b.w 0x080057f0` [U3-95] (dead,
  §2); tag-6 check `cmp r0,#0x6` [U3-93] → **`b.w 0x08005750` at `0x080098cc`**
  [U3-96]; tag-0 path `b.w 0x08009fdc` [U3-97][U3-98]; default path (incl. tag 2)
  `bl 0x08009a04` [U3-94][U3-100] whose literal resolves to USART1 [U3-101][U3-102]
  [U3-107]; sibling TX helpers `0x08009a4c` (USART2 base [U3-103][U3-108]) and
  `0x08009a70` (USART1 base [U3-104][U3-106][U3-109]); response header bytes `0x77`
  and `0xee` [U3-110][U3-111]; tag read again in decompiled [U3-112]; the inlined
  `FUN_080058c4(0x14,DAT_080058bc)` in `0800982c.c` belongs to the merged tail-call
  body [U3-113] (use listing, not this file, for the tag-6 branch); response buffer
  literals [U3-114][U3-115]; refs to `0x08005750` [CLOSE-22] and `0x080057f0`
  [CLOSE-23] are each single-site.

### 1.7 Frame collector channel map, lock and reachability (`FUN_08007d78`)

State base `0x2000015e` [COL-13]; buffers `0x200007d2` [COL-14], `0x200003f2`
[COL-15], [COL-16].

* **Channel map (exactly three call sites, verified set):** the collector
  `FUN_08007d78` has exactly three call sites in the pinned listing
  (`0x080061b6`, `0x08009c24`, `0x08009cf8`) [CLOSE-25]: tag 0 at `0x080061b6` in
  `FUN_08006198` [COL-19] (decompiled `FUN_08007d78(...,0);` [COL-22]); tag 2 at
  `0x08009c24` in `FUN_08009c04` [U1-19][COL-12]; tag 6 at `0x08009cf8` in
  `FUN_08009cd8` [U3-46][U3-49].
* **Tag write:** `strb r1,[r2,#0x12]` at `0x08007d88` is the **only** write of
  `state+0x12`; closure `0x20000170` = 8 rows, one write [COL-02][COL-03][COL-17].
* **Lock `state+8` (`0x20000166`):** read at `0x08007d7c` [COL-01]; when lock == 1 and
  the incoming tag differs from the stored tag the collector returns immediately
  (decompiled [COL-07]); tag stored otherwise [COL-08]; a completed frame with a
  non-USART1 tag sets `state+8 = 1` [COL-04][COL-09] while the USART1 tag sets
  `state+9 = 1` instead [COL-05][COL-06][COL-10]; the DD path also sets
  `state+0x11 = 1` and `state+9 = 1` [COL-11]. Consequence: **only tag 6 (reachable)
  can lock the channel**, after which the reply leaves on USART3.
* **Tag-0 feeder is statically unreachable:** `FUN_08006198` entry [COL-18] reads
  0x40 USB PMA bytes [COL-20][COL-23] and feeds tag 0 [COL-19][COL-22]; it has no
  ghidra caller row [CLOSE-20] and no listing `references` cell points at `0x08006198`
  [CLOSE-21]. Tags 3/4/5 are never passed because the three call sites pass 0/2/6 and
  `0x08007d88` is the only writer [COL-03]. `state+0x12` can therefore hold 2 or 6 (0
  only if the unreachable feeder were entered) — the `b.w 0x080057f0` branch at
  `0x080098bc` [U3-95] is dead for reachable inputs [CLOSE-23].

### 1.8 Mode apply `FUN_0800a0c0`, PB9, PB8 override and local key

* **`FUN_0800a0c0` callers (complete set, 8 call sites) [CLOSE-26]:** startup
  `0x08008f2c`; `A1/09/02` changed branch `0x0800a616`; panel sub `0x02`/`0x09`/`0x0A`
  (`0x0800b260`, `0x0800b652`, `0x0800b6c6`); local key `0x080071c0`; PB8 override
  `0x0800c35c` and `0x0800c376`. No other caller exists in the listing.
* **`FUN_0800a0c0`:** saves `G1[6]` [MODE-01]; if it was 1 clears it [MODE-02] and
  sends group-9 record 1 `(9,0,1)` [MODE-03][MODE-04][MODE-05][MODE-06]; bounds
  `cmp r6,#0x6` [MODE-07] and 6-entry TBB at `0x0800a0ec` [MODE-08]; PB9 mask `0x200`
  [MODE-09] on GPIOB `0x40010c00` [MODE-10][MODE-35]; **mode 2 →
  `bl 0x080066a8` at `0x0800a102`** [MODE-11] (BSRR set, `+0x10` [MODE-14], decompiled
  [MODE-16]); **every other value → `bl 0x080066a4`** (BRR clear, `+0x14`
  [MODE-12][MODE-13][MODE-15][MODE-17]); IDR helper [MODE-18]; sends group-9 record 0
  `(9,0,0)` [MODE-19][MODE-20][MODE-21][MODE-22]; restores `G1[6]` [MODE-23] and
  sends record 1 again [MODE-24][MODE-25][MODE-26][MODE-27]; sets the dirty triplet
  `0x200001e4/e5/e6` [MODE-28][MODE-29][MODE-30][MODE-31][MODE-32][MODE-33].
* **`A1/09/02` detail:** saves the old `G0[0]`/`G0[1]` into the USB context
  [MODE-41][MODE-42][MODE-43][MODE-44]; copies 8 bytes (see §1.1); compares the new
  `G0[0]`/`G0[1]` with the saved bytes [MODE-36][MODE-45][MODE-37][MODE-38]: unchanged
  → group-9 record 0 (see §1.4); changed → `bl 0x0800a0c0` at `0x0800a616` [MODE-39]
  and the applied value is stored to the shadow `0x20000003` [MODE-40][MODE-34].
* **PB8 override in `FUN_0800c1ec`:** mask `0x100` [MODE-46] on GPIOB `0x40010c00`
  [MODE-47][MODE-56]; IDR read [MODE-48]; when PB8 reads 1: saves current `G0[0]`
  [MODE-49], writes `G0[0] = 2` [MODE-50][MODE-51], calls `bl 0x0800a0c0` at
  `0x0800c35c` [MODE-52]; when PB8 returns to 0: reads the saved value [MODE-53],
  restores `G0[0]` [MODE-54], calls `bl 0x0800a0c0` at `0x0800c376` [MODE-55]. The
  pin's function is UNKNOWN-name (`startup-clock-dsp.md:38-39`).
* **Local key `FUN_08007090`** (called by `bl 0x08007090` at `0x0800c27c` in
  `FUN_0800c1ec` [MODE-57]): entry [MODE-58]; state base `[0x080071e8]` = `0x20000202`
  [MODE-59][MODE-60]; key test [MODE-61]; reads `G0[0]` [MODE-64] and compares with 1
  [MODE-62]; **`r2` is 1 here** (`movs r2,#0x1` at `0x08007098` [MODE-63]) so the
  `!= 1` branch stores **1** [MODE-65]; the `== 1` branch stores **3** [MODE-66]
  [MODE-67]; then flushes EEPROM `0x390` 8 bytes [MODE-68][MODE-69] (decompiled
  [MODE-71]), applies [MODE-70] (decompiled [MODE-72]) and stores the shadow
  `0x20000003` [MODE-73][MODE-74].

### 1.9 GPIO, EXTI, PC13 and the I²C bit-bang bus

* **Key scan `FUN_0800720c`:** entry [GPIO-01]; GPIOB base [GPIO-02][GPIO-07]; IDR
  read [GPIO-03]; 20 ms re-read [GPIO-04]; mask `0xc000` (PB15/PB14) [GPIO-05]
  [GPIO-06].
* **PC13 path in `FUN_0800c1ec`:** GPIOC base `0x40011000` [GPIO-08][GPIO-09]; IDR
  read [GPIO-10][GPIO-11]; two counters at `0x2000000c`/`0x2000000a` maintained
  [GPIO-12][GPIO-13][GPIO-14][GPIO-16][GPIO-17]; the only side effect is
  `bl 0x08007250` (LED/preset pattern) [GPIO-15]; closure: app references only in the
  main loop [CLOSE-09][CLOSE-10]. **No G0/G1/G2 or collector writes.**
* **EXTI handlers:** vectors IRQ6 `0x08005058`→`0x080061e1` [GPIO-56], IRQ7
  [GPIO-57], IRQ8 [GPIO-58], IRQ10 [GPIO-59], IRQ23 `0x0800509c`→`0x080063f9`
  [GPIO-19], IRQ40 [GPIO-60]. Handler entries `0x080061e0` [GPIO-28], `0x08006320`
  [GPIO-34], `0x0800638c` [GPIO-36], `0x0800624c` [GPIO-38] touch shared RAM
  `0x20000036`/`0x2000003c`/`0x2000003e` [GPIO-29][GPIO-30][GPIO-31][GPIO-32]
  [GPIO-35][GPIO-37] and clear the pending line [GPIO-39]; EXTI1 reads a GPIOA pin
  [GPIO-33]; closures [CLOSE-11][CLOSE-12][CLOSE-13] → handlers + bootloader only, no
  G0/G1/G2 writes.
* **EXTI9_5 `FUN_080063f8`** is the only EXTI handler that reads `G0[0]`: entry
  [GPIO-18]; pointer literal [GPIO-20]; `ldrb r0,[r0,#0x0]` [GPIO-21]; `cmp r0,#0x2`
  [GPIO-22] with `bls` skip [GPIO-23]; when `G0[0] > 2` stores to the bootloader-shared
  flag `0x20000024` [GPIO-24] (decompiled `if (2 < *DAT_08006420)` [GPIO-26],
  `*DAT_08006424 = 1;` [GPIO-27]) and clears the line [GPIO-25]. Closure
  `0x20000024` = 12 rows, bootloader + this single app write, **no app reader**
  [CLOSE-14]. The line's source pin is not established by the cited rows (see §3
  conflict C6).
* **I²C bit-bang is EEPROM-only:** write address byte `0xa0` [GPIO-40][GPIO-41] with
  decompiled [GPIO-44]; read address byte `0xa1` [GPIO-42][GPIO-43] with decompiled
  [GPIO-45] (`0xa0`/`0xa1` = 8-bit write/read forms of the 7-bit `0x50` device); helper
  `FUN_08006aa4` [GPIO-46] drives GPIOB ODR [GPIO-47] and BRR `0x40010c14` [GPIO-48]
  [GPIO-49]; address high byte [GPIO-50]. **No I²C controller base is referenced by
  any listing row** (`400054`/`400058` = 0 rows) [CLOSE-15].
* **Preset index path (not a source path):** local key `0x4000` writes
  `0x2000020c` [GPIO-51][GPIO-52]; main loop calls the preset loader
  `FUN_08007370` [GPIO-53][GPIO-54] and clears the index after loading [GPIO-55]. No
  G0[0] write in this path.

### 1.10 AT-command helper on USART1 — real code, statically dead handshake

* `A1` field3 `0x41` → `bl 0x080087fc` at `0x0800a75a` [AT-01] with the name literal
  `[0x0800aa3c]` → `0x08008015` [AT-02][AT-03] = flash string `"DSP Audio\0"`
  [AT-04]; parameter loads [AT-08]; `A1` field3 `0x42` → `bl 0x080087fc` at
  `0x0800a7a0` [AT-05] with a stack buffer [AT-09]; `A2` handler also calls it
  [AT-07]; success flag check `ldrb r0,[r7,#0xf]` [AT-06].
* `FUN_080087fc` drives `FUN_08007f20` over the literal AT strings [AT-10]..[AT-17].
  The strings in flash: `AT+\n` [AT-18], `+++` [AT-19], `+ok\0` [AT-20], `AT+RELD\n`
  [AT-21], `AT+FASSID\n` [AT-22], `AT+ENTM\n` [AT-23], `AT+FASSID=\0` [AT-24],
  `AT+FTCPTO=300\n` [AT-25], `AT+FMAXSK=1\n` [AT-26].
* Transmit path: `FUN_08007f20` → `bl 0x08009a24` [AT-27][AT-30], whose base literal
  `[0x08009a48]` resolves to **`0x40013800` (USART1)** [AT-28][AT-29]. So the AT
  strings leave on USART1 (this is **not** USART3 traffic).
* **Dead handshake:** `FUN_08007f20` zeroes the echo buffer with
  `bl 0x08005156` / `FUN_08005156(DAT_08007fd4,0x50)` [AT-31][AT-32]; `DAT_08007fd4`
  resolves to `0x20000732` [AT-33][AT-34][AT-35]; the compare uses
  `bl 0x08005192` at `0x08007f8c` [AT-36][AT-37] (delay [AT-38], TIM2 counter
  [AT-39][AT-40]). Closure `0x20000732` = exactly 2 rows (`0x08007f36`, `0x08007f84`),
  both in `FUN_08007f20`, **neither a write** [CLOSE-08] → the echo compare can never
  match, so the handshake cannot succeed statically. Device identity: UNKNOWN-name.

### 1.11 Documented bench correlation (not a static fact; labelled correlation only)

Existing docs record that the same unit read `G0[0]=0x04` with the Bluetooth source off and `G0[0]=0x02` with it connected, with no mode switch issued (bench correlation only — UNKNOWN-name, experimental docs: `input-source-backlog.md` §1, `protocol-reference.md` §5). This is a **bench correlation, not static evidence**, and the official `G0[0]` value table remains UNKNOWN; it is never used below as proof of any code path.

---

## 2. Negative and closure claims (exhaustive sets)

| Claim | Query / result | Cite |
|---|---|---|
| 50-byte blob never parsed | refs `200019a6` = 4 rows | [CLOSE-01] |
| G2 has no MCU consumer | refs `200019e8` = 4 rows | [CLOSE-02] |
| `G0[2]` written only by restore + USART2 IRQ | refs `200019da` = 6 rows | [CLOSE-03] |
| `G0[3]` write/read only factory + panel `A1`/`A2` sub `0x23` | refs `200019db` = 3 rows | [CLOSE-04] |
| `G0[1]` copied/compared, no logic consumer | refs `200019d9` = 5 rows | [CLOSE-05] |
| `G1[6]` gate only | refs `200019e6` = 12 rows | [CLOSE-06] |
| collector tag written once | refs `20000170` = 8 rows (1 write) | [CLOSE-07] |
| AT echo buffer never written | refs `20000732` = 2 rows (both reads) | [CLOSE-08] |
| PC13 counters app-only in main loop | refs `2000000a` / `2000000c` = 8 rows each | [CLOSE-09][CLOSE-10] |
| EXTI shared counters app-only in handlers | refs `2000003c` / `2000003e` / `20000036` | [CLOSE-11][CLOSE-12][CLOSE-13] |
| EXTI9_5 flag has no app reader | refs `20000024` = 12 rows (bootloader + 1 app write) | [CLOSE-14] |
| no I²C controller base referenced | refs regex `400054|400058` = 0 rows | [CLOSE-15] |
| no source-name string in the image | flash byte search (case-insensitive) = 0 | [CLOSE-16] |
| `08005750`/`080057f0`/`08006168` have no ghidra row | 0 rows | [CLOSE-17] |
| `0800569c` body = 152 B (boundary defect) | ghidra row | [CLOSE-18] |
| `080058c4` callers = 2 bl sites in `080057f0` | ghidra row | [CLOSE-19] |
| tag-0 feeder has no caller | ghidra callers empty + refs `08006198` = 0 rows | [CLOSE-20][CLOSE-21] |
| tag-6 sender reached only from tag-6 branch | refs `08005750` = `080098cc` | [CLOSE-22] |
| `080057f0` reached only from tag-3/4/5 branch | refs `080057f0` = `080098bc` | [CLOSE-23] |
| delay tail `08006168` referenced only twice | refs `08006168` = `08009a42`, `08009aae` | [CLOSE-24] |
| collector has exactly three call sites | refs `08007d78` = `080061b6`, `08009c24`, `08009cf8` | [CLOSE-25] |
| mode apply called from exactly 8 sites | refs `0800a0c0` = 8 rows (startup, `A1/09/02`, panel ×3, local key, PB8 ×2) | [CLOSE-26] |

A closure is only labelled VERIFIED_STATIC because the exact query and the **complete**
result set are recorded above; a "grep returned nothing" alone would not qualify.

---

## 3. Cross-track conflicts and corrections (recorded, then resolved)

| # | Conflict / discrepancy | Both citations | Resolution used here |
|---|---|---|---|
| C1 | Track B calls `FUN_0800a1a0` the "panel command parser"; Track A establishes it as the **USB HID `A1`** handler reached from `FUN_080097a4` | Track B §3.6 vs Track A §1.8; [DISP-01]..[DISP-06], [AT-01] | `FUN_0800a1a0` is the USB HID `A1` handler; the **panel** parser is `FUN_0800aaa4` ([U1-41]..[U1-54]). The AT helper is reached from USB `A1` field3 `0x41`/`0x42` ([AT-01][AT-05]) and from the USB `A2` handler ([AT-07]). |
| C2 | Listing `function` column attributes `0x08005792`/`0x080057d0` to `0800569c` and leaves `0x08005750`/`0x080057f0` blank; Track B corrects the enclosing function | [U3-71]..[U3-76], [CLOSE-17]..[CLOSE-19], [P-04] | Cite the bl-site VA plus the **corrected** enclosing function; `0800569c`/`080056bc` are the merged Ghidra block ([U3-86][U3-87]); `decompiled/0800569c.c` is flagged unreliable ([U3-83]..[U3-85]). |
| C3 | Track A `V-03..V-05` (u32 values at `0x50d4..dc`) vs Track B `V-01..V-03` (raw bytes at the same offsets) | [U1-03][U1-04][U1-05] vs [U3-36] | No contradiction — same words read two ways; both re-derived in this register. USART3 vector word 55 at `0x080050dc` = bytes `d99c0008` → `0x08009cd9`. |
| C4 | `globals-g0-g1-g2.md` says the local-key "else" store is `2`; Track A corrects it to `1` | [MODE-62][MODE-63][MODE-65], [MODE-72] | Store is **1** (the `G0[0]==1` branch stores 3); value `2` is written only by the PB8 override ([MODE-50][MODE-51]). |
| C5 | Action-item range `0x08006E04–0x08006E0E` for the blob restore ends before the read call | [BLOB-01]..[BLOB-05] | The read `bl 0x08006a10` is at `0x08006e14`; cite that instruction. `0x08008530` is `b 0x08008774` inside `FUN_0800802c`, not a function entry ([BLOB-40]). |
| C6 | Track B words the EXTI9_5 handler as "EXTI9_5 on PA5"; `startup-clock-dsp.md:202` lists PA5/PA6 as push-pull outputs and `:333-334` says the pin function is unverified | Track B §3.4 ([GPIO-18]..[GPIO-27]) vs `startup-clock-dsp.md:36-40,202,333` | The handler is verified (IRQ23 vector [GPIO-19]); the **source pin is not established** by the cited rows — do not probe PA5 as the EXTI9_5 line before checking `AFIO_EXTICR`. |
| C7 | Track A §0.3 says "all 474 citations … are VERIFIED_STATIC" while its CSV holds 480 rows | `input-source-track-a-evidence.md` §0.3 vs `input-source-track-a-citations.csv` (480 rows) | Documentation count typo in Track A, not a static conflict; this register transfers the 480-row set it cites and re-derives 621 rows (0 problems, §10). |
| C8 | Track B note "tags 3/4/5 never written": tag writer is reached only via the three call sites (0/2/6) | [COL-03][COL-19][U1-19][U3-46] | Confirmed: only writer `0x08007d88`, call sites pass tag 0 (unreachable), 2, 6 → tags 3/4/5 and the `0x080057f0` tail branch are statically dead [CLOSE-23]. |

No claim in this report is introduced that is not in the two track notes or an existing
repository document; the only additions are the closure rows in §2 ([CLOSE-15]..[CLOSE-26])
that give mechanical form to statements the track notes made in prose.

---

## 4. Ranked input-source hypotheses (with rationale, snippet, chain, falsifier)

Every hypothesis is `HYPOTHESIS`. None names an input source. `G0[0]` values are mode
values; all field names stay UNKNOWN-name (§8).

### H1 — USART3 (`0x40004800`) is a second serial request/control channel (tag 6) that feeds the shared frame collector and can lock it; its replies leave on USART3

**Rank:** 1
**Label:** HYPOTHESIS (mechanism VERIFIED_STATIC; device role and audio-source meaning UNKNOWN-name)

**Call chain from a named entry point:**
vector word 55 (`0x080050dc` = `0x08009cd9`) → handler `FUN_08009cd8` [U3-36][U3-37]
→ `FUN_08007d78(byte, 6)` [U3-46][U3-49] → tag stored at `state+0x12` [COL-03]
→ lock `state+8` set for non-USART1 tags [COL-04] → reply builder `FUN_0800982c`
`cmp r0,#0x6` → `b.w 0x08005750` [U3-93][U3-96] → `FUN_08005750` → `bl 0x08009a90`
[U3-71][U3-72] → `0x08009a90` loads `DAT_08009ab4` = `0x40004800` [U3-51][U3-52] and
writes DR via `FUN_08009e64` [U3-55][U3-58]. Init: `FUN_08009ab8` called from
`FUN_08008cc4` at `0x08008e68` [U3-01], enabling RXNEIE for USART3 [U3-26] and NVIC
IRQ39 [U3-34][U3-35].

**Disassembly snippet**

```
08009cda  ldr r4,[0x08009d00]     ; literal -> 0x40004800 (USART3)   [U3-38][U3-39]
08009cf6  movs r1,#0x6            ; collector tag 6                 [U3-45]
08009cf8  b.w 0x08007d78          ; feed shared collector           [U3-46]
08007d88  strb r1,[r2,#0x12]      ; only write of state+0x12        [COL-03]
08007e5c  strb r6,[r2,#0x8]       ; lock, non-USART1 tag            [COL-04]
08009898  cmp r0,#0x6             ; reply dispatch                  [U3-93]
080098cc  b.w 0x08005750          ; -> USART3 chunk sender          [U3-96]
08005792  bl 0x08009a90           ; USART3 TX byte                 [U3-71]
08009a92  ldr r4,[0x08009ab4]     ; literal -> 0x40004800           [U3-51][U3-52]
```

**Rationale:** this is the only *reachable* input path that is not USART1 (tag 2
[U1-19]) or the unreachable tag-0 feeder ([CLOSE-20][CLOSE-21]), and it is the only
input that can set the collector lock [COL-04], which then affects reply routing for
all later frames. The full init → RX → collector → dispatch → TX chain is cited at
instruction level. It does **not** show an audio path: the tag-6 reply is a serial
reply on the same port, and whether the device behind USART3 is accounted as an audio
input at all is UNKNOWN-name.

**Falsifier:** a passive logic-analyzer capture on the documented USART3 pins
(PB10/PB11, `startup-clock-dsp.md:36,171`) during a source transition shows no byte
stream (or only pre-boot traffic), **or** the captured frame never makes the collector
store tag 6 (reply-path evidence: the tag-6 sender is reached only from that branch
[CLOSE-22]). Secondary falsifier for the audio-source reading: a capture during an
audible source change shows a tag-6 frame yet `G0[0]`, PB9 and all Bank-04 blocks
unchanged and no output behaviour change.

**Confidence:** mechanism **high**; audio-source role **low / UNKNOWN-name**.

### H2 — `G0[0]` (`0x200019D8`, EEPROM `0x390`) is the user-facing mode/source byte; it is applied by `FUN_0800a0c0` with PB9 as the mode-2 output and is echoed to the peer as USART2 group-9 record 0

**Rank:** 2
**Label:** HYPOTHESIS (storage/control chain VERIFIED_STATIC; semantics and every value name UNKNOWN-name)

**Call chain from a named entry point:** USB `bl 0x080097a4` [DISP-01] → `bl
0x0800a1a0` at `0x0800981c` [DISP-06] → `cmp r6,#0x2` → `b 0x0800a57a` [DISP-11]
[DISP-13] → 8-byte copy into G0 [GLOB-41] → EEPROM `0x390` flush at `0x0800a5fe`
[GLOB-42]..[GLOB-44] → changed branch `bl 0x0800a0c0` at `0x0800a616` [MODE-39] →
PB9 TBB [MODE-08] with `bl 0x080066a8` only for mode 2 [MODE-11][MODE-14] and
`bl 0x080066a4` otherwise [MODE-12][MODE-13] → group-9 record 0 `(9,0,0)` [MODE-19]
[MODE-20][MODE-22], serialized by `FUN_080098ec` [SER-06]..[SER-16]. Other writers:
panel `A1` sub `0x02` [U1-55]..[U1-58], sub `0x09` (floor 1) [U1-59]..[U1-64], sub
`0x0A` (ceiling 3) [U1-65]..[U1-70]; local key `FUN_08007090` 1↔3 [MODE-63]..[MODE-70];
PB8 override writes 2 and restores the saved value [MODE-49]..[MODE-55]. Read back by
`A2/09/02` [GLOB-52] and echoed by `A2/09/03` [GLOB-56].

**Disassembly snippet**

```
0800a58e  strb.w r1,[r11,r0,lsl #0x0]  ; 8-byte payload -> G0       [GLOB-41]
0800a59e  mov.w r0,#0x390              ; EEPROM 0x390               [GLOB-43]
0800a5fe  bl 0x08006b48                ; flush 8 bytes              [GLOB-44]
0800a616  bl 0x0800a0c0                ; mode apply                 [MODE-39]
0800a0ec  tbb [pc,r6]                  ; mode TBB                   [MODE-08]
0800a102  bl 0x080066a8                ; mode 2 -> PB9 set (BSRR)   [MODE-11][MODE-14]
0800a0f6  bl 0x080066a4                ; other  -> PB9 clear (BRR)  [MODE-12][MODE-15]
0800c356  movs r0,#0x2                 ; PB8 override value         [MODE-50]
08007098  movs r2,#0x1                 ; local-key "else" value 1   [MODE-63]
```

**Rationale:** `G0[0]` is the only G0 byte with logic consumers besides the `G0[2]`
flags: it is written by every user-facing path (USB, panel ×3, local key, PB8
override), persisted to EEPROM `0x390` on every write ([GLOB-42]..[GLOB-44], [U1-57],
[MODE-68][MODE-69], [MODE-71]), applied through one routine [MODE-01]..[MODE-30] and
forwarded to the peer as record 0 of USART2 group 9 [SER-22]..[SER-25]. Both tracks
agree on the whole chain. Its *semantic* meaning — mode, source, or both — is not
established: the firmware never maps a value to a name (no string/table, [CLOSE-16]).

**Falsifier:** a controlled single-byte `A1/09/02` write that changes only `G0[0]`
(with a known signal present and all 10 Bank-04 blocks read back) and produces no
output change, **or** an observed source transition that occurs with `G0[0]` unchanged
and another byte (`G0[1]`/`G0[3]`) tracking it.

**Confidence:** control/persist chain **high**; value table and source semantics
**UNKNOWN-name**.

### H3 — EXTI9_5 handler `FUN_080063f8` reads `G0[0]` and, when it is `> 2`, sets a bootloader-shared flag `0x20000024`; a weak external-event candidate, not a source switch

**Rank:** 3
**Label:** HYPOTHESIS (weak)

**Call chain from a named entry point:** vector IRQ23 (`0x0800509c` = `0x080063f9`)
[GPIO-19] → handler `FUN_080063f8` [GPIO-18] → literal pointer to `G0[0]` [GPIO-20]
→ `ldrb r0,[r0,#0x0]` [GPIO-21] → `cmp r0,#0x2` [GPIO-22] → `bls` skip [GPIO-23]
→ `strb r0,[r1,#0x0]` to `0x20000024` [GPIO-24] → clear pending [GPIO-25].

**Disassembly snippet**

```
08006404  ldr r0,[0x08006420]   ; pointer to G0[0]                  [GPIO-20]
08006406  ldrb r0,[r0,#0x0]     ; only EXTI handler reading G0[0]   [GPIO-21]
08006408  cmp r0,#0x2           ; compare mode value with 2         [GPIO-22]
0800640a  bls 0x08006412        ; skip when <= 2                    [GPIO-23]
08006410  strb r0,[r1,#0x0]     ; set 0x20000024 when > 2           [GPIO-24]
```

**Rationale:** the only EXTI handler that consults `G0[0]`; the condition `> 2` and
the bootloader-shared destination suggest a factory/test/mode escape rather than a
source selector. Its closure shows **no application reader** of `0x20000024`
[CLOSE-14], so nothing in the app acts on the flag.

**Falsifier:** finding an app consumer of `0x20000024` outside the bootloader region
(closure [CLOSE-14] says there is none), or a capture where the EXTI9_5 event
correlates with an audible source transition. Also the pin: the EXTI9_5 source pin is
not established (conflict C6) — identify it from `AFIO_EXTICR` before probing.

**Confidence:** **low**.

### H4 — The AT-command helper on USART1 (`A1` field3 `0x41`/`0x42` → `FUN_080087fc` → `FUN_08007f20` → `FUN_08009a24`) is a real code path for an external serial device, but its handshake is statically dead and it never selects a source

**Rank:** 4
**Label:** HYPOTHESIS (dead handshake VERIFIED_STATIC; device identity UNKNOWN-name)

**Call chain from a named entry point:** USB `A1` handler `FUN_0800a1a0` [DISP-01]
→ `bl 0x080087fc` at `0x0800a75a` (`0x41`) [AT-01] / `0x0800a7a0` (`0x42`) [AT-05],
also from the `A2` handler [AT-07] → `FUN_080087fc` calls `FUN_08007f20` per string
[AT-10]..[AT-17] → `bl 0x08009a24` [AT-27] whose literal resolves to `0x40013800`
(USART1) [AT-28][AT-29]. Inside `FUN_08007f20`: `memset(0x20000732,0,0x50)`
[AT-31][AT-32], base read [AT-33][AT-34][AT-35], `memcmp(…)` [AT-36][AT-37].

**Disassembly snippet**

```
0800a75a  bl 0x080087fc          ; A1 field3 0x41 -> AT helper       [AT-01]
08007f38  bl 0x08005156          ; memset(0x20000732, 0, 0x50)       [AT-31][AT-32]
08007f36  ldr r0,[0x08007fd4]    ; literal -> 0x20000732             [AT-33][AT-35]
08007f8c  bl 0x08005192          ; memcmp over the zeroed buffer     [AT-36][AT-37]
08007f40  bl 0x08009a24          ; AT bytes out on USART1            [AT-27][AT-29]
```

**Rationale:** real code and real flash strings (`"DSP Audio"` [AT-04], `AT+RELD`,
`AT+FASSID`, `AT+ENTM`, `AT+FTCPTO=300`, `AT+FMAXSK=1` [AT-21]..[AT-26]), so a
serial-AT device on USART1 is a plausible reading — but the echo buffer `0x20000732`
is only memset and compared, never written by any listing row [CLOSE-08], so the
`state+0xf` success-flag read at `0x0800a75e` [AT-06] cannot become true statically.
There is no link from this path to `G0[0]`, PB9, or the collector.

**Falsifier:** any listing row writing `0x20000732` (closure [CLOSE-08] says none),
or a USART1 capture showing AT traffic answered and a simultaneous `G0[0]`/audible
change.

**Confidence:** dead handshake **high**; whether the helper is a source path **low /
UNKNOWN-name**.

### H5 — Excluded / dead candidates (I²C bit-bang, PC13 poll, collector tags 3/4/5, tag-0 USB feeder, G2, blob, Bank 03)

**Rank:** 5
**Label:** HYPOTHESIS / excluded candidates (negative evidence VERIFIED_STATIC via §2)

**Call chain / closure anchors:**
* collector tags 3/4/5: branches `cmp r0,#0x3/4/5` → `b.w 0x080057f0` [U3-90][U3-91]
  [U3-95]; the only tag writer receives 0/2/6 from the three call sites [COL-03]
  [COL-19][U1-19][U3-46]; `0x080057f0` is referenced from exactly one row, that dead
  branch [CLOSE-23];
* tag-0 USB feeder `FUN_08006198`: entry [COL-18], reads PMA [COL-20][COL-23], feeds
  tag 0 [COL-19][COL-22]; no ghidra caller [CLOSE-20], no listing reference
  [CLOSE-21];
* I²C bit-bang: EEPROM `0x50` address pair `0xa0`/`0xa1` only [GPIO-40]..[GPIO-45],
  no I²C controller base referenced anywhere [CLOSE-15];
* PC13 polling: LED/preset only, app refs only in the main loop [GPIO-08]..[GPIO-17],
  [CLOSE-09][CLOSE-10];
* other EXTI handlers: shared counters/status only, no G0/G1/G2 writes [GPIO-28]
  [GPIO-39], [CLOSE-11]..[CLOSE-13];
* G2: no MCU consumer [CLOSE-02]; 50-byte blob: never parsed [CLOSE-01]; `G1[6]`:
  gate only [CLOSE-06]; `G0[1]`/`G0[3]`: copied only [CLOSE-05][CLOSE-04];
* USART2 group-9 serializer returns immediately for groups 1/2/3 [SER-01][SER-02]
  (Bank 03 is never sent to the peer; protocol-reference §4);
* no source-name string exists in the image [CLOSE-16].

**Rationale:** each of these is closed by a full-set query in §2, not by a failed
search. Their negative evidence is the strongest in the report, so they are listed as
one excluded group rather than ranked as candidates.

**Falsifier:** any of the closures in §2 failing on a re-run of the query, or a listing
row outside the cited sets that reaches one of these paths (e.g. a caller of
`0x08006198`, a writer of `0x20000732`, an I²C controller register access).

**Confidence:** excluded **high** (within the pinned listing).

---

## 5. Candidate commands and payload structures (static-derived, **not sent**)

Nothing in this section was transmitted to any device. Where a frame example is shown
it is quoted from the committed `protocol-reference.md` / bench reports as an existing
documented example, not produced here.

| Path | Static payload structure | Cite |
|---|---|---|
| USB HID long frame (transport) | `77 77 77 EE` \| type `A1`/`A2` \| dev `01` \| slot `00` \| group \| index \| selector \| echo `00 00` \| `N` u16 LE \| payload | `protocol-reference.md` §2, `field-evidence-matrix.md:68` |
| `A1/09/02` (G0 write) | `N=8`; payload bytes copied verbatim into G0 (`[0]` = mode value, `[1..7]` unknown) + EEPROM `0x390`; if `G0[0]` or `G0[1]` changed → mode apply, else → USART2 group-9 record 0 | [DISP-11][DISP-13][GLOB-41]..[GLOB-44][MODE-36]..[MODE-40] |
| `A1/09/05` (G1 write) | `N=8` → G1, group-9 record 1, EEPROM `0x398`, dirty triplet `(9,0,1)` written by the branch | [DISP-14][DISP-18][GLOB-45]..[GLOB-47][GLOB-57][GLOB-58][SER-26]..[SER-29] |
| `A1/09/06` (G2 write) | `N=8` → G2, group-9 record 2, EEPROM `0x3A0`; no dirty-triplet row is cited for this branch in either track | [DISP-16][DISP-19][GLOB-48]..[GLOB-50][SER-30]..[SER-33] |
| `A1/09/40` (50-byte blob write) | `N=0x32` (50) copied to `0x200019a6`; then for blocks 0..5 `FUN_080098ec(4, block, 0x1f)`; dirty triplet `(4, block, 0x1f)`; EEPROM `0x355` flush | [BLOB-17]..[BLOB-37] |
| `A2/09/02` / `05` / `06` (reads) | load base `0x200019d8`, copy 8 bytes with `ldrb r2,[r1,r0]` at `+0`/`+8`/`+0x10`; reply length set by the common tail | [GLOB-51]..[GLOB-55][DISP-26]..[DISP-34] |
| `A2/09/40` (blob read) | 50-byte reply from `0x200019a6`, reply length `0x32` | [BLOB-38]..[BLOB-48] |
| USART2 MCU→DSP frame | 24 B: `5A 5A 5A EE` / `51 01 03 <grp> <p2> <p3> <flag> 08 <d0..d7> <p2> <p3> <xor> AA`; group 9 record `p3` = G0/G1/G2, `flag` = `0x200001c1` | `startup-clock-dsp.md:253`; [SER-06]..[SER-21] |
| USART2 DSP→MCU frame | `7F 7F 7F` + 17-byte payload, byte 16 = `0x5A`; `payload[14]` → `0x20000802`, `payload[15]` → `0x20000803`, `payload[16]` → `0x20000804`; `payload[15] & 0x30` drives `G0[2]` bit1 | `startup-clock-dsp.md:269`; [SER-39]..[SER-53] |
| USART1 panel request | `55 55 55 DD <cmd A1/A2> <sub> <p1> <p2> <p3> <xor> A5`; payload byte used by the G0 writers is request + 3 (`0x200007d5`) | `parameter-map.md:147`; [U1-47]..[U1-54] |
| USART3 request | **not statically demonstrable**: only the collector sync bytes `0x77`/`0x55`/`0xee`/`0xdd` + `0xa5` terminator and the tag-6 channel semantics exist | [U1-29]..[U1-37][U3-93][U3-96] |
| AT strings | USART1 transmit-only literals; not USART3 payloads | [AT-18]..[AT-29] |

A candidate command is **not** proposed for source selection: the only write path that
changes the candidate byte is `A1/09/02` (already documented, deliberately not exposed
by the Core SDK), and no static basis exists for a USART3 request payload. Do not send
the AT strings, do not fuzz the USART3 sync bytes.

---

## 6. Persistence summary

* Every G0/G1/G2 and blob write path calls the EEPROM page-write routine
  `bl 0x08006b48` in the same handler: `A1/09/02` → `0x390` [GLOB-44], `A1/09/05` →
  `0x398` [GLOB-47], `A1/09/06` → `0x3a0` [GLOB-50], `A1/09/40` → `0x355` [BLOB-36]
  (decompiled [BLOB-37]), panel `A1/02` → `0x390` [U1-57], `A1/09` → `0x390` [U1-63],
  `A1/0A` → `0x390` [U1-69], `A1/03`/`07` → `0x398` [U1-74][U1-77], local key → `0x390`
  [MODE-69] (decompiled [MODE-71]), plus the factory/restore 24-byte write
  [GLOB-29][GLOB-30] and the factory 50-byte template write [BLOB-10][BLOB-11].
* The dirty triplet `0x200001e4/e5/e6` (`group`/`p2`/`p3`, literals [MODE-31]..[MODE-33])
  is written by `A1/09/05` (`0x200001e4` and `0x200001e6` [GLOB-57][GLOB-58]), by
  `A1/09/40` [BLOB-30]..[BLOB-32] and by the mode apply [MODE-28]..[MODE-30]. Its
  deferred reader is the main-loop resend documented in
  `startup-clock-dsp.md:319-321` (re-sends the changed parameter over USART2); it is
  **not** an EEPROM flush flag, and this synthesis cites no reader row of its own for
  it.
* **What a RAM readback proves:** only RAM state. `protocol-reference.md` §3.3 records
  that slot-0 writes may be flushed to EEPROM asynchronously by the firmware, so a
  readback after ACK does not prove persistence; "persisted" requires a power-cycle
  and re-read (HV-IS-08 in `input-source-backlog.md`). Mark slot-0 async-flush timing
  **UNPROVEN from RAM**; do not describe a slot-0 write as RAM-only or as fully
  non-persistent.
* Restore side: at boot the 24-byte G0/G1/G2 area [GLOB-31]..[GLOB-35] and the
  50-byte blob [BLOB-01]..[BLOB-06] are read from EEPROM; `G0[2]` bit0 and `G1[6]` are
  then forced to 1 [GLOB-36]..[GLOB-40].

---

## 7. Proposed SAFE hardware verification procedure (NOT EXECUTED)

**Status: NOT EXECUTED.** No step below has been run; nothing in this task touched
hardware, USB, UART, EEPROM, flash or reset. Each step is a proposal for a later,
separately approved bench session and follows the existing backlog protocol
(`input-source-backlog.md` §3).

0. **Preconditions.** Read-only baseline only. Full backup of G0/G1/G2 (24 B) and all
   10 Bank-04 blocks per the bench routine, with SHA-256 recorded, before any write.
   No factory reset, no firmware flash, no direct EEPROM write, no retry after a
   timeout or malformed reply.
1. **Passive observation (no writes):** attach high-impedance probes to the pins in
   §8 and capture a full boot plus one user-driven source transition. Correlate
   frames with the static anchors: USART2 group-9 record 0/1/2, USART1 panel frames,
   USART3 traffic, PB9, the key scan pins.
2. **Read-only status tracking:** record `G0`/`G1`/`G2` (`A2/09/02`, `05`, `06`) at
   each event. Treat `G0[0]` as a mode value only; never pre-assign a name. Log
   `G0[2]` bit1 separately (peer-status flag, not a source bit).
3. **Single controlled write (only after step 1/2 show the relevant event and after
   approval):** the already-documented `A1/09/02` write with an 8-byte payload — one
   write per step, ACK/echo/XOR checked, full readback of G0 and all 10 Bank-04
   blocks, diff recorded, prepared rollback sent on any unexpected diff.
4. **Reject-by-observation rules:** if a source change happens with `G0[0]` unchanged,
   the mode byte is not the source axis; if USART3 carries no traffic on a source
   change, H1's audio-source reading fails; if a USART3 tag-6 frame never appears in
   the collector (no USART3 reply), H1's mechanism reading fails.
5. **Persistence check:** power-cycle after a write and re-read G0 before drawing any
   persistence conclusion (RAM readback is not persistence, §6).

---

## 8. Logic-analyzer capture points (static signal list)

Pin map from the existing static documentation (`startup-clock-dsp.md:36-40,169-171`):
PA9/PA10 = USART1 TX/RX, PA2/PA3 = USART2 TX/RX, PB10/PB11 = USART3 TX/RX, PB6/PB7 =
I²C bit-bang SCL/SDA, PB15/PB14 = key scan inputs (mask `0xc000` [GPIO-05]), PB9 =
mode-2 output [MODE-11][MODE-12], PB8 = override input [MODE-46]..[MODE-55], PC13 =
LED/preset poll [GPIO-08]..[GPIO-17].

| Point | Pins | Trigger | Expected frame offsets / event |
|---|---|---|---|
| USART3 (H1) | PB10 TX / PB11 RX (`startup-clock-dsp.md:36,171`) | any source event, boot | byte stream arriving on PB11 with the collector sync bytes `0x77`/`0x55`/`0xee`/`0xdd` and `0xa5` terminator [U1-29]..[U1-37]; a reply on PB10 at the tag-6 branch [U3-96]; tag path via IRQ39 handler `0x08009cd8` [U3-37] |
| USART2 | PA2 TX / PA3 RX (`:36,170`) | boot handshake, any global write, mode change | MCU→DSP 24-byte frame `5A 5A 5A EE 51 01 03 <grp> <p2> <p3> …` (`startup-clock-dsp.md:253`); group 9 record 0 carries the `G0[0]` byte at payload offset 0 [SER-08]..[SER-16]; DSP→MCU `7F 7F 7F` + 17 bytes with byte 16 = `0x5A` (`:269`) [SER-39]..[SER-53] |
| USART1 | PA9 TX / PA10 RX (`:36,169`) | panel command, AT helper | request `55 55 55 DD A1|A2 <sub> <p1> <p2> <p3> <xor> A5` (`parameter-map.md:147`); AT literals leave on USART1 [AT-27]..[AT-29] |
| PB9 | PB9 (`:37`) | mode apply | toggles only for mode value 2 [MODE-11][MODE-14] vs all other values [MODE-12][MODE-13] |
| PB8 | PB8 (`:38-39`) | override | when high, `G0[0]` forced to `2` and the old value restored on release [MODE-49]..[MODE-55] |
| Key scan | PB15/PB14 (`:36-40`; mask `0xc000` [GPIO-05]) | local key press | `G0[0]` becomes 1 or 3 (`1↔3` toggle) [MODE-63]..[MODE-70] |
| PC13 | PC13 (GPIOC `0x40011000` [GPIO-09]) | slow poll | counters only, LED/preset; no G0 write [GPIO-08]..[GPIO-17] |
| EXTI9_5 | source pin **not established** (C6) | edge on the EXTI9_5 line | handler reads `G0[0]`, sets `0x20000024` only when `> 2` [GPIO-21]..[GPIO-24]; check `AFIO_EXTICR` before probing |
| I²C bit-bang | PB6 SCL / PB7 SDA (`:37`) | EEPROM read/write | address byte `0xa0`/`0xa1` (EEPROM `0x50`) [GPIO-40]..[GPIO-45]; offsets `0x390`, `0x355` |

If a probe point is inaccessible, record it as a bench constraint; do not substitute
destructive probing.

---

## 9. UNKNOWN-name register and backlog impact

**Must stay UNKNOWN (no static evidence):**

1. the official `G0[0]` value table and the physical meaning of every value
   (`0x01`…`0x04`, factory `0x04` [GLOB-09]); the `0x02`/`0x04` bench correlation is
   correlation only (§1.11);
2. `G0[1]`, `G0[3]`, `G0[4..7]`, `G1[2..5]`, `G1[7]`, `G2[0..7]` meanings (access paths
   cited, closures [CLOSE-02]..[CLOSE-05]);
3. the meaning of the 50-byte blob `0x200019a6`/`0x355` [CLOSE-01];
4. the commercial/functional identity of the device behind USART3, and whether USART3
   is an audio input at all or a control/service port;
5. the identity of the AT-target device on USART1 [AT-01]..[AT-17];
6. the meaning of the EXTI9_5 flag `0x20000024` and the EXTI9_5 source pin;
7. the deferred reader of the dirty triplet as a *cited* row (only the existing doc
   `startup-clock-dsp.md:319-321` describes it) and slot-0 EEPROM flush timing (§6).

**Backlog impact (`input-source-backlog.md`):** the open questions in §2 and the HV-IS
items in §3 are unchanged in priority, so this task makes **no edit** to
`input-source-backlog.md`; the synthesis adds static answers the backlog can now point
to: USART3 exists with tag 6 and the collector lock (§1.6/§1.7), the AT path on USART1
is statically dead (§1.10), and `G0[0]` is written by three panel subcommands, the
local key and PB8 in addition to USB `A1/09/02` (§1.5/§1.8). No source name, value
table or priority rule is promoted.

---

## 10. Re-derivation (for the reviewer and future sessions)

```sh
cd /home/xdien/workspaces/zac009-core-sdk
python3 python-zac009/tools/verify_analysis_citations.py --check --check-doc
```

* Re-derives **every** row of `input-source-analysis-citations.csv` (621 rows) from
  `verified-run/evidence/listing.tsv`, `verified-run/input/flash_64k.bin`,
  `verified-run/evidence/decompiled/*.c` and `ghidra_functions.csv`: instruction
  address + line number + enclosing function (with the Track B `listing fn col=`
  correction for the `08005750`/`080057f0` rows) + verbatim instruction + `references`
  tokens; literal offset → u32; byte-run hex; decompiled line substring; exact xref
  sets; closure/absence counts; ghidra fields.
* `--check-doc` additionally asserts: every index id is cited in this report and no
  unknown id is used; each `### H1..H5` section carries Rank/Rationale/Falsifier/
  Confidence and at least one cite; the string `NOT EXECUTED` is present; the
  source-name guard passes (no source-name token outside a guarded line, no
  "0x02 is <name>" assertion).
* `--emit` rebuilds the index from the transfer map (`--show-map` prints the map);
  `--sync-register` rewrites Appendix A from the CSV; `--audit-tracks` re-derives all
  808 rows of both track indexes with the same readers
  (`audit done, 0 row(s) with problems`).
* Latest run: `OK: 621 citations verified`, `OK --check-doc`.

---

## Appendix A — synthesis citation register (machine-synced)

<!-- BEGIN SYNTHESIS CITATION REGISTER -->
| cite | claim | kind | source | locator | enclosing | expected | refs/note | label |
|---|---|---|---|---|---|---|---|---|
| [P-01] | P | sha | verified-run/evidence/listing.tsv | sha256 |  | 1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819 | listing.tsv pin | VERIFIED_STATIC |
| [P-02] | P | sha | verified-run/input/flash_64k.bin | sha256 |  | 97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386 | flash_64k.bin pin | VERIFIED_STATIC |
| [P-03] | P | sha | verified-run/evidence/ghidra_functions.csv | sha256 |  | 3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297 | ghidra_functions.csv pin | VERIFIED_STATIC |
| [P-04] | P | sha | verified-run/evidence/decompiled/0800569c.c | sha256 |  | aaf4f1ea6aa08e4fddb92ffc98938906b136a56e8e328512ea5c224a39241c36 | bad-instruction decompilation file pinned for warning citations | VERIFIED_STATIC |
| [P-05] | P | sha | verified-run/evidence/decompiled/08007d78.c | sha256 |  | 437d52aa57fe1783d089cc938cd70fc4ebcdac18d3d81680c4d8a89704af91a5 | shared frame collector pinned for tag/lock citations | VERIFIED_STATIC |
| [GLOB-01] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0x6f74; addr 08006f74 |  | u32 = 0x200019d8 | base pointer used by restore/factory | VERIFIED_STATIC |
| [GLOB-02] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0xaa1c; addr 0800aa1c |  | u32 = 0x200019e0 | G1 base pointer | VERIFIED_STATIC |
| [GLOB-03] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0xa5bc; addr 0800a5bc |  | u32 = 0x200019d8 | G0 base pointer | VERIFIED_STATIC |
| [GLOB-04] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0x87ac; addr 080087ac |  | u32 = 0x200019d8 | G0 base pointer (A2 reads) | VERIFIED_STATIC |
| [GLOB-05] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0x99f8; addr 080099f8 |  | u32 = 0x200019d8 | G0 base pointer (serializer group 9) | VERIFIED_STATIC |
| [GLOB-06] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0xa15c; addr 0800a15c |  | u32 = 0x200019d8 | G0 base pointer (mode apply) | VERIFIED_STATIC |
| [GLOB-07] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0xa160; addr 0800a160 |  | u32 = 0x40010c00 | GPIOB | VERIFIED_STATIC |
| [GLOB-08] | GLOB | lit | verified-run/input/flash_64k.bin | offset 0x9cd4; addr 08009cd4 |  | u32 = 0x200019d8 | G0 base pointer (USART2 IRQ) | VERIFIED_STATIC |
| [GLOB-09] | GLOB | instr | verified-run/evidence/listing.tsv | line 7718; addr 08006c3c | 08006bc4 | movs r0,#0x4 |  | VERIFIED_STATIC |
| [GLOB-10] | GLOB | instr | verified-run/evidence/listing.tsv | line 7719; addr 08006c3e | 08006bc4 | strb r0,[r5,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [GLOB-11] | GLOB | instr | verified-run/evidence/listing.tsv | line 7721; addr 08006c44 | 08006bc4 | strb.w r8,[r5,#0x1] | 200019d9:WRITE | VERIFIED_STATIC |
| [GLOB-12] | GLOB | instr | verified-run/evidence/listing.tsv | line 7722; addr 08006c48 | 08006bc4 | movs r0,#0x3c |  | VERIFIED_STATIC |
| [GLOB-13] | GLOB | instr | verified-run/evidence/listing.tsv | line 7723; addr 08006c4a | 08006bc4 | strh r0,[r5,#0x8] | 200019e0:WRITE | VERIFIED_STATIC |
| [GLOB-14] | GLOB | instr | verified-run/evidence/listing.tsv | line 7724; addr 08006c4c | 08006bc4 | movs r4,#0x19 |  | VERIFIED_STATIC |
| [GLOB-15] | GLOB | instr | verified-run/evidence/listing.tsv | line 7725; addr 08006c4e | 08006bc4 | strb r4,[r5,#0xa] | 200019e2:WRITE | VERIFIED_STATIC |
| [GLOB-16] | GLOB | instr | verified-run/evidence/listing.tsv | line 7726; addr 08006c50 | 08006bc4 | strb.w r8,[r5,#0xb] | 200019e3:WRITE | VERIFIED_STATIC |
| [GLOB-17] | GLOB | instr | verified-run/evidence/listing.tsv | line 7727; addr 08006c54 | 08006bc4 | strb.w r8,[r5,#0xc] | 200019e4:WRITE | VERIFIED_STATIC |
| [GLOB-18] | GLOB | instr | verified-run/evidence/listing.tsv | line 7728; addr 08006c58 | 08006bc4 | movs r0,#0x32 |  | VERIFIED_STATIC |
| [GLOB-19] | GLOB | instr | verified-run/evidence/listing.tsv | line 7729; addr 08006c5a | 08006bc4 | strb r0,[r5,#0xd] | 200019e5:WRITE | VERIFIED_STATIC |
| [GLOB-20] | GLOB | instr | verified-run/evidence/listing.tsv | line 7730; addr 08006c5c | 08006bc4 | strb r6,[r5,#0xe] | 200019e6:WRITE | VERIFIED_STATIC |
| [GLOB-21] | GLOB | instr | verified-run/evidence/listing.tsv | line 7731; addr 08006c5e | 08006bc4 | strb.w r8,[r5,#0x3] | 200019db:WRITE | VERIFIED_STATIC |
| [GLOB-22] | GLOB | instr | verified-run/evidence/listing.tsv | line 7732; addr 08006c62 | 08006bc4 | movs r0,#0x6 |  | VERIFIED_STATIC |
| [GLOB-23] | GLOB | instr | verified-run/evidence/listing.tsv | line 7733; addr 08006c64 | 08006bc4 | strb r0,[r5,#0x10] | 200019e8:WRITE | VERIFIED_STATIC |
| [GLOB-24] | GLOB | instr | verified-run/evidence/listing.tsv | line 7743; addr 08006c78 | 08006bc4 | strb r0,[r5,#0x15] | 200019ed:WRITE | VERIFIED_STATIC |
| [GLOB-25] | GLOB | instr | verified-run/evidence/listing.tsv | line 7745; addr 08006c7e | 08006bc4 | strb.w r8,[r5,#0x17] | 200019ef:WRITE | VERIFIED_STATIC |
| [GLOB-26] | GLOB | instr | verified-run/evidence/listing.tsv | line 7746; addr 08006c82 | 08006bc4 | movs r2,#0x18 |  | VERIFIED_STATIC |
| [GLOB-27] | GLOB | instr | verified-run/evidence/listing.tsv | line 7747; addr 08006c84 | 08006bc4 | ldr r1,[0x08006f74] | 08006f74:READ 200019d8:PARAM | VERIFIED_STATIC |
| [GLOB-28] | GLOB | instr | verified-run/evidence/listing.tsv | line 7748; addr 08006c86 | 08006bc4 | mov.w r0,#0x390 |  | VERIFIED_STATIC |
| [GLOB-29] | GLOB | instr | verified-run/evidence/listing.tsv | line 7749; addr 08006c8a | 08006bc4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GLOB-30] | GLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 53 |  | FUN_08006b48(0x390,DAT_08006f74,0x18); | factory/restore EEPROM 0x390 24 B write | VERIFIED_STATIC |
| [GLOB-31] | GLOB | instr | verified-run/evidence/listing.tsv | line 7930; addr 08006e76 | 08006bc4 | movs r2,#0x18 |  | VERIFIED_STATIC |
| [GLOB-32] | GLOB | instr | verified-run/evidence/listing.tsv | line 7931; addr 08006e78 | 08006bc4 | ldr r1,[0x08006f74] | 08006f74:READ 200019d8:PARAM | VERIFIED_STATIC |
| [GLOB-33] | GLOB | instr | verified-run/evidence/listing.tsv | line 7932; addr 08006e7a | 08006bc4 | mov.w r0,#0x390 |  | VERIFIED_STATIC |
| [GLOB-34] | GLOB | instr | verified-run/evidence/listing.tsv | line 7933; addr 08006e7e | 08006bc4 | bl 0x08006a10 | 08006a10:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GLOB-35] | GLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 117 |  | FUN_08006a10(0x390,DAT_08006f74,0x18); | restore 24-byte G0/G1/G2 read | VERIFIED_STATIC |
| [GLOB-36] | GLOB | instr | verified-run/evidence/listing.tsv | line 7939; addr 08006e90 | 08006bc4 | strb r6,[r5,#0x2] | 200019da:WRITE | VERIFIED_STATIC |
| [GLOB-37] | GLOB | instr | verified-run/evidence/listing.tsv | line 8026; addr 08006f6c | 08006bc4 | strb r6,[r5,#0x2] | 200019da:WRITE | VERIFIED_STATIC |
| [GLOB-38] | GLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 120 |  | puVar2[2] = 1; | G0[2] bit0 = 1 (PA15 branch) | VERIFIED_STATIC |
| [GLOB-39] | GLOB | instr | verified-run/evidence/listing.tsv | line 8019; addr 08006f5c | 08006bc4 | strb r6,[r5,#0xe] | 200019e6:WRITE | VERIFIED_STATIC |
| [GLOB-40] | GLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 146 |  | puVar2[0xe] = 1; | G1[6] = 1 after restore | VERIFIED_STATIC |
| [GLOB-41] | GLOB | instr | verified-run/evidence/listing.tsv | line 12964; addr 0800a58e | 0800a1a0 | strb.w r1,[r11,r0,lsl #0x0] | 200019d8:WRITE 200019d9:WRITE | VERIFIED_STATIC |
| [GLOB-42] | GLOB | instr | verified-run/evidence/listing.tsv | line 12970; addr 0800a59c | 0800a1a0 | ldr r1,[0x0800a5bc] | 0800a5bc:READ 200019d8:PARAM | VERIFIED_STATIC |
| [GLOB-43] | GLOB | instr | verified-run/evidence/listing.tsv | line 12971; addr 0800a59e | 0800a1a0 | mov.w r0,#0x390 |  | VERIFIED_STATIC |
| [GLOB-44] | GLOB | instr | verified-run/evidence/listing.tsv | line 12984; addr 0800a5fe | 0800a1a0 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GLOB-45] | GLOB | instr | verified-run/evidence/listing.tsv | line 13009; addr 0800a642 | 0800a1a0 | strb r1,[r2,#0x8] | 200019e0:WRITE 200019e1:WRITE | VERIFIED_STATIC |
| [GLOB-46] | GLOB | instr | verified-run/evidence/listing.tsv | line 13020; addr 0800a65a | 0800a1a0 | mov.w r0,#0x398 |  | VERIFIED_STATIC |
| [GLOB-47] | GLOB | instr | verified-run/evidence/listing.tsv | line 13021; addr 0800a65e | 0800a1a0 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GLOB-48] | GLOB | instr | verified-run/evidence/listing.tsv | line 13034; addr 0800a680 | 0800a1a0 | strb r1,[r2,#0x10] | 200019e8:WRITE 200019e9:WRITE | VERIFIED_STATIC |
| [GLOB-49] | GLOB | instr | verified-run/evidence/listing.tsv | line 13048; addr 0800a6a0 | 0800a1a0 | mov.w r0,#0x3a0 |  | VERIFIED_STATIC |
| [GLOB-50] | GLOB | instr | verified-run/evidence/listing.tsv | line 13049; addr 0800a6a4 | 0800a1a0 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GLOB-51] | GLOB | instr | verified-run/evidence/listing.tsv | line 10081; addr 08008588 | 0800802c | ldr r1,[0x080087ac] | 080087ac:READ | VERIFIED_STATIC |
| [GLOB-52] | GLOB | instr | verified-run/evidence/listing.tsv | line 10083; addr 0800858c | 0800802c | ldrb r2,[r1,r0] | 200019d8:READ 200019d9:READ | VERIFIED_STATIC |
| [GLOB-53] | GLOB | instr | verified-run/evidence/listing.tsv | line 10087; addr 08008594 | 0800802c | cmp r0,#0x8 |  | VERIFIED_STATIC |
| [GLOB-54] | GLOB | instr | verified-run/evidence/listing.tsv | line 10095; addr 080085a4 | 0800802c | ldrb r2,[r2,#0x8] | 200019e0:READ 200019e1:READ | VERIFIED_STATIC |
| [GLOB-55] | GLOB | instr | verified-run/evidence/listing.tsv | line 10107; addr 080085bc | 0800802c | ldrb r2,[r2,#0x10] | 200019e8:READ 200019e9:READ | VERIFIED_STATIC |
| [GLOB-56] | GLOB | instr | verified-run/evidence/listing.tsv | line 10125; addr 080085e0 | 0800802c | ldrb r0,[r0,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [GLOB-57] | GLOB | instr | verified-run/evidence/listing.tsv | line 13024; addr 0800a666 | 0800a1a0 | strb r0,[r1,#0x0] | 200001e4:WRITE | VERIFIED_STATIC |
| [GLOB-58] | GLOB | instr | verified-run/evidence/listing.tsv | line 13028; addr 0800a66e | 0800a1a0 | strb.w r9,[r0,#0x0] | 200001e6:WRITE | VERIFIED_STATIC |
| [BLOB-01] | BLOB | instr | verified-run/evidence/listing.tsv | line 7893; addr 08006e0a | 08006bc4 | ldr r1,[0x08006f74] | 08006f74:READ | VERIFIED_STATIC |
| [BLOB-02] | BLOB | instr | verified-run/evidence/listing.tsv | line 7894; addr 08006e0c | 08006bc4 | movs r2,#0x32 |  | VERIFIED_STATIC |
| [BLOB-03] | BLOB | instr | verified-run/evidence/listing.tsv | line 7895; addr 08006e0e | 08006bc4 | subs r1,#0x32 | 200019a6:PARAM | VERIFIED_STATIC |
| [BLOB-04] | BLOB | instr | verified-run/evidence/listing.tsv | line 7896; addr 08006e10 | 08006bc4 | movw r0,#0x355 |  | VERIFIED_STATIC |
| [BLOB-05] | BLOB | instr | verified-run/evidence/listing.tsv | line 7897; addr 08006e14 | 08006bc4 | bl 0x08006a10 | 08006a10:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [BLOB-06] | BLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 101 |  | FUN_08006a10(0x355,DAT_08006f74 + -0x32,0x32); | restore 50-byte blob read | VERIFIED_STATIC |
| [BLOB-07] | BLOB | instr | verified-run/evidence/listing.tsv | line 7868; addr 08006dcc | 08006bc4 | ldr r1,[0x08006f78] | 08006f78:READ | VERIFIED_STATIC |
| [BLOB-08] | BLOB | instr | verified-run/evidence/listing.tsv | line 7870; addr 08006dd0 | 08006bc4 | adds r1,#0x40 | 0800c55c:PARAM | VERIFIED_STATIC |
| [BLOB-09] | BLOB | instr | verified-run/evidence/listing.tsv | line 7871; addr 08006dd2 | 08006bc4 | movw r0,#0x355 |  | VERIFIED_STATIC |
| [BLOB-10] | BLOB | instr | verified-run/evidence/listing.tsv | line 7872; addr 08006dd6 | 08006bc4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [BLOB-11] | BLOB | decomp | verified-run/evidence/decompiled/08006bc4.c | line 92 |  | FUN_08006b48(0x355,DAT_08006f78 + 0x40,0x32); | factory 50-byte blob template write | VERIFIED_STATIC |
| [BLOB-12] | BLOB | bytes | verified-run/input/flash_64k.bin | offset 0xc55c; addr 0800c55c; len 50 |  | 0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000 | factory 50-byte blob template (all zero) | VERIFIED_STATIC |
| [BLOB-13] | BLOB | lit | verified-run/input/flash_64k.bin | offset 0x6f78; addr 08006f78 |  | u32 = 0x0800c51c | flash template base (+0x40 = 0x0800c55c) | VERIFIED_STATIC |
| [BLOB-14] | BLOB | lit | verified-run/input/flash_64k.bin | offset 0xaa8c; addr 0800aa8c |  | u32 = 0x200019a6 | 50-byte blob base pointer | VERIFIED_STATIC |
| [BLOB-15] | BLOB | lit | verified-run/input/flash_64k.bin | offset 0x87f8; addr 080087f8 |  | u32 = 0x200019a6 | 50-byte blob base pointer (A2 read) | VERIFIED_STATIC |
| [BLOB-16] | BLOB | lit | verified-run/input/flash_64k.bin | offset 0x7e70; addr 08007e70 |  | u32 = 0x200003f2 | received payload buffer | VERIFIED_STATIC |
| [BLOB-17] | BLOB | instr | verified-run/evidence/listing.tsv | line 12917; addr 0800a51a | 0800a1a0 | cmp r6,#0x40 |  | VERIFIED_STATIC |
| [BLOB-18] | BLOB | instr | verified-run/evidence/listing.tsv | line 12918; addr 0800a51c | 0800a1a0 | beq 0x0800a5fc | 0800a5fc:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-19] | BLOB | instr | verified-run/evidence/listing.tsv | line 12983; addr 0800a5fc | 0800a1a0 | b 0x0800a95e | 0800a95e:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-20] | BLOB | decomp | verified-run/evidence/decompiled/0800a1a0.c | line 477 |  | if (param_3 == 0x40) { | 50-byte blob write branch | VERIFIED_STATIC |
| [BLOB-21] | BLOB | instr | verified-run/evidence/listing.tsv | line 13318; addr 0800a95e | 0800a1a0 | movs r0,#0x0 |  | VERIFIED_STATIC |
| [BLOB-22] | BLOB | instr | verified-run/evidence/listing.tsv | line 13321; addr 0800a966 | 0800a1a0 | ldrb r2,[r2,#0xe] | 20000400:READ 20000401:READ | VERIFIED_STATIC |
| [BLOB-23] | BLOB | instr | verified-run/evidence/listing.tsv | line 13322; addr 0800a968 | 0800a1a0 | strb r2,[r1,r0] | 200019a6:WRITE 200019a7:WRITE | VERIFIED_STATIC |
| [BLOB-24] | BLOB | instr | verified-run/evidence/listing.tsv | line 13325; addr 0800a96e | 0800a1a0 | cmp r0,#0x32 |  | VERIFIED_STATIC |
| [BLOB-25] | BLOB | instr | verified-run/evidence/listing.tsv | line 13326; addr 0800a970 | 0800a1a0 | bcc 0x0800a962 | 0800a962:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-26] | BLOB | instr | verified-run/evidence/listing.tsv | line 13337; addr 0800a98a | 0800a1a0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [BLOB-27] | BLOB | instr | verified-run/evidence/listing.tsv | line 13335; addr 0800a986 | 0800a1a0 | movs r2,#0x1f |  | VERIFIED_STATIC |
| [BLOB-28] | BLOB | instr | verified-run/evidence/listing.tsv | line 13336; addr 0800a988 | 0800a1a0 | movs r0,#0x4 |  | VERIFIED_STATIC |
| [BLOB-29] | BLOB | instr | verified-run/evidence/listing.tsv | line 13349; addr 0800a9a8 | 0800a1a0 | cmp r4,#0x6 |  | VERIFIED_STATIC |
| [BLOB-30] | BLOB | instr | verified-run/evidence/listing.tsv | line 13341; addr 0800a996 | 0800a1a0 | strb.w r8,[r0,#0x0] | 200001e4:WRITE | VERIFIED_STATIC |
| [BLOB-31] | BLOB | instr | verified-run/evidence/listing.tsv | line 13343; addr 0800a99c | 0800a1a0 | strb r4,[r0,#0x0] | 200001e5:WRITE | VERIFIED_STATIC |
| [BLOB-32] | BLOB | instr | verified-run/evidence/listing.tsv | line 13346; addr 0800a9a2 | 0800a1a0 | strb r0,[r1,#0x0] | 200001e6:WRITE | VERIFIED_STATIC |
| [BLOB-33] | BLOB | instr | verified-run/evidence/listing.tsv | line 13351; addr 0800a9ac | 0800a1a0 | movs r2,#0x32 |  | VERIFIED_STATIC |
| [BLOB-34] | BLOB | instr | verified-run/evidence/listing.tsv | line 13352; addr 0800a9ae | 0800a1a0 | ldr r1,[0x0800aa8c] | 0800aa8c:READ 200019a6:PARAM | VERIFIED_STATIC |
| [BLOB-35] | BLOB | instr | verified-run/evidence/listing.tsv | line 13353; addr 0800a9b0 | 0800a1a0 | movw r0,#0x355 |  | VERIFIED_STATIC |
| [BLOB-36] | BLOB | instr | verified-run/evidence/listing.tsv | line 13354; addr 0800a9b4 | 0800a1a0 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [BLOB-37] | BLOB | decomp | verified-run/evidence/decompiled/0800a1a0.c | line 506 |  | FUN_08006b48(0x355,DAT_0800aa8c,0x32); | blob EEPROM flush 0x355 | VERIFIED_STATIC |
| [BLOB-38] | BLOB | instr | verified-run/evidence/listing.tsv | line 10043; addr 0800852c | 0800802c | cmp r4,#0x40 |  | VERIFIED_STATIC |
| [BLOB-39] | BLOB | instr | verified-run/evidence/listing.tsv | line 10044; addr 0800852e | 0800802c | bne 0x0800853a | 0800853a:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-40] | BLOB | instr | verified-run/evidence/listing.tsv | line 10045; addr 08008530 | 0800802c | b 0x08008774 | 08008774:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-41] | BLOB | decomp | verified-run/evidence/decompiled/0800802c.c | line 487 |  | if (param_3 == 0x40) { | A2 09/40 read branch | VERIFIED_STATIC |
| [BLOB-42] | BLOB | instr | verified-run/evidence/listing.tsv | line 10304; addr 08008774 | 0800802c | movs r0,#0x0 |  | VERIFIED_STATIC |
| [BLOB-43] | BLOB | instr | verified-run/evidence/listing.tsv | line 10305; addr 08008776 | 0800802c | ldr r1,[0x080087f8] | 080087f8:READ | VERIFIED_STATIC |
| [BLOB-44] | BLOB | instr | verified-run/evidence/listing.tsv | line 10307; addr 0800877a | 0800802c | ldrb r2,[r1,r0] | 200019a6:READ 200019a7:READ | VERIFIED_STATIC |
| [BLOB-45] | BLOB | instr | verified-run/evidence/listing.tsv | line 10311; addr 08008782 | 0800802c | cmp r0,#0x32 |  | VERIFIED_STATIC |
| [BLOB-46] | BLOB | instr | verified-run/evidence/listing.tsv | line 10312; addr 08008784 | 0800802c | bcc 0x08008778 | 08008778:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-47] | BLOB | instr | verified-run/evidence/listing.tsv | line 10313; addr 08008786 | 0800802c | strh r0,[r5,#0xc] | 2000059e:WRITE | VERIFIED_STATIC |
| [BLOB-48] | BLOB | instr | verified-run/evidence/listing.tsv | line 10314; addr 08008788 | 0800802c | b 0x0800853e | 0800853e:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-49] | BLOB | instr | verified-run/evidence/listing.tsv | line 12908; addr 0800a506 | 0800a1a0 | cmp r6,#0x36 |  | VERIFIED_STATIC |
| [BLOB-50] | BLOB | instr | verified-run/evidence/listing.tsv | line 12910; addr 0800a50a | 0800a1a0 | b 0x0800a936 | 0800a936:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [BLOB-51] | BLOB | instr | verified-run/evidence/listing.tsv | line 13305; addr 0800a936 | 0800a1a0 | ldr r0,[0x0800aa84] | 0800aa84:READ | VERIFIED_STATIC |
| [BLOB-52] | BLOB | instr | verified-run/evidence/listing.tsv | line 13307; addr 0800a93a | 0800a1a0 | str.w r9,[r0,#0x0] | 20000018:WRITE | VERIFIED_STATIC |
| [BLOB-53] | BLOB | instr | verified-run/evidence/listing.tsv | line 13317; addr 0800a95a | 0800a1a0 | bl 0x08007a58 | 08007a58:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [DISP-01] | DISP | instr | verified-run/evidence/listing.tsv | line 15501; addr 0800c21c | 0800c1ec | bl 0x080097a4 | 080097a4:UNCONDITIONAL_CALL 200001ba:PARAM 20000035:PARAM | VERIFIED_STATIC |
| [DISP-02] | DISP | instr | verified-run/evidence/listing.tsv | line 11651; addr 080097aa | 080097a4 | ldrb r1,[r0,#0x4] | 20000162:READ | VERIFIED_STATIC |
| [DISP-03] | DISP | instr | verified-run/evidence/listing.tsv | line 11686; addr 08009800 | 080097a4 | ldrb r4,[r5,#0x4] | 200003f6:READ | VERIFIED_STATIC |
| [DISP-04] | DISP | instr | verified-run/evidence/listing.tsv | line 11688; addr 08009804 | 080097a4 | beq 0x08009816 | 08009816:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-05] | DISP | instr | verified-run/evidence/listing.tsv | line 11690; addr 08009808 | 080097a4 | bne 0x08009812 | 08009812:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-06] | DISP | instr | verified-run/evidence/listing.tsv | line 11697; addr 0800981c | 080097a4 | bl 0x0800a1a0 | 0800a1a0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [DISP-07] | DISP | instr | verified-run/evidence/listing.tsv | line 11693; addr 0800980e | 080097a4 | bl 0x0800802c | 0800802c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [DISP-08] | DISP | instr | verified-run/evidence/listing.tsv | line 12557; addr 0800a1ae | 0800a1a0 | cmp r0,#0x6 |  | VERIFIED_STATIC |
| [DISP-09] | DISP | instr | verified-run/evidence/listing.tsv | line 12572; addr 0800a1da | 0800a1a0 | cmp.w r12,#0x9 |  | VERIFIED_STATIC |
| [DISP-10] | DISP | instr | verified-run/evidence/listing.tsv | line 12573; addr 0800a1de | 0800a1a0 | bne 0x0800a252 | 0800a252:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-11] | DISP | instr | verified-run/evidence/listing.tsv | line 12591; addr 0800a204 | 0800a1a0 | cmp r6,#0x2 |  | VERIFIED_STATIC |
| [DISP-12] | DISP | instr | verified-run/evidence/listing.tsv | line 12592; addr 0800a206 | 0800a1a0 | bne 0x0800a2de | 0800a2de:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-13] | DISP | instr | verified-run/evidence/listing.tsv | line 12593; addr 0800a208 | 0800a1a0 | b 0x0800a57a | 0800a57a:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-14] | DISP | instr | verified-run/evidence/listing.tsv | line 12869; addr 0800a4b8 | 0800a1a0 | cmp r6,#0x5 |  | VERIFIED_STATIC |
| [DISP-15] | DISP | instr | verified-run/evidence/listing.tsv | line 12870; addr 0800a4ba | 0800a1a0 | beq 0x0800a5a4 | 0800a5a4:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-16] | DISP | instr | verified-run/evidence/listing.tsv | line 12871; addr 0800a4bc | 0800a1a0 | cmp r6,#0x6 |  | VERIFIED_STATIC |
| [DISP-17] | DISP | instr | verified-run/evidence/listing.tsv | line 12872; addr 0800a4be | 0800a1a0 | beq 0x0800a5a6 | 0800a5a6:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-18] | DISP | instr | verified-run/evidence/listing.tsv | line 12973; addr 0800a5a4 | 0800a1a0 | b 0x0800a636 | 0800a636:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-19] | DISP | instr | verified-run/evidence/listing.tsv | line 12974; addr 0800a5a6 | 0800a1a0 | b 0x0800a674 | 0800a674:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-20] | DISP | decomp | verified-run/evidence/decompiled/0800a1a0.c | line 343 |  | else if (param_3 == 2) { | G0 write branch | VERIFIED_STATIC |
| [DISP-21] | DISP | decomp | verified-run/evidence/decompiled/0800a1a0.c | line 363 |  | if (param_3 == 5) { | G1 write branch | VERIFIED_STATIC |
| [DISP-22] | DISP | decomp | verified-run/evidence/decompiled/0800a1a0.c | line 376 |  | if (param_3 == 6) { | G2 write branch | VERIFIED_STATIC |
| [DISP-23] | DISP | instr | verified-run/evidence/listing.tsv | line 9581; addr 08008056 | 0800802c | cmp r1,#0x9 |  | VERIFIED_STATIC |
| [DISP-24] | DISP | instr | verified-run/evidence/listing.tsv | line 9582; addr 08008058 | 0800802c | bne 0x08008150 | 08008150:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-25] | DISP | decomp | verified-run/evidence/decompiled/0800802c.c | line 284 |  | if (param_2 != 9) { | group-9 gate | VERIFIED_STATIC |
| [DISP-26] | DISP | instr | verified-run/evidence/listing.tsv | line 9589; addr 08008068 | 0800802c | tbb [pc,r4] | 08008266:COMPUTED_JUMP 08008264:COMPUTED_JUMP 08008262:COMPUTED_JUMP 08008260:COMPUTED_JUMP 0800825e:COMPUTED_JUMP 0800825c:COMPUTED_JUMP 0800825a:COMPUTED_JUMP 08008156:COMPUTED_JUMP 08008258:COMPUTED_JUMP 08008256:COMPUTED_JUMP 08008254:COMPUTED_JUMP 08008252:COMPUTED_JUMP 08008250:COMPUTED_JUMP 0800806c:DATA | VERIFIED_STATIC |
| [DISP-27] | DISP | instr | verified-run/evidence/listing.tsv | line 9779; addr 0800825a | 0800802c | b 0x080085b4 | 080085b4:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-28] | DISP | instr | verified-run/evidence/listing.tsv | line 9780; addr 0800825c | 0800802c | b 0x0800859c | 0800859c:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-29] | DISP | instr | verified-run/evidence/listing.tsv | line 9783; addr 08008262 | 0800802c | b 0x08008586 | 08008586:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-30] | DISP | instr | verified-run/evidence/listing.tsv | line 10030; addr 08008508 | 0800802c | cmp r4,#0x27 |  | VERIFIED_STATIC |
| [DISP-31] | DISP | instr | verified-run/evidence/listing.tsv | line 10032; addr 0800850c | 0800802c | bgt 0x08008520 | 08008520:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [DISP-32] | DISP | instr | verified-run/evidence/listing.tsv | line 10037; addr 08008520 | 0800802c | ldr r6,[0x080087a4] | 080087a4:READ | VERIFIED_STATIC |
| [DISP-33] | DISP | instr | verified-run/evidence/listing.tsv | line 10051; addr 0800853e | 0800802c | strb.w r11,[r5,#0x4] | 20000596:WRITE | VERIFIED_STATIC |
| [DISP-34] | DISP | instr | verified-run/evidence/listing.tsv | line 10053; addr 08008546 | 0800802c | b.w 0x0800982c | 0800982c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-01] | SER | instr | verified-run/evidence/listing.tsv | line 11790; addr 080098fc | 080098ec | cmp r4,#0x1 |  | VERIFIED_STATIC |
| [SER-02] | SER | instr | verified-run/evidence/listing.tsv | line 11791; addr 080098fe | 080098ec | beq 0x080099ec | 080099ec:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [SER-03] | SER | instr | verified-run/evidence/listing.tsv | line 11798; addr 0800990c | 080098ec | strb r0,[r1,#0x0] | 200001d9:WRITE | VERIFIED_STATIC |
| [SER-04] | SER | lit | verified-run/input/flash_64k.bin | offset 0x99f0; addr 080099f0 |  | u32 = 0x200001d9 | aux flag byte (serializer clears) | VERIFIED_STATIC |
| [SER-05] | SER | instr | verified-run/evidence/listing.tsv | line 11831; addr 0800996c | 080098ec | ldr.w r10,[0x080099f8] | 080099f8:READ | VERIFIED_STATIC |
| [SER-06] | SER | instr | verified-run/evidence/listing.tsv | line 11840; addr 08009980 | 080098ec | cmp r4,#0x9 |  | VERIFIED_STATIC |
| [SER-07] | SER | instr | verified-run/evidence/listing.tsv | line 11841; addr 08009982 | 080098ec | beq 0x0800999c | 0800999c:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [SER-08] | SER | instr | verified-run/evidence/listing.tsv | line 11850; addr 0800999c | 080098ec | add.w r0,r10,r6, lsl #0x3 |  | VERIFIED_STATIC |
| [SER-09] | SER | instr | verified-run/evidence/listing.tsv | line 11851; addr 080099a0 | 080098ec | ldrb r7,[r0,r5] | 200019d8:DATA | VERIFIED_STATIC |
| [SER-10] | SER | instr | verified-run/evidence/listing.tsv | line 11852; addr 080099a2 | 080098ec | cmp r6,#0x1 |  | VERIFIED_STATIC |
| [SER-11] | SER | instr | verified-run/evidence/listing.tsv | line 11854; addr 080099a6 | 080098ec | ldrb.w r0,[r10,#0xe] | 200019e6:READ | VERIFIED_STATIC |
| [SER-12] | SER | instr | verified-run/evidence/listing.tsv | line 11856; addr 080099ac | 080098ec | cbnz r5,0x080099b0 | 080099b0:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [SER-13] | SER | instr | verified-run/evidence/listing.tsv | line 11857; addr 080099ae | 080098ec | movs r7,#0x0 |  | VERIFIED_STATIC |
| [SER-14] | SER | instr | verified-run/evidence/listing.tsv | line 11858; addr 080099b0 | 080098ec | cbnz r6,0x080099ba | 080099ba:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [SER-15] | SER | instr | verified-run/evidence/listing.tsv | line 11860; addr 080099b4 | 080098ec | ldrb.w r0,[r10,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [SER-16] | SER | instr | verified-run/evidence/listing.tsv | line 11861; addr 080099b8 | 080098ec | strb r0,[r1,#0x0] | 200001d7:WRITE | VERIFIED_STATIC |
| [SER-17] | SER | decomp | verified-run/evidence/decompiled/080098ec.c | line 34 |  | else if (((param_1 != 1) && (param_1 != 2)) && ((param_1 != 3 && (param_1 == 9)))) { | group 9 serve branch | VERIFIED_STATIC |
| [SER-18] | SER | decomp | verified-run/evidence/decompiled/080098ec.c | line 36 |  | if (((param_3 == 1) && (puVar2[0xe] == '\0')) && (uVar3 == 0)) { | G1[6] gate forces byte0=0 | VERIFIED_STATIC |
| [SER-19] | SER | decomp | verified-run/evidence/decompiled/080098ec.c | line 17 |  | FUN_08009a4c(0xee); | frame prefix 5A 5A 5A EE | VERIFIED_STATIC |
| [SER-20] | SER | decomp | verified-run/evidence/decompiled/080098ec.c | line 18 |  | FUN_08009a4c(0x51); | frame byte 0x51 | VERIFIED_STATIC |
| [SER-21] | SER | decomp | verified-run/evidence/decompiled/080098ec.c | line 26 |  | FUN_08009a4c(8); | 8 payload bytes | VERIFIED_STATIC |
| [SER-22] | SER | instr | verified-run/evidence/listing.tsv | line 12998; addr 0800a624 | 0800a1a0 | movs r2,#0x0 |  | VERIFIED_STATIC |
| [SER-23] | SER | instr | verified-run/evidence/listing.tsv | line 12999; addr 0800a626 | 0800a1a0 | mov r1,r2 |  | VERIFIED_STATIC |
| [SER-24] | SER | instr | verified-run/evidence/listing.tsv | line 13000; addr 0800a628 | 0800a1a0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [SER-25] | SER | instr | verified-run/evidence/listing.tsv | line 13001; addr 0800a62a | 0800a1a0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-26] | SER | instr | verified-run/evidence/listing.tsv | line 13014; addr 0800a64c | 0800a1a0 | movs r2,#0x1 |  | VERIFIED_STATIC |
| [SER-27] | SER | instr | verified-run/evidence/listing.tsv | line 13015; addr 0800a64e | 0800a1a0 | movs r1,#0x0 |  | VERIFIED_STATIC |
| [SER-28] | SER | instr | verified-run/evidence/listing.tsv | line 13016; addr 0800a650 | 0800a1a0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [SER-29] | SER | instr | verified-run/evidence/listing.tsv | line 13017; addr 0800a652 | 0800a1a0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-30] | SER | instr | verified-run/evidence/listing.tsv | line 13041; addr 0800a690 | 0800a1a0 | movs r2,#0x2 |  | VERIFIED_STATIC |
| [SER-31] | SER | instr | verified-run/evidence/listing.tsv | line 13042; addr 0800a692 | 0800a1a0 | movs r1,#0x0 |  | VERIFIED_STATIC |
| [SER-32] | SER | instr | verified-run/evidence/listing.tsv | line 13043; addr 0800a694 | 0800a1a0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [SER-33] | SER | instr | verified-run/evidence/listing.tsv | line 13044; addr 0800a696 | 0800a1a0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-34] | SER | lit | verified-run/input/flash_64k.bin | offset 0x9a00; addr 08009a00 |  | u32 = 0x200001d7 | G0[0] shadow byte | VERIFIED_STATIC |
| [SER-35] | SER | instr | verified-run/evidence/listing.tsv | line 12061; addr 08009c30 | 08009c30 | push {r4,r5,r6,lr} |  | VERIFIED_STATIC |
| [SER-36] | SER | instr | verified-run/evidence/listing.tsv | line 12065; addr 08009c3a | 08009c30 | bl 0x08009d2a | 08009d2a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-37] | SER | instr | verified-run/evidence/listing.tsv | line 12069; addr 08009c44 | 08009c30 | bl 0x08009e5c | 08009e5c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [SER-38] | SER | lit | verified-run/input/flash_64k.bin | offset 0x9cc8; addr 08009cc8 |  | u32 = 0x40004400 | USART2 base | VERIFIED_STATIC |
| [SER-39] | SER | instr | verified-run/evidence/listing.tsv | line 12081; addr 08009c5e | 08009c30 | strb r2,[r3,#0x8] | 200007ea:DATA | VERIFIED_STATIC |
| [SER-40] | SER | instr | verified-run/evidence/listing.tsv | line 12085; addr 08009c66 | 08009c30 | cmp r0,#0x11 |  | VERIFIED_STATIC |
| [SER-41] | SER | instr | verified-run/evidence/listing.tsv | line 12087; addr 08009c6a | 08009c30 | ldrb.w r0,[r1,#0x16]! | 200007f8:READ | VERIFIED_STATIC |
| [SER-42] | SER | instr | verified-run/evidence/listing.tsv | line 12093; addr 08009c78 | 08009c30 | ldrb r1,[r4,#0x6] | 200001c2:READ | VERIFIED_STATIC |
| [SER-43] | SER | instr | verified-run/evidence/listing.tsv | line 12096; addr 08009c7e | 08009c30 | strb r0,[r4,#0x6] | 200001c2:WRITE | VERIFIED_STATIC |
| [SER-44] | SER | instr | verified-run/evidence/listing.tsv | line 12098; addr 08009c82 | 08009c30 | tst r0,#0x30 |  | VERIFIED_STATIC |
| [SER-45] | SER | instr | verified-run/evidence/listing.tsv | line 12101; addr 08009c8a | 08009c30 | ldrb r1,[r0,#0x2] | 200019da:READ | VERIFIED_STATIC |
| [SER-46] | SER | instr | verified-run/evidence/listing.tsv | line 12102; addr 08009c8c | 08009c30 | orr r1,r1,#0x2 |  | VERIFIED_STATIC |
| [SER-47] | SER | instr | verified-run/evidence/listing.tsv | line 12103; addr 08009c90 | 08009c30 | strb r1,[r0,#0x2] | 200019da:WRITE | VERIFIED_STATIC |
| [SER-48] | SER | instr | verified-run/evidence/listing.tsv | line 12105; addr 08009c94 | 08009c30 | ldrb r1,[r0,#0x2] | 200019da:READ | VERIFIED_STATIC |
| [SER-49] | SER | instr | verified-run/evidence/listing.tsv | line 12106; addr 08009c96 | 08009c30 | bic r1,r1,#0x2 |  | VERIFIED_STATIC |
| [SER-50] | SER | instr | verified-run/evidence/listing.tsv | line 12107; addr 08009c9a | 08009c30 | strb r1,[r0,#0x2] | 200019da:WRITE | VERIFIED_STATIC |
| [SER-51] | SER | decomp | verified-run/evidence/decompiled/08009c30.c | line 35 |  | if ((bVar1 & 0x30) == 0) { | peer status bits 0x30 | VERIFIED_STATIC |
| [SER-52] | SER | decomp | verified-run/evidence/decompiled/08009c30.c | line 36 |  | *(byte *)(DAT_08009cd4 + 2) = *(byte *)(DAT_08009cd4 + 2) & 0xfd; | G0[2] bit1 clear | VERIFIED_STATIC |
| [SER-53] | SER | decomp | verified-run/evidence/decompiled/08009c30.c | line 39 |  | *(byte *)(DAT_08009cd4 + 2) = *(byte *)(DAT_08009cd4 + 2) \| 2; | G0[2] bit1 set | VERIFIED_STATIC |
| [U1-01] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x5000; addr 08005000 |  | u32 = 0x20001e10 | initial MSP (vector word 0) | VERIFIED_STATIC |
| [U1-02] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x5004; addr 08005004 |  | u32 = 0x08005101 | reset vector (word 1) | VERIFIED_STATIC |
| [U1-03] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x50d4; addr 080050d4 |  | u32 = 0x08009c05 | vector index 53 = IRQ37 USART1 -> 0x08009c04 | VERIFIED_STATIC |
| [U1-04] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x50d8; addr 080050d8 |  | u32 = 0x08009c31 | vector index 54 = IRQ38 USART2 -> 0x08009c30 | VERIFIED_STATIC |
| [U1-05] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x50dc; addr 080050dc |  | u32 = 0x08009cd9 | vector index 55 = IRQ39 USART3 -> 0x08009cd8 | VERIFIED_STATIC |
| [U1-06] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x9c2c; addr 08009c2c |  | u32 = 0x40013800 | USART1 base | VERIFIED_STATIC |
| [U1-07] | U1 | instr | verified-run/evidence/listing.tsv | line 12047; addr 08009c04 | 08009c04 | push {r4,lr} |  | VERIFIED_STATIC |
| [U1-08] | U1 | decomp | verified-run/evidence/decompiled/08009c04.c | line 2 |  | void app_vector_53(void) | Ghidra name for 0x08009c04 | VERIFIED_STATIC |
| [U1-09] | U1 | instr | verified-run/evidence/listing.tsv | line 12048; addr 08009c06 | 08009c04 | ldr r4,[0x08009c2c] | 08009c2c:READ | VERIFIED_STATIC |
| [U1-10] | U1 | instr | verified-run/evidence/listing.tsv | line 12051; addr 08009c0e | 08009c04 | bl 0x08009d2a | 08009d2a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-11] | U1 | decomp | verified-run/evidence/decompiled/08009c04.c | line 10 |  | iVar3 = FUN_08009d2a(DAT_08009c2c,0x525); | status check on USART1 | VERIFIED_STATIC |
| [U1-12] | U1 | decomp | verified-run/evidence/decompiled/08009d2a.c | line 2 |  | undefined4 FUN_08009d2a(ushort *param_1,uint param_2) | peripheral status-bit probe | VERIFIED_STATIC |
| [U1-13] | U1 | instr | verified-run/evidence/listing.tsv | line 12052; addr 08009c12 | 08009c04 | cmp r0,#0x0 |  | VERIFIED_STATIC |
| [U1-14] | U1 | instr | verified-run/evidence/listing.tsv | line 12053; addr 08009c14 | 08009c04 | beq 0x08009c28 | 08009c28:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U1-15] | U1 | instr | verified-run/evidence/listing.tsv | line 12055; addr 08009c18 | 08009c04 | bl 0x08009e5c | 08009e5c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-16] | U1 | decomp | verified-run/evidence/decompiled/08009e5c.c | line 5 |  | return *(ushort *)(param_1 + 4) & 0x1ff; | USART DR read, 9 bits | VERIFIED_STATIC |
| [U1-17] | U1 | instr | verified-run/evidence/listing.tsv | line 12056; addr 08009c1c | 08009c04 | uxtb r0,r0 |  | VERIFIED_STATIC |
| [U1-18] | U1 | instr | verified-run/evidence/listing.tsv | line 12058; addr 08009c22 | 08009c04 | movs r1,#0x2 |  | VERIFIED_STATIC |
| [U1-19] | U1 | instr | verified-run/evidence/listing.tsv | line 12059; addr 08009c24 | 08009c04 | b.w 0x08007d78 | 08007d78:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-20] | U1 | decomp | verified-run/evidence/decompiled/08009c04.c | line 13 |  | FUN_08007d78(uVar2,2); | byte handed to collector with tag 2 | VERIFIED_STATIC |
| [U1-21] | U1 | instr | verified-run/evidence/listing.tsv | line 9317; addr 08007d78 | 08007d78 | push {r4,r5,r6,r7,lr} |  | VERIFIED_STATIC |
| [U1-22] | U1 | instr | verified-run/evidence/listing.tsv | line 9322; addr 08007d82 | 08007d78 | ldrb r3,[r2,#0x12] | 20000170:READ | VERIFIED_STATIC |
| [U1-23] | U1 | instr | verified-run/evidence/listing.tsv | line 9323; addr 08007d84 | 08007d78 | cmp r3,r1 |  | VERIFIED_STATIC |
| [U1-24] | U1 | instr | verified-run/evidence/listing.tsv | line 9338; addr 08007da8 | 08007d78 | ldr r4,[0x08007e6c] | 08007e6c:READ | VERIFIED_STATIC |
| [U1-25] | U1 | instr | verified-run/evidence/listing.tsv | line 9340; addr 08007dac | 08007d78 | strb r0,[r4,r1] | 200007d2:DATA | VERIFIED_STATIC |
| [U1-26] | U1 | instr | verified-run/evidence/listing.tsv | line 9344; addr 08007db4 | 08007d78 | cmp r1,#0x7 |  | VERIFIED_STATIC |
| [U1-27] | U1 | instr | verified-run/evidence/listing.tsv | line 9348; addr 08007dbc | 08007d78 | cmp r0,#0xa5 |  | VERIFIED_STATIC |
| [U1-28] | U1 | instr | verified-run/evidence/listing.tsv | line 9350; addr 08007dc0 | 08007d78 | strb r6,[r2,#0x11] | 2000016f:WRITE | VERIFIED_STATIC |
| [U1-29] | U1 | instr | verified-run/evidence/listing.tsv | line 9355; addr 08007dca | 08007d78 | cmp r0,#0x77 |  | VERIFIED_STATIC |
| [U1-30] | U1 | instr | verified-run/evidence/listing.tsv | line 9359; addr 08007dd2 | 08007d78 | cmp r0,#0x55 |  | VERIFIED_STATIC |
| [U1-31] | U1 | instr | verified-run/evidence/listing.tsv | line 9362; addr 08007dd8 | 08007d78 | cmp r0,#0xee |  | VERIFIED_STATIC |
| [U1-32] | U1 | instr | verified-run/evidence/listing.tsv | line 9373; addr 08007dee | 08007d78 | cmp r1,#0x3 |  | VERIFIED_STATIC |
| [U1-33] | U1 | instr | verified-run/evidence/listing.tsv | line 9375; addr 08007df2 | 08007d78 | cmp r0,#0xdd |  | VERIFIED_STATIC |
| [U1-34] | U1 | instr | verified-run/evidence/listing.tsv | line 9381; addr 08007dfe | 08007d78 | cmp r4,#0x3 |  | VERIFIED_STATIC |
| [U1-35] | U1 | decomp | verified-run/evidence/decompiled/08007d78.c | line 20 |  | if (param_1 == 0x77) { | 77 77 77 EE payload branch | VERIFIED_STATIC |
| [U1-36] | U1 | decomp | verified-run/evidence/decompiled/08007d78.c | line 24 |  | else if (param_1 == 0x55) { | 55 55 55 DD header branch | VERIFIED_STATIC |
| [U1-37] | U1 | decomp | verified-run/evidence/decompiled/08007d78.c | line 62 |  | if (param_1 != 0xa5) { | frame must end 0xA5 | VERIFIED_STATIC |
| [U1-38] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x7e6c; addr 08007e6c |  | u32 = 0x200007d2 | collected request frame buffer | VERIFIED_STATIC |
| [U1-39] | U1 | lit | verified-run/input/flash_64k.bin | offset 0x7e68; addr 08007e68 |  | u32 = 0x2000015e | collector context block | VERIFIED_STATIC |
| [U1-40] | U1 | lit | verified-run/input/flash_64k.bin | offset 0xab50; addr 0800ab50 |  | u32 = 0x2000015e | panel parser context block | VERIFIED_STATIC |
| [U1-41] | U1 | instr | verified-run/evidence/listing.tsv | line 15502; addr 0800c220 | 0800c1ec | bl 0x0800aaa4 | 0800aaa4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-42] | U1 | instr | verified-run/evidence/listing.tsv | line 13392; addr 0800aaa4 | 0800aaa4 | push {r4,lr} |  | VERIFIED_STATIC |
| [U1-43] | U1 | instr | verified-run/evidence/listing.tsv | line 13393; addr 0800aaa6 | 0800aaa4 | ldr r0,[0x0800ab50] | 0800ab50:READ 2000015e:DATA | VERIFIED_STATIC |
| [U1-44] | U1 | instr | verified-run/evidence/listing.tsv | line 13394; addr 0800aaa8 | 0800aaa4 | ldrb r1,[r0,#0x11] | 2000016f:READ | VERIFIED_STATIC |
| [U1-45] | U1 | instr | verified-run/evidence/listing.tsv | line 13395; addr 0800aaaa | 0800aaa4 | cmp r1,#0x1 |  | VERIFIED_STATIC |
| [U1-46] | U1 | instr | verified-run/evidence/listing.tsv | line 13396; addr 0800aaac | 0800aaa4 | bne 0x0800ab4c | 0800ab4c:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U1-47] | U1 | instr | verified-run/evidence/listing.tsv | line 13412; addr 0800aacc | 0800aaa4 | cmp r4,#0xa1 |  | VERIFIED_STATIC |
| [U1-48] | U1 | instr | verified-run/evidence/listing.tsv | line 13414; addr 0800aad0 | 0800aaa4 | cmp r4,#0xa2 |  | VERIFIED_STATIC |
| [U1-49] | U1 | instr | verified-run/evidence/listing.tsv | line 13679; addr 0800ae0a | 0800aaa4 | tbb [pc,r0] | 0800ae38:COMPUTED_JUMP 0800ae6c:COMPUTED_JUMP 0800af1c:COMPUTED_JUMP 0800af84:COMPUTED_JUMP 0800b002:COMPUTED_JUMP 0800b008:COMPUTED_JUMP 0800b006:COMPUTED_JUMP 0800b004:COMPUTED_JUMP 0800ae0e:DATA | VERIFIED_STATIC |
| [U1-50] | U1 | instr | verified-run/evidence/listing.tsv | line 14001; addr 0800b1cc | 0800aaa4 | tbb [pc,r12] | 0800b2c8:COMPUTED_JUMP 0800b1f4:COMPUTED_JUMP 0800b24c:COMPUTED_JUMP 0800b2b8:COMPUTED_JUMP 0800b334:COMPUTED_JUMP 0800b3cc:COMPUTED_JUMP 0800b3ca:COMPUTED_JUMP 0800b3c8:COMPUTED_JUMP 0800b3c6:COMPUTED_JUMP 0800b3c4:COMPUTED_JUMP 0800b3c2:COMPUTED_JUMP 0800b3c0:COMPUTED_JUMP 0800b3be:COMPUTED_JUMP 0800b3bc:COMPUTED_JUMP 0800b3ba:COMPUTED_JUMP 0800b3b8:COMPUTED_JUMP 0800b3b6:COMPUTED_JUMP 0800b3b4:COMPUTED_JUMP 0800b3b2:COMPUTED_JUMP 0800b3b0:COMPUTED_JUMP 0800b3ae:COMPUTED_JUMP 0800b3ac:COMPUTED_JUMP 0800b3aa:COMPUTED_JUMP 0800b3a8:COMPUTED_JUMP 0800b3a6:COMPUTED_JUMP 0800b3a4:COMPUTED_JUMP 0800b3a2:COMPUTED_JUMP 0800b3a0:COMPUTED_JUMP 0800b39e:COMPUTED_JUMP 0800b39c:COMPUTED_JUMP 0800b39a:COMPUTED_JUMP 0800b398:COMPUTED_JUMP 0800b396:COMPUTED_JUMP 0800b394:COMPUTED_JUMP 0800b392:COMPUTED_JUMP 0800b390:COMPUTED_JUMP 0800b1d0:DATA | VERIFIED_STATIC |
| [U1-51] | U1 | instr | verified-run/evidence/listing.tsv | line 13985; addr 0800b19e | 0800aaa4 | ldrb.w r12,[r4,#0x1] | 200007d3:READ | VERIFIED_STATIC |
| [U1-52] | U1 | instr | verified-run/evidence/listing.tsv | line 13997; addr 0800b1c0 | 0800aaa4 | ldrb r0,[r0,#0x3] | 200007d5:READ | VERIFIED_STATIC |
| [U1-53] | U1 | instr | verified-run/evidence/listing.tsv | line 13999; addr 0800b1c6 | 0800aaa4 | cmp.w r12,#0x24 |  | VERIFIED_STATIC |
| [U1-54] | U1 | instr | verified-run/evidence/listing.tsv | line 14000; addr 0800b1ca | 0800aaa4 | bcs 0x0800b2c8 | 0800b2c8:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U1-55] | U1 | instr | verified-run/evidence/listing.tsv | line 14031; addr 0800b24c | 0800aaa4 | strb r0,[r5,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [U1-56] | U1 | instr | verified-run/evidence/listing.tsv | line 14033; addr 0800b250 | 0800aaa4 | strb r0,[r1,#0x0] | 20000002:WRITE | VERIFIED_STATIC |
| [U1-57] | U1 | instr | verified-run/evidence/listing.tsv | line 14037; addr 0800b25a | 0800aaa4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-58] | U1 | instr | verified-run/evidence/listing.tsv | line 14039; addr 0800b260 | 0800aaa4 | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-59] | U1 | instr | verified-run/evidence/listing.tsv | line 14366; addr 0800b636 | 0800aaa4 | cmp r2,#0x1 |  | VERIFIED_STATIC |
| [U1-60] | U1 | instr | verified-run/evidence/listing.tsv | line 14367; addr 0800b638 | 0800aaa4 | bls 0x0800b63e | 0800b63e:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U1-61] | U1 | instr | verified-run/evidence/listing.tsv | line 14368; addr 0800b63a | 0800aaa4 | subs r2,r2,#0x1 |  | VERIFIED_STATIC |
| [U1-62] | U1 | instr | verified-run/evidence/listing.tsv | line 14369; addr 0800b63c | 0800aaa4 | strb r2,[r5,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [U1-63] | U1 | instr | verified-run/evidence/listing.tsv | line 14376; addr 0800b64c | 0800aaa4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-64] | U1 | instr | verified-run/evidence/listing.tsv | line 14378; addr 0800b652 | 0800aaa4 | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-65] | U1 | instr | verified-run/evidence/listing.tsv | line 14407; addr 0800b6aa | 0800aaa4 | cmp r2,#0x3 |  | VERIFIED_STATIC |
| [U1-66] | U1 | instr | verified-run/evidence/listing.tsv | line 14408; addr 0800b6ac | 0800aaa4 | bcs 0x0800b6b2 | 0800b6b2:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U1-67] | U1 | instr | verified-run/evidence/listing.tsv | line 14409; addr 0800b6ae | 0800aaa4 | adds r2,r2,#0x1 |  | VERIFIED_STATIC |
| [U1-68] | U1 | instr | verified-run/evidence/listing.tsv | line 14410; addr 0800b6b0 | 0800aaa4 | strb r2,[r5,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [U1-69] | U1 | instr | verified-run/evidence/listing.tsv | line 14417; addr 0800b6c0 | 0800aaa4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-70] | U1 | instr | verified-run/evidence/listing.tsv | line 14419; addr 0800b6c6 | 0800aaa4 | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-71] | U1 | instr | verified-run/evidence/listing.tsv | line 14512; addr 0800b7fe | 0800aaa4 | strb r0,[r5,#0x3] | 200019db:WRITE | VERIFIED_STATIC |
| [U1-72] | U1 | instr | verified-run/evidence/listing.tsv | line 13942; addr 0800b10e | 0800aaa4 | ldrb r4,[r4,#0x3] | 200019db:READ | VERIFIED_STATIC |
| [U1-73] | U1 | instr | verified-run/evidence/listing.tsv | line 14068; addr 0800b2b8 | 0800aaa4 | strh r0,[r5,#0x8] | 200019e0:WRITE | VERIFIED_STATIC |
| [U1-74] | U1 | instr | verified-run/evidence/listing.tsv | line 14078; addr 0800b2d0 | 0800aaa4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-75] | U1 | instr | verified-run/evidence/listing.tsv | line 14270; addr 0800b4e4 | 0800aaa4 | cmp r1,#0x42 |  | VERIFIED_STATIC |
| [U1-76] | U1 | instr | verified-run/evidence/listing.tsv | line 14273; addr 0800b4ea | 0800aaa4 | strh r1,[r5,#0x8] | 200019e0:WRITE | VERIFIED_STATIC |
| [U1-77] | U1 | instr | verified-run/evidence/listing.tsv | line 14281; addr 0800b4fe | 0800aaa4 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U1-78] | U1 | instr | verified-run/evidence/listing.tsv | line 14319; addr 0800b572 | 0800aaa4 | subs r1,r1,#0x1 |  | VERIFIED_STATIC |
| [U1-79] | U1 | instr | verified-run/evidence/listing.tsv | line 14320; addr 0800b574 | 0800aaa4 | strh r1,[r5,#0x8] | 200019e0:WRITE | VERIFIED_STATIC |
| [U1-80] | U1 | instr | verified-run/evidence/listing.tsv | line 14324; addr 0800b57c | 0800aaa4 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-01] | U3 | instr | verified-run/evidence/listing.tsv | line 10818; addr 08008e68 | 08008cc4 | bl 0x08009ab8 | app_init calls USART3/peripheral init; refs=08009ab8:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-02] | U3 | instr | verified-run/evidence/listing.tsv | line 11940; addr 08009ab8 | 08009ab8 | push {r4,r5,r6,r7,r8,lr} | init entry | VERIFIED_STATIC |
| [U3-03] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9BF0; addr 0x08009BF0 |  | 0x40010800 | GPIOA base in 08009ab8 | VERIFIED_STATIC |
| [U3-04] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9BF4; addr 0x08009BF4 |  | 0x40010C00 | GPIOB base in 08009ab8 | VERIFIED_STATIC |
| [U3-05] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9BF8; addr 0x08009BF8 |  | 0x40013800 | USART1 base in 08009ab8 | VERIFIED_STATIC |
| [U3-06] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9BFC; addr 0x08009BFC |  | 0x40004400 | USART2 base in 08009ab8 | VERIFIED_STATIC |
| [U3-07] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9C00; addr 0x08009C00 |  | 0x40004800 | USART3 base in 08009ab8 | VERIFIED_STATIC |
| [U3-08] | U3 | instr | verified-run/evidence/listing.tsv | line 11988; addr 08009b46 | 08009ab8 | ldr r6,[0x08009bf8] | USART1 base 0x40013800; refs=08009bf8:READ | VERIFIED_STATIC |
| [U3-09] | U3 | instr | verified-run/evidence/listing.tsv | line 11991; addr 08009b4c | 08009ab8 | bl 0x08009da0 | init USART1; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-10] | U3 | instr | verified-run/evidence/listing.tsv | line 11993; addr 08009b52 | 08009ab8 | ldr r7,[0x08009bfc] | USART2 base 0x40004400; refs=08009bfc:READ | VERIFIED_STATIC |
| [U3-11] | U3 | instr | verified-run/evidence/listing.tsv | line 11996; addr 08009b58 | 08009ab8 | bl 0x08009da0 | init USART2; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-12] | U3 | instr | verified-run/evidence/listing.tsv | line 11998; addr 08009b5e | 08009ab8 | ldr r5,[0x08009c00] | USART3 base 0x40004800; refs=08009c00:READ | VERIFIED_STATIC |
| [U3-13] | U3 | instr | verified-run/evidence/listing.tsv | line 12001; addr 08009b64 | 08009ab8 | bl 0x08009da0 | init USART3; refs=08009da0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-14] | U3 | instr | verified-run/evidence/listing.tsv | line 11986; addr 08009b40 | 08009ab8 | mov.w r5,#0xe100 | baud 57600 = 0xE100 | VERIFIED_STATIC |
| [U3-15] | U3 | decomp | verified-run/evidence/decompiled/08009da0.c | line 22 | 08009da0 | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1); | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1); | VERIFIED_STATIC |
| [U3-16] | U3 | decomp | verified-run/evidence/decompiled/08009da0.c | line 25 | 08009da0 | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2); | uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2); | VERIFIED_STATIC |
| [U3-17] | U3 | decomp | verified-run/evidence/decompiled/08009da0.c | line 28 | 08009da0 | uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7; | uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7; | VERIFIED_STATIC |
| [U3-18] | U3 | decomp | verified-run/evidence/decompiled/08009da0.c | line 33 | 08009da0 | *(ushort *)(param_1 + 8) = uVar1 \| (ushort)(uVar2 / 100 << 4); | *(ushort *)(param_1 + 8) = uVar1 \| (ushort)(uVar2 / 100 << 4); | VERIFIED_STATIC |
| [U3-19] | U3 | decomp | verified-run/evidence/decompiled/08009da0.c | line 18 | 08009da0 | if (param_1 == DAT_08009e58) | if (param_1 == DAT_08009e58) { | VERIFIED_STATIC |
| [U3-20] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9E58; addr 0x08009E58 |  | 0x40013800 | DAT_08009e58 -> USART1 special case in 08009da0 | VERIFIED_STATIC |
| [U3-21] | U3 | instr | verified-run/evidence/listing.tsv | line 12146; addr 08009d08 | 08009d04 | ldrh r1,[r0,#0xc] | load CR1 | VERIFIED_STATIC |
| [U3-22] | U3 | instr | verified-run/evidence/listing.tsv | line 12147; addr 08009d0a | 08009d04 | orr r1,r1,#0x2000 | OR 0x2000 = UE | VERIFIED_STATIC |
| [U3-23] | U3 | instr | verified-run/evidence/listing.tsv | line 12002; addr 08009b68 | 08009ab8 | movw r8,#0x525 | flag descriptor 0x525 = CR1 bit5 (RXNEIE) + SR bit5 (RXNE) | VERIFIED_STATIC |
| [U3-24] | U3 | instr | verified-run/evidence/listing.tsv | line 12006; addr 08009b72 | 08009ab8 | bl 0x08009d6a | set RXNEIE USART1; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-25] | U3 | instr | verified-run/evidence/listing.tsv | line 12010; addr 08009b7c | 08009ab8 | bl 0x08009d6a | set RXNEIE USART2; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-26] | U3 | instr | verified-run/evidence/listing.tsv | line 12014; addr 08009b86 | 08009ab8 | bl 0x08009d6a | set RXNEIE USART3; refs=08009d6a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-27] | U3 | instr | verified-run/evidence/listing.tsv | line 12017; addr 08009b8e | 08009ab8 | bl 0x08009d04 | enable UE USART1; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-28] | U3 | instr | verified-run/evidence/listing.tsv | line 12020; addr 08009b96 | 08009ab8 | bl 0x08009d04 | enable UE USART2; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-29] | U3 | instr | verified-run/evidence/listing.tsv | line 12023; addr 08009b9e | 08009ab8 | bl 0x08009d04 | enable UE USART3; refs=08009d04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-30] | U3 | instr | verified-run/evidence/listing.tsv | line 12024; addr 08009ba2 | 08009ab8 | movs r0,#0x25 | IRQ number 0x25 = 37 (USART1) | VERIFIED_STATIC |
| [U3-31] | U3 | instr | verified-run/evidence/listing.tsv | line 12030; addr 08009bb6 | 08009ab8 | bl 0x080079cc | NVIC enable IRQ37; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-32] | U3 | instr | verified-run/evidence/listing.tsv | line 12031; addr 08009bba | 08009ab8 | movs r0,#0x26 | IRQ number 0x26 = 38 (USART2) | VERIFIED_STATIC |
| [U3-33] | U3 | instr | verified-run/evidence/listing.tsv | line 12037; addr 08009bce | 08009ab8 | bl 0x080079cc | NVIC enable IRQ38; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-34] | U3 | instr | verified-run/evidence/listing.tsv | line 12038; addr 08009bd2 | 08009ab8 | movs r0,#0x27 | IRQ number 0x27 = 39 (USART3) | VERIFIED_STATIC |
| [U3-35] | U3 | instr | verified-run/evidence/listing.tsv | line 12044; addr 08009be6 | 08009ab8 | bl 0x080079cc | NVIC enable IRQ39; refs=080079cc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-36] | U3 | bytes | verified-run/input/flash_64k.bin | offset 0x50DC; len 4; addr 0x080050DC |  | d99c0008 | IRQ39 (USART3) vector -> 0x08009cd9; text='Ù\x9c\x00\x08' | VERIFIED_STATIC |
| [U3-37] | U3 | instr | verified-run/evidence/listing.tsv | line 12130; addr 08009cd8 | 08009cd8 | push {r4,lr} | USART3 handler entry | VERIFIED_STATIC |
| [U3-38] | U3 | instr | verified-run/evidence/listing.tsv | line 12131; addr 08009cda | 08009cd8 | ldr r4,[0x08009d00] | USART3 base 0x40004800; refs=08009d00:READ | VERIFIED_STATIC |
| [U3-39] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9D00; addr 0x08009D00 |  | 0x40004800 | DAT_08009d00 -> USART3 base in 08009cd8 | VERIFIED_STATIC |
| [U3-40] | U3 | instr | verified-run/evidence/listing.tsv | line 12132; addr 08009cdc | 08009cd8 | movw r1,#0x525 | 0x525 flag descriptor | VERIFIED_STATIC |
| [U3-41] | U3 | instr | verified-run/evidence/listing.tsv | line 12134; addr 08009ce2 | 08009cd8 | bl 0x08009d2a | probe RXNE; refs=08009d2a:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-42] | U3 | instr | verified-run/evidence/listing.tsv | line 12135; addr 08009ce6 | 08009cd8 | cmp r0,#0x0 | branch if no RXNE | VERIFIED_STATIC |
| [U3-43] | U3 | instr | verified-run/evidence/listing.tsv | line 12138; addr 08009cec | 08009cd8 | bl 0x08009e5c | read DR; refs=08009e5c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-44] | U3 | instr | verified-run/evidence/listing.tsv | line 12139; addr 08009cf0 | 08009cd8 | uxtb r0,r0 | mask byte | VERIFIED_STATIC |
| [U3-45] | U3 | instr | verified-run/evidence/listing.tsv | line 12141; addr 08009cf6 | 08009cd8 | movs r1,#0x6 | source tag = 6 | VERIFIED_STATIC |
| [U3-46] | U3 | instr | verified-run/evidence/listing.tsv | line 12142; addr 08009cf8 | 08009cd8 | b.w 0x08007d78 | feed shared collector; refs=08007d78:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-47] | U3 | decomp | verified-run/evidence/decompiled/08009cd8.c | line 10 | 08009cd8 | iVar3 = FUN_08009d2a(DAT_08009d00,0x525); | iVar3 = FUN_08009d2a(DAT_08009d00,0x525); | VERIFIED_STATIC |
| [U3-48] | U3 | decomp | verified-run/evidence/decompiled/08009cd8.c | line 12 | 08009cd8 | uVar2 = FUN_08009e5c(uVar1); | uVar2 = FUN_08009e5c(uVar1); | VERIFIED_STATIC |
| [U3-49] | U3 | decomp | verified-run/evidence/decompiled/08009cd8.c | line 13 | 08009cd8 | FUN_08007d78(uVar2,6); | FUN_08007d78(uVar2,6); | VERIFIED_STATIC |
| [U3-50] | U3 | instr | verified-run/evidence/listing.tsv | line 11927; addr 08009a90 | 08009a90 | push {r4,lr} | USART3 TX entry | VERIFIED_STATIC |
| [U3-51] | U3 | instr | verified-run/evidence/listing.tsv | line 11928; addr 08009a92 | 08009a90 | ldr r4,[0x08009ab4] | USART3 base from literal 0x08009ab4; refs=08009ab4:READ | VERIFIED_STATIC |
| [U3-52] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9AB4; addr 0x08009AB4 |  | 0x40004800 | DAT_08009ab4 -> USART3 base 0x40004800 (used in 08009a92) | VERIFIED_STATIC |
| [U3-53] | U3 | decomp | verified-run/evidence/decompiled/08009a90.c | line 10 | 08009a90 | uVar1 = DAT_08009ab4; | uVar1 = DAT_08009ab4; | VERIFIED_STATIC |
| [U3-54] | U3 | instr | verified-run/evidence/listing.tsv | line 11930; addr 08009a96 | 08009a90 | mov r0,r4 | base passed as USART3; refs=40004800:PARAM | VERIFIED_STATIC |
| [U3-55] | U3 | instr | verified-run/evidence/listing.tsv | line 11931; addr 08009a98 | 08009a90 | bl 0x08009e64 | write DR; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-56] | U3 | decomp | verified-run/evidence/decompiled/08009a90.c | line 11 | 08009a90 | FUN_08009e64(DAT_08009ab4,param_1); | FUN_08009e64(DAT_08009ab4,param_1); | VERIFIED_STATIC |
| [U3-57] | U3 | instr | verified-run/evidence/listing.tsv | line 12287; addr 08009e64 | 08009e64 | ubfx r1,r1,#0x0,#0x9 | DR write helper entry | VERIFIED_STATIC |
| [U3-58] | U3 | instr | verified-run/evidence/listing.tsv | line 12288; addr 08009e68 | 08009e64 | strh r1,[r0,#0x4] | lower 9 bits to offset +4 (DR) | VERIFIED_STATIC |
| [U3-59] | U3 | decomp | verified-run/evidence/decompiled/08009e64.c | line 5 | 08009e64 | *(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17); | *(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17); | VERIFIED_STATIC |
| [U3-60] | U3 | instr | verified-run/evidence/listing.tsv | line 11932; addr 08009a9c | 08009a90 | movs r1,#0x40 | test mask 0x40 = TC | VERIFIED_STATIC |
| [U3-61] | U3 | instr | verified-run/evidence/listing.tsv | line 11934; addr 08009aa0 | 08009a90 | bl 0x08009d1c | poll SR; refs=08009d1c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-62] | U3 | instr | verified-run/evidence/listing.tsv | line 11936; addr 08009aa6 | 08009a90 | beq 0x08009a9c | loop until TC; refs=08009a9c:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-63] | U3 | decomp | verified-run/evidence/decompiled/08009a90.c | line 13 | 08009a90 | iVar3 = FUN_08009d1c(uVar1,0x40); | iVar3 = FUN_08009d1c(uVar1,0x40); | VERIFIED_STATIC |
| [U3-64] | U3 | instr | verified-run/evidence/listing.tsv | line 12156; addr 08009d20 | 08009d1c | ldrh r2,[r2,#0x0] | read SR at offset 0 | VERIFIED_STATIC |
| [U3-65] | U3 | instr | verified-run/evidence/listing.tsv | line 12157; addr 08009d22 | 08009d1c | tst r2,r1 | tst SR with mask | VERIFIED_STATIC |
| [U3-66] | U3 | decomp | verified-run/evidence/decompiled/08009d1c.c | line 5 | 08009d1c | return (*param_1 & param_2) != 0; | return (*param_1 & param_2) != 0; | VERIFIED_STATIC |
| [U3-67] | U3 | instr | verified-run/evidence/listing.tsv | line 11938; addr 08009aac | 08009a90 | movs r0,#0x64 | delay argument 100 | VERIFIED_STATIC |
| [U3-68] | U3 | decomp | verified-run/evidence/decompiled/08009a90.c | line 15 | 08009a90 | for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1) | for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1) { | VERIFIED_STATIC |
| [U3-69] | U3 | instr | verified-run/evidence/listing.tsv | line 11939; addr 08009aae | 08009a90 | b.w 0x08006168 | tail delay; 08006168 has no decompile file; refs=08006168:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-70] | U3 | instr | verified-run/evidence/listing.tsv | line 5907; addr 08005750 |  | push {r4,r5,r6,r7,r8,r9,r10,lr} | true function start; listing function column blank; corrected enclosing = 08005750 | VERIFIED_STATIC |
| [U3-71] | U3 | instr | verified-run/evidence/listing.tsv | line 5934; addr 08005792 | 08005750 | bl 0x08009a90 | corrected enclosing=08005750; listing fn col=0800569c; corrected enclosing 08005750; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-72] | U3 | instr | verified-run/evidence/listing.tsv | line 5961; addr 080057d0 | 08005750 | bl 0x08009a90 | corrected enclosing=08005750; listing fn col=0800569c; corrected enclosing 08005750; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-73] | U3 | instr | verified-run/evidence/listing.tsv | line 5968; addr 080057e2 | 08005750 | b.w 0x0800614e | corrected enclosing=08005750; listing fn col=0800569c; 0x6e (110) ms delay after 0x30-byte chunk; refs=0800614e:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-74] | U3 | instr | verified-run/evidence/listing.tsv | line 5970; addr 080057f0 |  | push {r4,r5,r6,r7,r8,r9,r10,r11,r12,lr} | second unlisted function start; dead branch target | VERIFIED_STATIC |
| [U3-75] | U3 | instr | verified-run/evidence/listing.tsv | line 5998; addr 08005836 | 080057f0 | bl 0x080058c4 | corrected enclosing=080057f0; listing fn col=(blank); corrected enclosing 080057f0; refs=080058c4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-76] | U3 | instr | verified-run/evidence/listing.tsv | line 6035; addr 08005892 | 080057f0 | bl 0x080058c4 | corrected enclosing=080057f0; listing fn col=(blank); corrected enclosing 080057f0; refs=080058c4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-77] | U3 | instr | verified-run/evidence/listing.tsv | line 6048; addr 080058c4 | 080058c4 | push {r4,r5,r6,r7,r8,lr} | real function 080058c4 entry | VERIFIED_STATIC |
| [U3-78] | U3 | instr | verified-run/evidence/listing.tsv | line 6052; addr 080058ce | 080058c4 | ldrb r2,[r3,#0x12] | reads source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [U3-79] | U3 | instr | verified-run/evidence/listing.tsv | line 6061; addr 080058e2 | 080058c4 | bl 0x08009a90 | USART3 TX via 08009a90; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-80] | U3 | instr | verified-run/evidence/listing.tsv | line 6116; addr 08005954 | 080058c4 | bl 0x08009a90 | USART3 TX via 08009a90; refs=08009a90:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-81] | U3 | decomp | verified-run/evidence/decompiled/0800569c.c | line 38 | 08005750 merged into 0800569c.c | unaff_r6 + uVar5 | FUN_08009a90(*(undefined *)(unaff_r6 + uVar5)); | VERIFIED_STATIC |
| [U3-82] | U3 | decomp | verified-run/evidence/decompiled/0800569c.c | line 40 | 08005750 merged into 0800569c.c | uVar5 < 0x30 | } while (uVar5 < 0x30); | VERIFIED_STATIC |
| [U3-83] | U3 | decomp | verified-run/evidence/decompiled/0800569c.c | line 2 | 0800569c | /* WARNING: Control flow encountered bad instruction data */ | /* WARNING: Control flow encountered bad instruction data */ | VERIFIED_STATIC |
| [U3-84] | U3 | decomp | verified-run/evidence/decompiled/0800569c.c | line 60 | 0800569c | /* WARNING: Bad instruction - Truncating control flow here */ | /* WARNING: Bad instruction - Truncating control flow here */ | VERIFIED_STATIC |
| [U3-85] | U3 | decomp | verified-run/evidence/decompiled/0800569c.c | line 61 | 0800569c | halt_baddata(); | halt_baddata(); | VERIFIED_STATIC |
| [U3-86] | U3 | instr | verified-run/evidence/listing.tsv | line 5846; addr 0800569c | 0800569c | ldr r4,[0x080056b8] | Ghidra-listed function start of merged block; refs=080056b8:READ | VERIFIED_STATIC |
| [U3-87] | U3 | instr | verified-run/evidence/listing.tsv | line 5859; addr 080056bc | 0800569c | bcc 0x080055c0 | pointer-table init in 0800569c region; refs=080055c0:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-88] | U3 | instr | verified-run/evidence/listing.tsv | line 6048; addr 080058c4 | 080058c4 | push {r4,r5,r6,r7,r8,lr} | separately recognized function after unlisted 08005750/080057f0 blocks | VERIFIED_STATIC |
| [U3-89] | U3 | instr | verified-run/evidence/listing.tsv | line 11745; addr 08009888 | 0800982c | ldrb r0,[r0,#0x12] | reads source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [U3-90] | U3 | instr | verified-run/evidence/listing.tsv | line 11747; addr 0800988c | 0800982c | cmp r0,#0x3 | tag3 check (would route to 080057f0) | VERIFIED_STATIC |
| [U3-91] | U3 | instr | verified-run/evidence/listing.tsv | line 11749; addr 08009890 | 0800982c | cmp r0,#0x4 | tag4 check (would route to 080057f0) | VERIFIED_STATIC |
| [U3-92] | U3 | instr | verified-run/evidence/listing.tsv | line 11751; addr 08009894 | 0800982c | cmp r0,#0x5 | tag5 check (would route to 080057f0) | VERIFIED_STATIC |
| [U3-93] | U3 | instr | verified-run/evidence/listing.tsv | line 11753; addr 08009898 | 0800982c | cmp r0,#0x6 | tag6 check (routes to 08005750 = USART3) | VERIFIED_STATIC |
| [U3-94] | U3 | instr | verified-run/evidence/listing.tsv | line 11755; addr 0800989c | 0800982c | movs r4,#0x0 | fallthrough default tag class (incl 2) | VERIFIED_STATIC |
| [U3-95] | U3 | instr | verified-run/evidence/listing.tsv | line 11768; addr 080098bc | 0800982c | b.w 0x080057f0 | dead tag3/4/5 tail-call to 080057f0; refs=080057f0:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-96] | U3 | instr | verified-run/evidence/listing.tsv | line 11774; addr 080098cc | 0800982c | b.w 0x08005750 | tag6 tail-call to USART3 chunk sender 08005750; refs=08005750:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-97] | U3 | instr | verified-run/evidence/listing.tsv | line 11757; addr 080098a0 | 0800982c | ldrh r0,[r5,#0xc] | case tag=0 -> USB path; refs=2000059e:READ | VERIFIED_STATIC |
| [U3-98] | U3 | instr | verified-run/evidence/listing.tsv | line 11762; addr 080098ac | 0800982c | b.w 0x08009fdc | tag0 tail-call USB sender; refs=08009fdc:UNCONDITIONAL_JUMP | VERIFIED_STATIC |
| [U3-99] | U3 | instr | verified-run/evidence/listing.tsv | line 11769; addr 080098c0 | 0800982c | ldrh r0,[r5,#0xc] | case tag=6 -> USART3 path; refs=2000059e:READ | VERIFIED_STATIC |
| [U3-100] | U3 | instr | verified-run/evidence/listing.tsv | line 11776; addr 080098d2 | 0800982c | bl 0x08009a04 | default path (incl tag2) uses 08009a04 (USART1 TX); refs=08009a04:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-101] | U3 | instr | verified-run/evidence/listing.tsv | line 11881; addr 08009a06 | 08009a04 | ldr r4,[0x08009a20] | 08009a04 USART1 base literal 0x40013800; refs=08009a20:READ | VERIFIED_STATIC |
| [U3-102] | U3 | instr | verified-run/evidence/listing.tsv | line 11884; addr 08009a0c | 08009a04 | bl 0x08009e64 | 08009a04 writes via 08009e64; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-103] | U3 | instr | verified-run/evidence/listing.tsv | line 11905; addr 08009a4e | 08009a4c | ldr r4,[0x08009a6c] | 08009a4c USART2 base; refs=08009a6c:READ | VERIFIED_STATIC |
| [U3-104] | U3 | instr | verified-run/evidence/listing.tsv | line 11917; addr 08009a72 | 08009a70 | ldr r4,[0x08009a8c] | 08009a70 USART1 base used by panel A1/A2 reply; refs=08009a8c:READ | VERIFIED_STATIC |
| [U3-105] | U3 | instr | verified-run/evidence/listing.tsv | line 11908; addr 08009a54 | 08009a4c | bl 0x08009e64 | 08009a4c writes via 08009e64 (USART2 poll also uses 08009d1c at 08009a5c); refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-106] | U3 | instr | verified-run/evidence/listing.tsv | line 11920; addr 08009a78 | 08009a70 | bl 0x08009e64 | 08009a70 writes via 08009e64; refs=08009e64:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [U3-107] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9A20; addr 0x08009A20 |  | 0x40013800 | USART1 base in 08009a04 | VERIFIED_STATIC |
| [U3-108] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9A6C; addr 0x08009A6C |  | 0x40004400 | USART2 base in 08009a4c | VERIFIED_STATIC |
| [U3-109] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x9A8C; addr 0x08009A8C |  | 0x40013800 | USART1 base in 08009a70 (panel reply TX) | VERIFIED_STATIC |
| [U3-110] | U3 | decomp | verified-run/evidence/decompiled/0800982c.c | line 20 | 0800982c | *DAT_080098e4 = 0x77; | *DAT_080098e4 = 0x77; | VERIFIED_STATIC |
| [U3-111] | U3 | decomp | verified-run/evidence/decompiled/0800982c.c | line 23 | 0800982c | puVar13[3] = 0xee; | puVar13[3] = 0xee; | VERIFIED_STATIC |
| [U3-112] | U3 | decomp | verified-run/evidence/decompiled/0800982c.c | line 40 | 0800982c | cVar1 = *(char *)(DAT_080098e8 + 0x12); | cVar1 = *(char *)(DAT_080098e8 + 0x12); | VERIFIED_STATIC |
| [U3-113] | U3 | decomp | verified-run/evidence/decompiled/0800982c.c | line 147 | 0800982c (merged tail-call target code) | FUN_080058c4(0x14,DAT_080058bc); | FUN_080058c4(0x14,DAT_080058bc); | VERIFIED_STATIC |
| [U3-114] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x98E4; addr 0x080098E4 |  | 0x20000592 | response header buffer base | VERIFIED_STATIC |
| [U3-115] | U3 | lit | verified-run/input/flash_64k.bin | offset 0x98E8; addr 0x080098E8 |  | 0x2000015E | collector state base in response sender | VERIFIED_STATIC |
| [COL-01] | COL | instr | verified-run/evidence/listing.tsv | line 9319; addr 08007d7c | 08007d78 | ldrb r5,[r2,#0x8] | read lock flag state+8; refs=20000166:READ | VERIFIED_STATIC |
| [COL-02] | COL | instr | verified-run/evidence/listing.tsv | line 9322; addr 08007d82 | 08007d78 | ldrb r3,[r2,#0x12] | read current source tag state+0x12; refs=20000170:READ | VERIFIED_STATIC |
| [COL-03] | COL | instr | verified-run/evidence/listing.tsv | line 9325; addr 08007d88 | 08007d78 | strb r1,[r2,#0x12] | only writer of source tag state+0x12; refs=20000170:WRITE | VERIFIED_STATIC |
| [COL-04] | COL | instr | verified-run/evidence/listing.tsv | line 9423; addr 08007e5c | 08007d78 | strb r6,[r2,#0x8] | sets state+8 for non-USART1 tags; refs=20000166:WRITE | VERIFIED_STATIC |
| [COL-05] | COL | instr | verified-run/evidence/listing.tsv | line 9351; addr 08007dc2 | 08007d78 | strb r6,[r2,#0x9] | sets ready flag state+9; refs=20000167:WRITE | VERIFIED_STATIC |
| [COL-06] | COL | instr | verified-run/evidence/listing.tsv | line 9426; addr 08007e62 | 08007d78 | strb r6,[r2,#0x9] | sets state+9 for USART1 tag; refs=20000167:WRITE | VERIFIED_STATIC |
| [COL-07] | COL | decomp | verified-run/evidence/decompiled/08007d78.c | line 15 | 08007d78 | if ((*pcVar1 == '\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2)) | if ((*pcVar1 == '\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2)) { | VERIFIED_STATIC |
| [COL-08] | COL | decomp | verified-run/evidence/decompiled/08007d78.c | line 18 | 08007d78 | *(char *)(DAT_08007e68 + 0x12) = (char)param_2; | *(char *)(DAT_08007e68 + 0x12) = (char)param_2; | VERIFIED_STATIC |
| [COL-09] | COL | decomp | verified-run/evidence/decompiled/08007d78.c | line 87 | 08007d78 | *(undefined *)(iVar4 + 8) = 1; | *(undefined *)(iVar4 + 8) = 1; | VERIFIED_STATIC |
| [COL-10] | COL | decomp | verified-run/evidence/decompiled/08007d78.c | line 66 | 08007d78 | *(undefined *)(iVar4 + 9) = 1; | *(undefined *)(iVar4 + 9) = 1; | VERIFIED_STATIC |
| [COL-11] | COL | decomp | verified-run/evidence/decompiled/08007d78.c | line 65 | 08007d78 | *(undefined *)(iVar4 + 0x11) = 1; | *(undefined *)(iVar4 + 0x11) = 1; | VERIFIED_STATIC |
| [COL-12] | COL | decomp | verified-run/evidence/decompiled/08009c04.c | line 13 | 08009c04 | FUN_08007d78(uVar2,2); | FUN_08007d78(uVar2,2); | VERIFIED_STATIC |
| [COL-13] | COL | lit | verified-run/input/flash_64k.bin | offset 0x7E68; addr 0x08007E68 |  | 0x2000015E | collector state base | VERIFIED_STATIC |
| [COL-14] | COL | lit | verified-run/input/flash_64k.bin | offset 0x7E6C; addr 0x08007E6C |  | 0x200007D2 | DD request buffer | VERIFIED_STATIC |
| [COL-15] | COL | lit | verified-run/input/flash_64k.bin | offset 0x7E70; addr 0x08007E70 |  | 0x200003F2 | EE (77) request buffer | VERIFIED_STATIC |
| [COL-16] | COL | lit | verified-run/input/flash_64k.bin | offset 0x7FD8; addr 0x08007FD8 |  | 0x2000015E | collector context base | VERIFIED_STATIC |
| [COL-17] | COL | xref | verified-run/evidence/listing.tsv | xref 20000170 |  | 0800583a 08005848 08005896 080058a4 080058ce 08007d82 08007d88 08009888 | writer closure: 08007d88 is the only write of state+0x12; other hits are reads/compares | VERIFIED_STATIC |
| [COL-18] | COL | instr | verified-run/evidence/listing.tsv | line 6710; addr 08006198 | 08006198 | push {r4,r5,r6,lr} | 08006198 entry; no callers in ghidra CSV | VERIFIED_STATIC |
| [COL-19] | COL | instr | verified-run/evidence/listing.tsv | line 6722; addr 080061b6 | 08006198 | bl 0x08007d78 | feeds collector with tag 0; refs=08007d78:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [COL-20] | COL | instr | verified-run/evidence/listing.tsv | line 6714; addr 080061a0 | 08006198 | bl 0x08007ba0 | reads 0x40 bytes from USB PMA 0x40006000; refs=08007ba0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [COL-21] | COL | instr | verified-run/evidence/listing.tsv | line 6717; addr 080061aa | 08006198 | bl 0x08008b0c | USB helper 08008b0c; refs=08008b0c:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [COL-22] | COL | decomp | verified-run/evidence/decompiled/08006198.c | line 13 | 08006198 | FUN_08007d78(*(undefined *)(iVar1 + uVar2),0); | FUN_08007d78(*(undefined *)(iVar1 + uVar2),0); | VERIFIED_STATIC |
| [COL-23] | COL | decomp | verified-run/evidence/decompiled/08006198.c | line 8 | 08006198 | FUN_08007ba0(DAT_080061c4,0x98,0x40); | FUN_08007ba0(DAT_080061c4,0x98,0x40); | VERIFIED_STATIC |
| [MODE-01] | MODE | instr | verified-run/evidence/listing.tsv | line 12481; addr 0800a0c8 | 0800a0c0 | ldrb r4,[r5,#0xe] | 200019e6:READ | VERIFIED_STATIC |
| [MODE-02] | MODE | instr | verified-run/evidence/listing.tsv | line 12485; addr 0800a0d0 | 0800a0c0 | strb r7,[r5,#0xe] | 200019e6:WRITE | VERIFIED_STATIC |
| [MODE-03] | MODE | instr | verified-run/evidence/listing.tsv | line 12489; addr 0800a0d8 | 0800a0c0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-04] | MODE | instr | verified-run/evidence/listing.tsv | line 12486; addr 0800a0d2 | 0800a0c0 | movs r2,#0x1 |  | VERIFIED_STATIC |
| [MODE-05] | MODE | instr | verified-run/evidence/listing.tsv | line 12487; addr 0800a0d4 | 0800a0c0 | movs r1,#0x0 |  | VERIFIED_STATIC |
| [MODE-06] | MODE | instr | verified-run/evidence/listing.tsv | line 12488; addr 0800a0d6 | 0800a0c0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [MODE-07] | MODE | instr | verified-run/evidence/listing.tsv | line 12494; addr 0800a0e8 | 0800a0c0 | cmp r6,#0x6 |  | VERIFIED_STATIC |
| [MODE-08] | MODE | instr | verified-run/evidence/listing.tsv | line 12496; addr 0800a0ec | 0800a0c0 | tbb [pc,r6] | 0800a0f6:COMPUTED_JUMP 0800a0fc:COMPUTED_JUMP 0800a102:COMPUTED_JUMP 0800a108:COMPUTED_JUMP 0800a10e:COMPUTED_JUMP 0800a114:COMPUTED_JUMP 0800a11a:COMPUTED_JUMP 0800a0f0:DATA | VERIFIED_STATIC |
| [MODE-09] | MODE | instr | verified-run/evidence/listing.tsv | line 12493; addr 0800a0e4 | 0800a0c0 | mov.w r1,#0x200 | mask 0x200 (PB9) | VERIFIED_STATIC |
| [MODE-10] | MODE | instr | verified-run/evidence/listing.tsv | line 12492; addr 0800a0e2 | 0800a0c0 | ldr r0,[0x0800a160] | GPIOB base for PB9; refs=0800a160:READ 40010c00:PARAM | VERIFIED_STATIC |
| [MODE-11] | MODE | instr | verified-run/evidence/listing.tsv | line 12501; addr 0800a102 | 0800a0c0 | bl 0x080066a8 | 080066a8:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-12] | MODE | instr | verified-run/evidence/listing.tsv | line 12497; addr 0800a0f6 | 0800a0c0 | bl 0x080066a4 | 080066a4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-13] | MODE | instr | verified-run/evidence/listing.tsv | line 12509; addr 0800a11a | 0800a0c0 | bl 0x080066a4 | 080066a4:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-14] | MODE | instr | verified-run/evidence/listing.tsv | line 7191; addr 080066a8 | 080066a8 | str r1,[r0,#0x10] | set helper: store to GPIOB BSRR (+0x10) | VERIFIED_STATIC |
| [MODE-15] | MODE | instr | verified-run/evidence/listing.tsv | line 7189; addr 080066a4 | 080066a4 | str r1,[r0,#0x14] | clear helper: store to GPIOB BRR (+0x14) | VERIFIED_STATIC |
| [MODE-16] | MODE | decomp | verified-run/evidence/decompiled/080066a8.c | line 5 |  | *(undefined4 *)(param_1 + 0x10) = param_2; | GPIO BSRR write | VERIFIED_STATIC |
| [MODE-17] | MODE | decomp | verified-run/evidence/decompiled/080066a4.c | line 5 |  | *(undefined4 *)(param_1 + 0x14) = param_2; | GPIO BRR write | VERIFIED_STATIC |
| [MODE-18] | MODE | decomp | verified-run/evidence/decompiled/08006696.c | line 5 |  | return (*(uint *)(param_1 + 8) & param_2) != 0; | GPIO IDR bit test | VERIFIED_STATIC |
| [MODE-19] | MODE | instr | verified-run/evidence/listing.tsv | line 12515; addr 0800a12a | 0800a0c0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-20] | MODE | instr | verified-run/evidence/listing.tsv | line 12512; addr 0800a124 | 0800a0c0 | movs r2,#0x0 |  | VERIFIED_STATIC |
| [MODE-21] | MODE | instr | verified-run/evidence/listing.tsv | line 12513; addr 0800a126 | 0800a0c0 | mov r1,r2 |  | VERIFIED_STATIC |
| [MODE-22] | MODE | instr | verified-run/evidence/listing.tsv | line 12514; addr 0800a128 | 0800a0c0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [MODE-23] | MODE | instr | verified-run/evidence/listing.tsv | line 12518; addr 0800a134 | 0800a0c0 | strb r4,[r5,#0xe] | 200019e6:WRITE | VERIFIED_STATIC |
| [MODE-24] | MODE | instr | verified-run/evidence/listing.tsv | line 12522; addr 0800a13c | 0800a0c0 | bl 0x080098ec | 080098ec:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-25] | MODE | instr | verified-run/evidence/listing.tsv | line 12519; addr 0800a136 | 0800a0c0 | movs r2,#0x1 |  | VERIFIED_STATIC |
| [MODE-26] | MODE | instr | verified-run/evidence/listing.tsv | line 12520; addr 0800a138 | 0800a0c0 | movs r1,#0x0 |  | VERIFIED_STATIC |
| [MODE-27] | MODE | instr | verified-run/evidence/listing.tsv | line 12521; addr 0800a13a | 0800a0c0 | movs r0,#0x9 |  | VERIFIED_STATIC |
| [MODE-28] | MODE | instr | verified-run/evidence/listing.tsv | line 12527; addr 0800a14a | 0800a0c0 | strb r0,[r1,#0x0] | 200001e4:WRITE | VERIFIED_STATIC |
| [MODE-29] | MODE | instr | verified-run/evidence/listing.tsv | line 12529; addr 0800a14e | 0800a0c0 | strb r7,[r0,#0x0] | 200001e5:WRITE | VERIFIED_STATIC |
| [MODE-30] | MODE | instr | verified-run/evidence/listing.tsv | line 12532; addr 0800a154 | 0800a0c0 | strb r0,[r1,#0x0] | 200001e6:WRITE | VERIFIED_STATIC |
| [MODE-31] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xaa20; addr 0800aa20 |  | u32 = 0x200001e4 | dirty group byte | VERIFIED_STATIC |
| [MODE-32] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xaa24; addr 0800aa24 |  | u32 = 0x200001e5 | dirty block byte | VERIFIED_STATIC |
| [MODE-33] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xaa28; addr 0800aa28 |  | u32 = 0x200001e6 | dirty record byte | VERIFIED_STATIC |
| [MODE-34] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xaa18; addr 0800aa18 |  | u32 = 0x20000003 | saved mode shadow | VERIFIED_STATIC |
| [MODE-35] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xa160; addr 0800a160 |  | u32 = 0x40010c00 | GPIOB | VERIFIED_STATIC |
| [MODE-36] | MODE | instr | verified-run/evidence/listing.tsv | line 12985; addr 0800a602 | 0800a1a0 | ldrb.w r0,[r11,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [MODE-37] | MODE | instr | verified-run/evidence/listing.tsv | line 12988; addr 0800a60a | 0800a1a0 | bne 0x0800a616 | 0800a616:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [MODE-38] | MODE | instr | verified-run/evidence/listing.tsv | line 12992; addr 0800a614 | 0800a1a0 | beq 0x0800a624 | 0800a624:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [MODE-39] | MODE | instr | verified-run/evidence/listing.tsv | line 12993; addr 0800a616 | 0800a1a0 | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-40] | MODE | instr | verified-run/evidence/listing.tsv | line 12996; addr 0800a620 | 0800a1a0 | strb r0,[r1,#0x0] | 20000003:WRITE | VERIFIED_STATIC |
| [MODE-41] | MODE | instr | verified-run/evidence/listing.tsv | line 12957; addr 0800a57a | 0800a1a0 | ldrb.w r0,[r11,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [MODE-42] | MODE | instr | verified-run/evidence/listing.tsv | line 12958; addr 0800a57e | 0800a1a0 | strb r0,[r7,#0xb] | 20000169:WRITE | VERIFIED_STATIC |
| [MODE-43] | MODE | instr | verified-run/evidence/listing.tsv | line 12959; addr 0800a580 | 0800a1a0 | ldrb.w r0,[r11,#0x1] | 200019d9:READ | VERIFIED_STATIC |
| [MODE-44] | MODE | instr | verified-run/evidence/listing.tsv | line 12960; addr 0800a584 | 0800a1a0 | strb r0,[r7,#0xc] | 2000016a:WRITE | VERIFIED_STATIC |
| [MODE-45] | MODE | instr | verified-run/evidence/listing.tsv | line 12989; addr 0800a60c | 0800a1a0 | ldrb.w r1,[r11,#0x1] | 200019d9:READ | VERIFIED_STATIC |
| [MODE-46] | MODE | instr | verified-run/evidence/listing.tsv | line 15616; addr 0800c324 | 0800c1ec | mov.w r1,#0x100 |  | VERIFIED_STATIC |
| [MODE-47] | MODE | instr | verified-run/evidence/listing.tsv | line 15617; addr 0800c328 | 0800c1ec | ldr r0,[0x0800c450] | 0800c450:READ 40010c00:PARAM | VERIFIED_STATIC |
| [MODE-48] | MODE | instr | verified-run/evidence/listing.tsv | line 15618; addr 0800c32a | 0800c1ec | bl 0x08006696 | 08006696:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-49] | MODE | instr | verified-run/evidence/listing.tsv | line 15634; addr 0800c34c | 0800c1ec | ldrb.w r0,[r9,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [MODE-50] | MODE | instr | verified-run/evidence/listing.tsv | line 15638; addr 0800c356 | 0800c1ec | movs r0,#0x2 |  | VERIFIED_STATIC |
| [MODE-51] | MODE | instr | verified-run/evidence/listing.tsv | line 15639; addr 0800c358 | 0800c1ec | strb.w r0,[r9,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [MODE-52] | MODE | instr | verified-run/evidence/listing.tsv | line 15640; addr 0800c35c | 0800c1ec | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-53] | MODE | instr | verified-run/evidence/listing.tsv | line 15645; addr 0800c368 | 0800c1ec | ldrb.w r1,[r9,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [MODE-54] | MODE | instr | verified-run/evidence/listing.tsv | line 15649; addr 0800c372 | 0800c1ec | strb.w r0,[r9,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [MODE-55] | MODE | instr | verified-run/evidence/listing.tsv | line 15650; addr 0800c376 | 0800c1ec | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-56] | MODE | lit | verified-run/input/flash_64k.bin | offset 0xc450; addr 0800c450 |  | u32 = 0x40010c00 | GPIOB | VERIFIED_STATIC |
| [MODE-57] | MODE | instr | verified-run/evidence/listing.tsv | line 15543; addr 0800c27c | 0800c1ec | bl 0x08007090 | 08007090:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-58] | MODE | instr | verified-run/evidence/listing.tsv | line 8103; addr 08007090 | 08007090 | push {r4,r5,r6,r7,r8,lr} | key decoder entry | VERIFIED_STATIC |
| [MODE-59] | MODE | instr | verified-run/evidence/listing.tsv | line 8106; addr 0800709a | 08007090 | ldr r5,[0x080071e8] | state base load; refs=080071e8:READ | VERIFIED_STATIC |
| [MODE-60] | MODE | lit | verified-run/input/flash_64k.bin | offset 0x71E8; addr 0x080071E8 |  | 0x20000202 | key state base | VERIFIED_STATIC |
| [MODE-61] | MODE | instr | verified-run/evidence/listing.tsv | line 8220; addr 08007190 | 08007090 | sub.w r1,r1,#0xc00 | test key == 0x8000 | VERIFIED_STATIC |
| [MODE-62] | MODE | instr | verified-run/evidence/listing.tsv | line 8230; addr 080071a6 | 08007090 | cmp r0,#0x1 | if G0[0]==1 set 3 else set 1 | VERIFIED_STATIC |
| [MODE-63] | MODE | instr | verified-run/evidence/listing.tsv | line 8105; addr 08007098 | 08007090 | movs r2,#0x1 |  | VERIFIED_STATIC |
| [MODE-64] | MODE | instr | verified-run/evidence/listing.tsv | line 8229; addr 080071a4 | 08007090 | ldrb r0,[r6,#0x0] | 200019d8:READ | VERIFIED_STATIC |
| [MODE-65] | MODE | instr | verified-run/evidence/listing.tsv | line 8232; addr 080071aa | 08007090 | strb r2,[r6,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [MODE-66] | MODE | instr | verified-run/evidence/listing.tsv | line 8234; addr 080071ae | 08007090 | movs r0,#0x3 |  | VERIFIED_STATIC |
| [MODE-67] | MODE | instr | verified-run/evidence/listing.tsv | line 8235; addr 080071b0 | 08007090 | strb r0,[r6,#0x0] | 200019d8:WRITE | VERIFIED_STATIC |
| [MODE-68] | MODE | instr | verified-run/evidence/listing.tsv | line 8238; addr 080071b6 | 08007090 | mov.w r0,#0x390 |  | VERIFIED_STATIC |
| [MODE-69] | MODE | instr | verified-run/evidence/listing.tsv | line 8239; addr 080071ba | 08007090 | bl 0x08006b48 | 08006b48:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-70] | MODE | instr | verified-run/evidence/listing.tsv | line 8241; addr 080071c0 | 08007090 | bl 0x0800a0c0 | 0800a0c0:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [MODE-71] | MODE | decomp | verified-run/evidence/decompiled/08007090.c | line 109 | 08007090 | FUN_08006b48(0x390,DAT_08007204,8); | FUN_08006b48(0x390,DAT_08007204,8); | VERIFIED_STATIC |
| [MODE-72] | MODE | decomp | verified-run/evidence/decompiled/08007090.c | line 110 | 08007090 | FUN_0800a0c0(*pcVar6); | FUN_0800a0c0(*pcVar6); | VERIFIED_STATIC |
| [MODE-73] | MODE | lit | verified-run/input/flash_64k.bin | offset 0x7208; addr 08007208 |  | u32 = 0x20000003 | saved mode shadow | VERIFIED_STATIC |
| [MODE-74] | MODE | instr | verified-run/evidence/listing.tsv | line 8244; addr 080071c8 | 08007090 | strb r0,[r1,#0x0] | save applied mode shadow; refs=20000003:WRITE | VERIFIED_STATIC |
| [GPIO-01] | GPIO | instr | verified-run/evidence/listing.tsv | line 8259; addr 0800720c | 0800720c | push {r4,r5,r6,lr} | key scan entry | VERIFIED_STATIC |
| [GPIO-02] | GPIO | instr | verified-run/evidence/listing.tsv | line 8264; addr 08007216 | 0800720c | mov r0,r6 | GPIOB base for IDR; refs=40010c00:PARAM | VERIFIED_STATIC |
| [GPIO-03] | GPIO | instr | verified-run/evidence/listing.tsv | line 8265; addr 08007218 | 0800720c | bl 0x08006690 | read GPIOB IDR; refs=08006690:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-04] | GPIO | instr | verified-run/evidence/listing.tsv | line 8270; addr 08007226 | 0800720c | bl 0x0800617e | 20 ms re-read compare; refs=0800617e:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-05] | GPIO | instr | verified-run/evidence/listing.tsv | line 8276; addr 08007238 | 0800720c | and r0,r0,#0xc000 | and r0,r0,#0xc000 (PB15/PB14 mask) | VERIFIED_STATIC |
| [GPIO-06] | GPIO | decomp | verified-run/evidence/decompiled/0800720c.c | line 20 | 0800720c | 0xc000 | uVar1 = (undefined2)(uVar4 & 0xc000); | VERIFIED_STATIC |
| [GPIO-07] | GPIO | lit | verified-run/input/flash_64k.bin | offset 0x724C; addr 0x0800724C |  | 0x40010C00 | GPIOB base in 0800720c | VERIFIED_STATIC |
| [GPIO-08] | GPIO | instr | verified-run/evidence/listing.tsv | line 15652; addr 0800c37c | 0800c1ec | ldr r0,[0x0800c454] | literal 0x40011000 = GPIOC; refs=0800c454:READ 40011000:PARAM | VERIFIED_STATIC |
| [GPIO-09] | GPIO | lit | verified-run/input/flash_64k.bin | offset 0xC454; addr 0x0800C454 |  | 0x40011000 | GPIOC base in main | VERIFIED_STATIC |
| [GPIO-10] | GPIO | instr | verified-run/evidence/listing.tsv | line 15653; addr 0800c37e | 0800c1ec | bl 0x08006690 | read GPIOC IDR; refs=08006690:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-11] | GPIO | decomp | verified-run/evidence/decompiled/0800c1ec.c | line 126 | 0800c1ec | uVar12 = FUN_08006690(DAT_0800c454); | uVar12 = FUN_08006690(DAT_0800c454); | VERIFIED_STATIC |
| [GPIO-12] | GPIO | instr | verified-run/evidence/listing.tsv | line 15656; addr 0800c386 | 0800c1ec | ldrh r0,[r6,#0xc] | PC13 high branch reads counter; refs=2000000c:READ | VERIFIED_STATIC |
| [GPIO-13] | GPIO | instr | verified-run/evidence/listing.tsv | line 15659; addr 0800c38c | 0800c1ec | strh r0,[r6,#0xc] | increment high counter; refs=2000000c:WRITE | VERIFIED_STATIC |
| [GPIO-14] | GPIO | instr | verified-run/evidence/listing.tsv | line 15663; addr 0800c396 | 0800c1ec | strh r4,[r6,#0xa] | clear low counter; refs=2000000a:WRITE | VERIFIED_STATIC |
| [GPIO-15] | GPIO | instr | verified-run/evidence/listing.tsv | line 15664; addr 0800c398 | 0800c1ec | bl 0x08007250 | only side effect: LED/preset pattern update; refs=08007250:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-16] | GPIO | instr | verified-run/evidence/listing.tsv | line 15699; addr 0800c3e8 | 0800c1ec | ldrh r0,[r6,#0xa] | PC13 low branch reads counter; refs=2000000a:READ | VERIFIED_STATIC |
| [GPIO-17] | GPIO | instr | verified-run/evidence/listing.tsv | line 15702; addr 0800c3ee | 0800c1ec | strh r0,[r6,#0xa] | increment low counter; refs=2000000a:WRITE | VERIFIED_STATIC |
| [GPIO-18] | GPIO | instr | verified-run/evidence/listing.tsv | line 6928; addr 080063f8 | 080063f8 | push {r4,lr} | EXTI9_5 handler entry (reads G0[0]) | VERIFIED_STATIC |
| [GPIO-19] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x509C; len 4; addr 0x0800509C |  | f9630008 | IRQ23 (EXTI9_5) vector -> 0x080063f9; text='ùc\x00\x08' | VERIFIED_STATIC |
| [GPIO-20] | GPIO | instr | verified-run/evidence/listing.tsv | line 6933; addr 08006404 | 080063f8 | ldr r0,[0x08006420] | EXTI9_5 reads pointer to G0[0]; refs=08006420:READ | VERIFIED_STATIC |
| [GPIO-21] | GPIO | instr | verified-run/evidence/listing.tsv | line 6934; addr 08006406 | 080063f8 | ldrb r0,[r0,#0x0] | ONLY EXTI handler that reads G0[0]; refs=200019d8:READ | VERIFIED_STATIC |
| [GPIO-22] | GPIO | instr | verified-run/evidence/listing.tsv | line 6935; addr 08006408 | 080063f8 | cmp r0,#0x2 | compares G0[0] with 2 | VERIFIED_STATIC |
| [GPIO-23] | GPIO | instr | verified-run/evidence/listing.tsv | line 6936; addr 0800640a | 080063f8 | bls 0x08006412 | if G0[0] <= 2 skip; refs=08006412:CONDITIONAL_JUMP | VERIFIED_STATIC |
| [GPIO-24] | GPIO | instr | verified-run/evidence/listing.tsv | line 6939; addr 08006410 | 080063f8 | strb r0,[r1,#0x0] | sets RAM flag 0x20000024 when G0[0]>2; refs=20000024:WRITE | VERIFIED_STATIC |
| [GPIO-25] | GPIO | instr | verified-run/evidence/listing.tsv | line 6942; addr 08006418 | 080063f8 | b.w 0x08006428 | clear EXTI line 5 pending; refs=08006428:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-26] | GPIO | decomp | verified-run/evidence/decompiled/080063f8.c | line 9 | 080063f8 | if (2 < *DAT_08006420) | if (2 < *DAT_08006420) { | VERIFIED_STATIC |
| [GPIO-27] | GPIO | decomp | verified-run/evidence/decompiled/080063f8.c | line 10 | 080063f8 | *DAT_08006424 = 1; | *DAT_08006424 = 1; | VERIFIED_STATIC |
| [GPIO-28] | GPIO | instr | verified-run/evidence/listing.tsv | line 6737; addr 080061e0 | 080061e0 | push {r4,lr} | EXTI0 (IRQ6) handler entry | VERIFIED_STATIC |
| [GPIO-29] | GPIO | instr | verified-run/evidence/listing.tsv | line 6756; addr 0800620a | 080061e0 | strb r2,[r1,#0x2] | writes shared state at 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [GPIO-30] | GPIO | instr | verified-run/evidence/listing.tsv | line 6762; addr 08006216 | 080061e0 | ldrh r0,[r1,#0x8] | updates shared counter 0x2000003c; refs=2000003c:READ | VERIFIED_STATIC |
| [GPIO-31] | GPIO | instr | verified-run/evidence/listing.tsv | line 6764; addr 0800621a | 080061e0 | strh r0,[r1,#0x8] | writes counter; refs=2000003c:WRITE | VERIFIED_STATIC |
| [GPIO-32] | GPIO | instr | verified-run/evidence/listing.tsv | line 6747; addr 080061f8 | 080061e0 | ldrh r0,[r1,#0xa] | reads 0x2000003e; refs=2000003e:READ | VERIFIED_STATIC |
| [GPIO-33] | GPIO | instr | verified-run/evidence/listing.tsv | line 6805; addr 080062a2 | 0800628c | bl 0x08006696 | EXTI1 handler reads GPIOA pin via 08006696; refs=08006696:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-34] | GPIO | instr | verified-run/evidence/listing.tsv | line 6854; addr 08006320 | 08006320 | push {r4,lr} | EXTI2 handler entry | VERIFIED_STATIC |
| [GPIO-35] | GPIO | instr | verified-run/evidence/listing.tsv | line 6873; addr 0800634a | 08006320 | strb r2,[r1,#0x2] | writes shared state 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [GPIO-36] | GPIO | instr | verified-run/evidence/listing.tsv | line 6891; addr 0800638c | 0800638c | push {r4,lr} | EXTI4 handler entry | VERIFIED_STATIC |
| [GPIO-37] | GPIO | instr | verified-run/evidence/listing.tsv | line 6910; addr 080063b6 | 0800638c | strb r2,[r1,#0x2] | writes shared state 0x20000036; refs=20000036:WRITE | VERIFIED_STATIC |
| [GPIO-38] | GPIO | instr | verified-run/evidence/listing.tsv | line 6774; addr 0800624c | 0800624c | push {r4,lr} | EXTI15_10 handler entry | VERIFIED_STATIC |
| [GPIO-39] | GPIO | instr | verified-run/evidence/listing.tsv | line 6780; addr 0800625c | 0800624c | bl 0x08006428 | clear pending helper; refs=08006428:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-40] | GPIO | instr | verified-run/evidence/listing.tsv | line 7298; addr 080067ee | 080067e0 | movs r0,#0xa0 | address byte 0xa0 (EEPROM write, 7-bit 0x50) | VERIFIED_STATIC |
| [GPIO-41] | GPIO | instr | verified-run/evidence/listing.tsv | line 7299; addr 080067f0 | 080067e0 | bl 0x08006a68 | send address byte; refs=08006a68:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-42] | GPIO | instr | verified-run/evidence/listing.tsv | line 7477; addr 080069d2 | 080069a0 | movs r0,#0xa1 | address byte 0xa1 (EEPROM read) | VERIFIED_STATIC |
| [GPIO-43] | GPIO | instr | verified-run/evidence/listing.tsv | line 7478; addr 080069d4 | 080069a0 | bl 0x08006a68 | send address byte; refs=08006a68:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-44] | GPIO | decomp | verified-run/evidence/decompiled/080067e0.c | line 12 | 080067e0 | FUN_08006a68(0xa0); | FUN_08006a68(0xa0); | VERIFIED_STATIC |
| [GPIO-45] | GPIO | decomp | verified-run/evidence/decompiled/080069a0.c | line 20 | 080069a0 | FUN_08006a68(0xa1); | FUN_08006a68(0xa1); | VERIFIED_STATIC |
| [GPIO-46] | GPIO | instr | verified-run/evidence/listing.tsv | line 7562; addr 08006aa4 | 08006aa4 | push {lr} | bit-bang helper entry | VERIFIED_STATIC |
| [GPIO-47] | GPIO | instr | verified-run/evidence/listing.tsv | line 7563; addr 08006aa6 | 08006aa4 | ldr r0,[0x08006ad8] | load GPIOB ODR (+0x10) via literal 0x08006ad8; set 0x80 then 0x40; refs=08006ad8:READ 40010c10:PARAM | VERIFIED_STATIC |
| [GPIO-48] | GPIO | instr | verified-run/evidence/listing.tsv | line 7540; addr 08006a6e | 08006a68 | ldr r3,[0x08006aa0] | GPIOB BRR (+0x14) used for bit-bang; refs=08006aa0:READ 40010c14:PARAM | VERIFIED_STATIC |
| [GPIO-49] | GPIO | lit | verified-run/input/flash_64k.bin | offset 0x6AA0; addr 0x08006AA0 |  | 0x40010C14 | GPIOB BRR for I2C bit-bang | VERIFIED_STATIC |
| [GPIO-50] | GPIO | decomp | verified-run/evidence/decompiled/080069a0.c | line 15 | 080069a0 | FUN_08006a68(param_3 >> 8); | FUN_08006a68(param_3 >> 8); | VERIFIED_STATIC |
| [GPIO-51] | GPIO | instr | verified-run/evidence/listing.tsv | line 8201; addr 08007166 | 08007090 | strb r4,[r5,#0xa] | key 0x4000 writes preset index; refs=2000020c:WRITE | VERIFIED_STATIC |
| [GPIO-52] | GPIO | lit | verified-run/input/flash_64k.bin | offset 0x7348; addr 0x08007348 |  | 0x2000020C | preset index | VERIFIED_STATIC |
| [GPIO-53] | GPIO | instr | verified-run/evidence/listing.tsv | line 15694; addr 0800c3dc | 0800c1ec | bl 0x08007370 | main calls preset loader; refs=08007370:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [GPIO-54] | GPIO | decomp | verified-run/evidence/decompiled/0800c1ec.c | line 156 | 0800c1ec | FUN_08007370(); | FUN_08007370(); | VERIFIED_STATIC |
| [GPIO-55] | GPIO | instr | verified-run/evidence/listing.tsv | line 15696; addr 0800c3e2 | 0800c1ec | strb r4,[r5,#0x0] | main resets preset index after load; refs=2000020c:WRITE | VERIFIED_STATIC |
| [GPIO-56] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x5058; len 4; addr 0x08005058 |  | e1610008 | IRQ6 (EXTI0) vector -> 0x080061e1; text='áa\x00\x08' | VERIFIED_STATIC |
| [GPIO-57] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x505C; len 4; addr 0x0800505C |  | 8d620008 | IRQ7 (EXTI1) vector -> 0x0800628d; text='\x8db\x00\x08' | VERIFIED_STATIC |
| [GPIO-58] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x5060; len 4; addr 0x08005060 |  | 21630008 | IRQ8 (EXTI2) vector -> 0x08006321; text='!c\x00\x08' | VERIFIED_STATIC |
| [GPIO-59] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x5068; len 4; addr 0x08005068 |  | 8d630008 | IRQ10 (EXTI4) vector -> 0x0800638d; text='\x8dc\x00\x08' | VERIFIED_STATIC |
| [GPIO-60] | GPIO | bytes | verified-run/input/flash_64k.bin | offset 0x50E0; len 4; addr 0x080050E0 |  | 4d620008 | IRQ40 (EXTI15_10) vector -> 0x0800624d; text='Mb\x00\x08' | VERIFIED_STATIC |
| [AT-01] | AT | instr | verified-run/evidence/listing.tsv | line 13117; addr 0800a75a | 0800a1a0 | bl 0x080087fc | A1 field3=0x41 calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-02] | AT | instr | verified-run/evidence/listing.tsv | line 13115; addr 0800a756 | 0800a1a0 | ldr r1,[0x0800aa3c] | AT name literal pointer = 0x08008015 ['DSP Audio']; refs=0800aa3c:READ 08008015:PARAM | VERIFIED_STATIC |
| [AT-03] | AT | lit | verified-run/input/flash_64k.bin | offset 0xAA3C; addr 0x0800AA3C |  | 0x08008015 | pointer to ASCII 'DSP Audio' | VERIFIED_STATIC |
| [AT-04] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8015; len 10; addr 0x08008015 |  | 44535020417564696f00 | DSP Audio\0; text='DSP Audio\x00' | VERIFIED_STATIC |
| [AT-05] | AT | instr | verified-run/evidence/listing.tsv | line 13145; addr 0800a7a0 | 0800a1a0 | bl 0x080087fc | A1 field3=0x42 calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-06] | AT | instr | verified-run/evidence/listing.tsv | line 13118; addr 0800a75e | 0800a1a0 | ldrb r0,[r7,#0xf] | checks AT success flag state+0xf == 1; refs=2000016d:READ | VERIFIED_STATIC |
| [AT-07] | AT | instr | verified-run/evidence/listing.tsv | line 10174; addr 0800864e | 0800802c | bl 0x080087fc | A2 handler calls AT helper; refs=080087fc:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-08] | AT | instr | verified-run/evidence/listing.tsv | line 13114; addr 0800a754 | 0800a1a0 | movs r2,#0x1 | A1 0x41 branch loads params r2=1 r1=[aa3c] r0=0 | VERIFIED_STATIC |
| [AT-09] | AT | instr | verified-run/evidence/listing.tsv | line 13143; addr 0800a79c | 0800a1a0 | mov r1,sp | A1 0x42 branch loads params r2=1 r1=buffer r0=0 | VERIFIED_STATIC |
| [AT-10] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 21 | 080087fc | *(undefined *)(DAT_08008960 + 0xf) = 1; | *(undefined *)(DAT_08008960 + 0xf) = 1; | VERIFIED_STATIC |
| [AT-11] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 22 | 080087fc | FUN_08007f20(&DAT_08008964 | FUN_08007f20(&DAT_08008964,&DAT_0800895c,100,1); | VERIFIED_STATIC |
| [AT-12] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 24 | 080087fc | FUN_08007f20(&DAT_08008970 | bVar3 = FUN_08007f20(&DAT_08008970,&DAT_0800896c,500,1); | VERIFIED_STATIC |
| [AT-13] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 44 | 080087fc | FUN_08007f20(s_AT_FTCPTO_300_080089c0 | bVar3 = FUN_08007f20(s_AT_FTCPTO_300_080089c0,&DAT_08008974,6000,1); | VERIFIED_STATIC |
| [AT-14] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 46 | 080087fc | FUN_08007f20(s_AT_FMAXSK_1_080089d0 | bVar3 = FUN_08007f20(s_AT_FMAXSK_1_080089d0,&DAT_08008974,6000,1); | VERIFIED_STATIC |
| [AT-15] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 48 | 080087fc | FUN_08007f20(s_AT_RELD_08008978 | bVar3 = FUN_08007f20(s_AT_RELD_08008978,&DAT_08008974,7000,1); | VERIFIED_STATIC |
| [AT-16] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 56 | 080087fc | FUN_08007f20(s_AT_FASSID_08008990 | bVar3 = FUN_08007f20(s_AT_FASSID_08008990,puVar2,4000,0); | VERIFIED_STATIC |
| [AT-17] | AT | decomp | verified-run/evidence/decompiled/080087fc.c | line 58 | 080087fc | FUN_08007f20(s_AT_ENTM_0800899c | FUN_08007f20(s_AT_ENTM_0800899c,&DAT_0800895c,100,1); | VERIFIED_STATIC |
| [AT-18] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8964; len 4; addr 0x08008964 |  | 41542b0a | AT+\n; text='AT+\n' | VERIFIED_STATIC |
| [AT-19] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8970; len 3; addr 0x08008970 |  | 2b2b2b | +++; text='+++' | VERIFIED_STATIC |
| [AT-20] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8974; len 4; addr 0x08008974 |  | 2b6f6b00 | +ok\0; text='+ok\x00' | VERIFIED_STATIC |
| [AT-21] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8978; len 8; addr 0x08008978 |  | 41542b52454c440a | AT+RELD\n; text='AT+RELD\n' | VERIFIED_STATIC |
| [AT-22] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x8990; len 10; addr 0x08008990 |  | 41542b4641535349440a | AT+FASSID\n; text='AT+FASSID\n' | VERIFIED_STATIC |
| [AT-23] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x899C; len 8; addr 0x0800899C |  | 41542b454e544d0a | AT+ENTM\n; text='AT+ENTM\n' | VERIFIED_STATIC |
| [AT-24] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x89AC; len 11; addr 0x080089AC |  | 41542b4641535349443d00 | AT+FASSID=\0; text='AT+FASSID=\x00' | VERIFIED_STATIC |
| [AT-25] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x89C0; len 14; addr 0x080089C0 |  | 41542b46544350544f3d3330300a | AT+FTCPTO=300\n; text='AT+FTCPTO=300\n' | VERIFIED_STATIC |
| [AT-26] | AT | bytes | verified-run/input/flash_64k.bin | offset 0x89D0; len 12; addr 0x080089D0 |  | 41542b464d4158534b3d310a | AT+FMAXSK=1\n; text='AT+FMAXSK=1\n' | VERIFIED_STATIC |
| [AT-27] | AT | instr | verified-run/evidence/listing.tsv | line 9507; addr 08007f40 | 08007f20 | bl 0x08009a24 | sends bytes via USART1 TX helper 08009a24; refs=08009a24:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-28] | AT | instr | verified-run/evidence/listing.tsv | line 11892; addr 08009a26 | 08009a24 | ldr r4,[0x08009a48] | USART1 TX 08009a24 base literal 0x40013800; refs=08009a48:READ | VERIFIED_STATIC |
| [AT-29] | AT | lit | verified-run/input/flash_64k.bin | offset 0x9A48; addr 0x08009A48 |  | 0x40013800 | USART1 base in 08009a24 (AT TX) | VERIFIED_STATIC |
| [AT-30] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 16 | 08007f20 | FUN_08009a24(); | FUN_08009a24(); | VERIFIED_STATIC |
| [AT-31] | AT | instr | verified-run/evidence/listing.tsv | line 9504; addr 08007f38 | 08007f20 | bl 0x08005156 | memset 0x20000732, 0x50; refs=08005156:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-32] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 14 | 08007f20 | FUN_08005156(DAT_08007fd4,0x50); | FUN_08005156(DAT_08007fd4,0x50); | VERIFIED_STATIC |
| [AT-33] | AT | instr | verified-run/evidence/listing.tsv | line 9503; addr 08007f36 | 08007f20 | ldr r0,[0x08007fd4] | echo buffer base read (symbol DAT_08007fd4); refs=08007fd4:READ 20000732:PARAM | VERIFIED_STATIC |
| [AT-34] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 23 | 08007f20 | iVar1 = DAT_08007fd4; | iVar1 = DAT_08007fd4; | VERIFIED_STATIC |
| [AT-35] | AT | lit | verified-run/input/flash_64k.bin | offset 0x7FD4; addr 0x08007FD4 |  | 0x20000732 | AT echo buffer; only literal in flash | VERIFIED_STATIC |
| [AT-36] | AT | instr | verified-run/evidence/listing.tsv | line 9532; addr 08007f8c | 08007f20 | bl 0x08005192 | memcmp echo buffer at running offset; refs=08005192:UNCONDITIONAL_CALL | VERIFIED_STATIC |
| [AT-37] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 30 | 08007f20 | FUN_08005192(iVar1 + uVar5,param_2,uVar6); | iVar4 = FUN_08005192(iVar1 + uVar5,param_2,uVar6); | VERIFIED_STATIC |
| [AT-38] | AT | decomp | verified-run/evidence/decompiled/08007f20.c | line 26 | 08007f20 | FUN_0800614e(200); | FUN_0800614e(200); | VERIFIED_STATIC |
| [AT-39] | AT | instr | verified-run/evidence/listing.tsv | line 11491; addr 080095dc | 08009558 | strh r0,[r1,#0x0] | TIM2 stores incremented 0x20000182 timeout counter; refs=20000182:WRITE | VERIFIED_STATIC |
| [AT-40] | AT | instr | verified-run/evidence/listing.tsv | line 9520; addr 08007f68 | 08007f20 | ldrh.w r0,[r9,#0x24] | reads TIM2 timeout counter; refs=20000182:READ | VERIFIED_STATIC |
| [CLOSE-01] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019a6 |  | 08006e0e,0800877a,0800a968,0800a9ae | every listing row referencing 0x200019a6 | VERIFIED_STATIC |
| [CLOSE-02] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019e8 |  | 08006c64,080085bc,0800a680,0800a69e | every listing row referencing 0x200019e8 | VERIFIED_STATIC |
| [CLOSE-03] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019da |  | 08006e90,08006f6c,08009c8a,08009c90,08009c94,08009c9a | every listing row referencing 0x200019da (G0[2]) | VERIFIED_STATIC |
| [CLOSE-04] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019db |  | 08006c5e,0800b10e,0800b7fe | every listing row referencing 0x200019db (G0[3]) | VERIFIED_STATIC |
| [CLOSE-05] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019d9 |  | 08006c44,0800858c,0800a580,0800a58e,0800a60c | every listing row referencing 0x200019d9 (G0[1]) | VERIFIED_STATIC |
| [CLOSE-06] | CLOSE | xref | verified-run/evidence/listing.tsv | all rows; refs contains 200019e6 |  | 08006c5c,08006f5c,080089f0,080089f6,08008a3e,080099a6,0800a0c8,0800a0d0,0800a134,0800b800,0800b804,0800b890 | every listing row referencing 0x200019e6 (G1[6]) | VERIFIED_STATIC |
| [CLOSE-07] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 20000170 |  | 0800583a 08005848 08005896 080058a4 080058ce 08007d82 08007d88 08009888 | writer closure: 08007d88 is the only write of state+0x12; other hits are reads/compares | VERIFIED_STATIC |
| [CLOSE-08] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 20000732 |  | 08007f36 08007f84 | AT echo buffer: only two refs in whole listing, both in 08007f20; no writer anywhere | VERIFIED_STATIC |
| [CLOSE-09] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 2000000a |  | 08000ef6 08000ff6 08001062 08003d0c 0800c396 0800c3e8 0800c3ee 0800c3f4 | PC13 low counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region | VERIFIED_STATIC |
| [CLOSE-10] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 2000000c |  | 08000ef2 08000ff2 0800105e 08003d0a 0800c386 0800c38c 0800c392 0800c3e6 | PC13 high counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region | VERIFIED_STATIC |
| [CLOSE-11] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 2000003c |  | 08000ee8 08000eec 08001006 0800100a 08001072 08001076 080015c6 08006216 0800621a 08006338 0800633c 080063a4 080063a8 08006fb8 | shared EXTI counter refs: handlers + bootloader only | VERIFIED_STATIC |
| [CLOSE-12] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 2000003e |  | 080061f8 080061fc 08006356 0800635a 080063c2 080063c6 08006fbc | shared EXTI flag refs: handlers + bootloader only | VERIFIED_STATIC |
| [CLOSE-13] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 20000036 |  | 08000efa 08000ffa 08001066 0800620a 0800634a 080063b6 | shared EXTI status refs: handlers + bootloader only | VERIFIED_STATIC |
| [CLOSE-14] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 20000024 |  | 08003018 08003044 0800304e 08003066 0800306e 08003080 08003088 080030a2 080030a8 0800311a 0800640c 08006410 | EXTI9_5 flag refs: bootloader main 08002f58 reads/writes + app handler 08006410 writes; no app reader | VERIFIED_STATIC |
| [CLOSE-15] | CLOSE | absent_refs | verified-run/evidence/listing.tsv | refs regex 400054\|400058 |  | 0 | no listing row references an I2C controller base (I2C1 0x40005400 / I2C2 0x40005800); the only bus code is the PB6/PB7 GPIO bit-bang | VERIFIED_STATIC |
| [CLOSE-16] | CLOSE | strings_absent | verified-run/input/flash_64k.bin | bytes regex bluetooth\|rca\|ats2825\|esp\|aux\|spdif\|usb\|bt |  | 0 | case-insensitive raw byte search of the whole 64 KiB image: no source-name string exists in the firmware, so no name table can be cited | VERIFIED_STATIC |
| [CLOSE-17] | CLOSE | ghidra_absent | verified-run/evidence/ghidra_functions.csv | entries 08005750 080057f0 08006168 |  | 0 | the three entries used by the USART3 TX chain / delay tail have no row in ghidra_functions.csv | VERIFIED_STATIC |
| [CLOSE-18] | CLOSE | ghidra | verified-run/evidence/ghidra_functions.csv | entry 0800569c; field body_bytes |  | 152 | Ghidra boundary table gives 0800569c a 152-byte body and calls interior 080056e0; that is why decompiled/0800569c.c merges 08005750/080057f0 | VERIFIED_STATIC |
| [CLOSE-19] | CLOSE | ghidra | verified-run/evidence/ghidra_functions.csv | entry 080058c4; field callers |  | 08005836 08005892 | 080058c4 callers are the bl sites inside the unlisted 080057f0 block | VERIFIED_STATIC |
| [CLOSE-20] | CLOSE | ghidra | verified-run/evidence/ghidra_functions.csv | entry 08006198; field callers |  | EMPTY | tag-0 USB feeder 08006198 has no caller row in ghidra_functions.csv (statically unreachable) | VERIFIED_STATIC |
| [CLOSE-21] | CLOSE | absent_refs | verified-run/evidence/listing.tsv | refs regex 08006198 |  | 0 | no listing row has 08006198 in its references cell: no bl/b/b.w target and no flash pointer into the tag-0 USB feeder | VERIFIED_STATIC |
| [CLOSE-22] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 08005750 |  | 080098cc | the tag-6 USART3 chunk sender 08005750 is referenced from exactly one listing row: the tag-6 tail branch | VERIFIED_STATIC |
| [CLOSE-23] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 080057f0 |  | 080098bc | the 080057f0 block is referenced from exactly one listing row: the unreachable tag-3/4/5 tail branch | VERIFIED_STATIC |
| [CLOSE-24] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 08006168 |  | 08009a42,08009aae | the delay tail 08006168 (no decompiled file) is referenced only from two delay call sites (one of them the USART3 TX primitive) | VERIFIED_STATIC |
| [CLOSE-25] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 08007d78 |  | 080061b6,08009c24,08009cf8 | the shared frame collector FUN_08007d78 has exactly three call sites in the listing: tag 0 (USB feeder), tag 2 (USART1), tag 6 (USART3) | VERIFIED_STATIC |
| [CLOSE-26] | CLOSE | xref | verified-run/evidence/listing.tsv | xref 0800a0c0 |  | 080071c0,08008f2c,0800a616,0800b260,0800b652,0800b6c6,0800c35c,0800c376 | all 8 call sites of the mode-apply FUN_0800a0c0: startup 08008f2c, A1/09/02 0800a616, panel sub 02/09/0A 0800b260/0800b652/0800b6c6, local key 080071c0, PB8 override 0800c35c/0800c376 | VERIFIED_STATIC |
<!-- END SYNTHESIS CITATION REGISTER -->
