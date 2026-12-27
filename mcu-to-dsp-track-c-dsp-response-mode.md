# Track C — ZAC-009 USART2 DSP responses, status bits, startup vs live serialization, and mode 0x02 vs 0x04

Date: 2026-12-27. Scope: static analysis of the committed ZAC-009 image and static evidence only. No hardware, UART, USB, network, firmware, EEPROM or git operations were performed.

Evidence grades used below:

- **VERIFIED_STATIC** — instruction/decompiled/byte-level fact in the pinned image and listing.
- **DATA_OBSERVATION** — byte content observed in an existing static dump/document, not a code-path proof.
- **UNKNOWN** — not decidable from the MCU image; peer/DSP behavior, wire behavior, or semantic naming.
- **HYPOTHESIS** — plausible explanation consistent with static facts; not proven.

Pinned inputs:

- Firmware: `verified-run/input/flash_64k.bin`, SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386`.
- Primary listing: `verified-run/evidence/listing.tsv`, SHA-256 `1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819`.
- `report/evidence/listing.tsv` (SHA-256 `42e5ef86dd290f1a55f1668108e9d4a8beb7c325a832c025def8db9210558cac`) differs globally from the pinned file, but every instruction row in the address ranges cited here (`08002b58..08002bd4`, `08009c30..08009cc6`, `08009e64..08009e6a`, `0800802c..08008610`, `080089e0..08008a58`, `0800a0c0..0800a160`) was compared and is identical in opcode/operand/refs. Line numbers below are from the pinned `verified-run` listing.
- Decompiled context: `report/evidence/decompiled/` and `report/evidence2/decompiled/` (target files `08009c30.c`, `08009e64.c`, `0800a0c0.c` are byte-identical across evidence/evidence2/verified-run).

## 0. Answers first

1. **`FUN_08009e64` is not a `7F 7F 7F` parser.** It is the 3-instruction USART data-register write helper (`ubfx r1,r1,#0,#9; strh r1,[r0,#4]; bx lr`), called only by the five USART TX helpers. The application listener/parser is **`app_vector_54` at `0x08009c30`** (USART2 IRQ38). A separate boot-phase handler **`boot_vector_54` at `0x08002b58`** implements an earlier 14-byte variant. **(VERIFIED_STATIC)**
2. Incoming application frame is **`7F 7F 7F` + 17 bytes**. There is **no record ID, no block ID, no per-record ACK/NAK/error code, no length byte, no checksum and no inter-byte timeout** in the parser. It accepts any 17 bytes after exactly three consecutive `7F`s. **(VERIFIED_STATIC)**
3. Only three payload bytes have named internal effects: `payload[14]` → `0x20000802`; `payload[15]` → `0x20000803` and edge-updates `G0[2]` bit1 from `(payload[15] & 0x30)`; `payload[16]` → `0x20000804`, and `payload[16] == 0x5A` sets peer-ready flags `0x200001BF`/`0x200001C0`. The byte-value semantics are **UNKNOWN (peer)**. **(VERIFIED_STATIC for the parser; UNKNOWN for DSP meaning)**
4. **Per-record MCU→DSP acknowledgment/rejection/error does not exist.** The MCU's `0x51` reply is a **local host/USB ACK** built after the group-4 frame has been written to USART2; it never waits for a `7F` frame or checks peer status. A pending-record retry in the main loop is time-based, not status/NAK-based. **(VERIFIED_STATIC)**
5. **Startup bulk and live USB writes use the same 8-byte raw serializer `FUN_080098ec`, but different framing controls.** Startup/bulk sends all 10 × 36 group-4 records (including r34/r35) with F flag byte `0x200001C1=1` and `G1[6]` temporarily 0, wrapped by group-9 frames. A live single-record A1 write sends one record with gate normally 0 unless the host flag byte is 1. **(VERIFIED_STATIC)**
6. **r34/r35 are not on a mode-specific MCU path.** Every group-4 record is copied and serialized by the same generic code; mode apply `FUN_0800a0c0` sends only group-9 G1/G0 frames and never touches Bank04. Mode `0x02` is the sole `mode_apply` special case (PB9 set via BSRR); mode `0x04` takes the same default path as 0/1/3/5 (PB9 reset via BRR). Any DSP-side mode dependence is **UNKNOWN** and can only be mediated by peer interpretation of group-9/G0[0] and/or the PB9 line, not by a different MCU forwarding path for r34/r35. **(VERIFIED_STATIC for MCU; UNKNOWN for DSP)**

---

## 1. `FUN_08009e64` identity and the two USART2 handlers

### 1.1 `FUN_08009e64` is a transmit data-register writer

- `verified-run/evidence/listing.tsv:L12287` (`0x08009e64`): `ubfx r1,r1,#0x0,#0x9`.
- `L12288` (`0x08009e68`): `strh r1,[r0,#0x4]` (USART base + `0x04` = data register).
- `L12289`: `bx lr`; decompiled `report/evidence/decompiled/08009e64.c` reduces to `*(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17)`.
- Callers are exactly the five static TX byte helpers: `08009a04`, `08009a24`, `08009a4c`, `08009a70`, `08009a90` (`report/evidence2/ghidra_functions.csv` row `08009e64`); USART2's helper `08009a4c` calls it at `L11908` (`0x08009a54`). **(VERIFIED_STATIC)**
- There is no comparison, branch, buffer or state machine in `08009e64`; it cannot decode `7F` frames. **(VERIFIED_STATIC)**

### 1.2 Application listener/parser: `0x08009c30` (`app_vector_54`)

- App vector table base `0x08005000`; word 53 = `0x08009c05`, word 54 = `0x08009c31`, word 55 = `0x08009cd9` (read from `flash_64k.bin` at file offsets `0x50d4`/`0x50d8`/`0x50dc`). `0800c1ec` sets VTOR to `0x08005000` via `FUN_08007a44(0x08000000,0x5000)` before calling `FUN_08008cc4` (`verified-run/evidence/listing.tsv:L15489`), so application startup handshake uses the `0x08009c30` parser. **(VERIFIED_STATIC)**
- Entry `L12061` (`0x08009c30`): `push {r4,r5,r6,lr}`.
- RX gate `L12061–L12071`: loads USART2 base `0x40004400`, calls status helper `FUN_08009d2a(base, 0x525)`, and returns if zero. In `FUN_08009d2a`, `0x525` decodes as CR1 bit 5 (`RXNEIE`, `0x525>>5 & 7 = 1`, register at `base+0x0C`) plus SR bit 5 (`RXNE`, `0x525>>8 = 5`, register `base+0`); only then is DR read at `L12076` (`bl 0x08009e5c`, returning `*(ushort*)(base+4) & 0x1ff`, `report/evidence/decompiled/08009e5c.c`). **(VERIFIED_STATIC)**
- Parser state base is `0x200001BC` (literal `0x08009ccc -> 0x200001BC`, `L12064`); payload buffer base is `0x200007E2 + 8 = 0x200007EA` (literal `0x08009cd0 -> 0x200007E2`, `L12068`; first store `L12081` `strb r2,[r3,#0x8]`).
- When armed (`state[0]==1`), each received byte is stored at `0x200007EA + state[2]`, `state[2]` incremented, and when `state[2] == 0x11` (17) the parser processes the frame (`L12085–L12113`).
- Frame-byte handling exact order:
  - `payload[14]` (`0x200007F8`) → `0x20000802` (`L12087–L12088`).
  - `payload[15]` (`0x200007F9`) → `0x20000803` (`L12089–L12090`). If `payload[15] != state[6]` (`0x200001C2`), store it at `state[6]`, zero the 16-bit counter at `state+8` (`0x200001C4`), and update bit1 of `G0[2]` (`0x200019DA`): `if (payload[15] & 0x30) G0[2] |= 2 else G0[2] &= ~2` (`L12094–L12107`). Note: `payload[14]` is **not** the cached/compared byte; it is stored separately. This corrects the summary sentence in `python-zac009/docs/input-source-analysis.md:213` that said payload[14] was saved to `0x200001C2`.
  - `payload[16]` (`0x200007FA`) → `0x20000804` (`L12091–L12092`). Only after the above, if `payload[16] == 0x5A` (`L12110`), set `0x200001BF=1` and `0x200001C0=1` (`L12112–L12113`).
  - Then `state[0]=0`, `state[2]=0` (`L12108–L12109`). A non-`0x5A` payload[16] therefore still updates `0x20000802/803` and `G0[2]` bit1; it only fails the ready-flag set. **(VERIFIED_STATIC)**
- Sync logic (`L12114–L12123`): while not armed, consecutive `0x7F` bytes increment `state[1]`; a non-`0x7F` resets it to 0; when `state[1]==3`, arm and set index 0. There is no explicit reset of `state[1]` upon arming, but the next collected byte clears it at `L12074`. The pattern is greedy: a fourth consecutive `0x7F` after arming is stored as `payload[0]`, not treated as extra sync. When a 17-byte frame completes, the same byte is re-tested by the not-armed sync block because `state[0]` has just been cleared; a payload[16] equal to `0x7F` can count as the first sync of the next frame. **(VERIFIED_STATIC)**
- After arm state is cleared, the code reaches the common sync block; if no byte available the ISR returns (`beq 0x08009cbe`, `L12071`). **(VERIFIED_STATIC)**

No `0x7F` comparison exists elsewhere in the application for USART2; the only `cmp r2,#0x7f` in this handler is at `L12117` (`0x08009cae`). The boot-phase handler is separate (§1.3).

### 1.3 Boot-phase listener: `0x08002b58` (`boot_vector_54`)

- Boot vector word 54 at `0x080000d8` = `0x08002b59` (verified from `flash_64k.bin`); decompiled `report/evidence/decompiled/08002b58.c`; listing `L3632–L3689`. It also gates on `(USART2 base 0x40004400, 0x525)` and reads DR through `FUN_08002d24`. **(VERIFIED_STATIC)**
- It implements a **14-byte** payload variant: arms after three `0x7F`, stores bytes at `0x200004D2 + idx`, triggers at `cmp r4,#0xe` (`L3668`). It does not retain all 14 bytes for application use in this handler; on completion it copies `payload[12]` → `0x200004EA` and `payload[13]` → `0x200004EB` (`L3670–L3673`), then if `payload[13] == 0x5A` sets `0x20000164=1` and `0x20000165=1` (`L3676–L3678`). It has **no** `0x20000802/803/804` stores and no `G0[2]` update. **(VERIFIED_STATIC)**
- The boot state at `0x20000161..0x20000165` is distinct from the app state at `0x200001BC..`; the boot flags `0x20000164/65` overlap collector fields but are not the app parser's status variables. This handler is the boot vector; after app VTOR relocation (`0x0800c1f4`) the app handler `0x08009c30` is the live USART2 ISR. **(VERIFIED_STATIC)**

The coexistence of a 14-byte boot handler and a 17-byte app handler is a real static fact; what the DSP sends in each phase is **UNKNOWN (peer / no wire capture)**.

---

## 2. Incoming frame layout and status variables

### 2.1 Application frame (VERIFIED_STATIC layout)

| Byte offset (frame) | Payload index | Stored at | MCU action | Grade |
|---:|---:|---|---|---|
| 0–2 | — | parser state only | must be three consecutive `0x7F`; non-`0x7F` resets sync counter | VERIFIED_STATIC |
| 3–16 | `payload[0..13]` | `0x200007EA..0x200007F7` | stored raw; no MCU parsing in `0x08009c30`; exposed in A2 group-9 selector `0x03` (14 bytes copied from `0x200007EA`, plus `G0[0]` appended; reply length `0xF`) (`0x080085CC..0x080085E6`) | VERIFIED_STATIC (storage/readout); UNKNOWN (semantics) |
| 17 | `payload[14]` | `0x20000802` | stored; only MCU reader is A2 group-9 selector `0x52` at `0x08008604` (`ldrb r0,[r1,#0x20]` → reply byte at `+0x0e`), which then writes reply length `0` (`strh r9,[r5,#0xc]`, `r9=0` from `0x08008048`); as coded this byte is placed after a zero-length payload and is not included in the serialized reply length/XOR | VERIFIED_STATIC (storage/readout quirk); UNKNOWN (meaning) |
| 18 | `payload[15]` | `0x20000803` | stored; compared against `0x200001C2`; on change reset `0x200001C4`; `bit0x30` drives `G0[2]` bit1 (`0x200019DA`). No USB selector reads `0x20000803`. | VERIFIED_STATIC (effects); UNKNOWN (meaning) |
| 19 | `payload[16]` | `0x20000804` | stored; `==0x5A` sets `0x200001BF` and `0x200001C0`; otherwise stored only. No USB selector reads `0x20000804`. | VERIFIED_STATIC (effects); UNKNOWN (meaning) |

- Total application frame length is **3 + 17 = 20 bytes**. No CRC/XOR is checked on reception, and no length field exists.
- `payload[15] & 0x30` collapses either of bits 4 or 5 (or both) into a single boolean in `G0[2]` bit1; bits 0–3, 6–7 of `payload[15]` are ignored by that update. The read-modify-write at `L12098–L12107` touches only bit1, preserving all other `G0[2]` bits.
- `0x200001BF` is written at `0x08009CA4` and has **no reader** in the static listing. `0x200001C0` is read only by the startup handshake at `0x08008F0C` (`L10880`) and is explicitly cleared before each handshake attempt at `0x08008E92` (`L10832`). Thus `0x200001C0` is a frame-level "peer seen ready" sticky flag, not a per-record ACK. **(VERIFIED_STATIC cross-reference of state base `0x200001BC`: `+3=BF`, `+4=C0`, `+6=C2`, `+8=C4`.)**

### 2.2 Status-related state map

| Address | Role in parser / system | Evidence |
|---|---|---|
| `0x200001BC` | parser armed flag | `L12074` read, `L12116`/`L12108` clear, `L12123` set |
| `0x200001BD` | sync counter (0..3) | `L12114–L12124` |
| `0x200001BE` | payload index (0..17) | `L12078–L12084`, `L12109` |
| `0x200001BF` | write-only same-frame marker when `payload[16]==0x5A` | `L12112`, no readers |
| `0x200001C0` | peer-ready flag; sets on app handshake success, cleared by startup retry | `L12113`, `L10880`, `L10832` |
| `0x200001C1` | **outgoing** MCU→DSP frame F flag byte (frame byte offset 10 / payload control); read by serializer `FUN_080098ec`, written by send paths; not an RX status byte | `report/evidence/decompiled/080098ec.c`; writes `080089EA`, `0800A424`, `0800A4A6`, `0800A2CC`, `0800A8...`; reads `0800994C`, `08009962` |
| `0x200001C2` | cached previous `payload[15]` | `L12094–L12096` |
| `0x200001C4` (u16) | status-change/resend counter: zeroed on `payload[15]` change; incremented in main loop only while pending-record counter `0x200001F6 > 3`, wraps at `>0x1F4` (500) | parser `L12097`; main loop `L15597–L15602` (`r5=0x1F4` loaded at `L15509`); no RX timeout/abort use |
| `0x20000802` | copy of `payload[14]` | `0x08009C6E`; reader `0x08008604` |
| `0x20000803` | copy of `payload[15]` | `0x08009C72`; reader only at `0x08009C78` compare |
| `0x20000804` | copy of `payload[16]` | `0x08009C76`; used at `0x08009CA0` compare |
| `0x200019DA` (`G0[2]`) bit1 | peer-status flag; set/clear from `payload[15] & 0x30` | parser `L12098–L12107`; not a source selector in any static reader |

**Important distinction:** `0x200001C1` (often called the "F flag") belongs to the **outbound** frame layout. It is read by `FUN_080098ec` while building the 24-byte TX frame; it is not derived from any incoming `7F` payload byte.

### 2.3 What the DSP response is *not*

- It is not a transaction response keyed to a group/block/record: the 17-byte payload has no echoed `group`, `block`, or `record` field that the MCU checks (the parser inspects only indices 14/15/16; indices 0–13 are opaque).
- It is not a per-record status table: there is no loop over records, no index arithmetic into a status array and no comparison against the last transmitted record (`pending triple 4/block/record` is not read by `0x08009C30`).
- It is not error-checked: no XOR/CRC/checksum validation and no reject/NAK counter exist in the RX handler. A malformed-length stream simply accumulates 17 bytes and treats them as a frame; only sync loss (non-`7F` while unarmed) resets the prefix counter.
- It has no timeout: `0x200001C4` is reset on status change and used as a main-loop counter, but the RX state machine never aborts an armed partial frame on time. **(VERIFIED_STATIC)**

---

## 3. Per-record acknowledgment / rejection / error behavior

### 3.1 Host→MCU A1 group-04 path (local, not DSP)

The A1 dispatcher at `0x080097A4` (`0x0800981C` calls `0x0800A1A0`) passes the host frame fields as: `param_1 = slot byte (frame[6])`, `param_2 = group (frame[7])`, `param_3 = block (frame[8])`, `param_4 = record (frame[9])`, `param_5 = payload length (u16 at frame offset +0x0c..+0x0d)`, `param_6 = host frame flag byte at +0x0a` (`0x08009818` stack arg; `param_6` read at `0x0800A460`/`0x0800A4A4`). Device address is parser-checked only (`frame[5] == 0x20000227`). For a standard A1 group04 write body (`A1 01 00 04 <block> <record> 00 00 08 ...`) the flag byte is `0x00`; gate `0x200001C1` therefore normally remains 0 for a live single write. **(VERIFIED_STATIC)**

Group-04 handler (`0x0800A1A0`, `L12551`):

| Step / address | Behavior | Grade |
|---|---|---|
| `0x0800A1CE–0x0800A1D8` (`L12568–L12571`) | `group==3` → `0x0800A20A`; `group==4` → `0x0800A2D8` → `0x0800A368`; `group==9` → `0x0800A1E0`; other group → `0x0800A252` (silent return, no ACK set in this path) | VERIFIED_STATIC |
| `0x0800A368–0x0800A370` (`L12734–L12736`) | bounds: block `r6 <= 0x0A`; record `r7 <= 0x24`. Out-of-range jumps to `0x0800A36A` → `0x0800A252` (epilogue, no `0x51` ACK) | VERIFIED_STATIC |
| `0x0800A372–0x0800A376` | `r11 = block*37 = block*0x25`; destination `0x20000DA6 + r11*8 + record*8` (`B(block)+record*8`) | VERIFIED_STATIC |
| `0x0800A3F4–0x0800A410` (`L12789–L12799`) | copy `len` bytes from `0x20000400` (host payload buffer) to `B(block)+record*8`; no record-specific branch | VERIFIED_STATIC |
| `0x0800A412–0x0800A414` (`L12801–L12802`) | if `record == 0x24` (r36), ACK only, no USART frame; copy already occurred into padding | VERIFIED_STATIC |
| `0x0800A416–0x0800A420` | dirty mask `r8 = 0x20 << block`; if `len <= 8` go single-record path; if `len > 8` go all-record loop | VERIFIED_STATIC |
| Single path `0x0800A460–0x0800A4B6` (`L12832–L12869`) | if `param_6 == 1`: set `0x200001C1=1`, call `FUN_080098ec(4, block, record)`, clear `0x200001C1=0` (`0x0800A4A4–0x0800A4B4`); else call `FUN_080098ec(4, block, record)` directly; then set dirty/pending flags; then ACK | VERIFIED_STATIC |
| Multi path `0x0800A422–0x0800A45E` (`L12807–L12831`) | set `0x200001C1=1`; loop `r4=0..0x23`, call `FUN_080098ec(4, block, r4)`, delay 2 each; clear gate `0x200001C1=0`; set dirty flags; ACK | VERIFIED_STATIC |
| ACK path `0x0800A3A2–0x0800A3AC` (`L12754`) | reply type `0x51`; reply length 0; call `FUN_0800982c`; no read of any DSP/RX status before ACK | VERIFIED_STATIC |

**Result for r34/r35:** valid records `0x22` and `0x23` take the single-record path, are copied raw and sent by `FUN_080098ec(4, block, record)` exactly like r17/r31, and receive the same local `0x51` ACK. If `len > 8`, they are included in the all-36 sweep. There is no branch on `0x22` or `0x23` in the group-04 handler; only `0x24` has a special ACK-only branch. Invalid records/blocks produce **silent return without ACK**, not an error packet. **(VERIFIED_STATIC)**

> Trap: the `cmp r6,#0x22` / `cmp r6,#0x23` tests at `0x0800A4DE`/`0x0800A4E2` are in the **A1 group-09 settings** path, not the group-04 Bank04 path. They write `0x20000276`/`0x20000277` and EEPROM `0x342`/`0x343` and do not touch Bank04 r34/r35. Do not attribute those tests to r34/r35 processing. **(VERIFIED_STATIC; consistent with `r34-r35-analysis.md`)**

### 3.2 ACK timing and pending resend

- The MCU→DSP byte transmit helper `08009a4c` (USART2) calls `FUN_08009e64` per byte and then delay loop `0800618a` (`L11904–L11910`; delay count 6000 is established in the decompiled helper/listing around `0x08009a58–0x08009a68`). `FUN_080098ec` serializes the whole frame synchronously. The A1 handler invokes `FUN_080098ec` **before** it reaches `0x0800A3A2` to build the `0x51` ACK. Thus the host ACK is emitted after the MCU has written the complete frame to USART2 (and after per-byte TX wait/delay), but **before/without** any DSP response, and without waiting for `0x200001C0` or `G0[2]` bit1. **(VERIFIED_STATIC)**
- The main loop's pending mechanism (`0x0800C2AA..0x0800C304`, `L15561–L15603`) re-sends the stored pending triple `(0x200001E4/E5/E6)` when its counter `0x200001F6 > 3` and `0x2000000E == 0`; the resend is not conditional on any incoming status byte or peer NAK. `0x200001C4` is reset when `payload[15]` changes, but no code tests it to decide acceptance/rejection. **(VERIFIED_STATIC)**
- Consequently, for a live r35 write: MCU ACK (`0x51`) does **not** prove the DSP accepted, rejected or applied r35; it only proves the MCU executed the local handler and TX serialization. Peer acceptance, if any, is **UNKNOWN** and can only be observed from peer behavior/wire capture/DSP state, none of which exists in this task's artifacts. **(VERIFIED_STATIC for local path; UNKNOWN for peer)**

### 3.3 Incoming DSP frame has no per-record status

The only RX-side state update is global:

- `G0[2] bit1` is set when `payload[15] & 0x30 != 0`, cleared when `payload[15] & 0x30 == 0`, but only on a change of `payload[15]` (edge-triggered cache compare). There is no record/block mapping.
- `0x200001C0` is peer-ready (sticky, set by `payload[16]==0x5A`), cleared only at startup handshake attempts. It is not a per-record acknowledgement.
- `0x20000802` (payload[14]) can be read only through A2 group-9 selector `0x52`, and that path sets reply length 0; it is not a per-record status array. `payload[15]` and `payload[16]` are not exposed by any USB selector in the static image.
- No NAK/reject/error frame type, error counter, or record-specific retry exists.

**Conclusion (VERIFIED_STATIC):** the protocol supports a global peer-status/ready byte stream, not per-record acknowledgment/rejection/error. Any claim that r35 was "ACKed/rejected by the DSP" cannot be inferred from this MCU firmware's `0x51` ACK or from the parser. **(UNKNOWN peer semantics)**

---

## 4. Startup bulk serialization vs live USB writes

### 4.1 Startup sequence

- Handshake loop in `FUN_08008cc4` (`0x08008E82–0x08008F30`; decompiled `08008cc4.c`): for up to 5 cycles, clears `0x2000002C` and `0x200001C0` (`L10832`), sends only `FUN_080098ec(4,0,0x1F)` (Bank04 block 0 record 0x1F = r31) with 10 ms delay until `0x200001C0 != 0` or timeout (`0x2000002C > 0xDAC`). On retry timeout it toggles GPIOC/GPIOB lines and eventually writes `0x20000018=1`, relocates/reboots path; not a Bank04 bulk. **(VERIFIED_STATIC)**
- After peer-ready: delay 200 + 10, set PC15 (`0x40011000`, mask `0x8000`) via `FUN_080066a8` (`L10892`), call mode apply `FUN_0800a0c0(G0[0])` (`L10892` `0x08008F2C`), then `bl 0x08006BC0` (`L10893`), which is a branch thunk to `FUN_080089e0` at `0x08006BC0` (`L7673`). **(VERIFIED_STATIC)**
- Bulk `FUN_080089e0` (`L10464`):
  1. set `0x200001C1=1` (`L10467` `0x080089EA`);
  2. save `G1[6]` from `0x200019E6` (`L10469`), zero it (`L10471`);
  3. send group 9 record 1 `(9,0,1)` and delay 5 (`L10475`), send group 9 record 0 `(9,0,0)` and delay 5 (`L10481`);
  4. nested loop block 0..9, record 0..0x23 inclusive: `FUN_080098ec(4, block, record)` and delay 10 (`L10485–L10498`): 10 × 36 = **360 frames**, including r34 (`0x22`) and r35 (`0x23`);
  5. restore `G1[6]` (`L10500`), send `(9,0,1)`, delay 10 (`L10504`);
  6. set `0x200001C1=0` (`L10507`).

All payloads come from RAM `B(block)+record*8` (`0x20000DA6 + block*0x128 + record*8`) via `FUN_080098ec`; no transformation of r34/r35 bytes. **(VERIFIED_STATIC)**
- A second bulk caller is preset select `FUN_08007370` → `bl 0x080089e0` (`L8416`); same bulk path. **(VERIFIED_STATIC)**

### 4.2 Comparison table

| Property | Startup/bulk `FUN_080089e0` | Live USB A1 group04 single write (`0x0800A1A0`) |
|---|---|---|
| Trigger | app startup after handshake + mode apply; also preset select `08007370` | host A1 frame group 4 with `len <= 8` |
| Serializer | `FUN_080098ec(4, block, record)` (`0x08008A24`) | `FUN_080098ec(4, block, record)` (`0x0800A46C` or `0x0800A4B0`) |
| Payload source | same RAM Bank04 bytes | same RAM Bank04 bytes (copied from host first) |
| Records | all 10 blocks × 36 records 0..0x23 (360) | selected record only (unless host `len > 8` → all 36 records of that block) |
| Gate `0x200001C1` | 1 for entire sweep, 0 after | 0 by default; set 1 only around one call if host flag byte `param_6 == 1`; set 1 for entire 36-record block sweep when `len > 8` |
| Group-9 wrapping | `(9,0,1)` and `(9,0,0)` before; `(9,0,1)` after; `G1[6]` forced 0 then restored | none |
| Delay | 5 units after group-9 frames; 10 units between group-4 frames | per-byte TX delay in `08009a4c`; no added record delay on single path (2 units per record in `len>8` sweep) |
| Dirty/pending flags | does not set pending triplet | sets dirty block mask and pending triplet `4/block/record`; main loop may resend after >3 passes |
| Host ACK | none (startup) | local `0x51` ACK after TX/flags; invalid record/block → no ACK; r36 → ACK only |
| r34/r35 handling | included generically in 360 frames | sent generically like any valid record |

**Interpretation (VERIFIED_STATIC + HYPOTHESIS boundary):** between startup bulk and a live single write the only differences are the **F flag byte value** (1 vs normally 0), **group-9/G1[6] bracketing**, **bulk record count**, and **timing**. There is no record-specific branch for r34/r35 in either path. Whether the DSP treats group-4 records differently when `F=1` or when `G1[6]` transitions is **UNKNOWN (peer)**; if it did, it would apply to all group-4 records, not specifically r34/r35, unless the peer has a record-specific rule not present in this MCU image.

---

## 5. Mode `0x02` vs `0x04` and whether r34/r35 are mode-specific

### 5.1 `FUN_0800a0c0` (mode apply) exact behavior

- Entry `L12478`; copies `G0[0]` argument to `r6`; loads `G0` base `0x200019D8` (`0x0800A15C`).
- Saves `G1[6]` from `G0+0x0E` (`0x200019E6`); if it was 1, clears it and sends `FUN_080098ec(9,0,1)` with delay `0x32` (`L12485–L12490`); otherwise skips that initial send.
- Tests `cmp r6,#0x6; bcs default` and dispatches via 7-entry TBB at `0x0800A0EC` (`L12496`):
  - mode 0 → `0x0800A0F6` → `bl 0x080066A4` → `L12509` (`0x0800A11A`) → next step;
  - mode 1 → `0x0800A0FC` → `0x080066A4`;
  - **mode 2 → `0x0800A102` → `bl 0x080066A8`**;
  - mode 3 → `0x0800A108` → `0x080066A4`;
  - **mode 4 → `0x0800A10E` → `bl 0x080066A4`**;
  - mode 5 → `0x0800A114` → `0x080066A4`;
  - value ≥6 → `0x0800A11A` → `0x080066A4`.
- GPIOB base is literal `0x40010C00` (`0x0800A160`), mask `0x200` (PB9). `FUN_080066A8` stores to `base+0x10` (STM32F1 BSRR, set), `FUN_080066A4` stores to `base+0x14` (BRR, reset). Therefore **only mode 2 sets PB9 high; mode 4 drives PB9 low exactly like modes 0/1/3/5/default.** **(VERIFIED_STATIC; register offsets are standard STM32F103 GPIO definitions.)**
- After the GPIO action: delay 10; send `FUN_080098ec(9,0,0)`; delay 50; restore saved `G1[6]`; send `FUN_080098ec(9,0,1)`; delay 50; set pending triple `(9,0,1)` (`L12510–L12531`). Mode apply sends **only group-9 frames**, never calls `FUN_080098ec` with group 4, and never reads or writes `B(block)+0x110..0x11F`. **(VERIFIED_STATIC)**

### 5.2 Other `G0[0]` comparisons in the image

- The only other nontrivial mode comparison is EXTI9_5 handler `FUN_080063f8` (`0x08006404–0x08006410`): reads `G0[0]` (`0x200019D8`), if `> 2` writes `0x20000024=1` (bootloader-shared flag); no application reader of `0x20000024` exists (`input-source-analysis.md` closure). This distinguishes mode 4 (`>2`) from mode 2, but it does not feed Bank04, USART2, or r34/r35. **(VERIFIED_STATIC)**
- PB8 override in main loop forces `G0[0]=2` while PB8 reads 1 and restores the saved value when released (`0x0800C35C`/`0x0800C376`, listing around `L15631`/`L15641`); local key sets modes 1 or 3; panel mode writes are clamped 1..3; host `A1/09/02` copies a host byte into `G0[0]` (bench observation only saw 0x02 and 0x04, not a static value table). None of these paths branches on record `0x22/0x23`. **(VERIFIED_STATIC for writers; UNKNOWN for semantic labels.)**
- Mode `0x04` is not special in mode apply: it takes the default BRR case; it is also not special in the group-4 serializer, bulk loop, live handler, or RX parser. **(VERIFIED_STATIC)**

### 5.3 Why r34/r35 are not mode-specific

- Bank04 layout: `B(i) = 0x20000DA6 + i*0x128`; record `r` at `B(i)+r*8`; r34 (`0x22`) at `B(i)+0x110..0x117`, r35 (`0x23`) at `B(i)+0x118..0x11F`. Copy in `0x0800A3F4..0x0800A410` addresses by generic `block*0x128 + record*8`; serializer in `080098ec.c` reads the same expression for all `uVar3=0..7`. No instruction compares `0x110`, `0x118`, `0x22`, or `0x23` in any group-4 path; the only group-4 record branch is `record == 0x24` (ACK-only), and the group-9 `0x22/0x23` tests are a different command namespace. **(VERIFIED_STATIC)**
- Bulk includes r34/r35 because its loop upper bound is `record < 0x24` (`L10496`), i.e. 0..0x23 inclusive. A live write to r34/r35 follows the same generic single-record branch as r17 (`0x11`) and r31 (`0x1F`). **(VERIFIED_STATIC)**
- Existing dump observations that Bank04 r34/r35 bytes differ between mode-0x02-derived and mode-0x04-derived captures (e.g. r35 `dd` word: mode02 H1..H8=0, H9/H10=1 vs mode04 H1..H8=1, H9=0, H10=1; r34 IDs `1,2,3,4,1,2,3,4,6,5` vs `1,2,3,4,5,6,1,2,3,4`) are **DATA_OBSERVATION** from stored presets, not evidence of a mode-specific MCU branch. In every mode the MCU treats r34/r35 as opaque 8-byte records and forwards them identically. **(UNKNOWN whether the DSP interprets those bytes by mode.)**

---

## 6. Implications for the r35 negative observations (TEST-014/015)

These are ranked **HYPOTHESES** only; the static MCU evidence does not prove why the bench effect was absent. No new test was run here.

1. **Peer-side record semantics are not the DCP680/GUI schema (highest compatibility with static evidence).** The MCU path for r35 is verified identical to r17/r31 and ACKs locally; a null result despite a successful USB ACK fits a DSP that does not consume r35 as the assumed threshold/limiter field, or maps it differently. The DCP680 coupled-field trace itself notes the right-column default 300 and no enable widget; ZAC r34/r35 are raw pass-through (`limiter-coupled-constraints-investigation.md`). Grade: HYPOTHESIS support, with VERIFIED_STATIC transport.
2. **Mode/state dependence at the DSP input (plausible, not proven).** The bench correlation `G0[0]=0x04` with Bluetooth off vs `0x02` with it connected is only a correlation; mode apply is the only place where mode 2 is special (PB9 high), and mode apply sends G0/G1 group-9 frames. If the DSP only enables or loads a limiter path in mode 0x02 or under a different source load, the same r35 write could be inert in mode 0x04. No static MCU branch on mode gates r34/r35; the effect would be peer-side. Grade: HYPOTHESIS / UNKNOWN.
3. **DSP requires bulk framing (`F=1`, `G1[6]` transition or group-9 bracketing) that a live single write with flag=0 does not provide.** This is a real static difference between startup bulk and live single write, but it would normally affect all group-4 records unless the peer has record-specific gating. r17/r31 live writes succeeded historically in the same single-record path (assuming flag 0), so this is lower-ranked as a r35-specific explanation. Grade: HYPOTHESIS, low-to-medium.
4. **Faulty/limited DSP handling (e.g. limiter implemented only on specific output path or disabled in this DSP firmware).** Consistent with null audio result; no DSP code or capture is available to verify. Grade: UNKNOWN.
5. **The r35 write did not reach the wire at all.** Static path contradicts this: `0800a1a0` copies to RAM and calls `080098ec`; the TX helper `080098ec` is reached. Without a USART2 wire capture one cannot exclude electrical/pin issues, but a total transport failure would also be expected to affect r17/r31. Grade: low-ranked UNKNOWN (wire verification absent).

A decisive follow-up would need existing-artifact peer evidence (DSP firmware/EEPROM docs or a wire capture already stored elsewhere) or controlled bench capture; those are outside the static-only scope of this task.

---

## 7. Exact key citations

| Claim | Address / file citation | Grade |
|---|---|---|
| `FUN_08009e64` TX DR write | `verified-run/evidence/listing.tsv:L12287–L12289`; `report/evidence/decompiled/08009e64.c` | VERIFIED_STATIC |
| USART2 TX helper calls it | `listing.tsv:L11904–L11910` (`08009a4c`/`08009a54`) | VERIFIED_STATIC |
| App parser entry/vector | `listing.tsv:L12061–L12123` (`0x08009c30`); app vector word 54 = `0x08009c31` from `flash_64k.bin` offset `0x50d8` | VERIFIED_STATIC |
| Boot parser | `report/evidence/decompiled/08002b58.c`; `listing.tsv:L3632–L3689` (`08002b58`); boot vector word 54 = `0x08002b59` | VERIFIED_STATIC |
| App frame sync/17-byte completion | `listing.tsv:L12085` (`cmp r0,#0x11`), `L12117` (`cmp r2,#0x7f`), `L12123` | VERIFIED_STATIC |
| payload[14..16] stores/effects | `listing.tsv:L12087–L12113`; `report/evidence/decompiled/08009c30.c` | VERIFIED_STATIC |
| A2/09/52 reads `0x20000802`, zero length | `listing.tsv:L10143–L10147` (`08008604`); `0x08008048` `mov.w r9,#0` | VERIFIED_STATIC |
| A2/09/03 returns 14 raw bytes + G0[0] | `listing.tsv:L10115–L10129` (`080085cc`–`080085e6`) | VERIFIED_STATIC |
| Startup handshake / ready flag | `listing.tsv:L10880` (`08008f0c` `ldrb r0,[r6]`), `L10832` clear, `L10892–L10893` apply+bulk | VERIFIED_STATIC |
| Bulk 360-record sequence | `listing.tsv:L10464–L10507` (`080089e0`); thunk `L7673` (`08006bc0`); preset caller `L8416` | VERIFIED_STATIC |
| A1 group4 copy/bounds/ACK | `listing.tsv:L12551–L12869` (`0800a1a0`), specifically `L12734–L12736` bounds, `L12789–L12802` copy+r36, `L12807–L12831` multi, `L12832–L12869` single, `L12754` ACK | VERIFIED_STATIC |
| Mode apply TBB/PB9 | `listing.tsv:L12478–L12531` (`0800a0c0`), TBB `L12496`, mode2 `L12501`, mode4 `L12505`, default `L12509`; literals `0x0800a160=0x40010c00` | VERIFIED_STATIC |
| EXTI mode>2 flag | `report/evidence/decompiled/080063f8.c`; `listing.tsv:L6935–L6939` (`08006408`–`08006410`) | VERIFIED_STATIC |
| Main-loop pending resend/counter | `listing.tsv:L15578–L15603` (`0800c2d0`–`0800c304`) | VERIFIED_STATIC |
| Existing DCP680 limiter constraint context | `limiter-coupled-constraints-investigation.md` §0/§2 | Context / HYPOTHESIS boundary |

**Bottom line:** Track C finds no MCU-side per-record DSP ACK/reject/error and no mode-specific or record-specific forwarding path for r34/r35. The only special mode is `0x02` (PB9 high in mode apply); mode `0x04` is default BRR. Startup bulk and live writes share `FUN_080098ec`; they differ only in gate `0x200001C1`, group-9/G1[6] bracketing, record count and timing. Any explanation of the r35 null result must therefore lie in peer/DSP semantics or peer-side mode state, not in an MCU routing branch.
