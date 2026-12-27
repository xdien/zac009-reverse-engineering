# Track A — USB A1 group04 write execution trace (ZAC-009 MLPH-EV1.03)

Scope: trace one USB `A1` group `0x04` record write (record `0x23` / r35 as the subject) from HID receive to the final handler: validation → dispatch → RAM write → dirty flags → USART2 forwarding call → USB ACK → EEPROM scheduling. Also compares records `0x11`, `0x1F`, `0x22`, `0x23`, answers ACK-vs-forwarding ordering and DSP-response dependence, and lists every conditional branch that gates record `0x23`.

All work is static/offline. No hardware, firmware, git, or network touched.

## 0. Evidence base

| Item | Path / identity |
|---|---|
| Firmware | `verified-run/input/flash_64k.bin` (65536 bytes, base `0x08000000`) |
| Disassembly | `report/evidence2/listing.tsv` (addr, function, insn, mem refs) |
| Decompiled C | `report/evidence2/decompiled/*.c` (newer/cleaner; `report/evidence/dec…` agrees on the key functions) |
| Init RAM image | `report/evidence/app_init_ram.bin` (starts at `0x20000000`: `0x20000227=01`, `0x200001AC="Custom\0"`) |
| Vector map | `python-zac009/docs/reference-index-vectors.csv` (`V-44` TIM2 → `0x08009558`, `V-54` USART2 → `0x08009C30`) |
| Protocol doc | `report/protocol.md` (USB RX/TX path, byte offsets), `python-zac009/docs/protocol-reference.md` |
| Host client | `python-zac009/zac009/client.py` (`Frame(0xa1, addr, slot, group, index, record, b'\0\0', payload)`, `slot=0` enforced) |
| Runtime tests | `test-014-plan.json`, `test-014-runtime-evidence.md`, `test-015-*` |

Resolved literal-pool pointers (read from flash image at the listed literal address):

| Literal | Value | Meaning |
|---|---|---|
| `0x0800A5B4` | `0x200003F2` | USB RX frame buffer base |
| `0x0800A5B8` | `0x2000022F` | current preset slot index (0..6) |
| `0x0800A5BC` | `0x200019D8` | G0 settings block (`G0[0]` used by group 09/03) |
| `0x0800A5C0` | `0x2000015E` | parser/transport state block (source byte at `+0x12` = `0x20000170`, frame-ready flag at `+4` = `0x20000162`) |
| `0x0800A5C4` | `0x20001936` | preset-name table in RAM |
| `0x0800A5C8` | `0x20000806` | Bank03("group 3") live RAM base, block × 0x120 |
| `0x0800A5CC` | `0x200001C1` | F flag byte, embedded as byte 10 of every `5A` USART2 frame |
| `0x0800A5D0…5F0` | `0x20000200/01D8/01F4/0238/01D9/01F6/01E4/01E5/01E6` | flush + resend flags (see §5) |
| `0x0800A5F4` | `0x20000DA6` | Bank04 live RAM base (10 blocks × 0x128, 37 records × 8) |
| `0x08009828` / `0x080098E4` | `0x20000592` | USB TX frame buffer base (`= RX + 0x1A0`) |
| `0x080099F4` | `0x200001BC` | USART2/DSP response state block; `+5` = `0x200001C1` |
| `0x080099F0` | `0x200001D9` | flag cleared at every serializer start |
| `0x080099FC` | `0x20000DA6` | Bank04 RAM base used by serializer type 4 |
| `0x08009A6C` | `0x40004400` | USART2 base (SR `+0`, DR `+4`) |
| `0x080077F8` / `0x080077FC` / `0x08007800` / `0x08007804` | `0x20000224` / `0x20000DA6` / `0x20000200` / `0x20000201` | flush control block / Bank04 RAM / granularity / record index |
| `0x0800C434…C44C` | `0x200001F4/01F6/01E6/01E5/01E4/01D9/01C4` | main-loop scheduling globals |

Frame offsets (USB, `77 77 77 EE A1 …`): `[4]` type, `[5]` device address, `[6]` slot, `[7]` group, `[8]` block/index, `[9]` record/selector, `[10..11]` echo, `[12..13]` LE payload length N, `[14..]` payload, `[N+14]` XOR, `[N+15]` `0xAA`. Verified against `test-014-plan.json` frames (`… A1 01 00 04 02 23 00 00 08 00 …`).

---

## 1. Receive → validation → foreground dispatch

### 1.1 USB HID receive (VERIFIED_STATIC; consistent with `report/protocol.md` §"App RX")
- EP1 OUT callback `0x08006198`: copies 64 bytes from PMA offset `0x98` (`0x08007BA0`), re-arms EP1 (`0x08008B0C`), then loops `r4=0..0x3F` calling `0x08007D78(byte, source=0)` (`0x080061B2–0x080061C0`). Parser state persists across reports.
- Main loop calls `0x080097A4` at `0x0800C21C`.

### 1.2 Byte parser `0x08007D78` (VERIFIED_STATIC)
Validation conditions that a record-`0x23` frame must satisfy before any handler runs:
1. **Source lock:** `0x08007D7C–0x08007D86` — if `*(0x20000166)==1` and `*(0x20000170) != source`, byte dropped.
2. **Sync:** `0x08007DCA–0x08007DE4` counts `0x77` in `0x2000017A`; `0x08007DD2–0x08007DE8` counts `0x55` in `0x20000165`; `0x08007DEE–0x08007DF0` accepts `0xEE` only when `count77 == 3`; `0x08007DFE–0x08007E00` accepts `0xDD` only when `count55 == 3`.
3. **Assembly:** while in frame (`0x20000163==1`, `0x08007D9C/9E`), each byte stored at `0x200003F6 + offset` (`0x08007E22`), offset in `0x2000017C`.
4. **Completion:** `0x08007E2A–0x08007E32` — frame complete when `offset >= N + 0xC`; else returns (`0x08007E0A`) to accumulate more bytes.
5. **Checksum/terminator:** `0x08007E34–0x08007E44` extracts XOR at `[N+14]` → `0x20000590`, terminator at `[N+15]` → `0x20000591`.
6. **Address match:** `0x08007E4C–0x08007E54` — `frame[5] == *(uint8_t*)0x20000227` (init `01`). Mismatch → `0x08007E0A` return, frame dropped silently. **No record/group filtering here.**
7. **Ready flag:** `0x08007E56` sets `0x20000162 = 1` for source 0 (USB), giving `0x080097A4` its work.

### 1.3 Foreground `0x080097A4` (VERIFIED_STATIC)
1. `0x080097AA–0x080097AE`: `0x20000162 != 1` → return.
2. `0x080097B2/0x080097B4`: clears flag, calls `0x08005B2C` (XOR recomputation over `[4..13]` + N payload bytes vs `0x20000590`).
3. `0x080097BC`: verification failed → `0x080097CA–0x080097D6` emits lightweight `0x52` error reply (no dispatch).
4. `0x080097C2–0x080097C8`: terminator `!= 0xAA` → same `0x52` path.
5. `0x080097DA–0x080097F8`: echoes header bytes `[5..11]` into TX buffer `0x20000597..0x2000059D`.
6. `0x08009802–0x08009808`: `frame[4]==0xA1` → `0x08009816`; `==0xA2` → `0x0800802C`; else return.

### 1.4 A1 call into `0x0800A1A0` (register→param mapping; VERIFIED_STATIC)
At `0x08009816–0x0800981C`: `ldrh r4,[r5,#0xc]` (N); `strd r4,r6,[sp]`; `bl 0x0800A1A0`. Register/stack state at the call (from `0x080097DC–0x080097F8`):

| `0x0800A1A0` arg | Register/stack | USB frame field | Test-014 value |
|---|---|---|---|
| `param_1` | `r0` | `frame[6]` slot | `00` |
| `param_2` | `r1` | `frame[7]` group | `04` |
| `param_3` | `r2` | `frame[8]` block/index | `02` |
| `param_4` | `r3` | `frame[9]` record | `23` |
| `param_5` | `[sp]` (`r4`) | `frame[12..13]` length N | `08` |
| `param_6` | `[sp+4]` (`r6`) | `frame[10]` echo byte 0 | `00` |

Entry prologue `0x0800A1A0–0x0800A1CA`:
- `0x0800A1A6–0x0800A1AC`: `r12=r1` (group), `r6=r2` (block), `r7=r3` (record), `r4=[sp+0x68]` (N).
- `0x0800A1AE–0x0800A1B2`: **slot > 6 is clamped to 0** (`cmp r0,#6; bls; movs r0,#0`). Note: this means slot values `7..255` fall into the slot-0 live path, not an error.
- `0x0800A1B4–0x0800A1C8`: `r8=0x200003F2` (RX), `r3=0x20000400` (payload), `r10=0x20000592` (TX), `r11=0x200019D8`, `r1=*(uint8_t*)0x2000022F` (current preset slot), `r5=0`, `r9=1`.
- `0x0800A1CE–0x0800A1DE`: group dispatch — `3`→`0x0800A20A`, `4`→`0x0800A2D8`→`0x0800A368`, `9`→`0x0800A1E0`, anything else → `0x0800A252` (silent return, no ACK).

There is **no per-record dispatch** in this function. `param_4` is only range-checked (`< 0x25`) and, for group 4, compared against `0x24` (see §3).

---

## 2. Group04 branch `0x0800A368–0x0800A4B6` (VERIFIED_STATIC)

Walkthrough for a normal host write (`slot=0`, `group=4`, block 0..10, record 0..0x24, `frame[10]=0`):

| Step | Addresses | What happens |
|---|---|---|
| Bounds | `0x0800A368–0x0800A370` | block > `0xA` → `0x0800A252` **return, no reply**; record > `0x24` → same |
| Index math | `0x0800A372/0x0800A376` | `r11 = block*0x25*8 = block*0x128` |
| Slot branch | `0x0800A37A` | `slot==0` → `0x0800A3B2` (live path). Non-zero → `0x0800A37C` |
| Slot write | `0x0800A37C–0x0800A3A0` | `cmp r1,#0x13; bhi` is unreachable after the `0..6` clamp at `0x0800A1AE–0x0800A1B2`; remaining slots `1..6` → `0x08006B48(dst=slot*0x1120 + block*0x128 + 0x9A0, src=0x20000400, len=0x128)` = **direct EEPROM block upload**, `0x0800614E(5)`, then ACK only. **No RAM update, no USART2 forward, no dirty flags.** |
| Housekeeping | `0x0800A3B2–0x0800A3F0` | Runs only if `current_slot(0x2000022F) != 0` **or** `0x08007C34(0)==0` (slot-0 name at `0x20001936` has no printable byte). Effect: `0x2000022F=0`; `0x08006B48(0x10, …, 1)`; copies 6 bytes from `0x200001AC` ("Custom") + zero-pads to 0xF; `0x08006B48(0x80, …, 0xF)`. With a valid slot-0 name present and current slot 0, skipped. |
| **RAM update** | `0x0800A3F4–0x0800A410` | For `i = 0..N-1`: `*(uint8_t*)(0x20000DA6 + block*0x128 + record*8 + i) = *(uint8_t*)(0x20000400 + i)`. **No clamp of N**: N=8 writes exactly one record; N>8 spills past the 8-byte record into following records/blocks. |
| Record-0x24 gate | `0x0800A412/0x0800A414` | `record == 0x24` → `0x0800A3A2` (ACK only; RAM was written, but no forward, no dirty flags). |
| Dirty mask | `0x0800A416/0x0800A41A` | `r8 = 0x20 << block` (block 0 → bit 5 … block 9 → bit 14) |
| Short vs long | `0x0800A41E/0x0800A420` | `N <= 8` → `0x0800A460`; `N > 8` → `0x0800A422` (bulk re-serialize of records 0..0x23) |
| Short, echo≠1 | `0x0800A466–0x0800A46C` | `0x080098EC(type=4, block, record)` — **forward happens here** |
| Short, echo=1 | `0x0800A4A4–0x0800A4B4` | sets `0x200001C1=1`; `0x080098EC(4, block, record)`; clears `0x200001C1=0`; → `0x0800A470` |
| Long path | `0x0800A422–0x0800A440` | sets `0x200001C1=1`; loop records `0..0x23` (`cmp r4,#0x24; bcc`): `0x080098EC(4, block, rec)` + `0x0800614E(2)`; then `0x200001C1=0` |
| Dirty flags | `0x0800A470–0x0800A4A0` (short), `0x0800A444–0x0800A45A` (long) | see §5 |
| ACK | `0x0800A3A2–0x0800A3B0` | `tx[4]=0x51`; `tx len=0`; `bl 0x0800982C`; return |

`0x0800A252` is the common epilogue (`add sp,#0x44; pop {r4-r11,pc}`).

### 2.1 Note: the two ways record 0x23 (and 0x11/0x1F/0x22) can be "forwarded"
- Normal `slot=0` write (host default, enforced by `client.py`) → RAM update + `0x080098EC` + dirty flags.
- `slot=7..255` write → clamped to 0 → same as `slot=0`.
- `slot=1..6` write → only EEPROM block upload (`0x9A0 + slot*0x1120 + block*0x128`, 0x128 bytes); RAM/DSP untouched. If a host ever wrote r35 with slot 1..6 it would get ACK 0x51, a readback mismatch in live RAM (readback reads `0x20000DA6`), and no sound change.

---

## 3. Record comparison: 0x11, 0x1F, 0x22, 0x23 (VERIFIED_STATIC)

Inside `0x0800A1A0` group04 there is **no record-specific branch for any of 0x11 / 0x1F / 0x22 / 0x23**. The only record tests in the group04 branch are the bounds check `record <= 0x24` (`0x0800A36E`) and the `record == 0x24` skip (`0x0800A412`). All four records execute the identical validation, RAM copy (`0x20000DA6 + block*0x128 + rec*8`), serializer call, dirty flags, and ACK.

Differences between them exist only **outside** the group04 A1 path (relevant because record numbers collide with other namespaces):

| Record | In group04 A1 | Elsewhere in firmware / docs |
|---|---|---|
| `0x11` | generic | `cmp r6,#0x11` at `0x0800A1EC` is in the **group 09** branch (settings selector), not group 04. No record-0x11 special case anywhere in group 04 processing. |
| `0x1F` | generic | No `cmp …, #0x1f` immediate exists in the whole image (grep of `listing.tsv`). Time-alignment/polarity records are re-sent through `0x0800A1A0` only via the generic paths; `0x0800A95E`-region (`0x0800A9C8` loop) re-issues `0x080098EC(4, block, 0x1F)` for the A1 `0x40` "apply" opcode, and the A2 handler does the same. |
| `0x22` | generic | `cmp r6,#0x22` at `0x0800A4DE` is the **group 09** branch (one-byte setting handler). `cmp r0,#0x22` at `0x0800093C` / `0x08001BE8` are boot/USB descriptor code. |
| `0x23` | generic | `cmp r7,#0x23` at `0x0800A20E` and `0x0800A2BA` are the **group 03** branch: group 03 *excludes* record 0x23 from forwarding (`beq 0x0800A244`) and its bulk loop stops at `<0x23` (`0x0800A302`). `cmp r4,#0x23` at `0x080081C8` is the A2 group-03 bulk loop (`0..0x22`, type 3). `cmp r1,#0x23` at `0x080062D4` is in the A2/USB block handler `0x0800628C` (not the A1 path). |

Serializer `0x080098EC` also has no record-value branch for type 4; record is only used for address math (`0x08009986–0x08009998`, `record*8`). It does have type guards: type `1/2/3` return immediately without sending (`0x080098FC–0x08009906`). Consequence: group 03 A1 writes (which call `0x080098EC(3, …)` at `0x0800A32C`/`0x0800A2F4`) send **no USART2 bytes at all** — another reason group-03 comparisons must not be used as evidence for group 04.

---

## 4. Serializer `0x080098EC` and the DSP-forward leg (VERIFIED_STATIC)

`0x080098EC(param_1=type, param_2=block, param_3=record)`:
- `0x080098F8`: `r9 = 8` (payload length constant).
- `0x080098FC–0x08009906`: type 1/2/3 → return (no-op). Types 4 and 9 proceed.
- `0x08009908–0x0800990C`: clears `0x200001D9`.
- Sends bytes in this exact order via `0x08009A4C`:
  1. `5A 5A 5A` (`0x0800990E–0x0800991E`)
  2. `EE` (`0x08009920`)
  3. `51` (`0x08009926`)
  4. `01` (`0x0800992C`)
  5. `03` (`0x08009932`)
  6. `type` (`0x08009938`)
  7. `block` (`0x0800993E`)
  8. `record` (`0x08009944`)
  9. **`*(uint8_t*)0x200001C1`** (F flag; `0x0800994A/0x0800994C`)
  10. `08` (`0x08009952`)
  11. 8 payload bytes: type 4 → `*(0x20000DA6 + block*0x128 + record*8 + i)` (`0x08009986–0x08009998`); type 9 → `*(0x200019D8 + record*8 + i)` (`0x0800999C`)
  12. `block` again (`0x080099CC`)
  13. `record` again (`0x080099D2`)
  14. checksum (`0x08009958–0x080099D8`): `type ^ 0x53 ^ block ^ record ^ gate ^ 0x08 ^ payload[0..7] ^ block ^ record` (record and block each appear twice, so they cancel in the final value)
  15. `AA` (`0x080099E6–0x080099E8`)

Transmit primitive: `0x08009A4C(value)` → `0x08009E64(0x40004400, value&0x1FF)` writes USART2->DR (`0x40004404`; `0x08009E64` is a 3-instruction DR-write helper — `ubfx; strh; bx lr` — **not** a response parser) → polls `0x08009D1C(0x40004400, 0x40)` on USART2->SR bit 6 (TC) (`0x08009A58–0x08009A62`) → tail-calls the fixed `0x0800618A` loop (`movw r0,#0x1770`, 6000 iterations) per byte. No RX read, no timeout, no status check other than TX-empty; a stuck USART2 would spin in `0x08009A58`. Value 0–255 is sent as 9-bit masked.

So: forwarding is **immediate and synchronous inside the USB command handler**, 24 bytes per record, byte 10 = F flag. The **8 payload bytes are preserved verbatim** (no transform, mask, or filter); only the gate byte and block/record echoes are added.

---

## 5. Dirty flags, pending resend, EEPROM scheduling (VERIFIED_STATIC)

Flags written by the group04 short path (`0x0800A470–0x0800A4A0`; long path omits the last five):

| Addr | Value written | Decompiled name / meaning |
|---|---|---|
| `0x20000200` | `0` | flush granularity: 0 = whole block (see `0x080077F8` block; `0x0800A3F4` consumers) |
| `0x200001D8` | `1` | flush requested (consumed every main loop, `0x0800C280`) |
| `0x200001F4` | `0` | flush countdown (16-bit, incremented at `0x0800C2AC`) |
| `0x20000238` | `old \| (0x20 << block)` | dirty block mask (16-bit; bit 5 = block 0 … bit 14 = block 9) |
| `0x200001D9` | `1` | resend marker; cleared at each `0x080098EC` start (`0x0800990C`) and after the main-loop resend (`0x0800C2F4` path) — never read, status only |
| `0x200001F6` | `0` | resend countdown (16-bit) |
| `0x200001E4` | `4` | pending resend group |
| `0x200001E5` | `block` | pending resend block |
| `0x200001E6` | `record` | pending resend record |

Main loop `0x0800C1EC` scheduling (only runs its tail once per TIM2 tick: `0x0800C224` requires `*(uint8_t*)0x20000035 == 1`, cleared at `0x0800C22C`; `0x20000035` is set in TIM2 ISR `0x08009558` at `0x08009582` after a 5-tick divider):

1. **Deferred EEPROM flush** (`0x0800C280–0x0800C2AA`): if `0x200001D8 == 1`, increments `0x200001F4`; when `0x200001F4 > 0x14` (20 ticks) → `FUN_080073F8(0, 0)` → `0x200001F4 = 0`, `0x200001D8 = 0`. Any new write resets the counter, so bursts collapse into one flush.
2. `FUN_080073F8(mode=0, slot=0)` (`0x080073F8`, invoked at `0x0800C2B8`): reads dirty mask `*(uint16_t*)0x20000238` (`0x0800748A`); for each bit `i`: bit 5→block 0, 6→1, 7→2, 8→3, 9→4, 10→5, 11→6, 12→7, 13→8, 14→9; writes `0x128` bytes from `0x20000DA6 + block*0x128` to EEPROM `0x400 + 0*0x1120 + 0x5A0 + block*0x128` = **`0x9A0 + block*0x128`** (matches the `slot=0` offset math in the A1 `slot!=0` branch and `0x9A0` base seen at `0x0800A38C`). Granularity: `*(uint8_t*)0x20000200` at `0x08007800`; 0 → whole block; non-zero → single 8-byte record at `*(uint8_t*)0x20000201` (`0x08007804`). Group04 live writes always set `0x20000200=0`, so flush is block-granular. Mask is cleared after flush (`0x080073F8`).
3. **Pending resend** (`0x0800C2C6–0x0800C306`): when `0x200001F6 > 3` and `*(uint16_t*)0x2000000E == 0` (no writer of `0x2000000E` exists in this image besides its own decrement at `0x0800C2DA`, so it stays 0) → `FUN_080098EC(*(0x200001E4), *(0x200001E5), *(0x200001E6))` — i.e. re-sends group `4`, block, record — then `0x200001D9=0`, `0x200001F6=0`, `*(uint16_t*)0x20000006 = 0x1F4`.

Notes:
- Long (N>8) writes set only the first four flags (`0x20000200`, `0x200001D8`, `0x200001F4`, `0x20000238`); they do **not** populate the resend triple.
- The flush/resend are tick-driven and **completely independent of the USB ACK** (ACK is already on the bus before either runs). The DSP does not need to answer for the ACK or for the EEPROM flush.
- Immediate EEPROM writes also exist outside this scheduling: slot `1..6` group04 path (0x128-byte block at `slot*0x1120 + block*0x128 + 0x9A0`), plus the conditional `0x10`/`0x80` name housekeeping write.

---

## 6. ACK generation, ordering vs forwarding, DSP-response dependence (VERIFIED_STATIC)

**USB ACK construction** (`0x0800A3A2–0x0800A3AC`, `0x0800982C`):
- `tx[4] = 0x51` (ACK; note test docs print "type 81" decimal = 0x51; `client.py:202` requires 0x51).
- `tx length = 0` (`0x0800A3A8`).
- Header echo bytes `[5..11]` were copied at `0x080097DA–0x080097F8`, so the ACK echoes address/slot/group/block/record/echo.
- `0x0800982C` builds `77 77 77 EE` (`0x08009830–0x0800983A`), XOR over `[4..11]` + len + payload (`0x0800983C–0x0800987C`), `0xAA` (`0x0800987E–0x08009884`), then dispatches by transport source `*(uint8_t*)0x20000170`: 0 (USB) → `0x08009FDC` EP2 IN path; 3/4/5 → `0x080057F0` (panel); 6 → `0x08005750`; other → bit-bang `0x08009A04`. USB source 0 is set by `0x080061B2` (`movs r1,#0`).

**Ordering for a record-0x23 write** (called path, in execution order):
1. `0x0800A3F4–0x0800A410` RAM copy.
2. `0x0800A466–0x0800A46C` (or `0x0800A4A4–0x0800A4B4`) `0x080098EC(4, 2, 0x23)` — all 24 USART2 bytes including 8 payload bytes are pushed to USART2 in this call (synchronous TX polling, `0x08009A58–0x08009A64`).
3. `0x0800A470–0x0800A4A0` dirty/scheduling flags.
4. `0x0800A3A2–0x0800A3AC` ACK built and queued to EP2.
5. Return `0x0800A3B0 → 0x0800A252`.

**Conclusion:** the USB ACK (`0x51`, zero length) is generated and sent **after** the DSP frame has been transmitted (and after RAM update + dirty flags), but its correctness does **not** depend on the DSP response: the handler and serializer never read any USART2 RX state (no `0x200001C0` marker check, no `0x200001C2` status check, no `USART2->DR` read). USART2->DR is only written (`0x08009E64`), SR only read for TC. DSP responses are consumed only by the USART2 RX ISR `0x08009C30` (`V-54`, which sets `0x200001BC/BD/BE/BF/C0/C2/C4`), asynchronously — that ISR is never consulted by the A1 path.

Consequently an ACK 0x51 proves: frame passed parse/XOR/address validation, bounds passed, branch reached, RAM copied, serializer executed (bytes clocked out), flags written. It does not prove DSP acceptance or audible effect.

---

## 7. Predicted USART2 bytes and USB ACK for r35 (derived from §4/§6)

Using the TEST-014 write frame `77 77 77 EE A1 01 00 04 02 23 00 00 08 00 C8 00 38 00 F4 01 00 01 89 AA` (slot 0, group 4, block 2, record 0x23, N=8, echo 0):

Predicted USART2 frame (`0x080098EC` type 4, block 2, record 0x23, gate 0):
`5A 5A 5A EE 51 01 03 04 02 23 00 08 C8 00 38 00 F4 01 00 01 02 23 5B AA`
Checksum check: `04^53^02^23^00^08 ^ C8^00^38^00^F4^01^00^01 ^02^23 = 5B`.

Other payloads on the same record (same checksum cancellation property — record value does not change the checksum):
- `A4 01 38 00 F4 01 00 01` → `5A 5A 5A EE 51 01 03 04 02 23 00 08 A4 01 38 00 F4 01 00 01 02 23 36 AA`
- same payload on records `0x11` / `0x1F` / `0x22` → identical frames except byte 9 (`11`/`1F`/`22`) and echoed byte 20; checksum still `36`.

Predicted USB ACK (matches `test-014-plan.json` expected ACK byte-for-byte):
`77 77 77 EE 51 01 00 04 02 23 00 00 00 00 75 AA`.

If `frame[10] == 1` (echo byte 0 = 1) on an otherwise identical frame, byte 10 of the USART2 frame becomes `01` and checksum changes by XOR 0x01 (`5A`→`5B` for the C8 payload). For N>8, records 0..0x23 of that block are each emitted with gate=1 (24 frames, delay 2 between).

These byte predictions are **VERIFIED_STATIC** (code-derived, not emulated, not captured). They have not been observed on a wire.

---

## 8. Every conditional branch affecting record 0x23 (VERIFIED_STATIC)

"Taken?" = for the standard TEST-014 write (addr 1, slot 0, group 4, block 2, record 0x23, N=8, echo 0, XOR valid).

| # | Address | Condition | Outcome if false / alternate | For r35 write |
|---|---|---|---|---|
| 1 | `0x08007D7C/80` | parser source-lock: `*(0x20000166)==1 && source!=*(0x20000170)` | byte dropped (`0x08007D86`) | not taken (no lock) |
| 2 | `0x08007DC6` | `pop` after every non-frame byte | — | — |
| 3 | `0x08007DCA/CCE` | byte == `0x77` → count | else next check | n/a for payload bytes |
| 4 | `0x08007DEE/F0` | byte == `0xEE` accepted only if `count77==3` | else reset counters (`0x08007E02–08`) | must hold; 3 leading 77 |
| 5 | `0x08007E30/32` | `offset >= N+0xC` | else return, await more bytes | full frame required |
| 6 | `0x08007E52/54` | `frame[5] == *(0x20000227)` (init `01`) | return at `0x08007E0A`, no frame flag | addr 01 == 01 |
| 7 | `0x08007E58/5A` | source == 2 (panel) → no USB flag | source 0 sets flag `0x20000162` | source 0 |
| 8 | `0x080097AC/AE` | `0x20000162 == 1` | return | yes |
| 9 | `0x080097BC` | `0x08005B2C()` (XOR/len verify) != 0 | `0x52` error reply, return | yes |
| 10 | `0x080097C6/C8` | terminator == `0xAA` | `0x52` error reply | yes |
| 11 | `0x08009802/04` | `frame[4] == 0xA1` | `0xA2`→`0x0800802C`; else return | yes |
| 12 | `0x0800A1AE/B0/B2` | `slot > 6` | slot := 0 | slot 0 |
| 13 | `0x0800A1CE/D2` | group == 3 | no | no |
| 14 | `0x0800A1D4/D8` | group == 4 | group 9 branch; else silent return `0x0800A252` | yes |
| 15 | `0x0800A368/36A` | block <= 0xA | return, **no ACK** | yes (2) |
| 16 | `0x0800A36E/370` | record <= 0x24 | return, **no ACK** | yes (0x23) |
| 17 | `0x0800A37A` | slot == 0 | non-zero → lines 18–19 | yes |
| 18 | `0x0800A37E/380` | `(slot-1) > 0x13` | ACK only (`0x0800A3A2`) | n/a |
| 19 | `0x0800A382–0x0800A3A0` | slot ∈ 1..6 → EEPROM 0x128-byte write + delay(5) | no RAM/no forward; ACK only | n/a |
| 20 | `0x0800A3B2` | `current_slot(0x2000022F) != 0` | skip housekeeping | not taken if current slot 0 |
| 21 | `0x0800A3B4–0x0800A3BA` | `0x08007C34(0) == 0` (no printable name) | condition true → housekeeping EEPROM writes `0x10`/`0x80` (`0x0800A3BC–0x0800A3F0`) | skipped when slot-0 name valid |
| 22 | `0x0800A40E/410` | copy loop `i < N` | ends | N=8 |
| 23 | `0x0800A412/414` | record == 0x24 | ACK only (skip forward + flags) | not taken |
| 24 | `0x0800A41E/420` | `N <= 8` | else bulk path 0x0800A422 (`N>8`) | taken (N=8) |
| 25 | `0x0800A460/462/464` | `frame[10] == 1` | false → `0x0800A466`; true → gate F=1 around serializer `0x0800A4A4–0x0800A4B4` | false (echo 00) |
| 26 | `0x0800A43E/440` (bulk only) | record loop `< 0x24` → sends 0..0x23, gate=1 | — | n/a |
| 27 | `0x080098FC/900/904/906` | type ∈ {1,2,3} | return without sending | type 4 → proceeds |
| 28 | `0x08009970/72` | type == 4 → read from `0x20000DA6` | type 9 path else | type 4 |
| 29 | `0x080099C8/CA` | serializer payload loop `i < 8` | fixed 8 bytes | 8 |
| 30 | `0x08009A60/62` (per byte) | USART2 SR bit 0x40 (TC) set | spin at `0x08009A58` | assumes USART2 clocked inited (done at boot `0x08009B94`) |
| 31 | `0x08009888–0x0800989A` (ACK) | source byte: 0→USB EP2 | 3/4/5→USART1, 6→other, default bit-bang | 0 → EP2 |

Also affecting whether a *second* USART2 emission happens later: main loop `0x0800C2C6` (`0x200001F6 > 3`, `0x2000000E == 0`) re-sends `(e4,e5,e6)`; not conditional on record value for 0x23 (all records equal).

---

## 9. Evidence classification

| Claim | Grade |
|---|---|
| Frame layout, offsets, XOR, parser branches, address check, dispatch mapping (`r0..r3`, stack args) | VERIFIED_STATIC (`0x08007D78`, `0x080097A4`, `0x08009816`) |
| Group04 branch logic, RAM destination `0x20000DA6+blk*0x128+rec*8`, dirty/resend flags, ACK type 0x51, ordering (forward → flags → ACK) | VERIFIED_STATIC (`0x0800A368–0x0800A4B6`, decompiled agrees) |
| Serializer frames `5A 5A 5A EE 51 01 03 <type> <blk> <rec> <gate> 08 <8 bytes> <blk> <rec> <xor> AA`, gate byte from `0x200001C1`, no DSP-response check, TC-poll TX | VERIFIED_STATIC (`0x080098EC`, `0x08009A4C`, `0x08009D1C`, `0x08009E64`) |
| Records 0x11/0x1F/0x22/0x23 identical in group04; no record-specific branch | VERIFIED_STATIC (address budget scan of whole listing; only 0x23 hits are group03/A2/boot) |
| F flag value is semantically meaningful to the DSP; DSP effect of `0x23` | UNKNOWN (no DSP firmware; only MCU side traced) |
| `0x20000035` TIM2 tick gates main-loop scheduling; flush after ~20 ticks; resend after >3 ticks | VERIFIED_STATIC for code; INFERRED for wall-clock duration (tick divider, no timing instrumented) |
| `frame[10]==1` gate semantics ("F" flag meaning) | UNKNOWN; only the embedding mechanism is VERIFIED_STATIC |
| Predicted USART2 bytes | VERIFIED_STATIC (code-derived) for all records/test payloads; Track D additionally **OFFLINE_EMULATED** block 0 synthetic r17/r31/r35 and block-2 r35 TEST-014 payloads, but not wire-captured |
| That TEST-014/015 negative result comes from DSP ignoring r35 or from block-level flush/dirty interaction | INFERRED/UNKNOWN — see §10 |

## 10. Contradictions / corrections to existing docs

1. **`r34-r35-analysis.md` argument mapping line** says `r0=frame[6]` — correct; if any note elsewhere says `frame[5]`, the listing shows `r0` is overwritten from `[r5,#6]` at `0x080097E0` after `[r5,#5]` is echoed, and `param_1` is the **slot** (`frame[6]`), not the device address. Device address is only checked in the parser (`0x08007E4C–0x08007E54` against `0x20000227`).
2. **`report/protocol.md` / task brief calling `0x08009E64` a "DSP response parser"**: it is a 3-instruction USART2 **DR write helper** (`ubfx r1,r1,#0,#9`; `strh r1,[r0,#4]`; `bx lr` at `0x08009E64–0x08009E6A`). The USART2 response consumer is the RX ISR `0x08009C30` (V-54); `0x08009E5C` is a DR-read helper called by all three USART IRQ handlers (`0x08009C18`, `0x08009C44`, `0x08009CEC`), not only USART1. No response parsing happens in the A1 path.
3. **`r34-r35-analysis.md` §6.5 / group03 notes**: confirmed group03 `0x23` is special-cased (`0x0800A2BA`), but additionally group03 serializer calls use type 3 which is a hard no-op (`0x080098FC–0x08009906`), so group03 writes emit **zero** USART2 bytes; do not treat group03 as a forwarding control.
4. **TEST/docs "ACK type `81`"**: decimal 81 = 0x51; consistent with `client.py` requiring 0x51 and `test-014-plan.json` expected ACK `… EE 51 01 00 04 02 23 00 00 00 00 75 AA`. Not a contradiction, just a radix difference worth noting so nobody searches for 0x81.
5. **`r34-r35-analysis.md` claim that group04 always copies RAM and forwards** holds only for `slot == 0` (or `slot > 6`, clamped to 0). `slot 1..6` takes the EEPROM block-write path with no RAM/DSP update; `record == 0x24` copies RAM but skips forward/flags; `block > 0xA` or `record > 0x24` returns with **no ACK at all** (the host would time out).
6. **Record 0x23 has no special branch in A1 group04.** The only record-specific exclusions in the A1 handler are group03 `0x23` and group04 `0x24`. Any claim that r35 fails because group04 skips record 0x23 is not supported by this firmware's A1 path.

## 11. Implication for TEST-014 / TEST-015 (Track A scope only)

- The r35 write frames used in TEST-014/015 (`A1 01 00 04 02 23 00 00 08 00 …`) take the exact same execution path as runtime-verified r31/r33/r17 writes: parser OK, group04, block 2 ≤ 0xA, record 0x23 ≤ 0x24, slot 0, RAM copied at `0x20000DA6 + 0x250 + 0x118 = 0x2000110E..0x20001115` (block base `0x20000FF6`), `0x080098EC(4,2,0x23)` emits 24 bytes to USART2 with payload preserved, dirty mask bit `0x20<<2 = 0x80`, resend triple `(4,2,0x23)`, ACK 0x51 queued after TX.
- Therefore the negative H3 measurement in TEST-014/015 is **not** explained by any A1-layer record filter or missing forward for `0x23`. Remaining candidate explanations live in Tracks B/C (DSP-side interpretation of r35 / limiter enable bit, or the deferred block flush interacting with later writes) and are out of this track's evidence.
- Predicted wire bytes for the two TEST-014 payloads are given in §7. A passive USART2 capture of the r35 write should show `5A 5A 5A EE 51 01 03 04 02 23 00 08 <8 bytes> 02 23 <5B|36> AA` immediately before the USB ACK — that is the falsifiable prediction of this track.

## Appendix — annotated call graph (Track A portion)

```
USB EP1 OUT ISR 0x08009F00 → CTR_RX callback 0x08006198
  └─ 0x08007BA0 (PMA copy 64B @0x98) ; 0x08008B0C (re-arm)
  └─ loop 0..0x3F: 0x08007D78(byte, src=0)
        ├─ 0x08007DCA/DD2 sync 0x77/0x55, 0xEE needs 3×77, 0xDD needs 3×55
        ├─ 0x08007E22 store @0x200003F6+off
        ├─ 0x08007E2A complete when off >= N+0xC
        ├─ 0x08007E34/7E44 xor→0x20000590, term→0x20000591
        ├─ 0x08007E4C addr check frame[5]==0x20000227
        └─ 0x08007E56 0x20000162=1
main loop 0x0800C1EC:
  ├─ 0x0800C21C: 0x080097A4 (USB foreground)
  │     ├─ 0x080097B4 → 0x08005B2C (xor verifier)
  │     ├─ 0x080097CA → 0x0800982C (0x52 error)
  │     ├─ 0x0800980E → 0x0800802C (A2)
  │     └─ 0x0800981C → 0x0800A1A0 (A1)
  │           ├─ group 3 → 0x0800A20A (RAM @0x20000806; serializer type 3 = no-op)
  │           ├─ group 4 → 0x0800A368 (RAM @0x20000DA6; 0x080098EC type 4)
  │           └─ group 9 → 0x0800A1E0 (G0 @0x200019D8; serializer type 9)
  │                 serializer 0x080098EC → 0x08009A4C → 0x08009E64 (USART2 DR) / 0x08009D1C (SR TC) / 0x0800618A (delay)
  │                 ACK 0x0800982C → src 0 → 0x08009FDC (EP2 IN)
  │                 EEPROM 0x08006B48 (immediate slot write / housekeeping)
  ├─ 0x0800C220: 0x0800AAA4 (panel/USB2 frame handler, out of scope)
  ├─ 0x0800C224 gate: 0x20000035 (set by TIM2 ISR 0x08009558)
  ├─ 0x0800C280: 0x200001D8 → count 0x200001F4 > 0x14 → 0x080073F8(0,0) (flush dirty blocks → EEPROM 0x9A0+blk*0x128)
  └─ 0x0800C2C6: 0x200001F6 > 3 && 0x2000000E==0 → 0x080098EC(e4,e5,e6) resend
```
