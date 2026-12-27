# Track B — ZAC-009 MLPH-EV1.03 DSP forwarding (0x080098EC / 0x08009E64)

Scope: static/offline analysis only. No hardware, no network, no firmware modification, no git changes.
Evidence base: `verified-run/input/flash_64k.bin` (sha256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`, repo HEAD `dac4371`), disassembly `report/evidence2/listing.tsv`, decompiled C `report/evidence2/decompiled/` (cross-checked against `report/evidence/decompiled` where noted), RAM init snapshot `verified-run/evidence/app_init_ram.bin` (20 480 B, auxiliary only).

Grades used: **VERIFIED_STATIC** = instruction/listing or decompiled C plus firmware literal, reproducible offline; **AUXILIARY** = snapshot/other non-wire artifact; **INFERRED** = follows from static code but not directly executed; **UNKNOWN** = no in-image evidence.

---

## 1. Bottom line: record 0x23 (r35)

- **Forwarded immediately** on the live A1/group-4 path: `FUN_0800a1a0` copies the payload into Bank04 RAM and calls `FUN_080098ec(4, block, record)` inline, before the host ACK is built (`0800a412..0800a414` skip only record `0x24`; send at `0800a46c`, or `0800a4b0` when the F-pulse condition holds; ACK at `0800a3a2..0800a3ac`). **VERIFIED_STATIC**.
- **Not skipped**: the only A1 record exclusion in group 4 is `record == 0x24` (`0800a412 cmp r7,#0x24; 0800a414 beq 0x0800a3a2`). Accepted records are `0x00..0x24` (`0800a36e/0800a370`); `0x23` is inside that range. **VERIFIED_STATIC**.
- **Not transformed**: all 8 bytes are read raw from `0x20000DA6 + block*0x128 + record*8` (`08009986..08009998`) and sent via `FUN_08009a4c` with no arithmetic/masking/scale. **VERIFIED_STATIC**.
- **Not bulk-only**: record `0x23` is also emitted by (a) startup bulk for blocks 0..9 (`080089e0`, loop to `0x24`), (b) A1 long-payload batch re-send for one block (`0800a430`, loop `0..0x23`), (c) A2 group-4 block-apply rebroadcast (`0800802c` at `080084c4`, loop `0..0x23`), and (d) the main-loop one-slot retransmit (`0800c1ec` at `0800c2ea`, when the saved triplet is `(4, block, 0x23)`). **VERIFIED_STATIC**.
- **Deferred?** The initial forward is not deferred. Separately, after a single-record live forward the handler stores the triplet `(4, block, record)` at `0x200001e4/e5/e6`; main loop `FUN_0800c1ec` may re-send it whenever `0x200001f6 > 3` and `0x2000000e == 0` (`0800c2d0..0800c2f2`). So record `0x23` can be **periodically retransmitted** after the immediate send. **VERIFIED_STATIC** (retransmission path); its practical wire repetition rate depends on main-loop pacing (**INFERRED**).
- **All 8 bytes preserved?** Yes for the normal length-8 A1 write: 8 bytes are copied to the record slot before forwarding (`0800a402..0800a410`) and the 8-byte serializer loop reads bytes `0..7` (`080099ba..080099ca`), with all 8 XORed into the checksum. **VERIFIED_STATIC**.

---

## 2. Functions, call graph, and exact serializer behaviour

### 2.1 `FUN_080098ec(group, block, record)` — frame builder + USART2 TX (VERIFIED_STATIC)

Entry `080098ec`; frame bytes are emitted by direct calls to `FUN_08009a4c`:

| Frame field | Value (group 4) | Emitting instructions |
|---|---|---|
| Sync/magic | `5A 5A 5A EE` | `0800990e..08009922` |
| Prefix | `51 01 03` | `08009926..08009934` |
| Group | `r4` (must be 4 for Bank04) | `08009938/0800993a` |
| Block | `r8` = `param_2` | `0800993e/08009940` |
| Record | `r6` = `param_3` | `08009944/08009946` |
| F flag | `*(byte *)(0x200001bc + 5)` = byte at `0x200001C1` | `0800994a..0800994e` (read at `0800994c`) |
| Payload length | `08` (`r9 = 8`) | `080098f8`, `08009952..08009954` |
| Payload | 8 bytes from Bank04 RAM | `08009986..08009998` (select), `080099ba..080099ca` (loop) |
| Trailer | block, record, XOR, `AA` | `080099cc..080099e8` |

Early branches: `cmp r4,#1/#2/#3` → `beq 0x080099ec` return (`080098fc..08009906`). These return **before** the `0x200001D9 = 0` store at `08009908..0800990c` (correction to older wording that group 3 stores zero there). **VERIFIED_STATIC**.

After the early return, `0x200001D9` is cleared once (`08009908 ldr r1,[0x080099f0]`; `0800990a movs r0,#0`; `0800990c strb r0,[r1]`) for every emitted frame, including group 4. **VERIFIED_STATIC**.

Payload selection inside the 8-iteration loop (`08009970..080099ca`):
- `r4 == 4` → `base = 0x20000DA6` (`0800998a ldr r1,[0x080099fc]`), address = `base + (block + block*4 + block*32)*8 + record*8 + i` = `base + block*296 + record*8 + i`; instruction sequence `08009986 add.w r0,r8,r8,lsl #2` (5·block), `0800998c add.w r0,r0,r8,lsl #5` (37·block), `08009990 add.w r0,r1,r0,lsl #3` (296·block), `08009994 add.w r0,r0,r6,lsl #3` (8·record), `08009998 ldrb r7,[r0,r5]`. `0x128 = 296`, `0x23*8 = 0x118`; block 2 record `0x23` maps to **`0x20000DA6 + 0x250 + 0x118 = 0x2000110E..0x20001115`**. **VERIFIED_STATIC**.
- `r4 == 9` → base `0x200019D8` (`080099f8`), with special cases: if `record == 1` and `[0x200019D8+0xe]==0` and `i==0`, byte becomes 0 (`080099a2..080099ae`); if `record == 0`, `*(0x200001D7) = G0[0]` (`080099b0..080099b8`).
- Any other non-1/2/3 group falls through to `08009984 b 0x080099ba` with `r7` still 0 → eight zero bytes. No in-image caller uses a group other than 3, 4, 9. **VERIFIED_STATIC**.

Checksum formula (`08009958..08009966`, `080099ba..080099dc`):
```
x = group ^ 0x53 ^ block ^ record ^ F ^ 0x08
x ^= d0 ^ d1 ^ ... ^ d7
wire_xor = x ^ block ^ record
```
Final bytes after payload are `block`, `record`, `wire_xor`, `0xAA` (`080099cc..080099e8`). **VERIFIED_STATIC**.

No record-number filter/mask exists inside `FUN_080098ec`: it does not test `record == 0x23` or `0x24`; bounds are entirely caller-side. **VERIFIED_STATIC**.

### 2.2 `FUN_08009a4c` → `FUN_08009e64` → polling TX (VERIFIED_STATIC)

- `08009a4e ldr r4,[0x08009a6c]` → literal `0x40004400` = USART2 base.
- `08009a50 mov r1,r0; 08009a52 mov r0,r4; 08009a54 bl 0x08009e64`.
- `08009e64 ubfx r1,r1,#0x0,#0x9; 08009e68 strh r1,[r0,#0x4]; 08009e6a bx lr` — writes low 9 bits to `USART2_DR` (`0x40004404`). This is a **DR write helper**, not a response parser. Its only callers are the TX wrappers `08009a04`, `08009a24`, `08009a4c`, `08009a70`, `08009a90`.
- `08009a58..08009a62`: `movs r1,#0x40; mov r0,r4; bl 0x08009d1c`; loop until `(USART2_SR & 0x40) != 0` (TC). `08009d1c` does `ldrh r2,[r2,#0]; tst r2,r1; beq ...; movs r0,#1`.
- `08009a68 b.w 0x0800618a` — 6000-iteration delay loop (`0800618a movw r0,#0x1770` ...); one per byte.
- **No DMA anywhere** in this path (no writes to `0x40020000..`); **no TX interrupt**: only RXNEIE bit 5 is enabled (`FUN_08009d6a(USART2, 0x525, 1)` at `08009b7a/08009b7c`; `0x525` selects CR1 bit 5). TX is polled. **VERIFIED_STATIC**.

The USART2 RX path (the actual response/parser side) is IRQ vector 54 (`0x08009C30`), which reads `DR` via `FUN_08009e5c` (`ldrh r0,[r0,#4]; ubfx r0,r0,#0,#9`) and tracks `0x7F` status bytes in the `0x200001BC` state block. `0x08009E64` is not involved in parsing. **VERIFIED_STATIC**.

### 2.3 Callers of `FUN_080098ec` (31 call sites in listing) (VERIFIED_STATIC)

| Caller | Call sites (selected) | Purpose / record coverage |
|---|---|---|
| `FUN_080089e0` (bulk) + thunk `08006bc0` | `08008a00`, `08008a10`, `08008a24`, `08008a46` | group9 sync `(9,0,1)/(9,0)`; blocks 0..9 × records `0x00..0x23`; final group9 `(9,0,1)` |
| `FUN_08008cc4` startup | `08008e9a` | probe `(4,0,0x1F)` only; `(9,0,1)` at `08008f..` |
| `FUN_0800a1a0` (A1 handler) | `0800a2f4` (grp3 batch 0..0x22), `0800a32c` (grp3 direct), `0800a430` (grp4 batch 0..0x23), `0800a46c` (grp4 direct), `0800a4b0` (grp4 direct with F pulse), `0800a62a/0800a652/0800a696/0800a98a/0800a9d4` (grp9 and `(4,block,0x1F)` paths) | A1 command forwarding; record 0x23 included in group-4 batch/direct |
| `FUN_0800802c` (A2 handler) | `080081ba` (grp3 0..0x22), `080084c4` (grp4 block-apply 0..0x23) | A2 block apply rebroadcast |
| `FUN_0800a0c0` (mode transition) | `0800a0d8`, `0800a12a`, `0800a13c` | group9 only `(9,0,1)/(9,0)` |
| `FUN_0800aaa4` (panel/USART1 handler) | `0800ab92`, `0800ac90`, `0800b2c0` ... | group9 and `(4,block,0x1F)` only |
| `FUN_0800c1ec` main loop | `0800c2ea` | re-send saved triplet `(group,block,record)` |

No caller passes a record value `>0x23` except the A1 direct path, which can pass `0x24` (uint8 from frame) and is explicitly skipped for forwarding.

---

## 3. Full payload path: Bank04 RAM to USART2 DR

`FUN_080097a4` (A1 command dispatch) is reached from the main USB handler path; it checks the command-ready flag at `0x20000162` (`**[0x2000015e+4]**`), calls `FUN_08005b2c`, requires the frame terminator `0xAA` at `0x200003f2+0x19f` (`080097c2`), then dispatches on command byte at `0x200003f6`: `0xA1` → calls `FUN_0800a1a0` at `0800981c`; `0xA2` → `FUN_0800802c` at `08009804`. **VERIFIED_STATIC**.

Argument extraction for `FUN_0800a1a0` at `080097e0..08009818` (A1 frame base `0x200003F2`; echo/protocol offsets 5..13):
- `r0 = frame[6]` = slot
- `r1 = frame[7]` = group
- `r2 = frame[8]` = block/index
- `r3 = frame[9]` = record/selector
- `r4 = u16 frame[0xc]` = payload length (stack arg 0)
- `r6 = frame[0xa]` = echo byte 0 (stack arg 1 → `param_6`)

Flow inside `FUN_0800a1a0` for group 4 (`0800a1d4 cmp r12,#4; beq 0800a2d8 → 0800a368`):
1. Slot coercion: `0800a1ae cmp r0,#6; bls ...; 0800a1b2 movs r0,#0` → slot >6 becomes 0 (live). Slots 1..6 take the preset-storage branch at `0800a37a..0800a380` (copy to `slot*0x1120 + block*0x128 + 0x9a0`, delay 5, status `0x51`, return) and do **not** forward. **VERIFIED_STATIC**.
2. Block bound: `0800a368 cmp r6,#0xa; 0800a36a bhi.w 0x0800a252` (return). **VERIFIED_STATIC**.
3. Record bound: `0800a36e cmp r7,#0x24; 0800a370 bhi ...return`. **VERIFIED_STATIC**.
4. Live slot (`r0==0` → `0800a3b2`): optional housekeeping prelude `0800a3bc..0800a3f0` runs if mode byte `[0x2000022F] != 0` or `FUN_08007c34(0) == 0` (the latter scans the 15-byte preset-name table at `0x20001936`/`DAT_08007c54` for printable ASCII; it only controls whether a 6-byte copy + 15-byte zero-fill is written through `FUN_08006b48`). It **does not** gate the payload copy or forwarding; both branches reach `0800a3f4`. The prelude also writes `[0x2000022F]=0`. **VERIFIED_STATIC** (control flow); `INFERRED` that this prelude is UI/slot bookkeeping.
5. Payload copy: `iVar31 = 0x20000DA6 + block*0x128` (`0800a3f6/0800a3f8`), then loop `0800a402..0800a410`: `dest = base + record*8 + i`, `src = frame_base + 0xe + i` (`0x20000400+i`), for `i = 0..param_5-1`. No length check; normal A1/04 is length 8. **VERIFIED_STATIC**.
6. Record `0x24` skip: `0800a412 cmp r7,#0x24; 0800a414 beq 0x0800a3a2` — RAM was written, but no USART2 send and normal flags after are skipped for 0x24. **VERIFIED_STATIC**.
7. Direct vs batch: `0800a41e cmp r4,#0x8; 0800a420 bls 0x0800a460`.
   - `length <= 8` (direct): `0800a460 ldr r0,[sp,#0x6c]` (= `param_6`/echo0); `0800a462 cmp r0,#1; 0800a464 beq 0x0800a4a4`. If echo0 != 1: `0800a46c bl 0x080098ec(4, block, record)`. If echo0 == 1: `0800a4a4..0800a4b4` sets `0x200001C1=1`, calls `080098ec(4,block,record)`, then `0x200001C1=0`. Both merge at `0800a470`.
   - `length > 8` (batch): `0800a422 ldr r7,[0x0800a5cc]` (0x200001C1); `0800a424 strb r9,#1`; `0800a428 movs r4,#0`; loop `0800a42a..0800a440` calls `0800a430 bl 0x080098ec(4, block, r4)` for `r4 = 0..0x23`, `FUN_0800614e(2)` between frames; `0800a442` resets F=0. **VERIFIED_STATIC**.
8. Post-send bookkeeping (both direct and batch, `0800a470..0800a4a2` / `0800a444..0800a45c`): `0x20000200=0`, `0x200001D8=1`, `0x200001F4=0`, `0x20000238 |= (0x20 << block)`. Direct path additionally sets `0x200001D9=1` (`0800a48c`), `0x200001F6=0` (`0800a492`), and stores triplet `0x200001E4=4`, `0x200001E5=block`, `0x200001E6=record` (`0800a494..0800a4a0`). Batch path does not store the triplet / 0x200001D9. **VERIFIED_STATIC**.
9. ACK construction: `0800a3a2 movs r0,#0x51; strb [r10+4]; strh 0 [r10+0xc]; bl 0x0800982c; b return` — the A1 response is built **after** `FUN_080098ec` returns. `0800a1a0` never reads the USART2 RX buffer or waits for a DSP response. **VERIFIED_STATIC**.

USART2 transmit path per byte: `FUN_080098ec` → `FUN_08009a4c` → `FUN_08009e64` (`strh` to `0x40004404`) → poll `USART2_SR & 0x40` → `0x0800618a` delay 6000. No queue between copy and TX; the 24-byte frame is fully serialized and clocked out before the ACK is produced. **VERIFIED_STATIC**.

---

## 4. Record 0x23 vs 0x11 / 0x1F: conditions and predicted frame

### 4.1 Decision table for A1 group-4 (`0xA1`, command payload routed to `FUN_0800a1a0`)

| Condition | Value needed for forward | Evidence |
|---|---|---|
| Upstream command ready / frame valid | flag `[0x20000162]==1`, `08005b2c()!=0`, terminator `0xAA` | `080097a8..080097c8` |
| Command | `0xA1` (`frame[4]`) | `080097fe..08009802`, call `0800981c` |
| Slot (`frame[6]`) | `0` or `>6` (coerced to 0); slots 1..6 store preset, no send | `0800a1ae..0800a1b2`, `0800a37a..0800a380` |
| Group (`frame[7]`) | `4` | `0800a1d4..0800a1d8` |
| Block (`frame[8]`) | `0..10` (`<=0xA`) | `0800a368/0800a36a` |
| Record (`frame[9]`) | `0..0x24`; `0x24` copied to RAM only; `0x00..0x23` forwarded | `0800a36e/0800a370`, `0800a412/0800a414` |
| Payload length (`frame[0xc..0xd]`) | if `<=8`: send this record; if `>8`: resend all 0..0x23 for the block | `0800a41e/0800a420`, `0800a42a..0800a440` |
| Echo byte 0 (`frame[0xa]`, `param_6`) | if `==1`: pulse `0x200001C1=1` around the single send; else no write | `0800a460..0800a464`, `0800a4a4..0800a4b4` |
| Mode byte `0x2000022F` | not a forward gate; only selects optional prelude at `0800a3b2..0800a3f0` | `0800a3b2..0800a3fa` |
| Dirty bitmap `0x20000238` | written after send (`0x20<<block`); never tested before send | `0800a416..0800a41a`, `0800a452..0800a45a` |
| Queue | none; direct call; main-loop retransmit triplet can re-send later | `0800a46c`, `0800c2ea` |

### 4.2 Other paths that emit record 0x23 (same serializer, same payload)

| Path | Evidence | Scope |
|---|---|---|
| Startup bulk `FUN_080089e0` | `08008a24`, loop `bVar4 < 0x24`, `bVar5 < 10`; F = 1 during bulk (`080089ea`, cleared `08008a50`) | all 10 blocks × records 0x00..0x23 |
| A1 long-payload batch | `0800a430`, loop to `0x24`; F=1 (`0800a424`) → 0 (`0800a442`) | one block × all 36 records |
| A2 group-4 block apply | `0800802c`; `080084c4`, loop to `0x24`; F=1 (`080084b4`) → 0 (`080084dc`) | one block × all 36 records |
| Main-loop triplet resend | `0800c1ec`: `0800c2d0 cmp r0,#3`; `0800c2d4..0800c2da` tests `[0x2000000e]==0`; `0800c2e4..0800c2ea` calls `FUN_080098ec(*(0x200001E4), *(0x200001E5), *(0x200001E6))` | last forwarded `(4,block,record)` only |
| A1 direct | `0800a46c` / `0800a4b0` | one record |

There is no path that treats record 0x23 with a different serializer or different payload base. **VERIFIED_STATIC**.

### 4.3 Wire frame template and worked example

```
5A 5A 5A EE 51 01 03 04 <blk> <rec> <F> 08 <d0 d1 d2 d3 d4 d5 d6 d7> <blk> <rec> <checksum> AA
checksum = (04 ^ 53 ^ blk ^ rec ^ F ^ 08 ^ d0 ^ ... ^ d7) ^ blk ^ rec
```

Using the offline export payload for block 2 record 0x23 (`python-zac009/export-01/bank-04.bin` bytes `[0x368:0x370]` = `A4 01 38 00 F4 01 00 00`; **AUXILIARY**, not live RAM):

- F = 0 (normal live single write):
  `5A 5A 5A EE 51 01 03 04 02 23 00 08 A4 01 38 00 F4 01 00 00 02 23 37 AA`
- F = 1 (same payload, e.g. bulk/batch or echo0==1 single pulse):
  `5A 5A 5A EE 51 01 03 04 02 23 01 08 A4 01 38 00 F4 01 00 00 02 23 36 AA`

The only differences between runtime-verified 0x11 / 0x1F frames and an 0x23 frame are the record byte (and its checksum contribution) and the RAM content; the code path and timing are identical. **VERIFIED_STATIC** for path; **UNKNOWN** for DSP interpretation of record 0x23.

---

## 5. `0x200001C1` (F flag) — complete audit

### 5.1 It is not an MCU-side forwarding gate

All listing rows touching `0x200001C1` (literal-resolved; 16 rows: 2 reads + 14 writes): **2 reads, both in `FUN_080098ec`**, and 14 writes. There is no branch on its value anywhere in the image. It is:
1. emitted at USART2 frame offset 10 (the 11th byte) (`0800994c ldrb r0,[r5,#5]`, `0800994e bl 0x08009a4c`), and
2. XORed into the checksum (`08009962 ldrb r1,[r5,#5]`; `08009964 eors r0,r1`).

Any effect of F on DSP behaviour is downstream of USART2 (peer interpretation). **VERIFIED_STATIC** for MCU side; DSP semantics **UNKNOWN**. The word "gate" should be read as "peer-visible frame flag", not an MCU condition (consistent with the D1 note in `python-zac009/docs/polarity-phase-limiter-review.md`).

### 5.2 Exhaustive writers of `0x200001C1` (all writes are 0 or 1) (VERIFIED_STATIC)

| Address | Caller | Value | Condition / phase |
|---|---|---|---|
| `080081ae` | `FUN_0800802c` | 1 | A2 group-3 block apply: after 0x120-byte block transfer, when group-3 block selector equals `param_3`; loop rec 0..0x22 (`080081ba`) follows |
| `080081cc` | `FUN_0800802c` | 0 | same path end (`080081ba` loop 0..0x22) |
| `080084b4` | `FUN_0800802c` | 1 | A2 group-4 block apply path after 0x128 transfer; loop rec 0..0x23 (`080084c4`) |
| `080084dc` | `FUN_0800802c` | 0 | same path end |
| `080089ea` | `FUN_080089e0` | 1 | startup bulk begin (also saves/zeros `0x200019E6`) |
| `08008a50` | `FUN_080089e0` | 0 | startup bulk end (also restores `0x200019E6`) |
| `0800a2cc` | `FUN_0800a1a0` | 1 | A1 group-3 `length>8` batch begin (conditional block match; loop rec 0..0x22 at `0800a2f4`) |
| `0800a306` | `FUN_0800a1a0` | 0 | same path end / mismatch |
| `0800a424` | `FUN_0800a1a0` | 1 | A1 group-4 `length>8` batch begin (unconditional; loop rec 0..0x23 at `0800a430`) |
| `0800a442` | `FUN_0800a1a0` | 0 | same path end |
| `0800a4a6` | `FUN_0800a1a0` | 1 | A1 group-4 direct single write when echo byte 0 (`param_6`) == 1 |
| `0800a4b4` | `FUN_0800a1a0` | 0 | same path end (`0800a4b0` send) |
| `0800a9ca` | `FUN_0800a1a0` | 1 | A1 selector-0x40 path (blocks loop): pulses F around `FUN_080098ec(4, block, 0x1F)` sends |
| `0800a9de` | `FUN_0800a1a0` | 0 | same path end |
| `080081ae/080081cc`, `080084b4/080084dc` used by A2 handler; no other writes appear | | | |

No write of any value other than 0/1 exists. No timer, IRQ handler, mode function (`FUN_0800a0c0`), serializer, or USART2 ISR writes it. **VERIFIED_STATIC**.

### 5.3 Initial value and effect on record 0x23

`app_init_ram.bin` offset `0x1c1` = `0x00` (and `0x2000000e` = `0x0000`) — **AUXILIARY**. Therefore a normal single A1/04 write (echo0=0, not during bulk/batch) is emitted with **F = 0**, unless some concurrent bulk/batch is active. Record `0x23` is never conditioned on F; changing F only changes frame offset 10 and the checksum. **VERIFIED_STATIC** for code; initial snapshot **AUXILIARY**.

---

## 6. Filters, dirty masks, mode gates, queue/timing summary

- **Record mask / bounds**: group-4 forwarding accepts records `0x00..0x24`, skips `0x24` (`0800a412..0800a414`), forwards `0x00..0x23`. Group-3 paths accept records `0x00..0x22` and skip `0x23` (`0800a20a` region; group-3 loop `<0x23` at `0800a302`/`0800a2f4`), which is why a group-3 write of record `0x23` is not the r35 path: r35 is group-4 record `0x23`. **VERIFIED_STATIC**.
- **Dirty masks**: `0x20000238` is ORed with `1<<block` (group 3) or `0x20<<block` (group 4) *after* a send (`0800a33e..0800a346`, `0800a452..0800a45a`, `0800a47e..0800a486`). It is never read in `0800a1a0`/`080098ec` before sending; other functions read it for status/persistence. It does not gate record 0x23. **VERIFIED_STATIC**.
- **Mode gate**: `FUN_080098ec` has no mode input/read. `FUN_0800a0c0` (mode transition) only emits group-9 `(9,0,1)/(9,0)`. `[0x2000022F]` appears in the A1 group-4 path only as the prelude condition at `0800a3b2..0800a3ba`, after which both branches copy payload and forward. The panel handler `FUN_0800aaa4` never writes Bank04 records; its only `FUN_080098ec` group-4 calls are fixed record `0x1F` (`0800ac90`, `0800b2c0` etc.). **VERIFIED_STATIC**.
- **Queue**: no queue. The only deferred element is the single saved triplet `0x200001E4/E5/E6` (set after single-record A1 forward at `0800a494..0800a4a0`, reset counter `0x200001F6=0` at `0800a492`). Main loop `FUN_0800c1ec` increments `0x200001F6` and, when `>3` and `0x2000000E == 0`, calls `FUN_080098ec(saved triplet)` then resets counter and clears `0x200001D9` (`0800c2c6..0800c2f2`). `0x2000000E` is only ever decremented in-image (`0800c2d4..0800c2da`); it starts 0 in the auxiliary RAM snapshot, so this resend fires about every 4th main-loop pass. **VERIFIED_STATIC** (code); timing **INFERRED**.
- **Startup/probe timing**: `FUN_08008cc4` polls `FUN_080098ec(4,0,0x1F)` at `08008e9a` until timeout (`>0xDAC` condition) before bulk; it never probes/forwards record 0x23. **VERIFIED_STATIC**.

---

## 7. Independent USART2 clock / baud / BRR verification

The image unambiguously puts USART2 on **APB1/PCLK1 = 36 MHz** and programs **BRR = 0x0271**, i.e. **57600 bit/s**. Evidence chain (all **VERIFIED_STATIC** unless noted):

1. **Clock setup in `FUN_08008c14`**:
   - `08008c20/08008c24`: `RCC_CR |= 0x10000` (HSEON), wait HSERDY (`08008c42..08008c46`).
   - `08008c78/08008c7a/08008c7e`: `RCC_CFGR` (`0x40021004`) `|= 0x400` → **PPRE1 = 100 (HCLK/2)**. No later write sets PPRE2 (bits 13:11 stay 0 → PCLK2 = HCLK).
   - `08008c80..08008c8e`: `RCC_CFGR &= ~0x3F0000; |= 0x1D0000` → PLLSRC=HSE, PLLXTPRE=0, PLLMUL=×9 (HSE 8 MHz → 72 MHz).
   - `08008c90..08008c96`: PLLON; `08008c9e..08008cac`: SW=2 (PLL); `08008cae..08008cb6`: wait SWS==2.
   - Result: SYSCLK = HCLK = 72 MHz; **PCLK1 = 36 MHz**; PCLK2 = 72 MHz.
2. **USART2 is APB1**: `FUN_08008cc4` at `08008ce4..08008ce8` computes bit 17 (`0x20000`, USART2EN) and calls `FUN_08007c88`, which executes `08007c8e ldr r1,[r2,#0x1c]; 08007c90 orrs r1,r0; 08007c92 str r1,[r2,#0x1c]` on `RCC_APB1ENR = 0x4002101C`. (Bit 18/USART3EN follows via `08008cee/08008cf0`; APB2ENR is accessed via `FUN_08007ca4` at `08007cae` on `0x40021018`.) USART2 base literal is `0x40004400` (`08009bfc`, `08009a6c`).
3. **BRR clock selection in `FUN_08009da0`**: `08009de0 ldr r0,[0x08009e58]` = `0x40013800` (USART1); `08009de4 bne 0x08009dea`; if equal (USART1) uses `[sp,#0xc]` (PCLK2, `08009de6`); otherwise `08009dea ldr r0,[sp,#0x8]` (**PCLK1**). USART2 (`0x40004400`) takes PCLK1 = 36 000 000.
4. **Baud literal**: `FUN_08009ab8` builds the config struct on stack with `08009b40 mov.w r5,#0xe100` (`57600`) stored at `[sp,#4]` (`08009b44`); for USART2 it does `08009b52 ldr r7,[0x08009bfc]` (`0x40004400`), `08009b54 add r1,sp,#4`, `08009b58 bl 0x08009da0`. USART1/USART3 follow with the same `0xe100`.
5. **BRR computation**: `FUN_08009da0` reads CR1 and branches at `08009dec/08009dee` on OVER8 bit15. For OVER8=0 (reset default; CR1 init path at `08009dca` preserves bit15 from software reset 0), the `bpl` at `08009df0` selects the OVER8=0 code at `08009e04..08009e10`, which computes `PCLK * 25 / (baud * 4)` = `36e6*25/(57600*4)` = **3906** (the alternate `08009df2..08009e02` is the OVER8=1 path); `08009e14..08009e3e` splits mantissa = 39 (`0x27`) and fraction = 1; `08009e50 strh r0,[r4,#0x8]` writes **`USART2_BRR (0x40004408) = 0x0271`**.
6. **Arithmetic check** (offline Python, same algorithm): USART2 36 MHz/57600 → mantissa 39, frac 1, BRR `0x0271`, effective baud `36e6/(16*(39+1/16)) = 57600.000`. USART1 72 MHz → `0x04E2` = 57600.000. Counterfactual `0x04E2` on 36 MHz would be 28800.000 (wrong); `0x0271` on 72 MHz would be 115200 (wrong).
7. **Format/enables**: config struct bytes `[sp+0xa]=0`, `[sp+0xc]=0`, `[sp+0xe]=0x0c` (`08009b3a/08009b3c`) → `FUN_08009da0` clears M/PCE and STOP bits and sets CR1 bits 2/3 = RE|TE (`08009dca` stores `(old & 0xe9f3)|0xc`); CR2 `(old & 0xcfff)|cfg` → 1 stop bit (`08009dd6..08009dd8`); CR3 masked (`08009ddc`). `08009d6a(USART2,0x525,1)` sets CR1 bit 5 = RXNEIE (`08009b76..08009b7c`); `08009d04(USART2,1)` sets CR1 bit 13 = UE (`08009b92..08009b96`, `08009d08..08009d0e`). Expected line format: **57600 8N1** (OVER8=0, 16× oversampling).
8. **Status of prior docs**: the in-image chain matches `baud-usart2-audit.md` (USART2 APB1 36 MHz, BRR `0x0271`, 57600). Any claim that USART2 uses APB2/72 MHz or BRR `0x04E2` is inconsistent with instructions `08009de0..08009dea` and the `0x40004400`/`0x20000` APB1ENR path; keep the current correction. This is static verification only — no physical bit-timing capture exists (**UNKNOWN** at the wire-measurement level).

---

## 8. Corrections / clarifications for existing notes

1. **`0x200001C1` is not a branch gate in the MCU.** It is a frame flag at USART2 offset 10 (11th byte) and checksum input. `FUN_080098ec` only reads it at `0800994c` and `08009962`; no instruction branches on it. All 14 writers set only 0/1. Docs should say "frame F flag / peer-visible flag", not "gate that suppresses forwarding". (Matches D1 in `polarity-phase-limiter-review.md`.)
2. **`0x08009E64` is the USART_DR write helper**, not the response parser (`ubfx r1,r1,#0,#9; strh r1,[r0,#4]` at `08009e64/08009e68`). The USART2 response/status parser is the USART2 IRQ handler `0x08009C30` using DR read helper `0x08009E5C`.
3. **Group-3 early return does not clear `0x200001D9`**: `080098fc..08009906` returns before the zero store at `08009908..0800990c`. Wording such as "group 3 stores zero to 0x200001D9" should be removed.
4. **A1 slot handling**: slots >6 are coerced to 0 (`0800a1ae..0800a1b2`); slots 1..6 take the preset-copy branch and do not forward. Docs that describe the slot filter as "slot != 0" should note the >6 coercion and effective 1..6 range.
5. **Record 0x23 status**: immediate on live A1/04, raw 8 bytes, also bulk/batch/apply/resend; not bulk-only, not skipped, not transformed. The earlier hypothesis that r35 might be suppressed before `FUN_080098ec` is not supported for group-4 slot-0 A1 writes.
6. **USART2**: confirm APB1 PCLK1 36 MHz, BRR `0x0271`, 57600 8N1, configured at `08009b52..08009b58`; `0x04E2` belongs to USART1 (PCLK2 72 MHz).

---

## 9. Evidence-grade summary / limits

- **VERIFIED_STATIC**: entire serializer, A1 group-4 copy/forward path, record 0x23 coverage, all `0x200001C1` accesses and writers, main-loop retransmit path, USART2 register/clock/BRR setup, RXIRQ parser identity.
- **AUXILIARY**: `app_init_ram.bin` initial `0x200001C1=0`, `0x2000000e=0`; `export-01/bank-04.bin` example payload for block 2 record 0x23.
- **INFERRED**: practical retransmit period (main-loop paced); DSP consumption/effect of record 0x23 and of the F flag is outside the MCU image.
- **UNKNOWN**: any physical-wire confirmation of baud/bit timing or of DSP acceptance/rejection; no hardware was used.

**Consequence for negative TEST-014/015-style observations:** the MCU does not suppress, clip, scale, or make record `0x23` bulk-only. For a valid A1/04 slot-0 frame with length 8, all 8 r35 bytes are copied to RAM and emitted on USART2 in the same format/order as records 0x11/0x1F (subject only to `record != 0x24`, block 0..10, and the usual upstream frame validation). If r35 has no observable effect at the DSP, the unresolved cause is downstream (DSP interpretation/mode/constraints) or measurement, not MCU forwarding suppression.
