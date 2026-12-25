# ZAC-009 (MLPH-EV1.03) — Input-source static analysis, Track A evidence consolidation

**Status:** Track A deliverable (static-only). Consolidated, re-derived and cited
evidence for the G0/G1/G2 globals, the 50-byte blob at `0x200019A6` / EEPROM
`0x355`, the USB HID `A1`/`A2` group-09 dispatch, and the USART1 handler chain at
`0x08009C04`.

**Method constraint:** static analysis only. No hardware was connected, no USB /
UART / HID traffic was sent, no firmware was flashed, no EEPROM was written, no
command was fuzzed, no reset/preset action was performed. Every statement below
is derived from `verified-run/` artefacts.

**Machine-readable index:** `python-zac009/docs/input-source-track-a-citations.csv`
(480 rows, one per verified citation).
**Re-derivation tool:** `python-zac009/tools/verify_track_a_citations.py`
(`--emit` rewrites the CSV, `--check-doc` asserts every cite id is referenced
here). Latest run: `OK: 480 citations verified`.

---

## 0. Pinned inputs and citation schema

### 0.1 Inputs (sha256)

| Artefact | sha256 | Cite |
|---|---|---|
| `verified-run/evidence/listing.tsv` (15 706 rows) | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` | [P-01] |
| `verified-run/input/flash_64k.bin` (65 536 B, base `0x08000000`) | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` | [P-02] |
| `verified-run/evidence/ghidra_functions.csv` | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` | [P-03] |

Also used: `verified-run/evidence/decompiled/*.c` (Ghidra pseudo-C, 341 files).

### 0.2 Shared citation schema (as adopted in motion `t_05b803df`)

* **Instruction claim** → `listing.tsv` row: `address` + `enclosing function` +
  verbatim `instruction` + the `references` cell (address:access pairs). The CSV
  records the listing line number for each row.
* **Call edge** → the `bl`/`b.w` VA **plus** the enclosing function, e.g.
  `bl 0x0800a0c0` at `0x0800a616` inside `FUN_0800a1a0` (cite `[A1G0-15]`). A
  call edge is never cited by callee address alone.
* **Literal / `DAT_`** → resolved in `flash_64k.bin`: literal address →
  little-endian u32 value, e.g. `0x08006f74` → `0x200019d8` (`[L-001]`).
* **Decompiled claim** → `decompiled/<func>.c:<line>` with the verbatim source
  text, e.g. `decompiled/08009c04.c:13` → `FUN_08007d78(uVar2,2);` (`[D-I-02]`).
* **Closure claim** (absence of a consumer) → full set of listing addresses whose
  `references` cell contains the symbol, e.g. `xref 0x200019a6` = 4 rows
  (`[X-01]`).
* **Flash byte run** → offset + length + exact hex (`[M-01]`).

### 0.3 Labels (one per claim)

* **VERIFIED_STATIC** — the instruction(s), literal(s), byte(s) or control-flow
  path are exactly as cited in the pinned artefacts. All 474 citations in the
  CSV are `VERIFIED_STATIC`.
* **HYPOTHESIS** — an interpretation of verified static facts that the static
  evidence alone does not prove (marked explicitly in the prose).
* **UNKNOWN-name** — the *name/meaning* of a field or value is not established;
  the byte locations and access paths are known, the semantic label is not.

---

## 1. Consolidated evidence

### 1.1 G0/G1/G2 — address map (VERIFIED_STATIC)

| Block | RAM | EEPROM | Size | Factory bytes written by `FUN_08006bc4` | Cites |
|---|---|---|---|---|---|
| G0 | `0x200019D8` | `0x390` | 8 | `[0]=0x04`, `[1]=0x00`, `[3]=0x00`; `[2]` set later by the restore tail; `[4..7]` not explicitly stored | [R-08] [R-09] [R-10] [R-20] [L-001] |
| G1 | `0x200019E0` | `0x398` | 8 | `0x3C 0x00` (word0 = `0x003C`), `[2]=0x19`, `[3]=0x00`, `[4]=0x00`, `[5]=0x32`, `[6]=0x01`; `[7]` not stored | [R-11] [R-12] [R-13] [R-14] [R-15] [R-16] [R-17] [R-18] [R-19] [L-007] |
| G2 | `0x200019E8` | `0x3A0` | 8 | `06 0C 0F 12 16 17 00 00` | [R-21] [R-22] [R-23] [R-24] |

* The three blocks are **contiguous, 24 bytes total**: the restore path reads
  `0x18` bytes from EEPROM `0x390` into `0x200019D8` (`movs r2,#0x18` [R-42],
  literal `0x08006f74` → `0x200019d8` [R-43] [L-001], `mov.w r0,#0x390` [R-44],
  `bl 0x08006a10` at `0x08006e7e` in `FUN_08006bc4` [R-45]; decompiled
  `FUN_08006a10(0x390,DAT_08006f74,0x18);` [D-R04]).
* The factory path writes the same 24 bytes back to EEPROM `0x390`
  (`0x08006c82`–`0x08006c8a`, `bl 0x08006b48` at `0x08006c8a` in `FUN_08006bc4`)
  [R-25] [R-26] [R-27] [R-28], decompiled [D-R01].
* G1 EEPROM `0x398`: literal `0x0800aa1c` → `0x200019e0` [L-007], `bl 0x08006b48`
  at `0x0800a65e` in `FUN_0800a1a0` [A1G1-04] [A1G1-05] [A1G1-06].
* G2 EEPROM `0x3A0`: literal `0x0800aa1c` + 8 = `0x200019e8` [A1G2-04]
  [A1G2-05], `bl 0x08006b48` at `0x0800a6a4` in `FUN_0800a1a0` [A1G2-06]
  [A1G2-07].

### 1.2 Factory / restore entry (`FUN_08006bc4`, VA `0x08006bc4`)

Call chain (VERIFIED_STATIC):

* main loop `FUN_0800c1ec` is reached by `bx r0` at `0x080050f6` (enclosing
  function `080050f4`), literal `[0x080050f8]` = `0x0800c1ed` (Thumb bit set)
  [C-001] [V-02].
* `bl 0x08008cc4` at `0x0800c1fe` in `FUN_0800c1ec` [C-002].
* `bl 0x08006bc4` at `0x08008e78` in `FUN_08008cc4` [C-003].

Inside `FUN_08006bc4`:

* **EEPROM magic check:** reads bytes 1, 2, 3 via `bl 0x08006a10` (0x08006bd2
  [R-01], 0x08006bf8 [R-04], 0x08006c0a [R-06]) and compares with `0xba`
  [R-02] [R-03], `0xbb` [R-05], `0xbc` [R-07]; only on mismatch does the factory
  block run (label `0x08006bf0` → `0x08006cf0`).
* **Factory block:** G0 store set [R-08]–[R-10], [R-20]; G1 store set
  [R-11]–[R-19]; G2 store set [R-21]–[R-24]; EEPROM 24-byte write [R-25]–[R-28];
  then the 50-byte blob template write (see §1.7) and magic bytes `0xBA`, `0xBB`,
  `0xBC` written to EEPROM 1, 2, 3 (`bl 0x08006b48` at 0x08006de4 / 0x08006df2
  [R-34], 0x08006e00 [R-36]; `movs r0,#0xba` [R-33], `movs r0,#0xbc` [R-35]).
* **Common restore tail (runs on both paths):**
  * delay, read 50 bytes EEPROM `0x355` → `0x200019A6` [R-37]–[R-41] (§1.7);
  * read 24 bytes EEPROM `0x390` → `0x200019D8` [R-42]–[R-45];
  * `bl 0x08006696` at `0x08006e88` in `FUN_08006bc4` with `GPIOA` `0x40010800`
    [R-46] [L-004] and mask `0x8000` (PA15) [R-47]; both branch targets store
    `r6` (=1) into G0[2] (`0x08006e90` when non-zero [R-49], `0x08006f6c` when
    zero [R-48] [R-50]; decompiled `puVar2[2] = 1;` [D-R05]);
  * `G1[6] = 1` at `0x08006f5c` (`strb r6,[r5,#0xe]`) [R-51] [D-R06].

### 1.3 G0 fields (8 bytes at RAM `0x200019D8`, EEPROM `0x390`)

| Byte | Access paths found (VERIFIED_STATIC) | Name |
|---|---|---|
| `G0[0]` | factory `=0x04` [R-08] [R-09]; restore 24-byte read [R-45]; USB `A1/09/02` 8-byte copy [A1G0-05] [A1G0-06] [A1G0-11]; panel `A1` sub `0x02` sets it from request byte at `0x200007d5` [PP-11] [PM2-01] [PM2-02] [PM2-03] [PM2-04]; panel sub `0x09` decrements if `>1` [PM9-01]–[PM9-06]; sub `0x0A` increments if `<3` [PMA-01]–[PMA-06]; main-loop PB8 override sets `0x02` and restores the saved value [PB8-04]–[PB8-10]; local key toggles `1→3` else `1` [LK-01]–[LK-07]. Sent to the peer as USART2 group 9 record 0 [S-07]–[S-15]. Read back by USB `A2/09/02` [A2G0-01]–[A2G0-05] and echoed by `A2/09/03` [A2G3-01] [A2G3-02]. | **UNKNOWN-name** (see §3) |
| `G0[1]` | xref closure `0x200019d9` = exactly 5 rows [X-05]: factory write [R-10]; `A2/09/02` 8-byte read loop (`0x0800858c`, row [A2G0-03]); `A1/09/02` old-value read [A1G0-03]; `A1/09/02` 8-byte copy [A1G0-05]; `A1/09/02` unchanged-compare read [A1G0-18] (old value saved to the shadow at [A1G0-04]). No logic consumer. | **UNKNOWN-name** |
| `G0[2]` | xref closure `0x200019da` = exactly 6 rows [X-03]: restore writes `1` at `0x08006e90` / `0x08006f6c` [R-49] [R-50] [D-R05]; USART2 IRQ handler saves the peer frame byte (`payload[14]` at `0x200007f8` [U2-06]) to `0x200001c2` [U2-07] [U2-08] and does `tst r0,#0x30` [U2-09]: sets bit1 (`orr …, #2`) [U2-10] [U2-11] [U2-12] or clears bit1 (`bic …, #2`) [U2-13] [U2-14] [U2-15]; decompiled `(bVar1 & 0x30)` / `| 2` / `& 0xfd` [D-U2-01] [D-U2-02] [D-U2-03]. | `bit0` = restored flag; `bit1` = peer-status flag (**VERIFIED_STATIC** mechanism); other bit names **UNKNOWN-name** |
| `G0[3]` | xref closure `0x200019db` = exactly 3 rows [X-04]: factory `0` [R-20]; panel `A1` sub `0x23` writes request byte at `0x200007d5` [PP-11] [PM23-01]; panel `A2` sub `0x23` reads it [PM23R-01]. | **UNKNOWN-name** |
| `G0[4..7]` | written only through the two bulk copies: restore 24-byte read [R-45] and USB `A1/09/02` 8-byte copy [A1G0-05]; read by `A2/09/02` [A2G0-03] and by the group-9 serializer [S-08] [S-14]. No other writer/reader in the listing xref sweep of the base pointers (`LITS` rows [L-001] [L-005] [L-018] [L-023]). | **UNKNOWN-name** |

USB `A1/09/02` detail (VERIFIED_STATIC) — dispatch branch at `0x0800a208`
→ `0x0800a57a` [A1-04]–[A1-06], decompiled `param_3 == 2` [D-A1-01]:

* saves the current `G0[0]`, `G0[1]` into the USB context block (`0x2000015e` +
  `0xb` / `0xc` = `0x20000169` / `0x2000016a`) [A1G0-01]–[A1G0-04];
* copies 8 payload bytes from the USB request buffer (`0x200003f2 + 0xe` =
  `0x20000400` [L-057]) into `G0` [A1G0-05] [A1G0-06] [B1-02] [B1-03];
* writes EEPROM `0x390`, 8 bytes [A1G0-07]–[A1G0-11] with literal
  `0x0800a5bc` → `0x200019d8` [L-005];
* compares new `G0[0]` and `G0[1]` with the saved bytes: if either changed →
  `bl 0x0800a0c0` at `0x0800a616` [A1G0-12] [A1G0-13] [A1G0-15] and the new
  mode is saved to `0x20000003` [A1G0-16] [L-011]; if unchanged → sends
  USART2 group 9 record 0 (`movs r2,#0` / `mov r1,r2` / `movs r0,#9` [SG-01]
  [SG-02] [SG-03]) via `bl 0x080098ec` at `0x0800a62a` [A1G0-14] [A1G0-17].

### 1.4 G1 fields (8 bytes at RAM `0x200019E0`, EEPROM `0x398`)

| Byte(s) | Access paths found (VERIFIED_STATIC) | Name |
|---|---|---|
| `G1[0..1]` | u16 level word (factory `0x003C` [R-11] [R-12]); panel `A1` sub `0x03` stores request value [PM3-01], sub `0x07` increments with ceiling `0x42` [PM7-01]–[PM7-07], sub `0x08` decrements with floor `0` [PM8-01]–[PM8-04] (each also sends 9/r1 and writes EEPROM `0x398`); USB `A1/09/05` copies all 8 bytes [A1G1-01] and persists `0x398` [A1G1-04]–[A1G1-06]; read by `A2/09/05` [A2G1-01]–[A2G1-04]; sent as group 9 record 1 [SG-04]–[SG-06] [S-09]–[S-12]. | **UNKNOWN-name** (field role = word0; the raw→dB law is not established by Track A) |
| `G1[2..5]`, `G1[7]` | only restored / copied / serialized (`G1[2]=0x19`, `G1[5]=0x32` from factory [R-13]–[R-18]; `G1[7]` not written by factory). No logic consumer in the checked paths. | **UNKNOWN-name** |
| `G1[6]` | xref closure `0x200019e6` = exactly 12 rows [X-06]: factory `=1` [R-19], restore `=1` [R-51], bulk-resend gate pulse (`0x080089f0`/`0x080089f6`/`0x08008a3e` [BK-01]–[BK-03]), serializer read [S-10], mode-apply clear/restore [MA-01] [MA-02] [MA-10], panel `A1` sub `0x23` clear/restore [PM23-02] [PM23-03] [PM23-07]. **Whenever `G1[6]==0` the serializer forces byte0 of group-9 record 1 to `0`** (`cmp r6,#0x1` [S-09], `ldrb.w r0,[r10,#0xe]` [S-10], `cbnz r5,0x080099b0` [S-11], `movs r7,#0x0` [S-12]; decompiled `puVar2[0xe] == '\0'` [D-S-02]). | gate flag — **VERIFIED_STATIC** mechanism, **HYPOTHESIS** that it means "muted/disabled level" |

USB `A1/09/05` detail (dispatch at `0x0800a4b8`→`0x0800a5a4`→`0x0800a636`,
decompiled `param_3 == 5` [A1-07]–[A1-11] [D-A1-02]):

* copies 8 payload bytes to `G1` (`strb r1,[r2,#0x8]`, `r2` = `0x200019d8`
  base `[L-005]`) [A1G1-01] [A1G1-02];
* `bl 0x080098ec` at `0x0800a652` in `FUN_0800a1a0` with (r0,r1,r2) = (9,0,1)
  [SG-04] [SG-05] [SG-06] [A1G1-03];
* writes EEPROM `0x398` 8 bytes [A1G1-04] [A1G1-05] [A1G1-06];
* sets the dirty triplet `0x200001e4=9`, `0x200001e5=0`, `0x200001e6=1`
  [A1G1-07] [A1G1-08] (literals [L-008] [L-009] [L-010]).

USB `A1/09/06` detail (dispatch at `0x0800a4bc`→`0x0800a5a6`→`0x0800a674`,
decompiled `param_3 == 6` [A1-09]–[A1-12] [D-A1-03]):

* copies 8 payload bytes to `G2` (`strb r1,[r2,#0x10]`) [A1G2-01];
* delay `bl 0x0800614e` (`movs r0,#5`) at `0x0800a68c` [A1G2-02];
* `bl 0x080098ec` at `0x0800a696` with (9,0,2) [SG-07] [SG-08] [SG-09] [A1G2-03];
* writes EEPROM `0x3A0` 8 bytes [A1G2-04]–[A1G2-07];
* **no dirty-triplet write** in this branch (the branch jumps directly to the
  ACK at `0x0800a9b8`), unlike `09/05`.

### 1.5 G2 (8 bytes at RAM `0x200019E8`, EEPROM `0x3A0`)

* Factory bytes `06 0C 0F 12 16 17 00 00` [R-21]–[R-24]; literal `0x08006f74`
  + 0x10 = `0x200019e8`.
* Read by USB `A2/09/06` [A2G2-01]–[A2G2-04] (TBB entry at `0x08008068` →
  `0x0800825a` → `0x080085b4` [A2-03] [A2-04]).
* Written by USB `A1/09/06` [A1G2-01]–[A1G2-07].
* Sent to the peer by the group-9 serializer as record 2 [S-07] [S-08].
* **xref closure `0x200019e8` = exactly 4 rows** [X-02] (`0x08006c64`,
  `0x080085bc`, `0x0800a680`, `0x0800a69e`) → **no MCU consumer / scale / clamp
  / comparison exists** (VERIFIED_STATIC). Byte meanings: **UNKNOWN-name**.

### 1.6 USART2 group-9 serializer `FUN_080098ec` (outgoing G0/G1/G2)

* `cmp r4,#0x1` [S-01], `beq 0x080099ec` [S-02]: groups 1, 2, 3 return
  immediately (VERIFIED_STATIC).
* Header bytes 5A 5A 5A EE 51 01 03… [D-S-03] [D-S-04], length byte `8` [D-S-05].
* Group 9 base pointer loaded from `[0x080099f8]` = `0x200019d8` [S-04]
  [L-023]; record selector `r6`: `cmp r4,#0x9` [S-05], `beq 0x0800999c` [S-06],
  `add.w r0,r10,r6, lsl #0x3` [S-07], `ldrb r7,[r0,r5]` [S-08]: record 0 = G0,
  1 = G1, 2 = G2 (`decompiled` group-9 branch [D-S-01]).
* Gate: for record 1 and byte index 0, if `G1[6]==0` the emitted byte is 0
  [S-09] [S-10] [S-11] [S-12] [D-S-02].
* When record 0, `G0[0]` is copied to the shadow byte `0x200001d7`
  (`ldrb.w r0,[r10,#0x0]` [S-14], `strb r0,[r1,#0x0]` [S-15], literal
  `0x08009a00` → `0x200001d7` [L-025]).
* At entry `0x200001d9` is cleared (`strb r0,[r1,#0x0]` at `0x0800990c`
  [S-03], literal [L-021]).

### 1.7 The 50-byte blob at RAM `0x200019A6` / EEPROM `0x355` (NOT G2)

**Closed xref set:** the symbol `0x200019a6` is referenced by exactly 4 listing
rows [X-01]: `0x08006e0e` (restore address computation), `0x0800877a`
(`A2/09/40` read), `0x0800a968` and `0x0800a9ae` (`A1/09/40` write/flush).
No serializer, no panel handler, no other consumer.

**(a) Restore read (VERIFIED_STATIC).** Action-item range `0x08006E04–0x08006E0E`
contains the setup; the EEPROM read call itself is at `0x08006E14`:

* `0x08006e04`–`0x08006e0a`: delay(`10`) then `ldr r1,[0x08006f74]` [R-37]
  (`[0x08006f74]` = `0x200019d8` [L-001]);
* `0x08006e0c` `movs r2,#0x32` [R-38] (length 50);
* `0x08006e0e` `subs r1,#0x32` → `0x200019A6` [R-39];
* `0x08006e10` `movw r0,#0x355` [R-40];
* `0x08006e14` `bl 0x08006a10` at `0x08006e14` in `FUN_08006bc4` [R-41];
  decompiled `FUN_08006a10(0x355,DAT_08006f74 + -0x32,0x32);` [D-R03].

**(b) Factory template (VERIFIED_STATIC).** Flash `0x0800c55c..0x0800c58d` is
50 bytes, all `0x00` [M-01]. `FUN_08006bc4` loads `[0x08006f78]` = `0x0800c51c`
[R-29] [L-003], adds `0x40` → `0x0800c55c` [R-30], sets `r0=0x355` [R-31], and
calls `bl 0x08006b48` at `0x08006dd6` [R-32]; decompiled
`FUN_08006b48(0x355,DAT_08006f78 + 0x40,0x32);` [D-R02].

**(c) USB `A1/09/40` write (VERIFIED_STATIC).** Dispatch: `0x0800a51a`
`cmp r6,#0x40` [A1-13] → `0x0800a51c` `beq 0x0800a5fc` [A1-14] → `0x0800a5fc`
`b 0x0800a95e` [A1-15]; decompiled `param_3 == 0x40` [D-A1-04]. Handler range
**`0x0800A95E–0x0800A9B4`** (action item `0x0800A968–0x0800A9B4` is the copy
loop + flush inside it):

* `0x0800a95e`–`0x0800a970`: copy loop, length `0x32` (`cmp r0,#0x32` [B1-05]),
  source = USB request payload at `0x200003f2 + 0xe` = `0x20000400`
  (`add.w r2,r8,r0` [B1-02], `ldrb r2,[r2,#0xe]` [B1-03], `r8` = `0x200003f2`
  [L-057]), destination = `[0x0800aa8c]` = `0x200019a6` (`strb r2,[r1,r0]`
  [B1-04] [L-012]); entry [B1-01], `bcc 0x0800a962` [B1-06].
* `0x0800a972`–`0x0800a9aa`: loop `r4 = 0..5` (`cmp r4,#0x6` [B1-20]):
  `bl 0x080098ec` at `0x0800a98a` in `FUN_0800a1a0` with (r0,r1,r2) = (4, `r4`,
  `0x1f`) [B1-14] [SG-10] [SG-11] [SG-12] — i.e. for each of the 6 blocks it
  resends group-4 record `0x1f` (r31) to the peer;
  writes `0x200001d9 = 1` [B1-15], `0x200001f6 = 0` [B1-16], and the dirty
  triplet `0x200001e4 = 4` [B1-17], `0x200001e5 = r4` [B1-18],
  `0x200001e6 = 0x1f` [B1-19] (literals [L-013] [L-014] [L-008] [L-009]
  [L-010]).
* `0x0800a9ac`–`0x0800a9b4`: EEPROM flush: `movs r2,#0x32` [B1-21],
  `ldr r1,[0x0800aa8c]` (`0x200019a6`) [B1-22], `movw r0,#0x355` [B1-23],
  **`bl 0x08006b48` at `0x0800a9b4` in `FUN_0800a1a0`** [B1-24]; decompiled
  `FUN_08006b48(0x355,DAT_0800aa8c,0x32);` [D-A1-05].
* `0x0800a9b8`–`0x0800a9c2`: ACK `0x51` stored into the USB reply buffer
  [B1-25] [B1-26] and response framer `bl 0x0800982c` at `0x0800a9c2`
  [B1-27].
* Conditional gate pulse: `ldr r0,[sp,#0x6c]` / `cmp r0,#0x1` [B1-11] [B1-12]:
  if the 7th argument is 1, `beq 0x0800a9c8` [B1-13], sets the USART2 peer gate
  byte `0x200001c1 = 1` [B1-28] [B1-29] (literal [L-015]), resends the same
  record (`bl 0x080098ec` at `0x0800a9d4` with (4, `r4`, `0x1f`) [B1-30]
  [SG-13] [SG-14] [SG-15]), then clears it [B1-31] and jumps back into the
  dirty-triplet/loop tail [B1-32].

**(c.2) Shared tail with `A1` sub `0x36` (VERIFIED_STATIC control flow, meaning
UNKNOWN-name).** `0x0800a506` `cmp r6,#0x36` [A1-16] → `0x0800a50a`
`b 0x0800a936` [A1-17]; that block writes `0x20000018 = 1` [A1-19] (literal
`0x0800aa84` [A1-18] [L-037]) and after its delay/`bl 0x08007a58` at
`0x0800a95a` [A1-20] falls through into `0x0800a95e`, i.e. it executes the same
50-byte copy + resend + EEPROM `0x355` flush. Decompiled confirms `goto
LAB_0800a95e;`.

**(d) USB `A2/09/40` read (VERIFIED_STATIC).** Dispatch inside `FUN_0800802c`:
`cmp r4,#0x27` [A2-07], `bgt 0x08008520` [A2-08], `ldr r6,[0x080087a4]`
[L-016] [A2-09], `cmp r4,#0x40` [A2-10], `bne 0x0800853a` [A2-11], **`b
0x08008774` at `0x08008530`** [A2-12]; decompiled `if (param_3 == 0x40)`
[D-A2-02] with the 50-byte loop [D-A2-03]. Handler range
**`0x08008774–0x08008788`**:

* `0x08008774` `movs r0,#0` [B2-01]; `0x08008776` `ldr r1,[0x080087f8]`
  [B2-02] (`[0x080087f8]` = `0x200019a6` [L-019]);
* `0x0800877a` `ldrb r2,[r1,r0]` [B2-03] — payload copied into the reply buffer
  at `r5+0xe`;
* `0x08008782` `cmp r0,#0x32` [B2-04], `bcc 0x08008778` [B2-05];
* `0x08008786` `strh r0,[r5,#0xc]` → reply length = `0x32` [B2-06];
* `0x08008788` `b 0x0800853e` → common USB reply tail (`strb r11,[r5,#4]`
  [A2-13], `b.w 0x0800982c` at `0x08008546` [A2-14]).

**Meaning:** the blob is never parsed, indexed or compared by any MCU code —
only restored, zero-filled, copied verbatim over USB and persisted. Semantic
label: **UNKNOWN-name**.

### 1.8 USB HID `A1` / `A2` dispatch

* **Entry:** USB command dispatcher `FUN_080097a4` is called from the main loop
  by `bl 0x080097a4` at `0x0800c21c` in `FUN_0800c1ec` [C-004]. It runs when the
  context flag at `0x2000015e+4` = `0x20000162` is 1 (`ldrb r1,[r0,#0x4]`
  [U-01], literal `0x08009824` → `0x2000015e` [L-058]).
* **Command select:** command byte at `0x200003f6` (`ldrb r4,[r5,#0x4]` [U-02],
  `r5` = `0x20000592 - 0x1a0` = `0x200003f2` [L-059] [L-026]):
  * `0xa1` → `beq 0x08009816` [U-03] → **`bl 0x0800a1a0` at `0x0800981c` in
    `FUN_080097a4`** [U-06];
  * `0xa2` → `bne 0x08009812` falls through [U-04] → **`bl 0x0800802c` at
    `0x0800980e` in `FUN_080097a4`** [U-05].
* **`A1` handler `FUN_0800a1a0` (entry `0x0800a1a0`)** — group selector in r12
  (`cmp.w r12,#0x9` [A1-02], `bne 0x0800a252` [A1-03]) → group 9 at
  `0x0800a1e0`; r6 = subcommand; `A1-01` bounds param_1 (`cmp r0,#0x6`).
  Group-9 sub-dispatch (VERIFIED_STATIC):
  * sub `0x02` → `cmp r6,#0x2` / `bne` / `b 0x0800a57a` at `0x0800a208`
    [A1-04] [A1-05] [A1-06] (G0 write, §1.3);
  * sub `0x05` → `cmp r6,#0x5` [A1-07] / `beq 0x0800a5a4` [A1-08] →
    `b 0x0800a636` [A1-11] (G1 write, §1.4);
  * sub `0x06` → `cmp r6,#0x6` [A1-09] / `beq 0x0800a5a6` [A1-10] →
    `b 0x0800a674` [A1-12] (G2 write, §1.4);
  * sub `0x40` → `cmp r6,#0x40` [A1-13] / `beq 0x0800a5fc` [A1-14] →
    `b 0x0800a95e` [A1-15] (50-byte blob, §1.7);
  * sub `0x36` → `cmp r6,#0x36` [A1-16] → shared blob tail [A1-17]–[A1-20].
  Decompiled branch anchors: [D-A1-01] (sub 2), [D-A1-02] (sub 5), [D-A1-03]
  (sub 6), [D-A1-04] (sub 0x40), [D-A1-05] (0x355 flush).
* **`A2` handler `FUN_0800802c` (entry `0x0800802c`)** — group gate:
  `cmp r1,#0x9` [A2-01] / `bne 0x08008150` [A2-02]; decompiled
  `if (param_2 != 9) { return; }` [D-A2-01]. Group-9 sub TBB at `0x08008068`
  [A2-03]: sub `0x02` → `0x08008262` → `b 0x08008586` [A2-06] (G0 read
  [A2G0-01]–[A2G0-05]); sub `0x05` → `0x0800825c` → `b 0x0800859c` [A2-05]
  (G1 read [A2G1-01]–[A2G1-04]); sub `0x06` → `0x0800825a` → `b 0x080085b4`
  [A2-04] (G2 read [A2G2-01]–[A2G2-04]); sub `0x40` → §1.7(d) [A2-07]–[A2-12].
* Common reply tail: `strb.w r11,[r5,#0x4]` [A2-13], `b.w 0x0800982c` at
  `0x08008546` [A2-14].
* **Note on the action-item text:** `0x0800A1A0` is the entry of `FUN_0800a1a0`;
  `0x08008530` is **not** a function entry — it is the `b 0x08008774`
  instruction inside `FUN_0800802c`, and `0x08008774` is the first instruction
  of the `A2/09/40` read loop (§1.7(c)/(d)).

### 1.9 USART1 handler chain: vector table, `0x08009C04`, collector, main-loop parser

**(a) Vector table (VERIFIED_STATIC).** Application vector table at
`0x08005000`:

| Word | Offset | Value | Meaning |
|---|---|---|---|
| 0 | `0x08005000` | `0x20001e10` | initial MSP [V-01] |
| 1 | `0x08005004` | `0x08005101` | reset vector (Thumb) [V-02] |
| 53 | `0x080050d4` | `0x08009c05` | IRQ37/USART1 → handler entry **`0x08009C04`** [V-03] |
| 54 | `0x080050d8` | `0x08009c31` | IRQ38/USART2 → handler entry `0x08009C30` [V-04] |
| 55 | `0x080050dc` | `0x08009cd9` | IRQ39/USART3 → handler entry `0x08009CD8` [V-05] |

(Word index = 16 + IRQn for the Cortex-M3 table; corroborated by the peripheral
base each handler loads: `0x40013800` USART1 [L-027], `0x40004400` USART2
[L-028], `0x40004800` USART3 [L-029].)

**(b) USART1 IRQ handler `0x08009C04` (`app_vector_53`, 38 bytes).**
VERIFIED_STATIC: it reads **one byte** from USART1 and hands it to the frame
collector; it does **not** parse commands itself.

* `0x08009c04` `push {r4,lr}` [I-01] (Ghidra name `app_vector_53` [D-I-05]);
* `0x08009c06` `ldr r4,[0x08009c2c]` [I-02] → `0x40013800` USART1 base [L-027];
* `0x08009c0e` `bl 0x08009d2a` at `0x08009c0e` in `app_vector_53` [I-03];
  decompiled `FUN_08009d2a(DAT_08009c2c,0x525);` [D-I-01] — `FUN_08009d2a`
  tests a status bit on a peripheral register block [D-I-04];
* `0x08009c12` `cmp r0,#0x0` [I-04], `0x08009c14` `beq 0x08009c28` (exit when
  no byte) [I-05];
* `0x08009c18` `bl 0x08009e5c` at `0x08009c18` in `app_vector_53` [I-06] —
  `FUN_08009e5c` returns `*(ushort *)(base+4) & 0x1ff` = USART1 data register
  [D-I-03];
* `0x08009c1c` `uxtb r0,r0` [I-07]; `0x08009c22` `movs r1,#0x2` [I-08];
  `0x08009c24` `b.w 0x08007d78` [I-09]; decompiled
  `FUN_08007d78(uVar2,2);` [D-I-02].

**(c) Byte collector `FUN_08007d78` (called from `0x08009c24`).**
VERIFIED_STATIC:

* entry `0x08007d78` [K-01]; tag `param_2` stored/compared at `0x2000015e+0x12`
  = `0x20000170` [K-02] [K-03] (so the USART1 stream is tagged 2; USART3 feeds
  the same collector with tag 6 via `movs r1,#0x6` at `0x08009cf6` [IRQ-03] and
  `b.w 0x08007d78` at `0x08009cf8` [IRQ-04], entry `0x08009cd8` [IRQ-01], probe
  `bl 0x08009d2a` at `0x08009ce2` [IRQ-02] — USART3 classification is Track B's
  scope);
* `0x55 55 55 DD` request framing [K-10] [K-13]; payload collection into the
  buffer `[0x08007e6c]` = `0x200007d2` [K-04] [K-05] [L-056]; 7-byte length
  check `cmp r1,#0x7` [K-06]; terminator `cmp r0,#0xa5` [K-07]; on success it
  sets the ready flag `0x2000015e+0x11` = `0x2000016f` to 1
  (`strb r6,[r2,#0x11]` [K-08]);
* `0x77 77 77 EE` payload branch (`cmp r0,#0x77` [K-09], `cmp r0,#0xee` [K-11],
  count `==3` [K-12], decompiled [D-K-01]); `0x55` header branch [D-K-02];
  `0xDD` branch requires three `0x55` [K-14]; 7th byte must be `0xA5`
  [D-K-03].

**(d) Panel parser `FUN_0800aaa4` (main-loop consumer of the ready flag).**

* Call edge: `bl 0x0800aaa4` at `0x0800c220` in `FUN_0800c1ec` [C-005].
* Entry `0x0800aaa4` [PP-01]; reads context `[0x0800ab50]` = `0x2000015e`
  [PP-02] [L-047], ready flag at `0x2000016f` [PP-03], proceeds only if `==1`
  [PP-04] [PP-05].
* Command byte switch between `0xa1` and `0xa2` [PP-06] [PP-07]; `A2` sub
  TBB at `0x0800ae0a` [PP-08]; `A1` sub TBB at `0x0800b1cc` [PP-09] (entries
  `sub 2 → 0x0800b24c`, `sub 3 → 0x0800b2b8`, `sub 7 → 0x0800b4e4`,
  `sub 8 → 0x0800b570`, `sub 9 → 0x0800b636`, `sub 0x0A → 0x0800b6aa`,
  `sub 0x23 → 0x0800b7fe`); subcommand byte is request buffer + 1
  (`ldrb.w r12,[r4,#0x1]` [PP-10]); payload byte used by the G0 writers is
  request buffer + 3 (`ldrb r0,[r0,#0x3]` [PP-11], ref `200007d5`);
  `sub < 0x24` gate [PP-12] [PP-13].
* Panel paths that touch G0/G1 (all VERIFIED_STATIC; each pair of writes also
  has a `bl 0x08006b48` EEPROM flush and, where noted, `bl 0x0800a0c0`):
  * `A1` sub `0x02` → G0[0] = request byte [PM2-01], shadow `0x20000002`
    [PM2-02], EEPROM `0x390` [PM2-03], mode apply [PM2-04];
  * `A1` sub `0x03` → G1 word0 [PM3-01], send 9/r1 [SG-25]–[SG-27] [PM3-02],
    EEPROM `0x398` [PM3-03] [PM3-04];
  * `A1` sub `0x07` → G1 word0 + 1, ceiling `0x42` [PM7-01]–[PM7-04],
    send 9/r1 [SG-28]–[SG-30] [PM7-05], EEPROM `0x398` [PM7-06] [PM7-07];
  * `A1` sub `0x08` → G1 word0 − 1, floor `0` [PM8-01]–[PM8-03], send 9/r1
    [SG-31]–[SG-33] [PM8-04];
  * `A1` sub `0x09` → G0[0] − 1, floor `1` [PM9-01]–[PM9-04], EEPROM `0x390`
    [PM9-05], mode apply [PM9-06];
  * `A1` sub `0x0A` → G0[0] + 1, ceiling `3` [PMA-01]–[PMA-04], EEPROM `0x390`
    [PMA-05], mode apply [PMA-06];
  * `A1` sub `0x23` → G0[3] = request byte [PM23-01]; saves G1[6] [PM23-02],
    clears it [PM23-03], sends 9/r1 [SG-34]–[SG-36] [PM23-04], flushes EEPROM
    `0x390` [PM23-05], sends 9/r0 [SG-37]–[SG-39] [PM23-06], restores G1[6]
    [PM23-07] and sends 9/r1 again [SG-40]–[SG-42] [PM23-08];
  * `A2` sub `0x23` reads G0[3] [PM23R-01].

### 1.10 Mode-apply `FUN_0800a0c0` and the other G0 writers

**`FUN_0800a0c0` (entry `0x0800a0c0`)** — VERIFIED_STATIC:

* saves `G1[6]` [MA-01] (`ldr r4,[r5,#0xe]`; `r5` = `[0x0800a15c]` =
  `0x200019d8` [L-033]); if it was 1, clears it [MA-02] and sends group 9
  record 1 (9,0,1) [SG-16]–[SG-18] [MA-03];
* PB9 (`GPIOB` `0x40010c00` [L-034], bit `0x200`) via 6-entry TBB at
  `0x0800a0ec` [MA-05]: `mode==2` → `bl 0x080066a8` at `0x0800a102` [MA-06]
  (BSRR set, `*(uint*)(param_1+0x10)=param_2` [D-MA-01]); every other value →
  `bl 0x080066a4` (BRR clear, `+0x14` [D-MA-02]), e.g. `0x0800a0f6` [MA-07],
  `0x0800a11a` (default ≥6) [MA-08]; `GPIOB` IDR helper `FUN_08006696` returns
  `(*(uint*)(param_1+8) & param_2) != 0` [D-MA-03]; bounds check `cmp r6,#0x6`
  [MA-04];
* sends group 9 record 0 (9,0,0) [SG-19]–[SG-21] [MA-09]; delays; restores
  `G1[6]` [MA-10] and sends group 9 record 1 [SG-22]–[SG-24] [MA-11]; sets the
  dirty triplet `0x200001e4=9`, `0x200001e5=0`, `0x200001e6=1` [MA-12] [MA-13]
  [MA-14].

Callers of `FUN_0800a0c0` found in the checked listing: `A1/09/02` changed-mode
branch [A1G0-15]; panel sub `0x02` [PM2-04], `0x09` [PM9-06], `0x0A` [PMA-06];
main-loop PB8 override [PB8-07] [PB8-10]; local key [LK-07].

**Main-loop PB8 override (in `FUN_0800c1ec`)** — VERIFIED_STATIC instruction
level:

* `mov.w r1,#0x100` [PB8-01], `ldr r0,[0x0800c450]` = `GPIOB` [PB8-02]
  [L-050], `bl 0x08006696` at `0x0800c32a` in `FUN_0800c1ec` [PB8-03];
* when PB8 reads 1 and saved state is clear: saves current `G0[0]` to
  `0x20000003` [PB8-04], writes `G0[0] = 2` [PB8-05] [PB8-06], calls
  `bl 0x0800a0c0` at `0x0800c35c` [PB8-07];
* when PB8 returns to 0 and the saved state was set: restores the saved
  `G0[0]` [PB8-08] [PB8-09] and calls `bl 0x0800a0c0` at `0x0800c376` [PB8-10].
* The *meaning* of PB8 (function / source) is **UNKNOWN-name**; only the
  instruction flow is verified.

**Local key `FUN_08007090` (called by `bl 0x08007090` at `0x0800c27c` in
`FUN_0800c1ec` [C-006])** — VERIFIED_STATIC:

* reads `G0[0]` [LK-01]; if it is not 1 it writes `r2`, and `r2` is 1 here
  (`movs r2,#0x1` at `0x08007098`; no other write to `r2` between there and the
  store) [LK-00] [LK-02]; if it is 1 it writes 3 [LK-03] [LK-04]; flushes EEPROM
  `0x390` 8 bytes [LK-05] [LK-06],
  calls `bl 0x0800a0c0` at `0x080071c0` [LK-07], saves `G0[0]` to `0x20000003`.

**USART2 IRQ `0x08009C30` (`app_vector_54`, vector word 54 [V-04])** —
VERIFIED_STATIC: collects the 17-byte `7F 7F 7F` peer frame at `0x200007ea`
[U2-04] (count check `cmp r0,#0x11` [U2-05]), takes byte `payload[14]` at
`0x200007f8` [U2-06], saves it to `0x200001c2` [U2-07] [U2-08] and updates
G0[2] bit1 from `& 0x30` [U2-09]–[U2-15]. Entry [U2-01]; peripheral probe
`FUN_08009d2a` [U2-02]; DR read `FUN_08009e5c` [U2-03].

---

## 2. Corrections / precision notes relative to the action-item wording

1. **G0/G1/G2 addresses confirmed exactly:** RAM `0x200019D8` / `0x200019E0` /
   `0x200019E8`, EEPROM `0x390` / `0x398` / `0x3A0`, 8 bytes each, contiguous
   24 bytes (`0x18` restore read [R-42]–[R-45]; literals [L-001] [L-007]).
2. **"restore `0x08006E04–0x08006E0E`" for the 50-byte blob:** `0x08006E04` is
   the delay call; the literal load is `0x08006E0A` [R-37], length `0x08006E0C`
   [R-38], address computation `subs r1,#0x32` at `0x08006E0E` [R-39], EEPROM
   offset `0x08006E10` [R-40], and the **EEPROM read call `bl 0x08006A10` is at
   `0x08006E14`** [R-41] (decompiled [D-R03]). Cite to `0x08006E14` when the
   read itself is meant.
3. **"A1 handler `0x0800A968–0x0800A9B4`" confirmed** as the body of the blob
   write: first store into `0x200019A6` at `0x0800A968` [B1-04]; the block
   actually starts at `0x0800A95E` [B1-01] and ends with `bl 0x08006B48` at
   `0x0800A9B4` [B1-24]; ACK at `0x0800A9B8` [B1-25].
4. **"A2 read `0x08008774–0x08008788`" confirmed** [B2-01]–[B2-07].
5. **`0x08008530` is not a function entry:** it is the `b 0x08008774`
   instruction inside `FUN_0800802c` (`A2` handler entry `0x0800802c`)
   [A2-12]. `0x0800A1A0` is the `A1` handler entry.
6. **`0x08009C04` is the USART1 IRQ vector handler** (table word 53 =
   `0x08009c05`, Thumb bit set) [V-03], and it only collects bytes into
   `FUN_08007d78` [I-09]. The **command parser is `FUN_0800aaa4`**, invoked from
   the main loop by `bl 0x0800aaa4` at `0x0800c220` [C-005], gated on the
   ready flag `0x2000016f` set by the collector [K-08] [PP-03].
7. **`A1/09/06` (G2 write) does not set the dirty triplet** unlike `09/05`
   (G1 write) and unlike `09/40` (blob write sets `(4, i, 0x1f)`)
   [A1G1-07] [A1G1-08] [B1-17]–[B1-19]; see §1.4/§1.7(c).
8. **`A1` sub `0x36` reaches the same 50-byte blob tail** with sub `0x40`
   [A1-16]–[A1-20]; the semantics of `0x36` are **UNKNOWN-name**.
9. **Correction to `globals-g0-g1-g2.md` §3.1 (local-key path):** that document
   says the local-key routine writes `G0[0]=2` when `G0[0]!=1`. The listing and
   the decompilation both show the opposite store value is **1**: `r2` is set
   to `1` at `0x08007098` [LK-00] and stored at `0x080071aa` [LK-02] when
   `G0[0] != 1`; only the `G0[0]==1` branch writes `3` [LK-03] [LK-04]
   (decompiled `08007090.c:103-107`: `*DAT_08007204 = '\x03'` / `= '\x01'`).
   Use `1` for the local-key "off" value; `2` is the PB8-override value
   [PB8-05] [PB8-06].

---

## 3. What Track A does and does not establish about *input source*

**Established static facts (VERIFIED_STATIC):**

* The complete write/read path set for G0/G1/G2: restore/factory
  [R-01]–[R-51], USB `A1/09/02,05,06` and `A2/09/02,05,06` (§1.3–§1.5), panel
  `A1` sub `02,03,07,08,09,0A,23` and `A2/23` (§1.9d), main-loop PB8 override
  (§1.10), local key (§1.10), USART2 IRQ (G0[2] bit1) (§1.10), and the outgoing
  USART2 group-9 serializer (§1.6).
* The **only bytes of G0/G1/G2 that have any logic consumer** in this MCU
  firmware are: `G0[0]` (mode/state byte, echoed to the peer as group-9
  record 0, PB9 driven for value 2, read by `A2/09/03` [A2G3-01]), `G0[2]`
  (flags: bit0 from restore, bit1 from peer status `& 0x30`, closure [X-03]),
  `G1[0..1]` (u16 level word with panel bounds), `G1[6]` (gate that zeroes
  group-9 record-1 byte 0, closure [X-06]). All other bytes are copied only.
* **`G0[0]` value 2 → PB9 set, all other values → PB9 cleared** (mode apply TBB
  [MA-05]–[MA-08], helper definitions [D-MA-01] [D-MA-02]).
* The **50-byte blob** at `0x200019A6`/`0x355` is never parsed by the MCU: its
  closure is exactly 4 rows [X-01]; restore, zero template, `A1/09/40` write,
  `A2/09/40` read.
* **G2** has no consumer beyond restore/copy/serialise (closure [X-02]).
* USART1 (`0x08009C04`) and USART3 (`0x08009CD8`) feed the same frame collector
  `FUN_08007d78` with tags 2 and 6 respectively [I-09] [V-05] [IRQ-01] [IRQ-03]
  [IRQ-04]; USART1 frames are parsed by `FUN_0800aaa4` (panel `A1/A2` grammar)
  from the main loop [C-005].

**Not established (labels for synthesis):**

* **UNKNOWN-name — `G0[0]` value table.** Track A finds no instruction, table,
  string or comparison in these paths that maps `G0[0]` values (`0x00..0x05`,
  factory `0x04`, PB8-forced `0x02`) to physical input names (Bluetooth, RCA,
  AUX, USB, …). In particular, `G0[0]=0x02` must **not** be reported as
  "Bluetooth" and `0x04` must not be reported as "RCA": the only static fact is
  `mode==2 → PB9 set` [MA-06] and that `0x02` is also what the PB8 override and
  the local key write [PB8-06] [LK-02].
* **UNKNOWN-name — `G0[1]`, `G0[3]`, `G0[4..7]`, `G1[2..5]`, `G1[7]`, `G2[0..7]`
  and the 50-byte blob contents.** Their access paths are cited above; no
  consumer exists in this firmware.
* **HYPOTHESIS (for ranking, not fact):** `G0[0]` is the leading *state/mode*
  selector in the MCU because it is the only G0 byte with a logic consumer
  (PB9 + outgoing peer record + panel/USB/local-key/PB8 writers). Whether the
  peer DSP turns that byte into an *input-source* selection is **unverified**
  from Track A artefacts (peer DSP firmware is not in `flash_64k.bin`).
* **HYPOTHESIS (for ranking, not fact):** the 50-byte blob is a candidate
  *configuration/table* written by the host over `A1/09/40` — its write is
  coupled with a resend of group-4 record `0x1f` for blocks 0..5 [B1-14]
  [SG-11], and it is persisted at EEPROM `0x355`. The MCU itself never reads it
  back for logic; its semantic name is **UNKNOWN-name**.
* Out of Track A scope, left to Track B / synthesis: USART3 classification
  (`FUN_08009ab8` at `0x40004800`, etc.) — Track A only cites the vector word
  [V-05], the base literal [L-029], the handler entry/probe/call-edge rows
  [IRQ-01] [IRQ-02] [IRQ-03] [IRQ-04] and the shared collector call edge
  (`b.w 0x08007d78` at `0x08009cf8` with tag 6).

---

## 4. Re-derivation procedure (for reviewer / synthesis)

```bash
cd /home/xdien/workspaces/zac009-core-sdk
python3 python-zac009/tools/verify_track_a_citations.py --check-doc
```

* Verifies all 480 citations against `listing.tsv`, `flash_64k.bin` and
  `decompiled/*.c` (exact address + enclosing function + instruction + refs
  substring; u32 literal value; byte run; decompiled line substring; xref
  closure set equality).
* Prints the pinned sha256 values for the three primary inputs and fails with a
  nonzero exit code on any mismatch.
* `--emit` regenerates `python-zac009/docs/input-source-track-a-citations.csv`
  (columns: `cite_id, claim_id, kind, source, locator, enclosing_function,
  expected, refs_or_note, label`); `--check-doc` additionally asserts every cite
  id in the CSV is referenced by this document and that no unknown cite id is
  used.

Latest verification output: `OK: 480 citations verified`; `OK --check-doc`.

---

## 5. Citation index by claim (all cite ids)

| Claim group | Cite ids |
|---|---|
| PROV (3) | [P-01] [P-02] [P-03] |
| START (6) | [C-001] [C-002] [C-003] [C-004] [C-005] [C-006] |
| RESTORE (57) | [R-01] [R-02] [R-03] [R-04] [R-05] [R-06] [R-07] [R-08] [R-09] [R-10] [R-11] [R-12] [R-13] [R-14] [R-15] [R-16] [R-17] [R-18] [R-19] [R-20] [R-21] [R-22] [R-23] [R-24] [R-25] [R-26] [R-27] [R-28] [R-29] [R-30] [R-31] [R-32] [R-33] [R-34] [R-35] [R-36] [R-37] [R-38] [R-39] [R-40] [R-41] [R-42] [R-43] [R-44] [R-45] [R-46] [R-47] [R-48] [R-49] [R-50] [R-51] [D-R01] [D-R02] [D-R03] [D-R04] [D-R05] [D-R06] |
| USB-DISP (6) | [U-01] [U-02] [U-03] [U-04] [U-05] [U-06] |
| A1-DISP (25) | [A1-01] [A1-02] [A1-03] [A1-04] [A1-05] [A1-06] [A1-07] [A1-08] [A1-09] [A1-10] [A1-11] [A1-12] [A1-13] [A1-14] [A1-15] [A1-16] [A1-17] [A1-18] [A1-19] [A1-20] [D-A1-01] [D-A1-02] [D-A1-03] [D-A1-04] [D-A1-05] |
| A1-0902 (21) | [A1G0-01] [A1G0-02] [A1G0-03] [A1G0-04] [A1G0-05] [A1G0-06] [A1G0-07] [A1G0-08] [A1G0-09] [A1G0-10] [A1G0-11] [A1G0-12] [A1G0-13] [A1G0-14] [A1G0-15] [A1G0-16] [A1G0-17] [A1G0-18] [SG-01] [SG-02] [SG-03] |
| A1-0905 (11) | [A1G1-01] [A1G1-02] [A1G1-03] [A1G1-04] [A1G1-05] [A1G1-06] [A1G1-07] [A1G1-08] [SG-04] [SG-05] [SG-06] |
| A1-0906 (10) | [A1G2-01] [A1G2-02] [A1G2-03] [A1G2-04] [A1G2-05] [A1G2-06] [A1G2-07] [SG-07] [SG-08] [SG-09] |
| BLOB-A1 (38) | [B1-01] [B1-02] [B1-03] [B1-04] [B1-05] [B1-06] [B1-07] [B1-08] [B1-09] [B1-10] [B1-11] [B1-12] [B1-13] [B1-14] [B1-15] [B1-16] [B1-17] [B1-18] [B1-19] [B1-20] [B1-21] [B1-22] [B1-23] [B1-24] [B1-25] [B1-26] [B1-27] [B1-28] [B1-29] [B1-30] [B1-31] [B1-32] [SG-10] [SG-11] [SG-12] [SG-13] [SG-14] [SG-15] |
| A2-DISP (17) | [A2-01] [A2-02] [A2-03] [A2-04] [A2-05] [A2-06] [A2-07] [A2-08] [A2-09] [A2-10] [A2-11] [A2-12] [A2-13] [A2-14] [D-A2-01] [D-A2-02] [D-A2-03] |
| A2-0902 (5) | [A2G0-01] [A2G0-02] [A2G0-03] [A2G0-04] [A2G0-05] |
| A2-0905 (4) | [A2G1-01] [A2G1-02] [A2G1-03] [A2G1-04] |
| A2-0906 (4) | [A2G2-01] [A2G2-02] [A2G2-03] [A2G2-04] |
| A2-0903 (2) | [A2G3-01] [A2G3-02] |
| BLOB-A2 (7) | [B2-01] [B2-02] [B2-03] [B2-04] [B2-05] [B2-06] [B2-07] |
| SERIALIZER (20) | [S-01] [S-02] [S-03] [S-04] [S-05] [S-06] [S-07] [S-08] [S-09] [S-10] [S-11] [S-12] [S-13] [S-14] [S-15] [D-S-01] [D-S-02] [D-S-03] [D-S-04] [D-S-05] |
| USART1-VEC (5) | [V-01] [V-02] [V-03] [V-04] [V-05] |
| USART1-IRQ (14) | [I-01] [I-02] [I-03] [I-04] [I-05] [I-06] [I-07] [I-08] [I-09] [D-I-01] [D-I-02] [D-I-03] [D-I-04] [D-I-05] |
| USART2-IRQ (18) | [U2-01] [U2-02] [U2-03] [U2-04] [U2-05] [U2-06] [U2-07] [U2-08] [U2-09] [U2-10] [U2-11] [U2-12] [U2-13] [U2-14] [U2-15] [D-U2-01] [D-U2-02] [D-U2-03] |
| COLLECTOR (17) | [K-01] [K-02] [K-03] [K-04] [K-05] [K-06] [K-07] [K-08] [K-09] [K-10] [K-11] [K-12] [K-13] [K-14] [D-K-01] [D-K-02] [D-K-03] |
| PANEL-PARSE (13) | [PP-01] [PP-02] [PP-03] [PP-04] [PP-05] [PP-06] [PP-07] [PP-08] [PP-09] [PP-10] [PP-11] [PP-12] [PP-13] |
| PANEL-A1-02 (4) | [PM2-01] [PM2-02] [PM2-03] [PM2-04] |
| PANEL-A1-03 (7) | [PM3-01] [PM3-02] [PM3-03] [PM3-04] [SG-25] [SG-26] [SG-27] |
| PANEL-A1-07 (10) | [PM7-01] [PM7-02] [PM7-03] [PM7-04] [PM7-05] [PM7-06] [PM7-07] [SG-28] [SG-29] [SG-30] |
| PANEL-A1-08 (7) | [PM8-01] [PM8-02] [PM8-03] [PM8-04] [SG-31] [SG-32] [SG-33] |
| PANEL-A1-09 (6) | [PM9-01] [PM9-02] [PM9-03] [PM9-04] [PM9-05] [PM9-06] |
| PANEL-A1-0A (6) | [PMA-01] [PMA-02] [PMA-03] [PMA-04] [PMA-05] [PMA-06] |
| PANEL-A1-23 (17) | [PM23-01] [PM23-02] [PM23-03] [PM23-04] [PM23-05] [PM23-06] [PM23-07] [PM23-08] [SG-34] [SG-35] [SG-36] [SG-37] [SG-38] [SG-39] [SG-40] [SG-41] [SG-42] |
| PANEL-A2-23 (1) | [PM23R-01] |
| MODE-APPLY (26) | [MA-01] [MA-02] [MA-03] [MA-04] [MA-05] [MA-06] [MA-07] [MA-08] [MA-09] [MA-10] [MA-11] [MA-12] [MA-13] [MA-14] [D-MA-01] [D-MA-02] [D-MA-03] [SG-16] [SG-17] [SG-18] [SG-19] [SG-20] [SG-21] [SG-22] [SG-23] [SG-24] |
| MAINLOOP-PB8 (10) | [PB8-01] [PB8-02] [PB8-03] [PB8-04] [PB8-05] [PB8-06] [PB8-07] [PB8-08] [PB8-09] [PB8-10] |
| LOCAL-KEY (8) | [LK-00] [LK-01] [LK-02] [LK-03] [LK-04] [LK-05] [LK-06] [LK-07] |
| IRQ-TRIO (4) | [IRQ-01] [IRQ-02] [IRQ-03] [IRQ-04] |
| BULK (3) | [BK-01] [BK-02] [BK-03] |
| LITS (61) | [L-001] [L-002] [L-003] [L-004] [L-005] [L-006] [L-007] [L-008] [L-009] [L-010] [L-011] [L-012] [L-013] [L-014] [L-015] [L-016] [L-017] [L-018] [L-019] [L-020] [L-021] [L-022] [L-023] [L-024] [L-025] [L-026] [L-027] [L-028] [L-029] [L-030] [L-031] [L-032] [L-033] [L-034] [L-035] [L-036] [L-037] [L-038] [L-039] [L-040] [L-041] [L-042] [L-043] [L-044] [L-045] [L-046] [L-047] [L-048] [L-049] [L-050] [L-051] [L-052] [L-053] [L-054] [L-055] [L-056] [L-057] [L-058] [L-059] [L-060] [L-061] |
| BLOB-XREF (1) | [X-01] |
| G2-XREF (1) | [X-02] |
| G0FLAGS-XREF (1) | [X-03] |
| G0B3-XREF (1) | [X-04] |
| G0B1-XREF (1) | [X-05] |
| G1GATE-XREF (1) | [X-06] |
| FLASH-RUN (1) | [M-01] |
