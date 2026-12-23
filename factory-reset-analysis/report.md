# ZAC-009 (MLPH-EV1.03) — USB HID factory reset & mode switch

Static analysis only. No USB frames were sent, no firmware or EEPROM was modified.
Firmware: `input/flash_64k.bin` (SHA-256 `97a5085c…6b4b2386`), listing `verified-run/evidence/listing.tsv` (SHA-256 `1deaab52…53a6819`).
Addresses below are image VAs.

## 0. TL;DR

- **Mode switch command:** `A1 09 02` with an 8-byte payload (write G0). To set factory mode `0x04` while keeping the current G0 status bytes:
  `77 77 77 EE A1 01 00 09 02 00 00 00 08 00 04 00 03 00 00 00 00 00 A4 AA`
- **Factory reset command:** `A1 09 60` with empty payload:
  `77 77 77 EE A1 01 00 09 60 00 00 00 00 00 C9 AA`
  It invalidates the EEPROM magic bytes (writes `0xFF` to 0x01–0x03), sends a `0x51` ACK, then triggers `NVIC_SystemReset`. On the next boot `app_restore_settings` writes factory defaults to EEPROM.
- **Recommended order:** try the mode switch first (small, reversible). Use factory reset only as a fallback: it also resets G1 master (66 → 60), the 0x40/0x54/0x80–0x11F/0x320–0x355 regions and the 7 preset slots in EEPROM.
- **Framing correction:** the real HID long-frame header is `77 77 77 EE`, not `55 55 55 EE`. `55 55 55 DD` is a separate short form handled by the USART/aux path (`0x0800AAA4`), not by the HID frame parser (`0x08007D78`). All captured HID frames in the backup/snapshot use `77 77 77 ee`.

Confidence: **high** for command IDs and byte layout (read directly in Thumb disassembly); **high** for factory default mode = 4; **medium** for the human meaning of modes 0–5 (firmware only exposes GPIO PB9 state and the value sent to the peer DSP).

## 1. Frame layout (as implemented)

HID: interrupt OUT EP `0x01`, IN EP `0x82`, 64-byte reports, **no Report ID**.

| Offset | Size | Meaning |
|---|---:|---|
| 0–3 | 4 | `77 77 77 EE` sync (`0x08007DCA–0x08007DF8`: exactly three `0x77` then `0xEE`) |
| 4 | 1 | Type: `A1` write/control, `A2` query, `51` write ACK, `53` reply, `52` validation error |
| 5 | 1 | Logical device address; must equal EEPROM `0x14` (currently `01`, read via `A2 09 15`) |
| 6 | 1 | Slot / index (0–6); `00` for global commands |
| 7 | 1 | Group (`09` = global settings) |
| 8 | 1 | Opcode (`02` = G0 write/read, `60` = factory reset/reset) |
| 9 | 1 | Selector/subindex (`00` for these commands) |
| 10–11 | 2 | Copied to reply; set `00 00` |
| 12–13 | 2 | Payload length, LE uint16 |
| 14…13+N | N | Payload |
| 14+N | 1 | XOR of bytes `[4, 14+N)` |
| 15+N | 1 | `AA` terminator |

A frame is rejected (type `0x52`, length 0) if XOR or the `AA` terminator fails (`0x080097A4`, checksum helper `0x08005B2C`). A frame with the wrong address is not queued at all (`0x08007E4C–0x08007E56`). Both commands below fit in one 64-byte report (zero-pad the rest). If a frame exceeds 64 bytes, split into 64-byte reports; the parser keeps state across reports.

## 2. Mode switch — `A1 09 02`

### 2.1 Command and payload

```
77 77 77 EE A1 01 00 09 02 00 00 00 08 00 <8 payload bytes> <xor> AA
```

Current G0 read (`A2 09 02`): `02 00 03 00 00 00 00 00` (byte 0 = mode = 2).

**Recommended payload to select factory mode 4** (only byte 0 changed):
`04 00 03 00 00 00 00 00`

Full frame (checksum `0xA4`, 24 bytes):
`77 77 77 EE A1 01 00 09 02 00 00 00 08 00 04 00 03 00 00 00 00 00 A4 AA`

Alternative canonical factory-shaped payload: `04 00 01 00 00 00 00 00` (checksum `0xA6`). Byte 2 is a runtime status byte (bit0 = boot default, bit1 = peer status `0x30`), not a stored factory constant; preserving the current `03` is the minimal change.

> Note: the handoff's suggested payload `XX 00 03 00 00 00 00 08` has byte 7 = `08`; the live snapshot and both backups read byte 7 = `00` (`02 00 03 00 00 00 00 00`). Use the bytes actually read back, length exactly 8.

### 2.2 Code behavior (`0x0800A57A–0x0800A634` in `FUN_0800A1A0`)

1. Saves old G0 bytes 0–1 to `0x20000169/0x2000016A`.
2. Copies exactly 8 payload bytes from `frame+14` to RAM G0 at `0x200019D8`.
3. Persists them with `FUN_08006B48(0x0390, 0x200019D8, 8)` (EEPROM 0x390–0x397 only; G1 at 0x398 and G2 at 0x3A0 are untouched).
4. Compares new G0+0/+1 with the saved old values. If either changed, calls `FUN_0800A0C0(new_mode)` immediately and updates the cached mode at `0x20000003`. If unchanged, it still sends `09/0/0` to the peer and then ACKs.
5. Sends ACK type `0x51`, length 0.

### 2.3 Mode values

`FUN_0800A0C0` switches on the mode byte (TBB, values 0–5; anything ≥6 falls to default):

| Mode | PB9 (GPIOB bit 9) | Evidence / notes |
|---|---|---|
| 0 | clear | `0x0800A0F6` |
| 1 | clear | `0x0800A0FC`; local key toggles 1↔3 |
| 2 | **set** | `0x0800A102`; only mode that asserts PB9; also forced in RAM when PB8 is high (not persisted) |
| 3 | clear | `0x0800A108`; local key toggles 1↔3 |
| 4 | clear | `0x0800A10E`; **factory default** written by `FUN_08006BC4` (`0x08006C3C`) |
| 5 | clear | `0x0800A114` |
| ≥6 | clear | default branch `0x0800A11A` |

Firmware constraints on reachability: panel +/- over USART1 clamps to 1..3 (`0x0800B636` decrement only if >1, `0x0800B6AA` increment only if <3); local key only toggles 1/3 (`0x08007090`). Modes 4 and 5 are reachable via direct USB/USART set (and 4 is the factory default). Mode 0, 4, 5 all behave the same on PB9 (clear); the MCU also sends the mode byte to the peer in the `09/0/0` record, so the peer may distinguish them. Firmware does not contain source names (BT/AUX/etc.) for modes; that is a peer/hardware interpretation.

`FUN_0800A0C0` mutes temporarily if `G1+6` (gate) is 1: sets gate=0, sends `09/0/1`, delays 50, changes PB9, delays 10, sends `09/0/0`, delays 50, restores gate, sends `09/0/1`, then queues a resend triple. Current `G1+6` = 1, so switching will briefly mute — expected, not a fault.

## 3. Factory reset — `A1 09 60`

### 3.1 Command

```
77 77 77 EE A1 01 00 09 60 00 00 00 00 00 C9 AA
```
(16 bytes, empty payload, checksum `0xC9`). No payload/confirmation field is read.

### 3.2 Code behavior

1. `FUN_0800A1A0` group 9, opcode 0x60 (`0x0800A52C` → `0x0800A9E2`).
2. Writes `0xFF` to EEPROM offsets `0x01`, `0x02`, `0x03` (`0x0800A9E2–0x0800AA00`) via `FUN_08006B48` — destroys the `BA BB BC` init markers.
3. Sends ACK `0x51` length 0 (`0x0800AA04–0x0800AA0E`).
4. Delays 50 (`0x0800AA12`) and calls `FUN_08007A58` = **system reset** (`SCB->AIRCR` at `0xE000ED0C`, value `0x05FA0004`, literal at `0x08007A70`).
5. Next boot: `app_main` `0x0800C1EC` calls `FUN_08008CC4` (`0x0800C1FE`), which calls `FUN_08006BC4` at `0x08008E78`.
6. `FUN_08006BC4` reads 0x01/0x02/0x03; none equals `0xBA/0xBB/0xBC`, so it takes the fallback branch (not the restore branch at `0x08006E04`) and writes factory defaults:
   - 7 × 16 bytes at `0x80 + n*0x10` (preset name/metadata area);
   - 7 preset slots (`n=0..6`) via `FUN_080073F8(2,n)`: factory blocks at `0x400 + n*0x1120 + 0x5A0…0x1128`;
   - G0/G1/G2 defaults at `0x0390` (24 bytes):
     - G0: mode `0x04`, +1 `0x00`, +2 is set to `0x01` at runtime after load (`0x08006E90`), +3 `0x00`, bytes 4–7 left 0;
     - G1: word0 `0x003C` (60), +2 `0x19` (25), +3 `0`, +4 `0`, +5 `0x32` (50), +6 `1` (gate), +7 `0`;
     - G2: `06 0C 0F 12 16 17 00 00`.
   - offsets `0x11–0x18`, `0x10`, `0x40/0x54` (2×20 B presets), `0x320`, `0x321–0x323`, `0x324`, `0x326`, `0x328`, `0x334`, `0x353`, `0x355` (50 B);
   - finally writes magic `BA`, `BB`, `BC` to `0x01–0x03`.

Because `0x08006BC4` runs on every boot, the fallback is also how a blank/first-boot EEPROM gets initialized.

### 3.3 What factory reset changes vs. current state

From the live snapshot:
- `G0`: `02 00 03 00 00 00 00 00` → mode 4 (`04 00 …`; status +2 becomes 1 until peer status updates it)
- `G1`: `42 00 19 00 00 32 01 00` (master 66) → `3C 00 19 00 00 32 01 00` (master 60)
- `G2`: unchanged (`06 0C 0F 12 16 17 00 00` already factory)
- Presets/name blocks/0x320–0x355 region: reset to factory defaults.

## 4. Safety mechanisms

| Mechanism | Implemented? | Evidence / consequence |
|---|---|---|
| Sync + exact header | Yes | 3×`0x77` + `0xEE` required (`0x08007DCA–0x08007DF8`) |
| XOR checksum | Yes | `0x08005B2C`, checked at `0x080097B4`; failure → type `0x52`, len 0 |
| `AA` terminator | Yes | checked at `0x080097C6`; failure → `0x52` |
| Device address filter | Yes | `frame[5] == EEPROM[0x14]` (`0x08007E4C–0x08007E56`); wrong address dropped silently |
| Type separation | Yes | Only `A1` reaches write handler (`0x08009802–0x0800981C`); `A2` goes to read/query dispatch (`0x0800802C`), so a query cannot trigger reset |
| Write acknowledgement | Yes | `0x51` length 0 before reset (`0x0800AA04`); mode write also `0x51` |
| Confirmation / second factor | No | Opcode `0x60` needs no payload, no magic value, no confirm opcode |
| Payload validation | No for reset; none for mode range | Mode byte is not range-checked; any value is accepted and persisted (values ≥6 clear PB9 on apply) |
| Payload length validation | Not for these arms | Handler copies fixed 8 bytes for `02`; `60` ignores payload. Send declared length matching the payload (8 or 0) |
| EEPROM write safety | Paged writes + I2C ACK | `0x08006B48` splits at 64-byte pages, `0x080067E0` checks I2C ACK; return ignored by callers → no retry and no error report to host |
| Delays | Yes | 10-unit delay between EEPROM pages (`0x0800C194`); 50-unit delay before reset (`0x0800614E`) |
| Mute during mode switch | Yes | `FUN_0800A0C0` gate handling if `G1+6 == 1`; restored in same call |
| Reset | Yes | AIRCR write `0x05FA0004` (`0x08007A58`) after ACK |

## 5. Risks and rollback

- **Mode switch (`A1 09 02`)** writes 8 bytes at `0x390` only and applies immediately. Rollback = write the original payload `02 00 03 00 00 00 00 00` with the same command. Backup already contains the original G0 bytes (`backup-20261222-203654/manifest.json`, `queries.global_02`).
- **Factory reset (`A1 09 60`)** is destructive and resets 7 preset slots plus presets/name blocks. The current backup covers globals `09/02,05,06,15,34,40` and slot-0 preset banks (`04/00..09`, `03/00..04`), but:
  - the existing `backup_live.py` bank reads encode the block index in the wrong field, so the 10 `bank_04` backups are the same block 4 repeated (see `h3-diagnosis/report.md` §5);
  - preset slots 1–6 (EEPROM `0x400 + n*0x1120`) were never read over USB.
  Therefore a full rollback after factory reset is **not** possible from the existing backup for slots 1–6; only globals, slot-0 blocks and factory defaults remain. Export/backup all 7 slots first if factory reset is ever considered.
- Power loss during EEPROM writes after reset could leave the invalid-marker state; next boot would re-run factory defaults (idempotent), but presets are already lost.

## 6. Test plan (run later, on the Gentoo host with the amp connected; NOT executed in this task)

Use dynamic hidraw discovery (match VID/PID `0483:5750` and serial `497521743638` or HID_UNIQ), do not hardcode `/dev/hidraw4`. Send 64-byte reports with no report ID. Wait for reply and validate header/checksum.

1. **Pre-check / backup**
   - Read `A2 09 04` (version `MLPH-EV1.03`), `A2 09 15` (address, expect 01), `A2 09 02` (G0), `A2 09 05` (G1), `A2 09 06` (G2), `A2 09 40`.
   - Confirm G0 still `02 00 03 00 00 00 00 00`. If different, record it for rollback.
   - Optional: correct slot-0 preset read (`A2 00 04 <block> 77` with byte 6 = slot, byte 8 = block) before any write.
2. **Mode switch to 4 (preferred)**
   - Send `77 77 77 EE A1 01 00 09 02 00 00 00 08 00 04 00 03 00 00 00 00 00 A4 AA`.
   - Expect `0x51` ACK (empty). Then read `A2 09 02`; expect payload byte 0 = `04` (`04 00 03 00 00 00 00 00` or with status byte 2 updated by peer).
   - Listen to all outputs (H1–H10) / verify symptom clears. Confirm no unexpected reboot.
3. **Rollback if mode switch causes problems**
   - Send `A1 09 02` with original payload `02 00 03 00 00 00 00 00`. Compute checksum dynamically (`xor` over frame bytes 4..21). Read back G0 to confirm `02`.
4. **Factory reset (only if step 2 does not restore all outputs and user accepts preset loss)**
   - Ensure full backup/export of all 7 preset slots and globals is stored.
   - Send `77 77 77 EE A1 01 00 09 60 00 00 00 00 00 C9 AA`.
   - Expect `0x51` ACK, then USB disconnect/re-enumerate (device reset). Wait ~2–3 s for boot.
   - Read `A2 09 04` (version), `A2 09 02` (expect `04 00 01 00 00 00 00 00` or `04 00 03 …` after peer status), `A2 09 05` (expect `3C 00 19 00 00 32 01 00`), `A2 09 06` (unchanged).
   - Test outputs. If still only H3, the issue is likely peer/PB9/wiring rather than stored mode; do not repeat resets blindly.
5. **Post-test**
   - Validate every response: sync `77 77 77 EE`, type `53`, address 01, XOR and `AA`.
   - Record frames/checksums and final G0/G1/G2.

## 7. Reproduction

```text
# static checks only (no hardware access)
python3 h3-diagnosis/validate.py
```

Key evidence files:
- `verified-run/evidence/listing.tsv` (instruction-level)
- `verified-run/evidence/decompiled/0800a1a0.c` (A1 dispatch: mode write + 0x60 reset branch)
- `verified-run/evidence/decompiled/0800a0c0.c` (mode → PB9)
- `verified-run/evidence/decompiled/08006bc4.c` (factory defaults)
- `verified-run/evidence/decompiled/08007a58.c` (system reset)
- `h3-diagnosis/hardware-snapshot.json` (current G0/G1/G2)
- `backup-20261222-203654/manifest.json` (backup)
