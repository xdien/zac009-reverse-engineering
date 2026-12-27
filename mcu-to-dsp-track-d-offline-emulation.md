# Track D — Offline Unicorn verification of A1 group 04 forwarding (r17 / r31 / r35)

Status: **OFFLINE_EMULATED (limited)** (Unicorn 2.1.4 / Python 3.14.9 scratch venv). No hardware, no UART injection, no repo or firmware modification. All code and output are under `trackd/`.

The emulation runs the real ingress parser, XOR checker, dispatcher, A1 handler and serializer; it deliberately stubs the USB ACK builder (`0x0800982C`), EEPROM page write (`0x08006B48`), preset probe (`0x08007C34` → 1), and USART2 status register (TC preloaded). Therefore **ACK bytes, housekeeping/EEPROM, main-loop scheduling, DSP responses and physical wiring are not emulated**. Execution ordering statements about ACK/DSP remain VERIFIED_STATIC, not OFFLINE_EMULATED.

## 1. Verdict

Emulation was feasible. Feeding complete 64-byte USB HID reports containing one A1 long frame for **r17 (0x11)**, **r31 (0x1F)** and **r35 (0x23)** through the real firmware ingress/handler/serializer (with the stubs listed below) produced:

- identical execution-path coverage (63 unique basic blocks in `0x08009000..0x0800B200`),
- identical call counts and call order,
- one 24-byte `5A 5A 5A EE ...` USART2 frame per write,
- exact preservation of all 8 payload bytes in the outgoing frame and in Bank04 RAM.

The exact TEST-014/015 block-2 r35 payloads were also emulated: `C8 00 38 00 F4 01 00 01` → `... 02 23 5B AA`; `A4 01 38 00 F4 01 00 01` → `... 02 23 36 AA`, with RAM write at `0x2000110E` via PC `0x0800A408`.

There is **no record-specific branch for 0x23** on the live A1 group-04 single-record path. r31 and r35 take the same path as r17; the only record-sensitive decisions are the guards `record <= 0x24` (`0x0800A36E`) and `record != 0x24` (`0x0800A412`). r35 passes both; r36 (`0x24`) would be skipped by the second guard (VERIFIED_STATIC).

## 2. Provenance / environment

| Item | Value |
|---|---|
| Firmware | `verified-run/input/flash_64k.bin`, SHA-256 `97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386` |
| Initial RAM | `verified-run/evidence/app_init_ram.bin` (0x5000 bytes), SHA-256 `1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642` |
| Emulator | Unicorn 2.1.4, ARM Thumb; Capstone 5.0.7 installed but not required by the harness |
| Python | 3.14.9, venv `trackd/venv` |

Memory layout in the emulator: flash at `0x08000000` (64 KiB), RAM at `0x20000000` (0x6000), peripheral page at `0x40004000` (0x1000), stack pointer `0x20005000`.

## 3. What was actually executed

For each case the harness does not call the handler directly. It:

1. builds a complete 64-byte HID report containing a valid A1 long frame
   (`77 77 77 EE A1 01 00 04 00 <record> 00 00 08 00 <8 payload bytes> XOR AA`, zero padded);
2. calls the real ingress byte parser `0x08007D78(byte, source=0)` 64 times;
3. verifies the parser set `frame_ready` at `0x20000162`;
4. runs the real foreground dispatcher `0x080097A4`, which runs the real XOR check `0x08005B2C`, stages the frame, and calls the real A1 handler `0x0800A1A0`;
5. the real handler copies the payload into Bank04 RAM and calls the real serializer `0x080098EC -> 0x08009A4C -> 0x08009E64`;
6. captures every halfword written to the USART2 DR address `0x40004404`.

The parser, XOR check, dispatcher, handler, serializer, 5A frame builder and TX delays are real firmware instructions. Delay loops `0x0800618A` (6000 iterations/byte) and `0x0800614E` also ran real code.

## 4. Representative A1 frames and simulated USART2 output

### r17 — record 0x11, block 0 (synthetic payload `1122334455667788`)

Input A1 frame (24 bytes):
```
77 77 77 ee a1 01 00 04 00 11 00 00 08 00 11 22 33 44 55 66 77 88 35 aa
```
Bank04 target `0x20000E2E` (block base `0x20000DA6 + 0x11*8`), written by handler instruction `0x0800A408`.
Output USART2 bytes (24):
```
5a 5a 5a ee 51 01 03 04 00 11 00 08 11 22 33 44 55 66 77 88 00 11 d7 aa
```

### r31 — record 0x1F, block 0 (payload `a1b2c3d4e5f60718`)

Input A1 frame:
```
77 77 77 ee a1 01 00 04 00 1f 00 00 08 00 a1 b2 c3 d4 e5 f6 07 18 bb aa
```
Bank04 target `0x20000E9E`.
Output USART2 bytes:
```
5a 5a 5a ee 51 01 03 04 00 1f 00 08 a1 b2 c3 d4 e5 f6 07 18 00 1f 57 aa
```

### r35 — record 0x23, block 0 (payload `0f1e2d3c4b5a6978`)

Input A1 frame:
```
77 77 77 ee a1 01 00 04 00 23 00 00 08 00 0f 1e 2d 3c 4b 5a 69 78 8f aa
```
Bank04 target `0x20000EBE`.
Output USART2 bytes:
```
5a 5a 5a ee 51 01 03 04 00 23 00 08 0f 1e 2d 3c 4b 5a 69 78 00 23 5f aa
```

### Block-2 r35 — exact TEST-014/015 payloads

- raw200 (`C8`): input frame `77 77 77 ee a1 01 00 04 02 23 00 00 08 00 c8 00 38 00 f4 01 00 01 89 aa` → USART2 `5a 5a 5a ee 51 01 03 04 02 23 00 08 c8 00 38 00 f4 01 00 01 02 23 5b aa`; Bank04 write at `0x2000110E`, PC `0x0800A408`.
- raw100 (`64`): input `77 77 77 ee a1 01 00 04 02 23 00 00 08 00 64 00 38 00 f4 01 00 01 25 aa` → USART2 `5a 5a 5a ee 51 01 03 04 02 23 00 08 64 00 38 00 f4 01 00 01 02 23 f7 aa`; Bank04 write at `0x2000110E`, PC `0x0800A408`.
- raw420 (`A4` baseline): input `77 77 77 ee a1 01 00 04 02 23 00 00 08 00 a4 01 38 00 f4 01 00 01 e4 aa` → USART2 `5a 5a 5a ee 51 01 03 04 02 23 00 08 a4 01 38 00 f4 01 00 01 02 23 36 aa`; Bank04 write at `0x2000110E`.

All three captured frames match the static 5A-frame formula (VERIFIED_STATIC):

```
5a 5a 5a ee 51 01 03 <group> <block> <record> <gate> <len=8> <8 data> <block> <record> <checksum> aa
checksum = 0x53 ^ group ^ gate ^ 8 ^ XOR(data)   (block and record cancel in the final checksum)
```

(gate = `RAM[0x200001C1]`; the serializer reads it at `0x0800994C` and again at `0x08009962`.)

### Path comparison

| Metric (base runs, byte10=0) | r17 | r31 | r35 |
|---|---:|---:|---:|
| Unique basic blocks `0x08009000..0x0800B200` | 63 | 63 | 63 |
| `usart2_5a_serializer` calls | 1 | 1 | 1 |
| `usart2_byte_tx` / DR writes | 24 / 24 | 24 / 24 | 24 / 24 |
| `delay_6000_after_tx_byte` calls | 24 | 24 | 24 |
| `usb_hid_response_builder` calls | 1 | 1 | 1 |
| Gate reads / gate writes | 2 / 0 | 2 / 0 | 2 / 0 |
| Bank04 write PC | `0x0800A408` | `0x0800A408` | `0x0800A408` |
| Frame-ready 0 -> 1 | yes | yes | yes |

Set differences: `r17 vs r31`, `r17 vs r35`, `r31 vs r35` are all **empty** (identical block sets and identical call counts).

Call chain observed (identical for all three):
```
0x08007D78 (x64) -> 0x080097A4 -> 0x08005B2C -> 0x0800A1A0 -> 0x0800A368
  -> 0x08007C34 (stub) -> 0x0800A3F4..0x0800A410 payload copy
  -> 0x080098EC -> 0x08009A4C (x24) -> 0x08009E64 (DR write) + 0x08009D1C (TC poll) + 0x0800618A (delay)
  -> 0x0800A470..0x0800A4A0 dirty-flag updates -> 0x0800982C (USB response builder, stub)
```

## 5. F flag at `0x200001C1`

OFFLINE_EMULATED facts:

- Serializer always **reads** `0x200001C1` twice per frame (`0x0800994C` before the header and `0x08009962` for the checksum) and emits it as byte index 10 of the 24-byte frame. It never branches on it.
- Single-record path (len=8, byte10=0): handler does **not** write the gate; value stays at initial 0. Captured frame carries `00`.
- Single-record path with byte10=1 (handler param_6==1): handler writes `0x200001C1=1` at `0x0800A4A6`, calls the serializer, then clears it at `0x0800A4B4`. All three records (`r17_flag1`, `r31_flag1`, `r35_flag1`) captured F flag byte `01` and checksum changed by XOR 0x01; path sets remained identical among records (64 blocks each).
- Pre-setting the gate to 1 before an r35 frame (`r35_gate1`, handler does not write gate) produced exactly the same bytes as `r35_flag1`: `... 23 01 08 ... 00 23 5e aa`. This confirms the gate is a serialized field, not a filter.
- Bulk path (len=16 >= 9, record 0x00): handler sets F flag=1 at `0x0800A424`, loops records 0..0x23 calling the serializer, then clears gate at `0x0800A442`. Captured 36 frames (864 bytes), every frame with F flag byte `01`; the final frame is record `0x23`:
```
5a 5a 5a ee 51 01 03 04 00 23 01 08 00 00 00 00 00 00 00 00 00 23 5e aa
```
  The first two bulk frames also confirm the 16-byte write split across r00/r01 in Bank04 (`... 00 00 01 08 00 11 22 33 44 55 66 77 ...`, then `... 00 01 01 08 88 99 aa bb cc dd ee ff ...`).

## 6. Side effects observed for r17/r31/r35

All three produced the same flag writes (difference only in record-dependent values):

| RAM | PC | r17 | r31 | r35 |
|---|---|---:|---:|---:|
| `0x20000200` | `0x0800A472` | 0 | 0 | 0 |
| `0x200001D8` | `0x0800A476` | 1 | 1 | 1 |
| `0x200001F4` | `0x0800A47C` | 0 | 0 | 0 |
| `0x20000238` (dirty mask) | `0x0800A486` | 0x0020 | 0x0020 | 0x0020 |
| `0x200001D9` | `0x0800A48C` | 1 | 1 | 1 |
| `0x200001F6` | `0x0800A492` | 0 | 0 | 0 |
| `0x200001E4` | `0x0800A498` | 4 | 4 | 4 |
| `0x200001E5` | `0x0800A49C` | 0 | 0 | 0 |
| `0x200001E6` | `0x0800A4A0` | 0x11 | 0x1F | 0x23 |

Also `0x200001D9` is cleared at `0x0800990C` inside the serializer before TX. The ACK/USB response builder call (`0x0800982C`) occurs **after** the serializer has written all 24 bytes and returned; the handler then sets reply type `0x51` and length 0 at `0x0800A3A2..0x0800A3AC`. No DSP/USART2 RX read occurs in this path; USART2 IRQ `0x08009C30` was not invoked. Real ACK bytes and USB timing were not emulated because `0x0800982C` is stubbed.

## 7. Stubbed registers, memory and functions

| Target | Stub / assumption | Reason |
|---|---|---|
| `0x0800982C` `usb_hid_response_builder` | patched in emulator memory to `bx lr` (hit logged) | USB PMA/EP2 TX hardware not modelled; ACK content out of scope |
| `0x08006B48` `eeprom_page_write` | patched in emulator memory to `bx lr` | I2C/EEPROM bit-bang on PB6/PB7 not modelled; not exercised on the chosen branch |
| `0x08007C34` `preset_slot_probe` | patched to `movs r0,#1; bx lr` (returns 1) | skips EEPROM preset-restore branch so the payload-forward path is reached deterministically |
| `0x40004400` USART2 SR | plain mapped halfword preloaded `0x40` (TC) | makes real `0x08009D1C` poll succeed immediately; no baud/BRR model |
| `0x40004404` USART2 DR | plain mapped memory; write hook records every halfword | no physical USART, no IRQ, no timing |
| `0x40004000..0x40004FFF` | mapped zeroed RAM | no peripheral side effects |
| `0x20000000..0x200050FF` | initialized from `app_init_ram.bin`; stack at `0x20005000` | no live device memory snapshot available |
| `0x2000022F` (current preset slot) | set to 0 | matches snapshot; triggers `0x08007C34` probe call |
| `0x200001C1` (F flag) | initial value parameter (0 or 1) | variant testing |
| Interrupts/DMA | not modelled | no USART2 IRQ/DMA; TX polling path only |

Not stubbed, actually executed: ingress parser `0x08007D78`, XOR checker `0x08005B2C`, dispatcher `0x080097A4`, handler `0x0800A1A0`, serializer `0x080098EC`, byte TX `0x08009A4C`, DR write `0x08009E64`, TC poll `0x08009D1C`, delay `0x0800618A`, delay `0x0800614E`.

## 8. Unsupported assumptions / limits

- `app_init_ram.bin` is treated as a realistic initial RAM image. It contains the pointer/table values used by the executed code, but it is a supplied snapshot, not a live dump.
- The EEPROM preset-restore branch at `0x0800A3BC..0x0800A3F0` is bypassed by the `0x08007C34 -> 1` stub and was not exercised. Static reading shows it would rejoin the same payload-copy block at `0x0800A3F4`.
- No DSP response, no USART2 RX/IRQ, no real baud timing, no USB host timing, no power/clock/GPIO model.
- Only block 0 and 64-byte USB reports were tested; byte10=0 and byte10=1 were tested; len=8 and len=16 were tested.
- Address byte 5 = 1, source = 0 in the parser. Other addresses/sources not tested.
- The outgoing bytes are what the firmware *would write* to the USART2 DR register. They are **not** physical wire-level evidence and do not prove the physical USART2 pins are connected to the DSP or that the DSP accepts r35.

## 9. Evidence classification

- **OFFLINE_EMULATED**: r17/r31/r35 outgoing 24-byte frames, identical block coverage/call counts, Bank04 RAM writes at `0x20000E2E/0x20000E9E/0x20000EBE`, dirty flag updates, F flag value propagation, byte10=1 gate pulse, bulk 36-frame resend including r35 with F flag=1.
- **VERIFIED_STATIC**: 5A frame layout/checksum, handler guards `record<=0x24` / `record!=0x24`, gate read sites `0x0800994C`/`0x08009962` and write sites `0x0800A424/0x0800A442` (bulk) and `0x0800A4A6/0x0800A4B4` (byte10=1).
- **INFERRED**: that `app_init_ram.bin` reflects live runtime state; that physical USART2 TX is wired to the DSP; that the blocking serializer delays the USB ACK by the real 24-byte transmission time.
- **UNKNOWN**: physical wire capture, DSP acceptance/r35 behavior, and whether TEST-014/015 negative results are caused by transport, timing or DSP-side handling.

## 10. Reproduce

```bash
cd /home/xdien/.hermes/cache/scratch/chip-word-gold/trackd
./venv/bin/python emulate_a1.py --out results.json   # writes results.json, prints summary
./venv/bin/python verify_results.py  # checks stored frames/checksums/bulk/path equality
```

Expected: `CHECKS: PASS`.

## 11. Files

- `emulate_a1.py` — isolated Unicorn harness (parser + dispatcher + handler + serializer).
- `verify_results.py` — assertions over captured bytes/RAM/path equality.
- `results.json` — full per-case traces, RAM writes, gate reads/writes, call counts, block coverage.
- `REPORT.md` — this report.
- `venv/` — scratch Python 3.14 venv with unicorn 2.1.4 and capstone 5.0.7.
