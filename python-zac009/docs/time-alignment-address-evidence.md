# ZAC-009 time-alignment address evidence (static synthesis)

Strictly static/offline evidence index; no hardware access and no runtime
confirmation. Offsets are relative to the live Bank04 base `0x20000DA6` with
block stride `0x128` unless stated. All numbers are cited through the shared
citation CSV and the Track B evidence document.

## Bank04 block geometry and alias-aware accesses

- Block 0 `r31+2..3` (`+0xFA`) live effective address `0x20000EA0`:
  saved at `0x0800AB7A` (read) and `0x0800AB88`/`0x0800AC2E` (writes);
  UART1 direct-set/readback at `0x0800AC86`, `0x0800ADAC` [B-046] [B-048]
  [B-051] [B-054] [B-056].
- Alias-aware fixed-displacement scan over all 10 blocks (`base + b*0x128 +
  offset`) finds eight refs to `+0xFA`: five block0 plus block4 read/write at
  `+0x59A` (`0x0800B04A` read at `0x20001340`, `0x0800B342` write) and block5
  write at `+0x6C2` (`0x0800B346` write at `0x20001468`) [B-063] [B-207]
  [B-212] [B-213].
- `r31[4:6]` (`+0xFC..+0xFE`) has zero fixed-displacement memory refs across
  all 10 blocks; whole-block copies are raw [B-064] [B-243]–[B-260].
- `r32..r35` (`+0x100..+0x11F`) likewise have no fixed-displacement MCU
  consumers [B-066] [B-067] [B-068] [B-069].

## Base literals and persistence paths

- Bank04 live base literals resolving to `0x20000DA6`: `0x08008450` (A2),
  `0x080099FC` (USART2 serializer), `0x0800A5F4` (A1), plus UART1 literals
  `0x0800AC38`, `0x0800ADF4`, `0x0800B190`, `0x0800B5B0`, and persistence
  literals `0x080077FC`, `0x080079C4` [B-001] [B-002] [B-003] [B-044]
  [B-045] [B-201] [B-203] [B-204] [B-222] [B-223].
- `FUN_080073F8` whole-block persistence copies 0x128-byte blocks (slot stride
  `0x1120`, slot EEPROM base `0x9A0` + slot*0x1120 + block*0x128) without
  field transforms [B-224]–[B-233] [B-103] [B-272].
- Bank04 dirty semantics: `0x20 << block` (bits 5..14) from
  `0x0800A416`/`0x0800A41A`/`0x0800A456`/`0x0800A45A`; UART1 blocks 4/5 OR
  `0x600` [B-262] [B-263] [B-264] [B-220] [B-221].
- Bank03 live base `0x20000806` and group3 path bound `0x5` records `0x23`;
  Bank03 dirty uses `1 << block`; group3 serializer path is no-op [B-134]
  [B-140] [B-142] [B-270] [B-271].

## Absence evidence

- Raw byte-level whole-image search of `flash_64k.bin` finds 0 occurrences for
  delay/phase/distance/compressor/limiter/threshold/attack/release/ratio/time
  and 0 for `cm|ms|db` [B-079] [B-080].
- Label semantics of `r34`/`r35` are not admitted; peer DSP meaning and
  physical units remain UNKNOWN/PENDING ITEMS.
