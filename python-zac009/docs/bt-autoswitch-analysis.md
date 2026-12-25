# ZAC-009 Bluetooth Auto-Switch — Static Synthesis Report

| Field | Value |
| --- | --- |
| Task | Kanban `t_ba014594` (motion `t_5f5e311a`, action item 5/6) |
| Tenant | `agora-zac009-bt-autoswitch` |
| Method | Static analysis only of the pinned STM32 image and its derived evidence |
| Synthesises | Rubric `6c4da12` (v1.0 final), reference index `ce72844`, Catalogue A `e21503c`, Catalogue B `87d827e` |
| Deliverable | This report only (`python-zac009/docs/bt-autoswitch-analysis.md`) + `python-zac009/tools/verify_bt_analysis_report.py` |
| Hardware touched | None. No UART/USB/HID traffic, no flashing, no EEPROM write, no reset/preset change, no command fuzzing |

## 0. How to read this report

**Method and constraints honoured:** static analysis only; no hardware
connection, no UART/USB/HID commands, no firmware flashing, no EEPROM writes,
no reset/preset changes, no blind command fuzzing. Every mechanism claim below
rests on the pinned static artifacts; the bench observation is quoted only as
`BENCH_REPORTED` and is never used as mechanism proof.

**Label contract** (rubric §2, normative):

- `VERIFIED_STATIC` — a claim that is literally checkable against the pinned
  artifacts listed in §2.1 (addresses, bytes, instruction rows, closure counts).
- `INFERRED` — a claim built from `VERIFIED_STATIC` premises with an explicit
  assumption and an explicit falsifier, and a confidence level.
- `UNKNOWN` — not established by the pinned evidence, with the search scope
  that was exhausted.
- `BENCH_REPORTED` — the owner's bench observation (the input phenomenon).
  It is **not** mechanism evidence and is never used to promote a mechanism to
  `VERIFIED_STATIC`.

**Two axes stay separate** (rubric §5): *output routing* (the `r33` matrix and
Bank 04 per-output records, which this report does not re-derive) versus
*input-source selection / arbitration* (the `G0[0]` / mode path, USART2 `09/r*`
frames, and the external devices). Nothing below claims routing behaviour from
source-selection evidence, or vice versa.

**Working interface names.** The pinned image never names its peers (CA-90:
`ATS2825`, `Bluetooth`, `BT`, `panel` occur 0 times in the image). This report
therefore uses three *working* labels, and every mechanism claim that depends
on them is labelled `INFERRED`:

| Working label | Verified anchor | Status |
| --- | --- | --- |
| USART1 = panel / host UART | 0x40013800, IRQ 37, AT+ strings, 0x55/0xDD replies | `INFERRED` (name), link itself `VERIFIED_STATIC` |
| USART2 = DSP-class peer link | 0x40004400, IRQ 38, `5A 5A 5A EE 51 01 03 …` frames, `'DSP Audio'`/`'DSP Processer'` strings | `INFERRED` (name) |
| USART3 = Bluetooth-module link | 0x40004800, IRQ 39, `'BLE=SPP='`/`'+SPPDATA'` RAM strings, collector tag 6 | `INFERRED` (name) |

## 1. The phenomenon to explain (`BENCH_REPORTED`)

| # | Bench observation | Label |
| --- | --- | --- |
| P1 | Connecting a Bluetooth device alone does **not** interrupt RCA playback | `BENCH_REPORTED` |
| P2 | Starting Bluetooth playback overrides RCA **immediately**, even at zero volume | `BENCH_REPORTED` |
| P3 | Pausing Bluetooth playback restores RCA after roughly **15–30 s** | `BENCH_REPORTED` |
| P4 | Resuming playback (still at zero volume) overrides RCA **immediately** again | `BENCH_REPORTED` |
| P5 | The Bluetooth link stays connected throughout | `BENCH_REPORTED` |

Bench correlation reported alongside the observation: `G0[0]` read `0x02` while
Bluetooth was connected/playing and `0x04` with Bluetooth off. Per
`input-source-backlog.md` and CB-U01 this correlation is **not** an official
source-name mapping; the `G0[0]` value table is `UNKNOWN`. (Note also that the
PB8 local-key override writes `0x02` as well, CB-H03, so `0x02` is not exclusive
to Bluetooth.)

What the phenomenon requires from *some* subsystem: (a) a playback-state
detector that is **not** the link-state detector (P1 vs P2), (b) an immediate
source change on playback start (P2, P4), and (c) a **15–30 s** delayed restore
after pause (P3).

## 2. Verified static baseline

### 2.1 Pinned inputs and reproduction

| Artifact | Size / count | SHA-256 |
| --- | --- | --- |
| `verified-run/input/flash_64k.bin` | 65,536 B @ 0x08000000 | `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| `verified-run/evidence/listing.tsv` | 15,705 rows | `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` |
| `verified-run/evidence/ghidra_functions.csv` | — | `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` |
| `verified-run/evidence/decompiled/*.c` | 341 files (manifest) | `2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118` |
| `verified-run/evidence/app_init_ram.bin` (auxiliary, outside rubric §1) | — | `1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642` |

Reproduction (all run 2026-12-25, all exit code 0):

```
python3 python-zac009/tools/verify_bt_rubric_anchors.py
  OK: 62 anchor checks verified against pinned static evidence
python3 python-zac009/tools/verify_bt_catalogue_a.py
  records: 44  verified anchors: 900  listing anchors: 593
  OK: 900 Catalogue A anchor/contract checks verified
python3 python-zac009/tools/verify_bt_catalogue_b.py --emit --check-doc
  OK: 119 Catalogue B records verified against pinned static evidence
      (VERIFIED_STATIC=99, INFERRED=5, UNKNOWN=13, AUXILIARY_OBSERVATION=2); 723 raw checks
python3 python-zac009/tools/verify_bt_analysis_report.py
  OK: 342 synthesis-report checks verified against pinned static evidence
```

### 2.2 Storage map (`VERIFIED_STATIC`, CB-B01..B10)

| Group | RAM | EEPROM | Factory bytes | Writers |
| --- | --- | --- | --- | --- |
| G0 (8 B) | `0x200019d8..0x200019df` | `0x390..0x397` | `04 00 ?? 00 00 00 00 00` | A1/09/02, A1/02, A1/09, A1/0A, panel 0x02/0x09/0x0A, local key, PB8 override, restore |
| G1 (8 B) | `0x200019e0..0x200019e7` | `0x398..0x39f` | `3C 00 19 00 00 32 01 ??` | A1/09/05, restore; `G1[6]` also forced/restored by `mode_apply` and the bulk sender |
| G2 (8 B) | `0x200019e8..0x200019ef` | `0x3a0..0x3a7` | `06 0C 0F 12 16 17 00 00` | A1/09/06, restore |

Restore/readback is `FUN_08006bc4` (validity markers `0xBA/0xBB/0xBC` at EEPROM
1..3; on mismatch it regenerates all 24 bytes and writes them to EEPROM `0x390`).
The 50-byte blob at RAM `0x200019a6` / EEPROM `0x355` is **not** G2 (CB-B..).

### 2.3 Interrupt inventory (`VERIFIED_STATIC`, CA-01..CA-05, CA-30..CA-33, CA-41, CA-42, CA-44)

- Two 59-entry vector tables: boot at `0x08000000`, app at `0x08005000`; VTOR is
  written twice (boot `0x08000000`, app `0x08005000`) — CA-01, CA-03.
- App interrupts that are actually enabled (CA-32): IRQ 20 USB_LP_CAN_RX0,
  IRQ 28 TIM2, IRQ 37 USART1, IRQ 38 USART2, IRQ 39 USART3. Nothing else.
- **EXTI cannot fire.** EXTI `IMR/EMR/RTSR/FTSR/SWIER` are never written
  (CA-31); the bootloader clears NVIC ISER bits 0..42 except 19/20/42 (CA-04);
  the app enables only the five IRQs above (CA-32); five of the six handlers
  gate on `(IMR & mask) & (PR & mask)` which is 0 (CA-30). `EXTI` is therefore
  a dead end for the BT path (`INFERRED`, CA-33, high confidence).
- SysTick is a busy-wait one-shot only; `TICKINT` is never set (CA-44).
- TIM2: `PSC=0xE0F`, `ARR=0x14` → update every **1.05 ms** at 72 MHz (CA-40,
  CA-41); the ISR `FUN_08009558` (vector 44) divides by 5 and sets the
  main-loop tick flag `0x20000035` every **5.25 ms** (CA-42, CB-T01).

### 2.4 UART links (`VERIFIED_STATIC`, CA-07, CA-10..CA-12, CA-50..CA-52, CB-G04, CB-G05)

All three USARTs: 8 data bits, no parity, 1 stop bit. The shared stack config
passes `0xE100` (= 57600) as the **baud-rate argument** to `FUN_08009da0`,
which computes BRR from PCLK (`0x08009de0..0x08009e50`): USART1 on PCLK2
(72 MHz) → BRR `0x04E2`; USART2/3 on PCLK1 (36 MHz) → BRR `0x0271` (CA-07;
corroborated by the pre-existing repo audit `baud-usart2-audit.md`). RXNEIE on.
Pins (CA-07): RX = PA10 / PA3 / PB11; TX = PA9 / PA2 / PB10.

| Link | Base | IRQ / vector | RX handler | Behaviour |
| --- | --- | --- | --- | --- |
| USART1 | `0x40013800` | 37 / 53 | `0x08009c04` | byte → `FUN_08007d78(b, tag 2)`; TX `FUN_08009a24` |
| USART2 | `0x40004400` | 38 / 54 | `0x08009c30` | **separate** parser (3×0x7F sync, 17-byte frame); never calls the collector |
| USART3 | `0x40004800` | 39 / 55 | `0x08009cd8` | byte → `FUN_08007d78(b, tag 6)`; TX `FUN_08009a90` |

### 2.5 The frame collector `FUN_08007d78` (`VERIFIED_STATIC`, CA-13, CA-15..CA-18)

Three call sites only: tag 0 at `0x080061b6` (USB EP1 64-byte buffer, CA-14),
tag 2 at `0x08009c24` (USART1), tag 6 at `0x08009cf8` (USART3). State block at
`0x2000015e`; the stored channel tag is `0x20000170` and the channel lock is
`0x20000166` (rejects a byte whose tag differs from `0x20000170` while set).
The lock is set on completion of a non-tag-2 frame (`0x08007e5c`) and cleared by
the main-loop 500-pass timeout (`0x0800c244`), i.e. ≈2.6 s (500 × 5.25 ms).

Two frame forms, **both reachable from any accepted channel**:

1. **Length-prefixed host frame** `77 77 77 EE <10 header bytes> <len payload> <xor> AA`.
   Sync: three `0x77` then `0xEE` (`0x08007dde..0x08007df8`). Body is stored at
   `0x200003f2` from `[4]` onward; payload length is the u16 at `[0xc]`
   (`0x200003fe`); payload at `[0xe]` (`0x20000400`). On completion the collector
   gates on `frame[5] == *0x20000227` (`0x08007e4e..0x08007e54`) and sets
   `state[4] = 0x20000162` (`0x08007e56`); tag 2 additionally sets
   `0x20000167`, any other tag sets the lock `0x20000166`. The main loop calls
   `FUN_080097a4` at `0x0800c21c`, which clears `0x20000162`, re-checks the
   checksum with `FUN_08005b2c` (XOR of bytes `[4..0xd]` plus payload must equal
   `frame[0x19e]`), requires `frame[0x19f] == 0xAA`, then dispatches on the
   opcode at `frame[4]`: `0xA1` → `FUN_0800a1a0`, `0xA2` → `FUN_0800802c`.
2. **7-byte frame** `55 55 55 DD <b0 b1 b2 b3 b4> <xor> A5`. Sync: three `0x55`
   then `0xDD`, accepted only while the lock is clear (`0x08007e0c`). Seven
   bytes are collected at `0x200007d2`; if the 7th is `0xA5`, the collector sets
   `0x2000016f = 1` (`0x08007dc0`). The main loop calls `FUN_0800aaa4` at
   `0x0800c220`, which clears the flag, requires `b5 == b0^b1^b2^b3^b4`
   (`0x0800aaba..0x0800aaca`), then dispatches on `b0`: `0xA1` → subcommand
   table at `0x0800b1cc` (index = `b1`), `0xA2` → read/query table at
   `0x0800ae0a`.

Neither handler reads the channel tag. All replies from `FUN_0800aaa4` are
emitted on **USART1** via `FUN_08009a70` regardless of the source channel.

### 2.6 The source-change call chains (`VERIFIED_STATIC` unless noted)

**C1 — host frame A1/09/02 (CB-C01..C08, CB-E10, CA-19 premises).**
`77 77 77 EE` frame, opcode `0xA1`, handler `FUN_0800a1a0` condition
`param_2 == 3 && param_3 == 2`: saves old `G0[0]`/`G0[1]` (`0x20000169/6a`),
copies 8 payload bytes from `0x20000400` into `G0` (`0x0800a58e`), persists
EEPROM `0x390` via `FUN_08006b48` (`0x0800a59a..`), compares new/old
`G0[0]`, `G0[1]` (`0x0800a602..0x0800a614`); if either changed it calls
`FUN_0800a0c0(new G0[0])` at `0x0800a616` and saves `0x20000003`; if unchanged
it only sends USART2 `9/0/0` and delays 5.

**C2 — 7-byte frame A1/02 (CA-16..CA-18, CA-19).**
`55 55 55 DD A1 02 <x> <y> <z> <xor> A5` → `FUN_0800aaa4` case 2: writes
`b3` (from `0x200007d5`, loaded at `0x0800b1c0`) into `G0[0]` (`0x0800b24c`),
mirrors to `0x20000002` (`0x0800b250`), persists 8 B to EEPROM `0x390`
(`0x0800b25a`), calls `FUN_0800a0c0` (`0x0800b260`), replies
`55 55 55 DD 08 51 A1 02 <b2> <b3> <b2^b3^0xFA> A5` on USART1 (`0x0800b29c`
`eor r5,r0,#0xfa`, `0x0800b2a8` `eors r0,r5`; `0800aaa4.c:309`); `b2`
(`0x200007d4`) is reply-only and never written to `G0`. `A1/09`
(`0x0800b636..0x0800b652`, branch table entry `0x0800b3c4`) decrements
current `G0[0]` if >1; `A1/0A` (`0x0800b6aa..0x0800b6c6`) increments
current `G0[0]` if <3; both then persist, call `FUN_0800a0c0`, and reply on
USART1 with `<b2><current G0[0]><checksum>`, where the received byte `b3` only
enters the checksum (`0x0800b698..0x0800b69a`, `0x0800b70c..0x0800b70e`; unlike
A1/02 it is not echoed).

**C3 — panel cases (CB-E01..E07).** `FUN_0800aaa4` cases `0x02`, `0x09`, `0x0A`
as above; case `0x23` writes `G0[3]` and runs a G1-gated USART2 sequence.

**C4 — PB8 hardware override (CB-H03, CB-H04, CA-36, CB-I01).**
Main loop polls GPIOB bit 8 (`0x0800c32a`). While high: if `0x20000001 == 0`
and `G0[0] != 2`, save `G0[0]` to `0x20000003`, write `G0[0] = 2`
(`0x0800c358`), call `FUN_0800a0c0` (`0x0800c35c`), set `0x20000001 = 1`.
After PB8 is low for >500 passes: if `G0[0]` differs from `0x20000003`,
restore it (`0x0800c372`), call `FUN_0800a0c0` (`0x0800c376`), clear
`0x20000001`. **No EEPROM write** on this path (CB-H05). Local hardware input,
not BT-driven (CA-37).

**C5 — local-key / PB14-PB15 toggle (CA-38, CB-E08, CB-E09).**
`FUN_08007090` → `FUN_0800720c` polls GPIOB bits 14-15 (`0x08007218`,
`0x0800722c`); the `0xCFD` branch with state `0x20000217 == 2` toggles `G0[0]`
between 1 and 3 (`0x080071aa/0x080071b0`), persists EEPROM `0x390`
(`0x080071ba`), copies `G0[0]` to `0x20000003` (`0x080071c8`) and calls
`FUN_0800a0c0` (`0x080071c0`). A user input, not BT-driven.

**C6 — startup apply (CB-D09, CA-46).** `FUN_08008cc4` (called once from main at
`0x0800c1fe`, before the main loop) runs the USART2 handshake and calls
`FUN_0800a0c0` at `0x08008f2c` to apply the persisted `G0[0]`.

**C7 — `mode_apply` = `FUN_0800a0c0(mode)` (CB-D01..D08).**
Saves `G1[6]`; if `G1[6] == 1`, forces it to 0 and sends USART2 `9/0/1` with
delay 50. Then, by computed jump on `mode`: **only `mode == 2` sets PB9**
(`FUN_080066a8`, GPIOB BSRR `0x40010c10`); every other mode (`0,1,3,4,5,>=6`)
resets PB9 (`FUN_080066a4`, GPIOB BRR `0x40010c14`). Delays 10, sends USART2
`9/0/0`; delays 50, restores `G1[6]`, sends `9/0/1`; delays 50; writes the
resend triplet `0x200001e4..e6 = (9, 0, 1)`. **The MCU's only source outputs are
the single PB9 level and USART2 group-9 frames** — there is no mode→routing
table in the image: the complete `0x200019d8:READ` consumer closure is 32
distinct rows — the 31 exact `200019d8:READ` token rows (which already include
the A2 reply copy `0x0800858c`) plus the single indexed alias read `0x080099a0`
(group-9 serializer, base `0x200019d8`, `p3 = 0/1/2`; §5.2 S1). It contains
only compare, mirror, readback/reply and `mode_apply` consumers, and no table
indexed by mode (CA-22 alias-aware closure; §5.2 S1).

**Writer closures (`VERIFIED_STATIC`).**

- `G0[0]` (`0x200019d8:WRITE`): exactly **9** listing rows — `0x08006c3e`
  (restore), `0x080071aa` + `0x080071b0` (local key), `0x0800a58e` (A1/09/02),
  `0x0800b24c` (A1/02), `0x0800b63c` (A1/09), `0x0800b6b0` (A1/0A),
  `0x0800c358` + `0x0800c372` (PB8 override/restore). CB-B11.
- `FUN_0800a0c0` callers: exactly **8** — `0x080071c0` (local key),
  `0x08008f2c` (startup), `0x0800a616` (A1/09/02), `0x0800b260` (A1/02),
  `0x0800b652` (A1/09), `0x0800b6c6` (A1/0A), `0x0800c35c` + `0x0800c376`
  (PB8). CB-D09.
- `0x20000166` (channel lock) writes: **2** — `0x08007e5c` (set),
  `0x0800c244` (clear). CB-H09.
- `0x2000016f` writes: `0x08007dc0` (set) and `0x0800aab0` (clear). CA-16/17.

### 2.7 USART2 (DSP-class link) protocol (`VERIFIED_STATIC`, CA-12, CA-20..CA-23, CB-E15, CB-F01..F07)

- Outbound `FUN_080098ec(group, p2, p3)`: `5A 5A 5A EE 51 01 03 <group>
  <p2> <p3> <flag> 08 <d0..d7> <p2> <p3> <xor> AA`. The body never reads `r3`;
  the `<flag>` byte is RAM `0x200001c1` (state+5; CB-E16). Groups 1/2/3 emit
  nothing (CB-F01). Group 4 reads bank-04 records; group 9 reads `G0/G1/G2` by
  `p3 = 0/1/2` (CB-F03). Group 9 `p3=1` with `G1[6]==0` forces payload byte 0 to
  0 (reads `G1[6]` at `0x080099a6`; CB-E16). 31 call sites (CB-F04).
- Inbound `FUN_08009c30`: 3×`0x7F` sync, 17-byte frame. On completion it copies
  bytes `0x200007f8..fa` to `0x20000802..04`; if the third byte is `0x5A` it sets
  `0x200001bf`/`0x200001c0` (peer-ready, CA-21). If the status byte changed, it
  tests `status & 0x30` and sets/clears **bit 1 of `G0[2]` (`0x200019da`)**.
  It **never** writes `G0[0]`, never calls `FUN_0800a0c0`, and has no
  command dispatch for source selection.
- `G0[2]` bit1: exact-byte xref closure is six rows (four in the USART2 ISR, two
  in restore, CA-22). It is **not** true that G0[2] has no reader: G0 is read
  as an 8-byte block by the A2 reply copy (`0x08008586..0x08008596`,
  `ldrb r2,[r1,r0]`, `r1 = 0x200019d8`, reply on USART1) and by the group-9
  serializer `FUN_080098ec` (`0x0800999c..0x080099ca`, `r10 = 0x200019d8`,
  `p3 = 0`, `ldrb r7,[r0,r5]`, `r5 = 0..7`, sent on USART2 via `0x08009a4c`).
  The alias-aware write closure has **5** sites (the 4 exact rows plus the
  `A1/09/02` indexed 8-byte store `0x0800a58e`, which writes `G0[0..7]`
  including `G0[2]`). **No in-image decision/branch consumer uses bit1**; the
  byte is forwarded in the USART2 group-9 payload and in an A2 reply on
  USART1, so its semantics remain `UNKNOWN` (CA-23).
- `G0[1]` (`0x200019d9`): exact write closure has **2** rows — `0x08006c44`
  (restore) and `0x0800a58e` (`A1/09/02` 8-byte copy). Panel case `0x02` does
  **not** write `G0[1]` (it writes only `G0[0] = b3 = 0x00`; `b2` is echoed
  only). Reads: `0x0800a580` and `0x0800a60c` (A1/09/02 save/compare),
  `0x0800858c` (A2 reply 8-byte copy), and the group-9 serializer loop
  (`0x080099a0`). No in-image decision consumer → semantics `UNKNOWN`.

### 2.8 USART3 (Bluetooth-module candidate) (USART3 RX path `VERIFIED_STATIC`; role name `INFERRED`)

- RX: tag 6 into the collector (§2.5). TX: `FUN_08009a90` (USART3).
- Reply router `FUN_0800982c` builds `77 77 77 EE <ctx[4..0xd]> <payload> <xor>
  AA` at `0x20000592` and dispatches on the stored tag: tag 0 → `0x08009fdc`,
  tags 3/4/5 → `0x080057f0`, tag 6 → `0x08005750`, default (incl. tag 2) →
  USART1 TX byte loop `0x08009a04` (CB-T05).
- `0x08005750`: USART3 sender in `0x30`-byte chunks with `0x6e` delay (CB-G12;
  `0x08005750` has no Ghidra-decompiled file — cite the listing branch
  `0x080098cc b.w 0x08005750`, not a `.c` file).
- `0x0800569c`: USART3 chunked sender, `0x30`-byte chunks + `0x6e` delay (CA-49,
  CB-G12); `FUN_080058c4`: builds the `0x1c`-byte name reply from RAM
  `0x20000188` (`'BLE=SPP='`) via `FUN_08009a90` (CB-G13, CB-G19).
- Auxiliary RAM-init observation (non-rubric, outside §1 pin set; **NOT
  `VERIFIED_STATIC`**, records `AUXILIARY_OBSERVATION`): `app_init_ram.bin`
  shows `'BLE=SPP='` @`0x20000188`, `'\r\n+SPPDATA=\r\n+GATTDATA=Custom\0'`
  @`0x20000195`, `'RD8888'` @`0x2000023e`, `'   Car Audio    '`
  @`0x2000024c`, `' DSP Processer  '` @`0x20000261` (CB-G10, CB-G11). The
  USART3 role label is `INFERRED` and does not rest on these records.
- **No Bluetooth stack / no playback flag**: no `ATS2825`/`Bluetooth`/`BT`/`auto`/`priority`
  literal anywhere (CB-G16..G18); no AT state machine on USART3 (AT+ lives on
  USART1, §2.9). The collector does **not** test the channel tag (§2.5; CA-19),
  so both frame forms from tag 6 reach the same command handlers. The lock
  consumer at `0x0800c268` calls the empty `FUN_08005bf0` directly at
  `0x0800c298`; `FUN_08006f8c` is the latch-clear / 4000-pass path and calls
  only empty stubs (`FUN_0800734c` twice, `FUN_08005bf0`) — no source action
  (CB-H06/H07, CB-T02).

### 2.9 USART1 AT+ path (`VERIFIED_STATIC`, CA-50..CA-52, CB-G01..G09)

Flash strings `AT+\n`, `+++`, `+ok`, `AT+RELD`, `AT+FASSID`, `AT+ENTM`,
`AT+FASSID=`, `AT+FTCPTO=300`, `AT+FMAXSK=1` are sent on **USART1** by
`FUN_080087fc`. It has exactly three call sites, all inside command handlers:
`0x0800864e` (A2/09/42 in `FUN_0800802c`), `0x0800a75a` and `0x0800a7a0`
(A1/09/41, A1/09/42 in `FUN_0800a1a0`). `A1/09/41` passes `'DSP Audio'`. No
timer or autonomous path starts AT+ traffic (CA-51). Waiter `FUN_08007f20`
timeouts at all 11 call sites are ≤ `0x2710` = 10000 ticks = 10.5 s (CA-43,
CA-52).

### 2.10 Timebase and the 15–30 s question (`VERIFIED_STATIC` inventory, `INFERRED` conclusion)

| Carrier | Period / bound | Wall time | Source effect |
| --- | --- | --- | --- |
| TIM2 update | `PSC=0xE0F`, `ARR=0x14` | 1.05 ms | ISR only (§2.3) |
| Main-loop pass (tick flag every 5th TIM2 event) | 5 ticks | 5.25 ms | pacing only |
| `0x2000002c` vs `0x0DAC` (3500) | 3500 × 5.25 ms | ≈18.4 s | **boot-only** handshake in `FUN_08008cc4`, 5 attempts, then bootloader jump (`0x20000018=1`, `FUN_0800907c(0x08004c00)`, SCB->AIRCR) — CA-46 |
| `0x20000182` vs `0x20000184` (`FUN_08007f20`) | ≤ 10000 ticks | ≤10.5 s | AT response wait only |
| `0x2000017e`, `0x20000180`, `0x200001c4`, `0x200001ba`, `0x20000008` | 500 passes | ≈2.6 s | flag timeouts |
| `0x20000004` | 4000 passes | ≈21 s | calls `FUN_08006f8c` once (clears RAM flags, calls empty stubs `FUN_0800734c` twice and `FUN_08005bf0`; **no source action**) — CB-T02, CA-43 |
| `0x200001f4` | 20 passes | ≈105 ms | block-EEPROM flush `FUN_080073f8(0,0)` |
| SysTick | one-shot busy wait | — | never interrupt-enabled (CA-44) |

**Conclusion (`INFERRED`, high).** No timer, compare, subtraction or loop counter
in the STM32 image produces a **15–30 s delayed source change** (CA-43, CA-45).
The only ≈18.4 s threshold runs once before the main loop and ends in a
bootloader jump, not a source change. Any 15–30 s state behind P3 is therefore
tracked **outside** the MCU's timer logic.

### 2.11 Playback flags, manual selection, priority-disable

- **No Bluetooth playback flag exists** in the image: the verified runtime flags
  are PB8 override state, saved mode, loop counters, channel-6 packet flags,
  preset flags, EEPROM-dirty flags and the resend triplet (CB-U10). Nothing in
  the image can distinguish "link connected" from "playback active".
- **Manual source selection**: the verified `G0[0]` writers (panel 0x02 / 0x09 /
  0x0A, local-key 1↔3 toggle, PB8 override to 2, A1/09/02, A1/02/09/0A) are a
  manual-selection *surface* (`INFERRED`, CB-I02) but the value→source table is
  `UNKNOWN` (CB-U01, CB-U07). The image has no source-selection label mapping:
  flash contains only `'DSP Audio'`/`'DSP Processer'` labels and the auxiliary
  RAM-init contains `'BLE=SPP='`/`'Car Audio'`; none maps `G0[0]` values to
  sources.
- **Bluetooth-priority-disable**: no flag, handler, or string named
  priority/auto exists in the image (CB-G16, CB-G18, CB-U08). Absence from the
  MCU image does **not** exclude a disable option implemented in an external
  device.

## 3. Catalogue adjudication and corrections

| # | Item | Ruling |
| --- | --- | --- |
| A1 | **Catalogue B `CB-I03` vs Catalogue A `CA-16`/`CA-17`/`CA-18`/`CA-19`** | **`CB-I03` is wrong as written and is superseded.** `CB-I03` traced only the `0x20000166` lock consumer (`0x0800c268` → direct call to empty `FUN_08005bf0` at `0x0800c298`) and concluded tag-6 frames cannot actuate `G0`/PB9/USART2; `FUN_08006f8c` is the separate latch-clear / 4000-pass path (also only empty stubs). Both collector frame forms are channel-independent: a tag-6 `55 55 55 DD …A5` frame sets `0x2000016f` → `FUN_0800aaa4` A1/02 writes `G0[0]` + EEPROM `0x390` + `FUN_0800a0c0` (CA-16..CA-18); and a tag-6 `77 77 77 EE` frame sets `0x20000162` → `FUN_080097a4` → `FUN_0800a1a0` A1/09/02 writes all of `G0` + `FUN_0800a0c0`. Neither handler tests `0x20000170`. `CB-I03`'s own falsifier ("additional static path shows a USART3 RX frame changing G0/G1/G2, PB9 or USART2") is met by the pinned listing. Adopt `CA-19` (`INFERRED`, medium) and **do not** assert rubric §7.4 A2 exclusion. |
| A2 | **`CB-E03`/`CB-E04`/`CB-E05`/`CB-E06` wording** | The *clamp constants* are right (floor 1 for 0x09, ceiling 3 for 0x0A) but the *operand* is mislabelled "relative to the received byte". `bVar17`/`r2` is the **current `G0[0]`**: `0800b1be ldrb r2,[r5,#0x0] 200019d8:READ` (r5 = `G0` base) → `0800b636 cmp r2,#0x1` / `0800b63a subs r2,r2,#1` / `0800b63c strb r2,[r5,#0x0]`; `0800b6aa cmp r2,#0x3` / `0800b6ae adds r2,r2,#1` / `0800b6b0 strb r2,[r5,#0x0]`; decompiled `0800aaa4.c:272` `bVar17 = *DAT_0800b598`. The received byte at frame+3 (`0x200007d5`) feeds only the reply checksum, not the clamp operand. Corrected reading: case 0x09 = decrement current `G0[0]` down to floor 1; case 0x0A = increment current `G0[0]` up to ceiling 3. |
| A3 | **`CB-U06` vs `CA-43`/`CA-45`/`CA-46`** | Catalogue B did not verify TIM2 period; Catalogue A does (72 MHz APB1 timer clock, `PSC=0xE0F`, `ARR=0x14` → 1.05 ms). Merge: `CB-U06`'s seconds conversion is resolved to 5.25 ms per main-loop pass, which turns 500 passes into ≈2.6 s and 4000 passes into ≈21 s — and still yields **no** 15–30 s source-changing carrier. |
| A4 | **Auxiliary artifact `app_init_ram.bin`** (`CA-14A`, `CB-P05`, `CB-G10`/`G11`) | Outside the rubric §1 pin table. Used only for RAM-initialised strings/bytes; records `CA-14A`/`CB-G10`/`CB-G11` are relabelled `AUXILIARY_OBSERVATION` (non-rubric observation, **not** `VERIFIED_STATIC`), hashed in the verifiers. Not used for the locus conclusion or for any `VERIFIED_STATIC` sentence; the USART3 name is already `INFERRED`. |
| A5 | **Interface role names** (USART1 = panel, USART2 = DSP, USART3 = BT) | Working labels only (`INFERRED`); no pinned artifact names any peer (CA-90, CA-91). `CB-I04`'s "USART1 peer is Bluetooth-class" is plausible but not verified; note that AT+ traffic goes out USART1, so "BT is on USART3" and "AT+ is ATS2825" cannot both be assumed. |
| A6 | **`0x08005750` decompilation** | No `decompiled/08005750.c` exists (function not recovered by Ghidra). Cite the listing branch `0x080098cc b.w 0x08005750` (CB-T05) and the `0x0800569c` chunked sender instead. |

## 4. Ranked hypotheses (address-level)

### H1 — The external module on USART3 decides, and commands the STM32 (rank 1, `INFERRED`, medium)

**Mechanism.** The module detects playback start/pause itself (it has the audio
and the link state; the MCU sees neither). On playback start it sends an A1
source-change frame on USART3 → the STM32 writes `G0[0]`/EEPROM `0x390`, sets
PB9 = 1 and emits USART2 group-9 frames to the DSP. After pause it keeps a
15–30 s timer in its own firmware and then sends the reverse frame → `G0[0]`
back to `0x04`, PB9 = 0, USART2 `9/0/0`. P1/P5 fit naturally (a connected but
idle link sends no command); P2/P4 fit (immediate command); P3 fits (module
timer). Zero-volume override fits because nothing on this path depends on audio
level.

**Verified premises (address level).**

| Step | Evidence |
| --- | --- |
| Module TX reaches the collector as tag 6 | `0x08009cf8 b.w 0x08007d78`, `0x08009cd8` (CA-11, CA-13) |
| Collector accepts either frame form from tag 6 | `0x08007dc0` (`0x2000016f`), `0x08007e56` (`0x20000162`); lock only rejects *other* tags (`0x08007d82..0x08007d86`) (CA-15..CA-16) |
| Path A: `55/DD` A1/02 | `0x0800aaa8` → `0x0800aab0` → `0x0800aaba` → `0x0800b1cc` → `0x0800b24c` (`G0[0]`) → `0x0800b25a` (EEPROM `0x390`) → `0x0800b260` (`mode_apply`) (CA-17, CA-18) |
| Path B: `77/EE` A1/09/02 | `0x0800c21c` (`FUN_080097a4`) → `0x0800981c` (`FUN_0800a1a0`) → `0x0800a58e` (`G0[0..7]`) → `0x0800a616` (`mode_apply`) (CB-C01..C05, CA-19 premises) |
| Actuation | `FUN_0800a0c0`: PB9 via `0x0800a0e2..0x0800a11a` (only mode 2 sets), USART2 `9/0/1`, `9/0/0`, `9/0/1` (CB-D01..D07) |
| Peer notification | `FUN_080098ec` group 9 `p3=0` = `G0`, `p3=1` = `G1`, `p3=2` = `G2` (CB-F03) |
| No MCU timer can do P3 | §2.10 (CA-43, CA-45, CA-46) |
| Reply path exists to the module | tag 6 → `0x080098cc b.w 0x08005750` (CB-T05), `FUN_080058c4` (CB-G13) |

**Assumption.** USART3 pins PB10/PB11 are wired to the Bluetooth module; the
module's firmware contains the playback detector, the 15–30 s timer, and emits
one of the two A1 frames.

**Falsifier.** A logic capture on PB10/PB11 during playback start and across the
15–30 s pause window shows no frame at all (or shows only frames that are not
`55 55 55 DD A1 02 …A5` / `77 77 77 EE A1 …`), while PB9 still toggles; or a
schematic shows USART3 is not connected to the Bluetooth module.

**Confidence: medium.** Every MCU-side link is `VERIFIED_STATIC`, but the
decisive half (module firmware, wiring) is not in the pinned evidence
(CA-91, CA-92). It is rank 1 because it is the only hypothesis consistent with
both the immediate override and the absence of any MCU 15–30 s carrier.

### H2 — The DSP-class subsystem arbitrates internally (rank 2, `INFERRED`, low-medium, NOT EXCLUDED)

**Mechanism.** The DSP-class device receives audio directly (Bluetooth and RCA
both arrive there) and switches its internal input selector on playback/pause
with its own 15–30 s timer; the MCU is a bystander that only mirrors `G0[0]`
over USART2.

**Evidence for / against.** USART2 carries a full peer protocol (`5A 5A 5A EE
51 01 03 …`, 31 call sites, group 4 bank-04 records, group 9 settings) and the
DSP does report a status byte (`status & 0x30` → `G0[2]` bit1, CA-20), so the
DSP-class peer is an active participant. Against: the STM32 **does** expose
verified source-change writers to a remote frame (`C1`, `C2`), and the bench
correlation `G0[0]` 0x02↔BT on / 0x04↔BT off shows the stored mode changes with
Bluetooth state — if the DSP switched internally without telling the MCU,
`G0[0]` would not track it. **No MCU-visible USART2 command path** for source
selection exists (USART2 RX only updates `G0[2]` bit1 and the peer-ready flag),
so if the DSP decides, the MCU learns of it only through `G0[0]` writes that
must still come from §2.6 — or not at all.

**Falsifier.** Passive capture shows `G0[0]`/PB9/USART2 group-9 frames changing
at playback start while USART3 and USART1 carry no frames; or the DSP's own
status output changes source with `G0[0]` unchanged.

**Confidence: low-medium.** Not excluded, because no DSP runtime image exists in
the pinned set (`CA-92` scope).

### H3 — The STM32 decides autonomously via an internal timer/flag (rank 3, **EXCLUDED** as an internal mechanism; relay role NOT excluded)

**E1–E4 exclusion evidence (rubric §7.2) for "STM32 is the autonomous decider":**

- **E1 — Mechanism definition (rubric §7.2).** An autonomous STM32 decider
  would require (a) an input edge carrying a BT-playback-state signal that is
  not merely link-up and not a user/host command; (b) an internal decision
  selecting the source within the 15–30 s pause window; and (c) an output edge
  changing source selection: a `G0`/`G1`/`G2` store (`0x200019d8..ef`, EEPROM
  `0x390`), a `FUN_0800a0c0` call, a PB9 set/reset, or a USART2 group-9 `9/r*`
  frame. Its internal-only observable effect would be `G0[0]`/PB9/USART2
  changing with no USART3/USART1/USB frame and no PB8/PB14/PB15/local-key
  input.
- **E2 — Surface enumeration (rubric §7.2).** Input edges: collector call
  sites tag 0 `0x080061b6` / tag 2 `0x08009c24` / tag 6 `0x08009cf8` (CA-13);
  the five enabled IRQs 20/28/37/38/39 (CA-32); EXTI handlers (entries
  22/23/24/26/39, dead because EXTI IMR/EMR/RTSR/FTSR never written, CA-31/33);
  polled PB8 and PB14/PB15 inputs (CA-34..38); GPIOB bit-bang EEPROM helpers
  `0x08006a28/6aa4/6b08` (CB-B16/B17); TIM2 ISR `0x08009558`; SysTick
  `0x08007ff0` (one-shot only); main-loop pass counters; and the USART1 AT+
  flow `FUN_080087fc → FUN_08007f20 → FUN_08009a24` (CA-50..52). Output edges:
  the complete alias-aware S1 closure in §5.2.
- **E3 — Closure / contrary proof (rubric §7.2).** Closure over the pinned
  image: every candidate input reaches either a user/local input (PB8,
  PB14/15, panel commands), a host/USB command (tag 0/2), or a peer frame
  (tag 6) whose handler runs only when such a frame arrives; none is a
  Bluetooth playback-state signal, and the MCU image has no playback flag
  (verified runtime-flag inventory, §2.11; CB-U10) and no 15–30 s timer carrier (CA-43/44/45/46). The lock
  `0x20000166`'s consumer calls empty `FUN_08005bf0` directly at
  `0x0800c298`; the 4000-pass path calls `FUN_08006f8c`, which clears RAM flags
  and calls empty stubs `FUN_0800734c` (twice) and `FUN_08005bf0` (CB-T02).
  No playback→S1 actuation path exists (S1–S4 in §5.2).
- **E4 — Residual statement (rubric §7.2).** Not excluded: the external
  module on USART3 (firmware, wiring, internal/analog behaviour), the DSP
  subsystem (no runtime image), and the STM32's verified relay/executor role
  (`C1`..`C7`). Absence from the MCU flash is not treated as evidence against
  an external device (rubric §5/§7.2); AT+ strings do exist on USART1 and
  name no peer (CA-50..52).

**What is *not* excluded:** the STM32 as **relay/executor** (`C1`, `C2`, `C7`)
is `VERIFIED_STATIC`. H3 is excluded only in its "autonomous decider" form.

### H4 — The MCU local-key / PB8 path is being mistaken for Bluetooth (rank 4, **EXCLUDED**)

Both writers are verified local inputs with different value patterns (PB8 forces
2 and restores the saved value; the key toggles 1↔3), neither is time-based
(PB8 restores after 500 passes ≈2.6 s, not 15–30 s), and neither is coupled to
any link state (CA-36, CA-37, CA-38, CB-H03, CB-H04). Cannot produce P2–P4.

### Ranking summary

| Rank | Hypothesis | Label | Confidence | Decisive test |
| --- | --- | --- | --- | --- |
| 1 | H1 external module on USART3 commands source change | `INFERRED` | medium | USART3 frame at playback start and at pause+15–30 s |
| 2 | H2 DSP-class peer arbitrates internally | `INFERRED` | low-medium | `G0[0]`/PB9 change with silent USART3/1 |
| 3 | H3 STM32 autonomous decider | `EXCLUDED` (rubric §7.2 E1–E4; §7.3 S1–S5) | high | — (excluded); relay role `VERIFIED_STATIC` |
| 4 | H4 MCU local-key / PB8 mistaken for BT | `EXCLUDED` | high | — |

## 5. Arbitration-locus conclusion

### 5.1 Locus dispositions (rubric §7.1 format)

| Locus | Disposition | Evidence / criteria |
| --- | --- | --- |
| **STM32** (app image `0x08005000..0x0800ffff`) | **As autonomous decider: `EXCLUDED`** (rubric §7.2 E1–E4; §7.3 S1–S5; `INFERRED`, high). **As executor/relay: `RULED IN` / `VERIFIED_STATIC`** — `C1`/`C2`/`C7`, `0x0800b24c`, `0x0800a58e`, `0x0800a0c0`, PB9, USART2 group 9. | E1 §4 H3; E2 S2 closure; E3 §5.2 S1–S3 closure; E4 §4 H3; S5 §5.2 wording; closures CA-13, CA-22, CA-31..CA-38, CA-43..CA-46, CA-50..CA-52, CB-B11, CB-B13 (alias-aware), CB-B14 (alias-aware), CB-D09, CB-F01..F04, CB-H09, CB-T01..T04. |
| **ATS2825 / external Bluetooth module** | **RULED IN (`INFERRED`, medium, H1)** as preferred locus; **A3 residual: internal/analog behaviour `NOT EXCLUDED / UNKNOWN`**. | A1 (positive evidence): the MCU exposes two verified tag-independent digital source-change paths to whatever drives USART3 RX (`0x08007dc0`, `0x08007e56` → `0x0800b24c`/`0x0800a58e` → `0x0800a0c0`). A2 (digital-control-path exclusion) is unavailable: the MCU does provide the command path, so the module is not excluded; no "ATS2825 excluded" claim. A3 (residual): module firmware, wiring, internal/analog gating, and the 15–30 s timer are outside the pinned evidence (CA-91, CA-92). A4 (no false absences): AT+ command strings do exist on USART1 (`FUN_080087fc`, CA-50..CA-52); their target/identity is unproven, not absent; token scan shows no `ATS2825`/`Bluetooth`/`priority`/`auto` literal (CA-90, CB-G16..G18); USART3 RX path exists (`0x08009cd8`, tag 6); the image has no playback-state flag (§2.11 verified runtime-flag inventory; CB-U10). A5 (ruling in): 15–30 s carrier absent in the MCU (CA-43/45/46), present nowhere else in the pinned set → external side is the remaining owner. |
| **DSP subsystem** | **NOT EXCLUDED / `UNKNOWN`** (candidate hypothesis H2 `INFERRED` low-medium). No DSP runtime image in the pinned set. | D1: no DSP firmware, ROM dump, or datasheet in the pinned evidence (CA-92 scope). D2: the MCU-visible USART2 command path contains **no** source-selection command (USART2 RX only sets `G0[2]` bit1 and the peer-ready flag; `FUN_080098ec` is MCU→peer). D3: `G0[2]` bit1 has no in-image decision consumer (it is forwarded in the USART2 group-9 payload and in an A2 reply on USART1; CA-22) and `G0[1]` has no in-image decision consumer. D4: the only MCU evidence tying DSP to source is indirect (the `'DSP Audio'` AT string, `'DSP Processer'` preset name, `status & 0x30` → `G0[2]` bit1). Because D1 blocks inspection, the DSP cannot be excluded. |

### 5.2 Exclusion-evidence conformance (rubric §7.2 E1–E4 and §7.3 S1–S5)

**Rubric §7.2 E1–E4.** The four required elements are stated in §4 H3:
E1 mechanism definition; E2 surface enumeration; E3 closure or contrary proof;
E4 residual statement. (The old carrier/no-input labels were not the rubric's
E1–E4 and have been replaced.)

**Rubric §7.3 S1–S5 (STM32 as autonomous decider).**

- **S1 Output-surface closure (rubric §7.3).** All source-changing output
  surfaces are closed over the pinned listing; aliases (indexed/halfword
  base+offset) are included:
  - **G0/G1/G2 stores (alias-aware).** All 18 flash word literals resolving
    into `0x200019d8..0x200019ef` are enumerated; the store closure is:
    `G0[0]` 9 sites (`0x08006c3e`, `0x080071aa`, `0x080071b0`, `0x0800a58e`
    index 0, `0x0800b24c`, `0x0800b63c`, `0x0800b6b0`, `0x0800c358`,
    `0x0800c372`); `G0[1]` 2 (`0x08006c44`, `0x0800a58e` index 1); `G0[2]` 5
    (`0x08006e90`, `0x08006f6c`, `0x08009c90`, `0x08009c9a`, `0x0800a58e`
    index 2); `G0[3]` 3 (`0x08006c5e`, `0x0800b7fe`, `0x0800a58e` index 3);
    `G0[4..7]` 1 each (`0x0800a58e` indices 4..7); `G1[0..1]` 5 each
    (`0x08006c4a` halfword, `0x0800b2b8` halfword, `0x0800b4ea` halfword,
    `0x0800b574` halfword, `0x0800a642` loop); `G1[2..5]` 2 each
    (`0x08006c4e`, `0x08006c50`, `0x08006c54`, `0x08006c5a` plus `0x0800a642`
    indices 2..5); `G1[6]` 9 (`0x08006c5c`, `0x08006f5c`, `0x080089f6`,
    `0x08008a3e`, `0x0800a0d0`, `0x0800a134`, `0x0800a642` index 6,
    `0x0800b804`, `0x0800b890`); `G1[7]` 1 (`0x0800a642` index 7);
    `G2[0..7]` 2 each (restore `0x08006c64/6c68/6c6c/6c70/6c74/6c78/6c7a/6c7e`
    plus `0x0800a680` loop). The indexed `A1/09/02` store `0x0800a58e`
    (`G0[0..7]`), `A1/09/05` `0x0800a642` (`G1[0..7]`) and `A1/09/06`
    `0x0800a680` (`G2[0..7]`) are the previously omitted aliases.
  - **`FUN_0800a0c0` callers:** exactly 8 (`0x080071c0`, `0x08008f2c`,
    `0x0800a616`, `0x0800b260`, `0x0800b652`, `0x0800b6c6`, `0x0800c35c`,
    `0x0800c376`; CB-D09).
  - **EEPROM `0x390` writes:** exactly 7 `FUN_08006b48` call sites with
    `r0=#0x390`: `0x08006c8a` (restore, 24 B), `0x080071ba` (local key),
    `0x0800a5fe` (A1/09/02), `0x0800b25a` (A1/02), `0x0800b64c` (A1/09),
    `0x0800b6c0` (A1/0A), `0x0800b81e` (panel case 0x23).
  - **PB9 set/reset:** the only `#0x200` pin-mask immediate is `0x0800a0e4`,
    paired with GPIOB from literal `0x0800a160` (`0x0800a0e2`), tbb at
    `0x0800a0ec`; exactly 7 branch sites in `FUN_0800a0c0`: set only
    `0x0800a102` (`FUN_080066a8`), reset `0x0800a0f6`, `0x0800a0fc`,
    `0x0800a108`, `0x0800a10e`, `0x0800a114`, `0x0800a11a` (`FUN_080066a4`).
  - **USART2 group-9 mode frames:** `FUN_080098ec` has 31 call sites
    (CB-F04); group 9 (`p3=0/1/2` = `G0/G1/G2`) only reads the block and emits
    frames on USART2; no other serializer emits source group-9 state.
  - **Every other source/priority surface:** collector has exactly 3 call
    sites (tags 0/2/6; CA-13); NVIC enables only IRQs 20/28/37/38/39 (CA-32);
    EXTI cannot fire (CA-31/33); AT+ `FUN_080087fc` has exactly 3 call sites,
    all inside command handlers (CA-51) and is never autonomously started;
    PB8/local-key are user inputs (`C4`/`C5`).
  - **`0x200019d8` reader closure (positive, no UNKNOWN citations):** 32
    distinct rows — the 31 exact `200019d8:READ` token rows (verified; they
    already include the A2 reply copy `0x0800858c`, `ldrb r2,[r1,r0]`,
    `r1` = `0x200019d8`), plus the single indexed alias read `0x080099a0`
    (`ldrb r7,[r0,r5]`, `r10` = `0x200019d8`, `p3` selects G0/G1/G2). Every
    consumer is a compare, mirror/store, readback/reply, serializer copy or
    `mode_apply` input; no lookup table indexed by mode exists (CA-22
    alias-aware closure). Source outputs remain only PB9 and USART2 group-9
    frames.
- **S2 Input-surface closure (rubric §7.3).** Enumerated from pinned listing:
  USART3 IRQ vector 55 → `0x08009cd8` → collector tag 6 at `0x08009cf8`, with
  the lock consumer at `0x0800c268` calling empty `FUN_08005bf0` at
  `0x0800c298`; USART1 IRQ vector 53 → `0x08009c04` → tag 2 at `0x08009c24`;
  USB tag 0 at `0x080061b6` (CA-14); EXTI handlers entries 22/23/24/26/39
  (dead: EXTI IMR/EMR/RTSR/FTSR never written, CA-31; IRQs only 20/28/37/38/39
  enabled, CA-32; gates evaluate 0, CA-30/33); GPIOB IDR poll paths (CA-34),
  including the bit-bang helpers `0x08006a28`/`0x08006aa4`/`0x08006b08` which
  are EEPROM I²C only (CB-B16/B17), plus PB8 (`C4`, CA-36) and PB14/15
  (`C5`, CA-38) local-user inputs; TIM2 ISR `0x08009558` (vector 44; reads
  `G1[2]` at `0x08009618` to set compare `0x20000026 = 5*G1[2]+10`, no G0/G1/G2
  write and no `FUN_0800a0c0` call); SysTick `0x08007ff0` (one-shot busy-wait,
  `TICKINT` never set, CA-44); RAM tick/loop counters (500/4000/20 passes,
  CB-T01..T04; boot-only ≈18.4 s handshake ends in bootloader jump CA-46;
  ≈21 s 4000-pass event calls `FUN_08006f8c` which clears RAM flags and calls
  empty stubs `FUN_0800734c` twice and `FUN_08005bf0`); USART1 AT+ flow
  `FUN_080087fc → FUN_08007f20 → FUN_08009a24` (3 command-handler call sites;
  waiters ≤10000 ticks = 10.5 s; never autonomously started).
- **S3 No playback→source edge (rubric §7.3).** User/host flows are explicitly
  separated: `C1` (host `77/EE` A1/09/02), `C2` (7-byte A1/02/09/0A),
  `C3` (panel cases), `C4` (PB8), `C5` (PB14/15 key), `C6` (boot apply) and
  `C7` (`mode_apply`). No MCU-visible Bluetooth-playback-specific input exists
  (no playback flag — §2.11 verified runtime-flag inventory, CB-U10); no timer/tick-delta branch in the 15–30 s window
  writes G0, calls `FUN_0800a0c0`, or changes PB9; the only ≈18.4 s threshold is
  the boot-only handshake ending in a bootloader jump (CA-46). A tag-6 frame
  can command a source change only when an external peer sends it (C1/C2);
  that is relay/peer-triggered, not STM32-autonomous.
- **S4 Citations (rubric §7.3).** Each closure above carries addresses,
  counts and record ids; the channel map includes all three collector tags
  0/2/6 (CA-13); AT+ strings are treated as candidate actuation (not omitted)
  and shown command-handler-only (CA-50..52); `verify_bt_analysis_report.py`
  re-derives every S1 count/set and the E1–E4/S1–S5 wording anchors.
- **S5 Wording (rubric §7.3).** Scoped exclusion statement: **"no autonomous
  BT-playback→source-change path exists in the MLPH-EV1.03 STM32 image"**.
  The STM32 is `RULED IN` as relay/executor (`C1`, `C2`, `C7`,
  `VERIFIED_STATIC`); the statement does not claim "STM32 is not involved".

**Conclusion of §7.3 test.** S1–S4 are met and S5 is satisfied with the scoped
wording above; STM32 is `EXCLUDED` only as an *autonomous decider* (`INFERRED`,
high), and `RULED IN` as relay/executor (`VERIFIED_STATIC`).

### 5.3 Conclusion (with confidence and evidence classification)

1. **Source arbitration is not implemented in the STM32 app image.** The STM32
   is a *relay*: it owns `G0[0]` (RAM `0x200019d8`, EEPROM `0x390`), exposes the
   source-change command surface to the panel/host/USB and to whatever drives
   USART3, and emits the decision to the rest of the unit as **one GPIO level
   (PB9)** and **USART2 group-9 frames** (`FUN_0800a0c0`). `VERIFIED_STATIC` for
   the relay; `EXCLUDED` (rubric §7.2 E1–E4; §7.3 S1–S5; `INFERRED`, high) for the autonomous-decider
   form.
2. **Preferred locus (RULED IN, `INFERRED`, medium): the external Bluetooth
   module on USART3** (H1). It ranks first because it is the only candidate
   with a verified, tag-independent MCU-side source-change command path
   (`USART3` tag 6 → `0x2000016f`/`0x20000162` → `0x0800b24c`/`0x0800a58e` →
   A1 actuators), while no MCU-visible USART2 source-selection command exists.
   This does not rest on a claim that other candidates cannot hold state: the
   DSP-class peer also receives audio and can hold its own timer (H2), and the
   MCU image contains no 15–30 s source-change timer.
3. **The DSP subsystem is not excluded** (H2, `INFERRED` low-medium) and cannot
   be settled without its runtime image or a capture; the MCU-visible USART2
   protocol carries no source-selection command, which weakens but does not
   eliminate it.
4. **What would change the conclusion.** A passive capture showing a USART3
   frame at playback start and again 15–30 s after pause, with PB9/USART2
   following it, promotes H1 toward `VERIFIED_RUNTIME`. A capture showing
   `G0[0]`/PB9/USART2 changing with USART3 and USART1 silent, or `G0[0]`
   unchanged while audio switches, promotes H2 and demotes H1. No capture exists
   in the pinned evidence; the 15–30 s origin remains `UNKNOWN` in the sense of
   CA-92 (the *carrier* is unknown; the MCU-side carrier is excluded).

## 6. Candidate commands and payloads (static-derived, UNEXECUTED)

**None of these were sent.** They are derived from the pinned listing for use in
the verification procedure of §7, and each is marked with the write risk.

### 6.1 7-byte `55/DD` family (fully literal; from `FUN_0800aaa4`)

Rule (`VERIFIED_STATIC`, `0x0800aaba..0x0800aaca`): `b5 = b0^b1^b2^b3^b4`;
last byte `0xA5`; wire form `55 55 55 DD b0 b1 b2 b3 b4 b5 A5`. Replies go out
**USART1** (`FUN_08009a70`).

| Purpose | Bytes (hex) | Effect (`VERIFIED_STATIC`) | Writes EEPROM? |
| --- | --- | --- | --- |
| Set `G0[0] = 0x02` | `55 55 55 DD A1 02 00 02 00 A1 A5` | `0x0800b24c` `G0[0]`; `0x0800b25a` EEPROM `0x390`; `0x0800b260` `mode_apply(2)` → PB9 set + USART2 `9/0/1`, `9/0/0`, `9/0/1` | **yes** |
| Set `G0[0] = 0x04` (factory) | `55 55 55 DD A1 02 00 04 00 A7 A5` | same, `mode_apply(4)` → PB9 reset + USART2 `9/0/0` | **yes** |
| Set `G0[0] = 0x00` (b3 = 0x00; b2 = 0x01 echoed only, `G0[1]` untouched) | `55 55 55 DD A1 02 01 00 00 A2 A5` | `0x0800b24c` `G0[0]=0x00`; `0x0800b25a` EEPROM `0x390`; `0x0800b260` `mode_apply(0)` → PB9 reset + USART2 `9/0/0`; reply echoes b2 | **yes** |
| Decrement `G0[0]` (floor 1) | `55 55 55 DD A1 09 00 00 00 A8 A5` | `0x0800b63c`; persist; `mode_apply` | **yes** |
| Increment `G0[0]` (ceiling 3) | `55 55 55 DD A1 0A 00 00 00 AB A5` | `0x0800b6b0`; persist; `mode_apply` | **yes** |
| Read `G0[0]` | `55 55 55 DD A2 02 00 00 00 A0 A5` | `0x0800af58` reads `G0[0]`; reply `55 55 55 DD 0A 53 A2 02 <b2> <G0[0]> 01 03 <xor> A5` | no |
| Read `G1[0..1]` (u16) | `55 55 55 DD A2 03 00 00 00 A1 A5` | `0x0800afc0` reads `G1[0]`; reply `55 55 55 DD 0D 53 A2 03 <b2> <G1[0]> <G1[1]> 00 00 42 00 <xor> A5` | no |

Reply checksum formulas (`VERIFIED_STATIC`): A1/02 `b2^b3^0xFA`
(`0800aaa4.c:309`; listing `0x0800b29c` `eor r5,r0,#0xfa` / `0x0800b2a8`
`eors r0,r5`), A1/01 `b2^b3^0xF9` (`:290`; `0x0800b230`), A1/09
`b2^b3^0xF1` (`:465`), A1/0A `b2^b3^0xF2` (`:486`).
Error reply for bad XOR or unknown opcode: `55 55 55 DD 04 52 56 A5`
(`0x0800ab18..0x0800ab48`).

Other verified A1 subcommands in the same switch: `0x01` (calls `FUN_08007370`
preset recall, `0x0800b1f4`), `0x20` (bank-04 volume step,
`0x0800b63c`-style `FUN_080098ec(4,…)` path), plus table entries up to `0x24`
and an `0xA2` read family (subcommands `0x01..0x11`, `0x12`, `0x23`, `0x51`;
`0x0800ae0a`). Not tabulated here because their semantics are not part of the
source path.

### 6.2 `77/EE` host frame family (field-level; header bytes not fully pinned)

Verified structure: `77 77 77 EE` + `[4..0xb]` header + `[0xc..0xd]` u16 payload
length + `[0xe..]` payload + `[0x19e]` XOR(header `[4..0xd]` + payload) +
`[0x19f] = 0xAA`; opcode at `[4]`; collector gate `frame[5] == *0x20000227`
(persisted at EEPROM `0x14`, `0x08006cbc`, `0x0800a8aa`).

| Purpose | Handler condition (`VERIFIED_STATIC`) | Payload |
| --- | --- | --- |
| Write `G0` (8 B) + persist + `mode_apply` | opcode `0xA1`, `param_2 == 3`, `param_3 == 2` (`FUN_0800a1a0`, `0x0800a57a..0x0800a632`) | 8 bytes copied verbatim to `G0` (e.g. `02 00 00 00 00 00 00 00`) |
| Write `G1` (8 B) | opcode `0xA1`, group 9 sub 05 (CB-E10) | 8 bytes → `G1`, EEPROM `0x398`, USART2 `9/1` |
| Write `G2` (8 B) | opcode `0xA1`, group 9 sub 06 (CB-E11) | 8 bytes → `G2`, EEPROM `0x3a0`, USART2 `9/2` |
| AT command run | opcode `0xA1` group 9 sub 41/42; opcode `0xA2` group 9 sub 42 (CB-G08/G09) | name/buffer arguments |
| Read (host query) | opcode `0xA2` → `FUN_0800802c` | varies |

The exact byte values the vendor host tool places in header bytes `[5..0xb]`
are not pinned; do not send hand-built `77/EE` frames.

### 6.3 USART2 frames the STM32 will emit (expected observation, not a command)

`FUN_080098ec` (`VERIFIED_STATIC`): `5A 5A 5A EE 51 01 03 <group> <p2> <p3>
<flag> 08 <d0..d7> <p2> <p3> <xor> AA`. Group 9: `p3=0` → `G0` (bytes
`0x200019d8..df`), `p3=1` → `G1` (byte 0 forced 0 when `G1[6]==0`), `p3=2` →
`G2`. `mode_apply` emits `9/0/1`, `9/0/0`, `9/0/1` with 50/10/50 delay units
between them, and the resend triplet `0x200001e4..e6 = (9,0,1)` is re-sent by
the main loop (`0x0800c2de..0x0800c2ee`). Boot handshake: group 4 `p2=0`,
`p3=0x1f` every ~10 ms until the peer sends `0x5A` (CB-F12, CA-46).

### 6.4 AT+ strings on USART1 (`VERIFIED_STATIC`, host-triggered only)

`AT+\n` (`0x08008964`), `+++` (`0x08008970`), `AT+RELD\n` (`0x08008978`),
`AT+FASSID\n` (`0x08008990`), `AT+ENTM\n` (`0x0800899c`), `AT+FASSID=`
(`0x080089ac`), `AT+FTCPTO=300\n` (`0x080089c0`), `AT+FMAXSK=1\n`
(`0x080089d0`). Sent only from `FUN_080087fc` via A1/09/41, A1/09/42, A2/09/42
(CA-50..CA-51, CB-G01..G09). Useful as a **module-identity probe** in a passive
capture: if these strings appear on USART1 during a source change, the USART1
peer (not USART3) is the module being queried.

### 6.5 Safety notes

- Every `A1/02`, `A1/09`, `A1/0A` frame **writes EEPROM `0x390`** (persistent
  across power cycles). They are destructive to the unit's stored state and must
  not be sent outside a backed-up, rollback-prepared session with owner
  approval.
- The read-only probes are the `A2` frames (`A2/02`, `A2/03`) and the MCU's own
  USART2 group-9 frames; even those require a write-capable connection, which
  this static task explicitly forbids.
- Do **not** hand-build `77/EE` frames: header bytes `[5..0xb]` are not pinned
  and the collector's `frame[5]` gate rejects unknown values silently.

## 7. Proposed SAFE hardware verification procedure (UNEXECUTED)

> This section is a *proposal*. Nothing here was executed. **No hardware was
> connected**, no UART/USB/HID traffic was sent, no firmware or EEPROM was
> written, no reset/preset change was performed, and no blind command fuzzing
> was done. It respects the task constraints: no hardware connection, no
> UART/USB/HID commands, no flashing, no EEPROM writes, no reset/preset
> changes, no blind fuzzing.

### 7.1 Preconditions and safety rules

1. Passive capture first (Phase V0). No TX on any line.
2. Read-only bench reads only in Phase V1 (`A2/09/02`-style raw reads through the
   existing read-only SDK path; `dsp.source.read_raw()` is the verified
   read-only accessor for the 8 `G0` bytes).
3. Any write test (Phase V3) is **out of scope of this task**, requires the
   owner's explicit approval, a full backup, a prepared rollback, one write per
   step, no automatic retry, and a readback diff — per the bench protocol in
   `input-source-backlog.md`.
4. No factory reset, no firmware flash, no direct EEPROM write, no command
   fuzzing.

### 7.2 Capture points (logic analyzer + UART decode)

| Signal | MCU pin | Role | Trigger / decode |
| --- | --- | --- | --- |
| USART3 RX (module → MCU) | PB11 | collector tag 6 | decode 8-N1; trigger on `0x55` and `0x77`; look for `55 55 55 DD A1 02 …A5` or `77 77 77 EE A1 …` |
| USART3 TX (MCU → module) | PB10 | replies (`0x08005750`, `FUN_080058c4`) | decode; check whether the MCU replies at all on source change |
| USART1 RX / TX | PA10 / PA9 | panel/host link | decode; check for AT+ strings and `55 55 55 DD 51 A1 …` replies (these appear on USART1 whenever `FUN_0800aaa4` handles a frame from *any* channel) |
| USART2 RX / TX | PA3 / PA2 | DSP-class link | decode; expect `5A 5A 5A EE 51 01 03 09 …` around any source change |
| PB9 | PB9 | mode output (only mode 2 high) | edge trigger; the single most compact MCU-side indicator |
| PB8 | PB8 | local override input | edge trigger (must stay quiet during the BT test) |
| PB14 / PB15 | PB14, PB15 | local-key input | edge trigger (must stay quiet during the BT test) |
| PB4, PC15 | PB4, PC15 | boot handshake fault pins (CA-46) | only relevant at power-on |
| GND + 3V3 | — | reference | — |

### 7.3 Phase V0 — passive capture (no writes)

Sequence, with time-stamped markers: power-on → wait for boot handshake on
USART2 (`5A 5A 5A EE 51 01 03 04 00 1F …`) → Bluetooth connects, **idle** (P1)
→ start playback (P2) → pause (P3) → wait 60 s → resume (P4) → disconnect.

| Window | Expected under H1 (external module) | Expected under H2 (DSP) |
| --- | --- | --- |
| BT connect, idle | no `A1` frame on USART3; PB9 unchanged; `G0[0]` stays 0x04 | same |
| Playback start | `55 55 55 DD A1 02 00 02 00 A1 A5` (or a `77/EE` A1/09/02 frame) on **PB11** within ms; then PB9 rises; then USART2 group-9 frames; USART1 echoes a `55 55 55 DD 51 A1 …` reply | USART3 silent; PB9 unchanged; possibly no USART2 traffic |
| Pause | USART3 silent for the whole window; **no** MCU timer event | USART3 silent; USART2/DSP internal |
| Pause + 15–30 s | a second `A1` frame on PB11 (`G0[0]` → 0x04) **precedes** PB9 falling and USART2 `9/0/0` | no USART3 frame; PB9 unchanged (or changes with no frame) |
| Resume | immediate `A1` frame on PB11 → PB9 rises | USART3 silent |

Also capture the **falsifiers already recorded in Catalogue A**: if no
`55 55 55 DD A1 02` (and no `77/EE A1`) frame ever appears on PB11 during
playback or the pause window (CA-19 falsifier); if PB14/PB15 never transition
near the pause (CA-38 falsifier); if there is no external frame *and* no MCU
timer activity in the 15–30 s window (CA-45/CA-46 falsifier, which would leave
the carrier unidentified rather than assigned).

### 7.4 Phase V1 — read-only state sampling

Using only the verified read-only path (raw `G0` read), sample at: BT off,
BT connected idle, playback 0–5 s, pause +0 s, +5 s, +10 s, +15 s, +20 s, +25 s,
+30 s, resume. Record `G0[0]`, `G0[2]`, `G1[6]`, plus PB9 from the logic
capture. Pass criteria: `G0[0]` changes at playback start and returns 15–30 s
after pause; `G0[2]` bit1 (peer status) is checked as a candidate side-channel
but its meaning is `UNKNOWN` (CA-23) so it is recorded, not interpreted.

### 7.5 Phase V2 — decision matrix

| Observation | Conclusion |
| --- | --- |
| USART3 A1 frame precedes PB9/USART2 at playback start and at pause+15–30 s | H1 supported; promote to `VERIFIED_RUNTIME` (module = arbitration locus) |
| PB9/USART2 change at playback start with USART3 + USART1 silent, `G0[0]` unchanged | H2 supported (DSP-class peer switches internally); H1 demoted |
| `G0[0]` changes with no USART3/USART1/USART2 frame and PB9 toggling | re-open H3 with the new evidence (would falsify E1–E3) |
| PB8 or PB14/15 toggles during the test | re-run with the inputs isolated; H4 contamination |
| No frame and no PB9 change while audio switches | arbitration is downstream of the MCU (DSP or analog mux); the MCU image is a bystander for that transition |

### 7.6 Phase V3 — controlled write (requires owner approval; NOT part of this task)

If and only if V0–V2 are inconclusive, a single backed-up write of the `A1/02`
frame (e.g. `55 55 55 DD A1 02 00 02 00 A1 A5`) into the verified host/panel
command channel, with readback of `G0`, EEPROM `0x390`, PB9 and USART2, would
confirm that the MCU-side actuation path works end-to-end. This is listed for
completeness only; it is a persistent EEPROM write and must not be attempted
under the static-only constraint.

## 8. Open questions (`UNKNOWN`)

| # | Question | Search scope exhausted | Next evidence needed |
| --- | --- | --- | --- |
| U1 | Meaning of `G0[0]` values (0x02 = BT? 0x04 = RCA?) | all writers/readers in the image (CB-U01, CB-B11) | controlled V1 sampling + bench labels |
| U2 | Origin of the 15–30 s pause-restore delay | whole image timer inventory (CA-43/45/46, CA-92) | USART3 capture across the pause window (V0) |
| U3 | Identity of the USART3 peer (ATS2825 or other) | full-image token scan (CA-90, CB-G16..G18, CB-U04) | schematic / module marking / AT+ probe |
| U4 | Whether USART3 PB10/PB11 is wired to the Bluetooth module | no schematic/netlist in pinned set (CA-91) | board schematic or continuity check |
| U5 | Meaning/consumer of `G0[2]` bit1 (peer status) | exact-byte closure 6 rows (CA-22) + alias-aware writers 5 incl. `0x0800a58e`; no in-image decision consumer; byte forwarded on USART2 group-9 (`0x080099a0`, `p3=0`) and A2 reply (`0x0800858c`) (CA-22, CA-23, CB-U02) | DSP documentation or capture |
| U6 | Semantics of `G0[1]`, `G1[2..6]`, all `G2` bytes | writer/serializer closures only (CB-U03) | DSP documentation |
| U7 | Which runtime flag represents "Bluetooth playback active" | verified flag inventory (CB-U10) | capture (no such flag in image) |
| U8 | Manual source-selection mapping | writer closures (CB-U07) | panel test with `G0` readback |
| U9 | Bluetooth-priority-disable support | string scan + writer closures (CB-U08) | external module docs |
| U10 | Bench EEPROM contents at `0x390..0x3a7` | not in pinned set (CB-U09) | readback in a backed-up session |
| U11 | Whether the AT+ peer on USART1 is a Bluetooth-class device | AT strings only (CB-U05, CB-I04) | capture / module identification |

## 9. Evidence map

| Report section | Primary record ids |
| --- | --- |
| §2.1 pins, vectors, EXTI, NVIC | CA-01..CA-07, CA-30..CA-33, CB-P01..P05 |
| §2.2 storage map | CB-B01..B17, CB-I05 |
| §2.3 interrupts/timers | CA-05, CA-40..CA-46, CB-T01, CB-T02, CB-T05 |
| §2.4 UARTs | CA-07, CA-10..CA-12, CA-50..CA-52, CB-G04, CB-G05, CB-F14 |
| §2.5 collector | CA-13..CA-18, CB-G14, CB-G15, CB-H09, CB-H10 |
| §2.6 chains C1–C7 | CB-C01..C08, CA-16..CA-19, CB-E01..E09, CB-H03..H05, CA-36..CA-38, CB-D01..D09, CB-B11, CB-B13, CB-B14 |
| §2.7 USART2 | CA-12, CA-20..CA-23, CB-E15, CB-E16, CB-F01..F07, CB-F12..F14 |
| §2.8 USART3 | CA-11, CA-13, CB-G10..G13, CB-G19, CB-H06, CB-H07, CB-T05 |
| §2.9 AT+ | CA-50..CA-52, CB-G01..G09 |
| §2.10 timebase | CA-40..CA-46, CB-T01..T04, CB-U06 |
| §2.11 flags / manual / priority | CB-U01..U03, CB-U07, CB-U08, CB-U10, CB-G16..G18, CB-I01, CB-I02 |
| §3 adjudication | CA-19, CA-16..CA-18, CB-I03, CB-E03..E06, CB-U06, CA-43/45/46, CA-14A, CB-P05, CA-90/91, CB-T05 |
| §4 hypotheses | CA-92, CA-90, CA-91, CB-I04, CB-U05 |
| §6 candidates | CA-16..CA-18, CA-17, CB-C01..C08, CB-F01..F03, CB-F12, CB-G01..G09 |
| §7 procedure | CA-19, CA-38, CA-45, CA-46, CA-92, `input-source-backlog.md` |

## 10. Re-verification of this report

```
python3 python-zac009/tools/verify_bt_rubric_anchors.py     # 62 anchors
python3 python-zac009/tools/verify_bt_catalogue_a.py        # 900 anchors
python3 python-zac009/tools/verify_bt_catalogue_b.py --emit --check-doc
python3 python-zac009/tools/verify_bt_analysis_report.py    # this report

Expected output of the last command:

    OK: 342 synthesis-report checks verified against pinned static evidence
      candidates           7 literal 55/DD frames XOR-valid + effects checked
      closures             15 complete listing closures re-derived; 24 alias-aware byte stores; 15 pointer literals
      anchors              142 instructions, 15 literals, 7 decompiled lines
```

`verify_bt_analysis_report.py` checks, against the pinned artifacts only:
pinned SHA-256 values; every literal `55/DD` candidate frame in §6.1
(recomputes `b5 = b0^b1^b2^b3^b4` and the `0xA5` terminator) **and** recomputes
each frame's effect statement (`b3`→`G0[0]`, `b2` reply-only, `A2/03` reply
`00 00 42 00` tail); alias-aware byte-level writer closures for every G0/G1/G2
byte (token hits plus indexed `0x0800a58e`/`0x0800a642`/`0x0800a680` and
halfword stores); the complete 18-literal pointer inventory into
`0x200019d8..0x200019ef`; the EEPROM `0x390` writer closure (7 `FUN_08006b48`
call sites with nearest `r0=#0x390`); the PB9 set/reset closure (`#0x200`
immediate only at `0x0800a0e4`; set only `0x0800a102`, six reset sites); the
`0x200019d8:READ` 31-row closure and `0x200019d9/200019da/200019db/200019e6`
closures; the §2.6 closures (`G0[0]` 9 writes, 8 `FUN_0800a0c0` callers, 2
`0x20000166` writes, 3 collector call sites, 31 `FUN_080098ec` calls, 3
`FUN_080087fc` calls, 3 `FUN_08006f8c` calls); the §3 correction anchors
(`0800b1be`, `0800b636`, `0800b63a`, `0800b63c`, `0800b6aa`, `0800b6ae`,
`0800b6b0`, `0800aaa4.c:272`); the required §7.2 E1–E4 and §7.3 S1–S5
conformance strings; the absence of the reviewed false statements
(the old panel-candidate overlap, the G0[2]/G0[1] closure errors, the `0xE100`
divisor mislabel, the dead-end STM32 wording, etc.); and the
required sections/labels of this document (three loci dispositions, E1–E4, four
ranked hypotheses, `BENCH_REPORTED` not used as proof, unexecuted-verification
wording).
