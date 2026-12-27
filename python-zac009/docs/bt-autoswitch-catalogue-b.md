# Catalogue B — Runtime state / output side (ZAC-009 BT auto-switch investigation)

Static-only evidence catalogue. **No hardware was connected, no UART/USB/HID
traffic was sent, no firmware or EEPROM was written, no reset/preset change was
performed, and no blind command fuzzing was done.**

- Normative rubric: `python-zac009/docs/bt-autoswitch-evidence-rubric.md` (v1.0
  final, commit `6c4da12`), including its locus exclusion criteria and the
  two-axis separation (output routing vs input-source selection/arbitration).
- Machine-readable output: `python-zac009/docs/bt-autoswitch-catalogue-b.jsonl`
  (119 records: 99 `VERIFIED_STATIC`, 5 `INFERRED`, 13 `UNKNOWN`,
  2 `AUXILIARY_OBSERVATION`).
- Re-verifier: `python-zac009/tools/verify_bt_catalogue_b.py` (723 raw checks,
  exit 0 on success; see below).
- Scope split: this catalogue is **Catalogue B** (runtime state and output
  side). Peer-facing protocol / ISR / timer mechanics on the "input" side are
  Catalogue A's scope; this file cites only what it re-derives itself.

Evidence classes used below are the rubric's three (`VERIFIED_STATIC`,
`INFERRED`, `UNKNOWN`) plus the non-rubric `AUXILIARY_OBSERVATION` label for
records derived only from `app_init_ram.bin` (outside the rubric §1 pin table;
not `VERIFIED_STATIC`). Bench observations are `BENCH_REPORTED` (input
phenomenon only, never used here as mechanism proof).
Each record id is written as `[CB-…]` and every one appears verbatim in the
JSONL; the synthesis report can cite record ids directly.

## 0. Re-verification

```sh
# 1) verify every record against the pinned evidence, and rewrite the JSONL
python3 python-zac009/tools/verify_bt_catalogue_b.py --emit

# 2) also assert that this document mentions every record id
python3 python-zac009/tools/verify_bt_catalogue_b.py --check-doc

# 3) rubric anchor self-check (unchanged, must still pass)
python3 python-zac009/tools/verify_bt_rubric_anchors.py
```

Expected output: `OK: 119 Catalogue B records verified against pinned static
evidence (VERIFIED_STATIC=99, INFERRED=5, UNKNOWN=13, AUXILIARY_OBSERVATION=2);
… raw checks`, then the rubric anchor check's `OK: 62 anchor checks verified
against pinned static evidence`.

## 1. Pinned inputs

| Record | Artifact | Pinned value |
|---|---|---|
| [CB-P01] | `verified-run/input/flash_64k.bin` (65,536 B, base `0x08000000`) | SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| [CB-P02] | `verified-run/evidence/listing.tsv` (15,705 data rows) | SHA-256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819` |
| [CB-P03] | `verified-run/evidence/ghidra_functions.csv` | SHA-256 `3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297` |
| [CB-P04] | `verified-run/evidence/decompiled/*.c` (341 files) | manifest SHA-256 `2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118` |
| [CB-P05] | `verified-run/evidence/app_init_ram.bin` (RAM init snapshot; auxiliary, non-rubric) | SHA-256 pinned by this catalogue (`1c133769…`); not in the rubric pin table; used only for the two `AUXILIARY_OBSERVATION` RAM string/byte records [CB-G10] [CB-G11] |

Any non-authoritative duplicate listing under `report/evidence*/` is ignored
per rubric §pinned inputs.

## 2. Storage map: G0 / G1 / G2

RAM is one contiguous 24-byte block at `0x200019d8..0x200019ef` [CB-B02]; its
EEPROM image is 24 bytes at `0x390..0x3a7` [CB-B08] [CB-B09]. The 50-byte blob
at RAM `0x200019a6` / EEPROM `0x355` is **not** G2 (rubric pitfall; not used
here).

| Group | RAM | EEPROM | Factory bytes (restore template) | Records |
|---|---|---|---|---|
| G0 | `0x200019d8..0x200019df` | `0x390..0x397` | `04 00 ?? 00 00 00 00 00` | [CB-B03] [CB-B06] |
| G1 | `0x200019e0..0x200019e7` | `0x398..0x39f` | `3C 00 19 00 00 32 01 ??` | [CB-B04] [CB-B05] [CB-B01] |
| G2 | `0x200019e8..0x200019ef` | `0x3a0..0x3a7` | `06 0C 0F 12 16 17 00 00` | [CB-B07] |

Verified write/readback contract of `FUN_08006bc4` (factory restore):

- validity check reads EEPROM offsets 1, 2, 3 and compares to `0xBA`, `0xBB`,
  `0xBC`; match jumps straight to readback [CB-B10];
- otherwise writes defaults: G0[0]=`0x04`, G0[1]=`0x00` [CB-B03], G1 level=60
  [CB-B04], G1[2..5]=`0x19,0,0,0x32` [CB-B05], G0[3]=0 [CB-B06], G2 bytes
  [CB-B07], G1[6]=1 and G0[2] bit0=1 (r6=1 in both PA15 branches) [CB-B01];
- then writes the 24-byte block to EEPROM `0x390` [CB-B08] and reads it back
  into `0x200019d8` [CB-B09];
- literals: `0x08006f74 -> 0x200019d8` [CB-B02].

Complete listing closures for the key writer tokens:

- writers of G0[0] (`200019d8:WRITE`, 9 sites) [CB-B11];
- writers of G0[3] (2 token sites + indexed A1/09/02 `0x0800a58e`, 3 byte-level) [CB-B12];
- writers of G0[2] (4 token sites: two restore branches + two USART2-ISR writes;
  alias-aware closure **5** sites adds A1/09/02 indexed 8-byte store
  `0x0800a58e` writing G0[0..7]) [CB-B13];
- writers of G1[6] (8 token sites; alias-aware closure **9** sites adds
  A1/09/05 indexed 8-byte copy `0x0800a642` into G1[0..7], index 6) [CB-B14];
- writers of G2[0] (2 sites: restore + A1/09/06, alias-aware unchanged) [CB-B15].

### 2.1 I²C path correction (important pitfall)

The "GPIOB accesses" at `0x08006a28`, `0x08006aa4`, `0x08006b08` are the
software-I²C bit-bang primitives for the EEPROM, **not** input-source polling:
they write `GPIOB_BSRR` (`0x40010c10`) and read `GPIOB_IDR` at `0x40010c08`
(BSRR literal `0x08006a64 = 0x40010c10`) to clock PB6/PB7, and are called from
the EEPROM layer [CB-B16] [CB-B17].

## 3. A1/09/02 write path (USB host command)

Handler inside `FUN_0800a1a0`, `0x0800a57a..0x0800a632`.

| Step | Instruction evidence | Records |
|---|---|---|
| Save old G0[0], G0[1] into `0x20000169` / `0x2000016a` | `0800a57a..0800a584` | [CB-C01] |
| Copy 8 payload bytes (frame+0xe, buffer `0x20000400+`) verbatim to G0 `0x200019d8` | loop `0800a586..0800a598` | [CB-C02] |
| Persist EEPROM `0x390` 8 bytes (`FUN_08006b48`) | `0800a59a..0800a5a2` → `0800a5fe` | [CB-C03] |
| Compare new/old G0[0], G0[1] | `0800a602..0800a614` | [CB-C04] |
| If changed: `FUN_0800a0c0` (mode apply, r0 = new G0[0]) then save G0[0] to `0x20000003` | `0800a616..0800a622` | [CB-C05] |
| If unchanged: send USART2 `9/0/0` and delay 5 units | `0800a624..0800a630` | [CB-C06] |
| Literals: `0x0800a5bc -> 0x200019d8`, `0x0800aa18 -> 0x20000003` | — | [CB-C07] |
| No validation: complete `cmp` set is only `cmp r0,#0x8`, `cmp r0,r1`, `cmp r1,r2` | `0800a596/608/612` | [CB-C08] |

Consequences (all directly from the instructions): A1/09/02 writes **all 8 G0
bytes verbatim** with no clamp/range check, persists them immediately before
any apply, and only runs the apply when G0[0] or G0[1] changed. No `status`
byte / playback state is consulted. Whether the host uses this as a "manual
source select" is **not** established (see [CB-U07]); it is a verified arbitrary
G0 write path.

## 4. `mode_apply` = `FUN_0800a0c0(mode)`

| Behaviour | Evidence | Records |
|---|---|---|
| Saves G1[6] into r4 (via G1 base `0x200019d8`) | `0800a0c4..0800a0c8` | [CB-D01] |
| If G1[6]==1: force G1[6]=0, send USART2 `9/0/1`, delay 50 | `0800a0ca..0800a0de` | [CB-D02] |
| Drive PB9 (mask `0x200`): computed table over mode; **only mode 2** calls `FUN_080066a8` (BSRR set), modes 0,1,3,4,5,>=6 call `FUN_080066a4` (BRR reset) | `0800a0e2..0800a11a`, `tbb [pc,r6]` | [CB-D03] |
| GPIO helpers: `FUN_080066a4` writes `[GPIO+0x14]` (BRR), `FUN_080066a8` writes `[GPIO+0x10]` (BSRR) | `080066a4/080066a8` | [CB-D04] |
| Delay 10, send `9/0/0` | `0800a11e..0800a12a` | [CB-D05] |
| Delay 50, restore old G1[6], send `9/0/1`, delay 50 | `0800a12e..0800a142` | [CB-D06] |
| Resend triplet `0x200001e4/e5/e6 = (9, 0, 1)` | `0800a146..0800a154` | [CB-D07] |
| Literals for G1/G1[6]/GPIOB/triplet | — | [CB-D08] |
| All 8 callers of `FUN_0800a0c0` | closure | [CB-D09] |

Key verified semantics: the stored mode byte itself has only **one** verified
hardware effect inside `mode_apply` — PB9 set only when `mode == 2`; all other
values reset PB9. The USART2 sequence is otherwise identical for every mode
(`9/0/1` when gate closed, then `9/0/0` after PB9 write, restore + `9/0/1`).
There is no mode→route lookup table in this function.

Note: G1[6] is a **serialization gate**, not source selection: it temporarily
suppresses byte 0 of the G1 record on the peer link [CB-D02] [CB-D06] and in
the serializer [CB-E16]. Do not read G1[6] as a source name.

## 5. Other write paths to G0/G1/G2

### 5.1 Panel UART1 (FUN_0800aaa4) and local key (FUN_08007090)

| Case | Verified behaviour | Records |
|---|---|---|
| Panel 0x02 | Writes received byte `bVar16` / `b3` verbatim into G0[0] **and** shadow `0x20000002` (no clamp, no bound), persists `0x390` 8 B, calls `FUN_0800a0c0`, replies; `b2` is echoed only and never stored | [CB-E01] [CB-E02] |
| Panel 0x09 | `if current G0[0] > 1: G0[0] = current G0[0] - 1` (floor 1 on current G0[0], loaded from `0x200019d8`), copy to `0x20000002`, persist, apply, reply; received byte echoed only | [CB-E03] [CB-E04] |
| Panel 0x0A | `if current G0[0] < 3: G0[0] = current G0[0] + 1` (ceiling 3 on current G0[0], loaded from `0x200019d8`), copy to `0x20000002`, persist, apply, reply; received byte echoed only | [CB-E05] [CB-E06] |
| Panel 0x23 | Writes byte to G0[3], saves G1[6], forces G1[6]=r6, sends `9/0/1`, persists G0 @`0x390`, sends `9/0/0`, sets resend triplet (r11,r6,r7), replies `0x55` | [CB-E07] |
| Local key | If G0[0]==1 → write 3, else write 1 (decompiled: `\x03` / `\x01` toggle), persist `0x390`, apply, save into `0x20000003` | [CB-E08] [CB-E09] |

**Correction (review t_95c9da2b B1/minor 7; report §3):** panel 0x09/0x0A bounds
are applied to the **current `G0[0]`** value loaded from `0x200019d8`
(`0x0800b1be`), not to the received byte; the received byte (`frame+3`) is
echoed only. Panel 0x02 and A1/09/02 have no bound at all.

### 5.2 A1/09/05 (G1) and A1/09/06 (G2)

| Command | Verified behaviour | Records |
|---|---|---|
| A1/09/05 | Copies 8 payload bytes into G1[0..7] verbatim (loop only bound `#8`; indexed store `0x0800a642` = alias writer of G1[6]), sends USART2 `9/r1`, persists 8 B at EEPROM `0x398`, sets triplet `(9, r5, r9)` | [CB-E10] [CB-E13] [CB-E14] |
| A1/09/06 | Copies 8 payload bytes into G2[0..7], delay 5, sends `9/0/2`, persists 8 B at EEPROM `0x3a0`; **no** triplet write in this block | [CB-E11] [CB-E12] |

No clamp/scale/validation exists on either payload; the G1 dB law measured on
the bench (TEST-009) is unaffected by firmware (this catalogue asserts only the
absence of validation, not the law).

### 5.3 Runtime flag writers inside the USART2 ISR

- `FUN_08009c30` tests `(r0 & 0x30)` and sets bit1 (`orr r1,r1,#2` →
  `strb r1,[r0,#2]`) or clears bit1 (`bic` → `strb`) of G0[2] at `0x200019da`
  [CB-E15]. So G0[2] is a flags byte, not a fixed `0x03`: bit0 is set by
  restore [CB-B01]; bit1 tracks that ISR condition. Alias-aware writers add
  A1/09/02 `0x0800a58e` (5 byte-level sites); readers include the A2 reply copy
  `0x0800858c` and group-9 serializer indexed read `0x080099a0`; no in-image
  decision consumer of bit1 exists, and the byte is forwarded on USART2 group-9
  (`p3=0`) and in an A2 reply on USART1 [CB-B13].
- Serializer group-9 rules for G0/G1: G1 record byte 0 is forced 0 when
  G1[6]==0 (index r5==0 only); when sending G0 (`p3==0`), G0[0] is copied to
  shadow `0x200001d7` [CB-E16].

## 6. USART2 outgoing frames tied to source/mode changes

Frame layout (verified instruction by instruction in `FUN_080098ec`):

```
5A 5A 5A EE 51 01 03 <group> <p2> <p3> <flag> 08 <d0 d1 d2 d3 d4 d5 d6 d7> <p2> <p3> <xor> AA
```

- `<flag>` = `byte [0x200001bc + 5]` = `0x200001c1` [CB-F02], also written to 1
  during bulk send [CB-F06].
- `xor` is seeded `group ^ 0x53 ^ p2 ^ p3 ^ flag ^ 8`, then XORed with the 8
  payload bytes, and p2/p3 are sent again before the checksum [CB-F02].
- `0x200001d9` is write-only (no reader): the serializer stores 0 near entry
  (after the early-return guards) and the main loop stores 1 after a resend;
  it does not gate resends [CB-F02][CB-F05].
- Groups 1, 2 and 3 emit **no bytes at all** (early return) [CB-F01].
- Group 9: `p3=0` G0, `p3=1` G1, `p3=2` G2, each 8 bytes from
  `0x200019d8 + p3*8`; group 4: five 288-byte blocks in RAM at
  `0x20000da6 + p2*0x128 + p3*8` (p2=0..9, p3=0..0x23 = 360 records) [CB-F03].
- All 31 call sites of `FUN_080098ec` are enumerated; the only dynamic
  (variable-group) call is the resend path at `0x0800c2ea` [CB-F04].

Resend / replay mechanics:

- Main loop holds a resend triplet `0x200001e4/e5/e6` (group, p2, p3). When
  counter `0x200001f6 > 3` and `0x2000000e == 0`, it calls
  `FUN_080098ec(e4, e5, e6)`, sets `0x200001d9=1`, resets counters, reloads
  `0x20000006=500` [CB-F05].
- Bulk sender `FUN_080089e0`: sets flag `0x200001c1=1`, closes G1[6] (saves/forces
  0), sends `9/0/1` (G1) 5 units, `9/0/0` (G0) 5 units, then for p2=0..9 and
  p3=0..0x23 sends group-4 record with 10 units delay, restores G1[6], sends
  `9/0/1` 10 units, clears flag [CB-F06] [CB-F07].
- `FUN_080089e0` has only one `bl` caller (`FUN_08007370` at `0x0800739c`);
  `FUN_08006bc0` is a tail `b.w` reached from startup `0x08008f30` [CB-F08].
- `FUN_08007370(preset 0..6)` forces bulk send and table copy, bounds 0..6, and
  is called from main loop `0x0800c3dc` plus three panel handlers [CB-F09]
  [CB-F10] [CB-F11].
- Startup handshake `FUN_08008cc4`: clears `0x2000002c` / `0x200001c0`, sends
  USART2 group 4 `p2=0, p3=0x1f` every loop, waits for `0x200001c0 != 0` before
  `0x2000002c` exceeds `3500` (0xdac), then applies persisted G0[0] via
  `FUN_0800a0c0` and triggers bulk `FUN_08006bc0`; after 5 failed attempts it
  writes `AIRCR` (`0xe000ed0c`) and loops forever (reset) [CB-F12].
- ISR side: USART2 ISR sets `0x200001bf/0x200001c0 = 1` when it sees byte
  `0x5A`; TIM2 ISR sets `0x20000035=1` every 5th event and increments
  `0x2000002c`; main loop waits on `0x20000035==1` then clears it [CB-F13].
  **Main-loop iterations are therefore paced by TIM2 events**; the absolute
  TIM2 period is not established here (see [CB-U06]).
- USART2 TX literal: `0x08009a6c = 0x40004400` [CB-F14].

So any observable source/mode change that goes through STM32 produces, right
after it, USART2 group-9 records `9/0/0` and `9/0/1` (and maybe `9/0/2` or
group-4 bulk), with a mandatory `p2=0, p3=0`/`p3=1` pair from `mode_apply`.
This is the frame set to capture on a controlled source change (see
`input-source-backlog.md` bench protocol); no frames carried a verified
"playback" field.

## 7. ATS2825 / Bluetooth-module communication evidence

Evidence boundary first:

- `flash_64k.bin` is the STM32 image only; it contains no ATS2825 firmware and
  no DSP runtime firmware (rubric). String searches over the image and
  `app_init_ram.bin` find zero occurrences of `ATS2825`, `Bluetooth`,
  `priority` (also `BT`, `auto`, `PRIO`) [CB-G16] [CB-G17] [CB-G18].
- Absence of a string does **not** exclude an external device [CB-U04]; it only
  means the MCU image does not name it.

What *is* verified on the MCU side:

- **USART1 AT driver** (`FUN_080087fc` + waiter `FUN_08007f20`): literal pool
  contains `AT+\n` (`0x08008964`), `+++` (`0x08008970`), `+ok`
  (`0x08008974`), `AT+RELD\n` (`0x08008978`), `+ok=` (`0x08008988`),
  `AT+FASSID\n` (`0x08008990`), `AT+ENTM\n` (`0x0800899c`), `AT+FASSID=`
  (`0x080089ac`), `AT+FTCPTO=300\n` (`0x080089c0`), `AT+FMAXSK=1\n`
  (`0x080089d0`) [CB-G01] [CB-G02]; response/name buffers at `0x20000782` and
  `0x200002e0` [CB-G03].
- UART TX primitives use USART1 `0x40013800`, USART2 `0x40004400`, USART3
  `0x40004800` [CB-G04] [CB-G05]; the AT waiter calls the USART1 TX primitive
  [CB-G06]; decompiled `FUN_080087fc` references the AT strings above [CB-G07].
- AT command call sites: `0x0800864e` (A2/09/42 inside `FUN_0800802c`),
  `0x0800a75a` (A1/09/41), `0x0800a7a0` (A1/09/42) [CB-G08]; A1/09/41 loads
  `r1=0x08008015` (`"DSP Audio"`), r2=1; A2/09/42 passes `r0=0`, `r1` a zero
  literal, r2=0 [CB-G09].
- **RAM-initialised module strings** (`AUXILIARY_OBSERVATION`, non-rubric,
  outside §1 pin set): `BLE=SPP=` + 5 NUL at `0x20000188`,
  `\r\n+SPPDATA=\r\n+GATTDATA=Custom\0` at `0x20000195` [CB-G10]; device/preset
  names `RD8888` (`0x2000023e`), `   Car Audio    ` (`0x2000024c`),
  ` DSP Processer  ` (`0x20000261`) [CB-G11]. These records assert the
  **RAM-initial** bytes only (not `VERIFIED_STATIC`); the labels on these
  strings are observations, not verified function names.
- **USART3 output path**: `FUN_08005750` chunks output via USART3 TX
  (`FUN_08009a90`) in `0x30`-byte slices with `0x6e` (110) delay constants
  [CB-G12]; `FUN_080058c4` builds a 0x1c-byte frame from `BLE=`/`SPP=` name
  bytes and sends it via `FUN_08009a90` [CB-G13].
- **USART3 input path**: the frame collector `FUN_08007d78` has exactly three
  `bl` callers, passing tags 0, 2 and 6; tag-6 is the USART3 RX path
  (`0x08009cd8` → `0x08009cf8`), tag-2 is USART2 RX (`0x08009c24`), tag-0 comes
  from a RAM loop (`0x200002f9..`) [CB-G14] [CB-G15].
- **Reply router** `FUN_0800982c` builds `77 77 77 EE … XOR AA` in RAM and
  routes on the reply tag `*(0x20000170)`: tag 0 → `0x08009fdc`, tags 3/4/5 →
  `FUN_080057f0` (tag-3/4 builder → USART3), tag 6 → `FUN_08005750` (USART3),
  all other tags (incl. 2) → byte loop `FUN_08009a04` (USART1) [CB-T05].
- Tag 3/4/5 is never produced by any pinned collector call site, so the
  `BLE=`/`SPP=`-named reply builder is statically unreachable via the app's
  collector path [CB-G19].

Important negative result for the module link: **none of the verified AT
literals (`AT+\n`, `+++`, `+ok`, `+ok=`, `AT+RELD\n`, `AT+FASSID=`,
`AT+FASSID\n`, `AT+ENTM\n`, `AT+FTCPTO=300\n`, `AT+FMAXSK=1\n`) is a
connection/playback/status query**, and no verified AT call site writes G0[0]
or PB9. The module's device class (ATS2825) stays `UNKNOWN` [CB-U04] [CB-U05];
`AT+FASSID`/`AT+ENTM`/`AT+RELD`/`AT+FTCPTO`/`AT+FMAXSK` are
configuration-like commands. A BT-protocol stack is not in this image.

## 8. Runtime flags and timers (main loop `FUN_0800c1ec`)

Verified runtime state machine (all addresses are RAM; `r6 = 0x20000000` state
base, `r9 = 0x200019d8` G0 base):

| State | Meaning from code | Records |
|---|---|---|
| `0x20000001` | PB8 override active latch | [CB-H03] [CB-H04] |
| `0x20000003` | pre-override saved G0[0] / last host-written G0[0] | [CB-H03] [CB-C05] [CB-E08] |
| `0x20000008` | PB8-low pass counter (clamp 500 = `0x1f4`) | [CB-H04] [CB-H11] |
| `0x20000004` | slow pass counter; call `FUN_08006f8c` once at `0xfa0` (4000), clamp `0xfa1`; cleared on ch6 flag | [CB-T02] |
| `0x20000166` | ch-6 frame-completed flag; set by collector at `08007e5c`, cleared by 500-pass timeout or on consumption | [CB-H06] [CB-H08] [CB-H09] [CB-H10] |
| `0x200001b6` | ch-6 edge latch; 0→1 calls empty stub `FUN_08005bf0` | [CB-H06] [CB-H07] |
| `0x2000017e`, `0x20000180` | 500-pass counters clearing ch-6 related flags | [CB-H08] [CB-H11] |
| `0x20000169/16a` | saved G0[0]/G0[1] before A1/09/02 overwrite | [CB-C01] |
| `0x200001d7` | last G0[0] sent on `9/0/0` | [CB-E16] |
| `0x200001d8` | block-EEPROM dirty flag; 20-pass debounce → `FUN_080073f8(0)` | [CB-T03] |
| `0x200001d9` | write-only completion flag (0 by serializer, 1 after resend); no reader | [CB-F02] [CB-F05] |
| `0x200001e4/e5/e6` | resend triplet (group, p2, p3) | [CB-D07] [CB-F05] |
| `0x200001f4` | flush debounce counter (threshold 20) | [CB-T03] |
| `0x200001f6` | resend debounce counter (>3 + delay 0 triggers) | [CB-F05] |
| `0x200001b9/1ba/1d6` | preset recall request/counter/enable-mask | [CB-T04] |
| `0x200001c4` | bounded periodic counter | [CB-F05] |
| `0x2000002c` | handshake timeout counter (limit 3500) | [CB-F12] [CB-T01] |
| `0x20000035` | TIM2 5-event tick flag consumed by main loop | [CB-F13] [CB-T01] |
| `0x20000034` | TIM2 prescaler counter (0..5) | [CB-T01] |
| `0x2000022f`, `0x2000020c` | preset index inputs (sum mod 7) | [CB-T04] |

### 8.1 PB8 override path (the only verified hardware-driven G0[0] write)

- PB8 is sampled via `FUN_08006696(GPIOB 0x40010c00, 0x100)` (reads IDR
  `+8`, returns 1 iff bit set) [CB-H01].
- PB8 high: if override latch clear and G0[0] != 2, save G0[0] to `0x20000003`,
  write **G0[0]=2**, call `FUN_0800a0c0` (→ PB9 set, USART2 `9/0/0` + `9/0/1`),
  set latch, reset counter [CB-H03].
- PB8 low: counter increments each pass; when >500 and latch set, compare
  current G0[0] with saved `0x20000003`; if different restore it, call
  `FUN_0800a0c0`, clear latch [CB-H04].
- **No EEPROM write** is called anywhere in the main loop (zero calls to
  `FUN_08006b48`) [CB-H05].
- PB8 override is **not persisted** (restores to saved mode without touching
  `0x390`), while panel/host writers persist immediately.

### 8.2 Channel-6 (USART3 RX) consumer path

- `FUN_08005bf0` is an empty function (`return;`) [CB-H07]; the first
  channel-6 frame only sets latch `0x200001b6=1`, calls the stub, clears
  counters `0x20000211/0x20000010/0x20000004/0x2000021a`, and is then
  re-armed/cleared at 500 passes [CB-H06] [CB-H08].
- The channel-6 flag is written exactly twice in the listing: collector
  `0x08007e5c` (set) and main loop `0x0800c244` (timeout clear) [CB-H09]
  [CB-H10].
- Consequence (**CORRECTED — [CB-I03] superseded**, report §3 A1 / CA-19):
  incoming frames on USART3 (collector tag 6) are **not** blocked from
  actuating G0/PB9/USART2. Both collector frame forms are channel-independent:
  a tag-6 `55/DD A1 02` frame reaches `0x0800b24c` (G0[0]) → EEPROM `0x390` →
  `FUN_0800a0c0`, and a tag-6 `77/EE A1 09 02` frame reaches `0x0800a58e`
  (G0[0..7]) → EEPROM `0x390` → `FUN_0800a0c0`. The channel-6 lock consumer
  (`0x0800c268`) calls empty `FUN_08005bf0` directly at `0x0800c298`;
  `FUN_08006f8c` is the separate latch-clear / 4000-pass path (empty stubs
  only) [CB-H06] [CB-H07].

### 8.3 Timers

- TIM2 ISR `FUN_08009558`: increments prescaler `0x20000034`; at 5 sets tick
  flag `0x20000035=1`; increments bounded `0x2000002c`; main loop blocks on the
  flag and clears it [CB-T01] [CB-F13].
- All main-loop timeouts are **iteration counts**:
  - `0x1f4` = 500 [CB-H11] (ch-6 flags, PB8 restore, `0x200001c4`);
  - `0x14` = 20 [CB-T03] (EEPROM-dirty flush debounce);
  - `0xfa0` = 4000 [CB-T02] (slow periodic call `FUN_08006f8c`);
  - `500` in preset counter [CB-T04].
- No instruction in the main loop forms a 15–30 s wall-clock constant; TIM2
  input clock / prescaler is not verified in this catalogue, so converting
  500 or 4000 passes to seconds is `UNKNOWN` [CB-U06].
- ISR pacing facts and reply router are recorded in [CB-T05].

## 9. UNKNOWN records (explicit non-claims)

| ID | Unknown | Why it stays UNKNOWN |
|---|---|---|
| [CB-U01] | G0[0] byte values ↔ physical input sources (is `0x02` Bluetooth? is `0x04` RCA/off?) | no table/string resolves it; bench correlation is not mapping evidence. Note `0x02` is also the PB8-forced value [CB-H03] and an arbitrary host/panel value, so correlation with BT connection is not unique. |
| [CB-U02] | Meaning of G0[2] bit0/bit1 beyond write/forward mechanics | no in-image decision consumer named/resolved; byte forwarded on USART2 group-9 and in an A2 reply |
| [CB-U03] | Meaning of G1[2..6] (beyond gate) and G2 bytes | only defaults/write paths known |
| [CB-U04] | External module identity (ATS2825?) | no literal in image; external device not inspected |
| [CB-U05] | Whether USART1 AT peer is the BT module and what capabilities it has | AT strings exist; peer identity/feature query absent |
| [CB-U06] | 15–30 s pause-restore timing mechanism | no wall-clock constant; TIM2 period unverified; external module/DSP equally plausible |
| [CB-U07] | Manual source selection support | many G0[0] writers exist but no byte→source mapping |
| [CB-U08] | Bluetooth-priority-disable support | no flag/string/handler found; could live in external device |
| [CB-U09] | Real EEPROM 0x390..0x3a7 contents on the bench unit | hardware dump absent; old 15-byte capture conflicts with 24-byte layout |
| [CB-U10] | Which runtime flag (if any) represents "Bluetooth playback active" | verified runtime flags are all listed in §8; none binds to playback state |

## 10. INFERRED records (each with assumption / falsifier / confidence)

- [CB-I01] **PB8 is an external override input**: forces mode 2 and restores
  pre-override mode after >500 low loops, non-persistent. Supports:
  [CB-H01] [CB-H02] [CB-H03] [CB-H04] [CB-H05] [CB-D03]. Confidence: medium.
- [CB-I02] **Panel/local-key/A1 G0[0] writers are a manual source-selection
  menu surface candidate** (toggle 1↔3; panel 0x02 writes b3 straight to G0[0];
  0x09/0x0A adjust the current G0[0] within 1..3). Supports: [CB-C01] [CB-C05]
  [CB-C08] [CB-E01] [CB-E03] [CB-E05] [CB-E08] [CB-E09]. Confidence: medium.
- [CB-I03] (**SUPERSEDED correction**, report §3 A1 / CA-19) Incoming frames on
  USART3 (collector tag 6) are **not** blocked from actuating G0/PB9/USART2:
  both collector frame forms are channel-independent, so a tag-6 `55/DD A1 02`
  reaches `0x0800b24c` (G0[0]) → EEPROM `0x390` → `FUN_0800a0c0`, and a tag-6
  `77/EE A1 09 02` reaches `0x0800a58e` (G0[0..7]) → EEPROM `0x390` →
  `FUN_0800a0c0`. The channel-6 lock consumer calls empty `FUN_08005bf0`
  directly; `FUN_08006f8c` is the latch-clear / 4000-pass path (empty stubs).
  Supports: [CB-C02] [CB-B11] [CB-D09] [CB-H06] [CB-H07] [CB-H08] [CB-H09]
  [CB-H10] [CB-G14] [CB-G15]. Confidence: medium.
- [CB-I04] **USART1 AT peer is a plausible Bluetooth-class module** (config AT
  set, `+ok=` replies, name query "DSP Audio") but not verified as BT.
  Supports: [CB-G01] [CB-G02] [CB-G06] [CB-G07] [CB-G08] [CB-G09].
  Confidence: low.
- [CB-I05] **G0/G1/G2 = one contiguous EEPROM record 0x390..0x3a7 gated by
  validity markers 0xBA/0xBB/0xBC at 1..3**. Supports: [CB-B02] [CB-B08]
  [CB-B09] [CB-B10] [CB-B13] [CB-B14]. Confidence: medium.

## 11. Inputs to the arbitration-locus decision (B side only)

Per rubric, the locus disposition (STM32 vs ATS2825 vs DSP) belongs to the
synthesis + independent review; Catalogue B does not settle it. What B adds:

1. **STM32 has a verified, complete mode→output path**: any G0[0] change drives
   PB9 only for value 2, sends USART2 `9/0/0` and `9/0/1` (and restores the G1
   gate), and stores the value in RAM/EEPROM as documented above
   ([CB-D02]–[CB-D07], [CB-F02], [CB-F03]). STM32 is therefore the **actuator**
   of mode storage/announcement and PB9.
2. **STM32 has no verified BT stack, no verified playback state, and no
   verified 15–30 s wall-clock timer in this image** ([CB-G16] [CB-U04]
   [CB-U06] [CB-U10]). The USART3 RX (tag 6) path is **not** a dead-end: the
   channel-6 lock consumer only calls empty `FUN_08005bf0` directly, while the
   collector is channel-independent so tag-6 frames reach the same A1 command
   handlers as tags 0/2 ([CB-I03] superseded; report §3 A1 / CA-19).
3. **The STM32 receives its external command traffic on three distinct links**:
   USB A1/A2 frames (A1/09/02, A1/09/05, A1/09/06, A1/09/41/42), panel UART1
   commands (FUN_0800aaa4 cases), and the USART2 peer protocol (`5A 5A 5A EE`
   groups 4/9), plus AT traffic on USART1 ([CB-G08] [CB-F02]) and USART3
   replies ([CB-G12] [CB-T05]). Which of these is driven by Bluetooth playback
   is not in static evidence.
4. **Bench phenomenon mapping** (BENCH_REPORTED → what B can/cannot support):
   - "BT connect alone doesn't override RCA": consistent with no MCU path
     toggling G0[0] on mere connect (no connection flag exists in the image);
     does not identify module behavior.
   - "Playback start immediately overrides RCA": STM32 has several immediate
     override/arbitration entries (PB8 → G0[0]=2 → PB9 [CB-H03]; panel/local
     key changes → `mode_apply` [CB-E08] [CB-D03]; A1/09/02 [CB-C05]); none of
     them is tied to playback by static evidence. An external actor (module or
     DSP) remains equally plausible [CB-U10].
   - "Pause restores after 15–30 s": no verified STM32 timer produces this
     duration ([CB-U06]); the only sub-second/periodic STM32 mechanisms are
     iteration counters (500/4000/20) paced by an unverified TIM2 period.
   - "Resume at zero volume overrides again": same unknown trigger as start;
     volume is not part of any verified path here.
5. **Manual selection / BT-priority-disable**: STM32 exposes several
   G0[0]/G0[3]/G1/G2 write surfaces (panel 0x02/0x09/0x0A/0x23, local key,
   A1/09/02/05/06) but no byte→source map and no priority/auto flag exists in
   the image ([CB-U07] [CB-U08]). "Manual selection support" is therefore
   **UNKNOWN at MCU level**, and a disable-priority control would have to be
   looked for in the external module/DSP or in the undocumented meaning of the
   panel commands.

## 12. Pitfalls corrected / reaffirmed here

- G0/G1/G2 are 8+8+8 bytes at `0x390..0x3a7`; the 50-byte blob at `0x355` is
  not G2 [CB-B08].
- G0[2] is a flags byte updated at runtime (bit0 restore, bit1 USART2 ISR
  `status & 0x30`), not a fixed `0x03`; alias-aware writers incl. A1/09/02
  `0x0800a58e`, and the byte is forwarded on USART2 group-9 / A2 reply, with no
  in-image decision consumer [CB-B01] [CB-B13] [CB-E15].
- G1[6] is a serialization gate (forces G1 byte0=0 on the peer link), not the
  source selector; alias-aware writers include A1/09/05 `0x0800a642`
  [CB-D02] [CB-E16] [CB-B14].
- `mode_apply`'s only verified mode-dependent hardware effect is PB9 = set only
  for mode 2 [CB-D03].
- No clamp on A1/09/02 (or A1/09/05 / A1/09/06) writes; panel 0x09/0x0A bounds
  apply to the **current G0[0]** (floor 1 / ceiling 3), not the received byte
  [CB-C08] [CB-E03] [CB-E05].
- "absent from flash" (no `ATS2825`/`Bluetooth`/`priority` strings) is not
  exclusion evidence for an external device [CB-G16] [CB-G17] [CB-G18]
  [CB-U04].
- Output routing (r33 matrix / Bank 04 audio output records) is a different
  axis from the input-source selection / mode / PB9 / group-9 state recorded
  here; do not infer source arbitration from output routing.

## 13. Coverage / functions touched

`FUN_08006bc4` (restore/readback), `FUN_08006a28`/`08006aa4`/`08006b08`
(I²C bit-bang), `FUN_08006a10` (EEPROM read wrapper), `FUN_08006b48` (EEPROM
write wrapper, 105 call sites), `FUN_0800a1a0` (A1 command dispatch incl.
09/02, 09/05, 09/06, 09/41, 09/42), `FUN_0800a0c0` (mode_apply),
`FUN_080066a4`/`080066a8`/`08006696` (GPIO helpers), `FUN_0800aaa4` (panel UART1
handler), `FUN_08007090` (local key handler), `FUN_080098ec` (USART2 group
serializer), `FUN_080089e0` (bulk sender), `FUN_08007370` (preset recall),
`FUN_080073f8` (block flush), `FUN_08006f8c` / `FUN_08005bf0` (called from
main loop), `FUN_08008cc4` (startup handshake), `FUN_08009c30` (USART2 ISR),
`FUN_08009558` (TIM2 ISR), `FUN_0800c1ec` (main loop), `FUN_080087fc` /
`FUN_08007f20` (AT driver / waiter), `FUN_08005750` /
`FUN_080058c4` (USART3 send paths), `FUN_0800982c` (reply router),
`FUN_08007d78` (frame collector), `FUN_08009a24` / `08009a4c` / `08009a90`
(UART TX primitives), `FUN_08009a70` (panel reply), `FUN_0800614e` (delay),
`FUN_08009a04` (USART1 send).

Not covered / explicitly deferred: DSP runtime firmware, ATS2825 module
firmware, real EEPROM dump, EEPROM `0x390` value on the user's bench unit,
output-routing (`r33`/Bank 04) internals, and any runtime capture (static-only
constraint).
