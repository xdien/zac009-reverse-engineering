# ZAC-009 — code references: USB HID factory reset & mode switch

All addresses are image VAs. Decompiled files are under `verified-run/evidence/decompiled/`; instruction-level authority is `verified-run/evidence/listing.tsv`.

## 1. Function list

| Address | Name / role | Key evidence |
|---|---|---|
| `08007D78` | USB HID byte-stream frame parser | `08007DCA` compares `0x77`; `08007DD8` `0xEE`; `08007DF2` `0xDD` short form; `08007E4C–0x08007E56` address match against `*(uint8_t*)0x20000227`; `08007E34–0x08007E48` extracts checksum and `AA` |
| `08005B2C` | Frame XOR checksum helper | called from `080097B4` and response builder |
| `080097A4` | Foreground frame validator/dispatcher | `080097B4` checksum; `080097C6` `0xAA`; failure → `0x52` at `080097CA`; copies header; `08009802–0800981C` type split (`A1` → `0800A1A0`, `A2` → `0800802C`) |
| `0800982C` | Response builder / TX | writes `77 77 77 EE`, type, echoes fields, XOR, `AA`; sends via HID EP2 |
| `0800802C` | A2 query dispatch (group 03/04/09) | group 09 case 2 reads 8-byte G0 (`0800859?` region/case 2), case 0x11 reads 0x18 G0/G1/G2 bytes, case 0xCC session flag; no write path |
| `0800A1A0` | A1 write/control dispatch (groups 03/04/09) | group 09 opcode `0x02` writes G0 (`0800A57A–0800A634`); opcode `0x60` factory reset (`0800A52C`→`0800A9E2`); opcode `0x05` G1 (`0800A636`), `0x06` G2, `0x40` 0x355 table, `0x36` reset/preset apply path (`0800A936–0800A95A`) |
| `0800A0C0` | Mode apply / PB9 switch | TBB over mode 0–5; sets PB9 only for mode 2 (`0800A102`); clears for 0,1,3,4,5,≥6; gate handling via `G1+6` (`0x200019E6`); sends `09/0/0` and `09/0/1` with `080098EC` |
| `0800AAA4` | Auxiliary (USART/panel) command handler | short `55 55 55 DD` replies via `08009A70`; also writes 0x390 on USART mode paths (`0800B1B8–0800B260`, `0800B636–0800B652`, `0800B6AA–0800B6C6`); not the HID long-frame path |
| `0800C1EC` | `app_main` | `0800C1FE` calls `08008CC4` (init); main loop calls `080097A4` at `0800C21C` and `0800AAA4` at `0800C220` |
| `08008CC4` | App init + peer handshake | `08008E78` calls `08006BC4`; configures GPIO/USART/peer handshake; calls `0800907C` reset sequence if peer handshake fails after 5 tries |
| `08006BC4` | `app_restore_settings` (factory defaults / restore) | reads magic 0x01/02/03 (`08006BEE`, `08006C00`, `08006C12`); if none match → fallback writes defaults (`08006C1C–08006E04`: G0 mode 4 at `08006C3C`, G1 defaults, G2, preset areas, magic `BA/BB/BC` at `08006DE0` region); else restore branch at `08006E04` loads EEPROM |
| `08006A10` | EEPROM read wrapper | `08006A10` → `080069A0` I2C read transaction |
| `080069A0` | I2C EEPROM read transaction | bit-banged I2C, `A0` write + repeated START `A1` read |
| `08006B48` | EEPROM paged write | splits at 64-byte page boundaries; calls `080067E0`; 10-unit delay between pages via `0800C194`; return value ignored |
| `080067E0` | I2C EEPROM write transaction | bit-bang; checks ACK from each byte/page (returns 0 on failure, no retry loop) |
| `080073F8` | Preset block I/O / factory preset init | base `0x400 + slot*0x1120`; `param_1==2` writes 10 factory blocks (`080073F8` lines 194–215) for slot |
| `08007090` | Local key/pot handler | toggles G0+0 between 1 and 3 (`080071A4–080071BA`), writes 0x390 8 bytes, calls `0800A0C0` |
| `08007A58` | System reset | writes `SCB->AIRCR` `0xE000ED0C` with `0x05FA0004` (literal at `0x08007A70`), `DSB`, infinite loop |

## 2. USB HID handler chain

```
EP1 OUT IRQ (vector 36, 0x08005090)
  → 0x08007FFC → ISR 0x08009F00
  → CTR_RX table 0x20000084 (EP1 slot) → 0x08006198
  → copy 64 B from PMA 0x98 (0x08007BA0)
  → feed bytes to 0x08007D78 (source 0, call at 0x080061B6)
      • sync 77 77 77 EE (0x08007DCA–0x08007DF8)
      • length/checksum/AA extraction (0x08007E2A–0x08007E48)
      • address filter frame[5] == 0x20000227 (0x08007E4C–0x08007E56)
      → stages completed frame, sets 0x20000162 = 1
main loop 0x0800C1EC
  → 0x0800C21C calls 0x080097A4
      → 0x08005B2C XOR check (0x080097B4); 0xAA check (0x080097C6)
      → copy 7 header bytes to reply (0x080097DA–0x080097F8)
      → if frame[4] == A2: 0x0800980E → 0x0800802C (query)
      → if frame[4] == A1: 0x0800981C → 0x0800A1A0 (write/control)
          args: r0=frame[6] slot, r1=frame[7] group,
                r2=frame[8] opcode, r3=frame[9] selector,
                stack[0]=length (frame[12..13]), stack[1]=frame[10]
response: 0x0800982C → 0x0800A174 (PMA 0x118) → 0x08008BD0 EP2 TX
```

## 3. Factory reset chain (`A1 09 60`)

```
0x080097A4 (validated A1 frame)
  → 0x0800981C → 0x0800A1A0
      group 9 (r6=frame[8]): 0x0800A52C cmp r6,#0x60 → 0x0800A530 → 0x0800A9E2
        0x0800A9E2  r0=0xFF; [sp+0x3c]=0xFF
        0x0800A9EC  FUN_08006B48(0x01, sp+0x3c, 1)
        0x0800A9F2  FUN_08006B48(0x02, sp+0x3c, 1)
        0x0800A9F6  FUN_08006B48(0x03, sp+0x3c, 1)   ← destroy BA/BB/BC markers
        0x0800AA04  reply type 0x51, length 0
        0x0800AA0E  FUN_0800982C()                      ← ACK sent
        0x0800AA12  r0=0x32; b 0x0800AA9C
        0x0800AA9C  FUN_0800614E(50)                    ← delay
        0x0800AAA0  FUN_08007A58()                      ← SCB AIRCR 0x05FA0004 → reset

next boot:
0x0800C1EC app_main → 0x0800C1FE FUN_08008CC4
  → 0x08008E78 FUN_08006BC4
      reads 0x01 (0x08006BEE), 0x02 (0x08006C00), 0x03 (0x08006C12)
      none == BA/BB/BC → fallback
      0x08006C1C–0x08006C3A: 7×16 B at 0x80 + n*0x10
      0x08006C3C: G0+0 = 4; +1=0; +3=0
      0x08006C48–0x08006C5C: G1 word0=60, +2=25, +5=50, +6=1
      0x08006C62–0x08006C7E: G2 = 06 0C 0F 12 16 17 00 00
      0x08006C82–0x08006C8A: write 24 B to EEPROM 0x390
      0x08006C90–0x08006DC8: 0x11,0x12,0x13,0x14,0x16,0x17,0x18,0x10,
                              0x40/0x54, 0x320–0x328, 0x353, 0x334, 0x355
      0x08006D..: write magic 0xBA,0xBB,0xBC to 0x01–0x03
      0x08006E04+: read back 0x355, 7×0x80 blocks, presets, 0x390;
                    set G0+2=1 (0x08006E90); force G1+6=1 (0x08006F5C)
      loop 0..6 calls FUN_080073F8(2, n) → factory preset blocks 0x400+n*0x1120
```

## 4. Mode switch chain (`A1 09 02`, 8-byte payload)

```
0x080097A4 → 0x0800981C → 0x0800A1A0
  group 9: 0x0800A1E2..; opcode r6==2 → 0x0800A204 → 0x0800A57A
    0x0800A57A  save old G0[0] → 0x20000169
    0x0800A580  save old G0[1] → 0x2000016A
    0x0800A588–0x0800A598  copy 8 payload bytes (frame+14) → 0x200019D8 (G0)
    0x0800A59A–0x0800A5FE  FUN_08006B48(0x0390, 0x200019D8, 8)
    0x0800A602–0x0800A616  compare new G0[0]/[1] vs old;
                             if changed: FUN_0800A0C0(new_mode) at 0x0800A616
    0x0800A61A–0x0800A620  cache mode at 0x20000003 = G0[0]
    0x0800A624  (unchanged case) FUN_080098EC(9,0,0)
    0x0800A9B8  ACK type 0x51, length 0; FUN_0800982C()

mode apply 0x0800A0C0:
  G1+6 gate 0x200019E6; if 1: zero gate, send 09/0/1, delay 50
  TBB:
    mode 0 → 0x0800A0F6 clear PB9
    mode 1 → 0x0800A0FC clear PB9
    mode 2 → 0x0800A102 SET PB9 (FUN_080066A8, GPIOB 0x40010C00, mask 0x200)
    mode 3 → 0x0800A108 clear PB9
    mode 4 → 0x0800A10E clear PB9
    mode 5 → 0x0800A114 clear PB9
    other  → 0x0800A11A clear PB9
  delay 10; send 09/0/0; delay 50; restore gate; send 09/0/1; delay 50
  set resend triple 0x200001E4=9, 0x200001E5=0, 0x200001E6=1
```

## 5. EEPROM write/read chain

```
write:
  0x0800A1A0 (A1 handler) / 0x0800A0C0 callers
    → 0x08006B48(addr, src, len)
        compute offset&0x3F, page count; split into ≤64-byte page chunks
        → 0x080067E0(src, len, eeprom_addr)
            → 0x08006AA4 (bus check/init?), 0x08006A68 (START+0xA0),
              0x08006B08 (send byte, check ACK),
              send addr high/low, data bytes, 0x08006ADC (STOP),
              0x0800C194(10) delay between pages
            returns 1 on success, 0 on ACK failure (caller ignores)

read:
  0x08006A10(addr, dst, len) → 0x080069A0(dst, len, addr)
      → bit-banged I2C: START, 0xA0, addr hi/lo, repeated START, 0xA1, read bytes
```

## 6. Frame byte-to-argument mapping (from `0x080097DA–0x0800981C`)

- `frame[4]` = type (`A1`/`A2`), `frame[5]` = address
- `frame[6]` → `r0` (slot/index)
- `frame[7]` → `r1` (group)
- `frame[8]` → `r2` (opcode / block index)
- `frame[9]` → `r3` (selector/subindex)
- `frame[10]` → second stack arg (`param_6`)
- `frame[11]` = copied to reply, not used by these arms
- `frame[12..13]` LE → payload length (`stack[0]`)
- `frame[14..]` = payload

## 7. Relevant literal / global addresses

| Address | Meaning |
|---|---|
| `0x200019D8` | G0 base (8 bytes; EEPROM 0x0390) |
| `0x200019E0` | G1 base (8 bytes; EEPROM 0x0398) |
| `0x200019E8` | G2 base (8 bytes; EEPROM 0x03A0) |
| `0x200019E6` | G1+6 gate flag |
| `0x20000169` / `0x2000016A` | cached old G0+0 / G0+1 for change detection |
| `0x20000003` | cached current mode |
| `0x20000227` | expected logical address from EEPROM 0x14 (currently 1) |
| `0x20000400` | RX frame buffer base (payload at +0x0E, reply buffer at +0x1A0-ish) |
| `0x40010C00` | GPIOB base; PB9 mask `0x0200`; BSRR `+0x10`, BRR `+0x14` |
| `0xE000ED0C` | SCB AIRCR; reset value `0x05FA0004` (literal `0x08007A70`) |
| `0x08007A6C` | pointer to AIRCR-adjacent literal area used by `FUN_08007A58` |

## 8. Confidence notes

- `A1/09/60` and `A1/09/02` byte positions follow directly from `080097DA–0800981C` and branch comparisons in `0800A1A0` (high).
- Mode list 0–5 and PB9 mapping follow directly from the TBB in `0800A0C0` (high); semantic names of modes are not present in firmware (medium/low).
- The `55 55 55 EE` header in the task context is not what the HID parser accepts; captured HID traffic and `08007DCA` require `77 77 77 EE` (high). `55 55 55 DD` belongs to the separate auxiliary USART/short frame path at `0800AAA4`.
