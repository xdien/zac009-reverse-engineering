# ZAC-009 Time Alignment — static synthesis (Track C)

## Static constraints and scope

Strictly static and offline analysis. No hardware, no USB/HID, no UART, no
EEPROM read/write, no firmware flashing, no GPIO, no preset modification, no
fuzzing, and no PXE assertions. Hardware validation is NOT EXECUTED and is
listed only in PENDING ITEMS. Source/pin names are provisional and unverified
unless explicitly proven; source-name guard applies.

Confidence vocabulary: `VERIFIED_STATIC`, `HYPOTHESIS`, `UNKNOWN`. Track A
findings are scoped to `DCP680_HOST_APP` and are schema-level evidence only;
they do not assert ZAC-009 MCU runtime semantics. PXE-DSP APP AV1.08 is absent
from the workspace: `PENDING/BLOCKED`, no PXE-DSP AV1.08 analysis is invented,
and Track B/synthesis does not wait on it. Bank 03 is not assumed to be Time
Alignment; its semantics are UNKNOWN. No field is labelled confirmed Time
Alignment; no runtime confirmation exists.

## Ranked hypotheses

### H1 — Bank04 r31+2..3 is the only proven MCU scalar field path

Rank: 1

Rationale: live Bank04 base `0x20000DA6` plus block stride `0x128` reaches
`+0xFA` (`0x20000EA0` in block 0); UART1 panel code reads it at `0x0800AB7A`
and writes it at `0x0800AB88`/`0x0800AC2E`/`0x0800AC86`, with clamp 0..600 and
display/direct-set arithmetic around `0x0800B04A`/`0x0800B342`; alias-aware
accounting gives eight fixed-displacement refs across all 10 live blocks
[B-063] and the sub-`0x128` panel conversion uses `0x0800B04E` display /10.
No fixed-displacement ref reaches `+0xFC..+0xFE` [B-064], and no raw flash
unit strings occur [B-079].

Falsifier: a second fixed-displacement MCU consumer of `r31[4:6]` or a field
formatter at `B+0xFC..B+0xFE`, or a proven physical-unit string in the image,
would refute the exclusivity portion; none is present [B-064] [B-079].

Confidence: HYPOTHESIS (instructions VERIFIED_STATIC; physical unit UNKNOWN)

### H2 — Bank04 r32..r35 are opaque peer-DSP payload bytes with no MCU consumer

Rank: 2

Rationale: the base literal at `0x08008450` resolves the live Bank04 region
`0x20000DA6` [B-001]; serializers copy 8-byte records, but alias-aware scans
over all 10 live blocks find no fixed-displacement memory ref to offsets
`+0x100..+0x107`, `+0x108..+0x10F`, `+0x110..+0x117`, or `+0x118..+0x11F`
[B-066] [B-067] [B-068] [B-069]. Whole-block template/persistence copies are
raw and imply no field transform [B-243]–[B-260] [B-224]–[B-233]. DCP680
similar offset evidence [A-R31-03] is `DCP680_HOST_APP` schema context only,
not a ZAC MCU label.

Falsifier: any fixed-displacement read, compare, clamp, table lookup, or
formatter using `B+0x100..B+0x11F` across the 10 live blocks; or a proven
branch that parses one of these byte positions as a delay/time value.

Confidence: HYPOTHESIS (field consumer absence VERIFIED_STATIC; meanings UNKNOWN)

### H3 — Bank03 mirrors a record/template path and is not Time Alignment

Rank: 3

Rationale: Bank03 live base `0x20000806` and group3 path bounds blocks/records
at `0x5`/`0x23`; G0 block compare gates a send path, the serializer path is a
no-op/empty return [B-012] [B-013] [B-014] [B-015], and USART2 emits no Bank03
group3 output [B-134] [B-140] [B-142]. Bank03 uses `1<<block` dirty masking at
`0x0800A29C`-adjacent paths [B-270] [B-271], distinct from Bank04
`0x20<<block` [B-262] [B-263]. Nothing in the static listing proves a Bank03
Time Alignment semantic.

Falsifier: static proof of a group3 consumer/formatter using Bank03 bytes, or
a proven USART2/A1 packet path emitting a field-aligned Bank03 delay value;
runtime-only questions remain in PENDING ITEMS.

Confidence: UNKNOWN

## Conflict register (Track A vs Track B)

- Track A (`DCP680_HOST_APP`) establishes host-app field offsets and resource
  strings around `DCP680.exe`; Track B (`ZAC-009` MCU) establishes live-RAM
  stores/copies and UART1/USART2 paths around `0x20000806`/`0x20000DA6`.
  Scope is disjoint: Track A similarity is schema-only and does not confirm a
  ZAC delay/time field [A-PIN-01] [A-R31-03] [B-001].
- Track B rework corrected the earlier false exhaustive "five" fixed-ref claim:
  alias-aware counting gives eight refs to `+0xFA` across live blocks
  [B-063]; it also corrected Bank04 dirty-mask to `0x20<<block`
  [B-262] [B-263]. No Track A file was edited; corrections are recorded in
  append-only ERRATA below and in the Track B evidence.
- Track A and Track B agree that DCP680 strings and MFC prompts are host-app
  only; raw ZAC flash has no delay/phase/distance/ms/db strings [A-STR-01]
  [B-079] [B-080].

## PENDING ITEMS

- Hardware validation not executed; operator approval required before any
  future static-protocol observation (see hardware validation plan).
- Physical unit and function of `r31+2..3` (`0x20000EA0` block 0) are UNKNOWN;
  no runtime confirmation of any Time Alignment field exists.
- Bank03 `block == G0[0]` semantic and Bank03 group3 send path are UNKNOWN;
  no hardware question is treated as an experiment here.
- Peer-DSP semantics of `r32..r35` (including offsets `+0x100..+0x11F`) are
  outside the ZAC MCU static boundary; UNKNOWN.
- PXE-DSP APP AV1.08 is absent: PENDING/BLOCKED; do not invent PXE-DSP AV1.08
  analysis and do not stall Track B/synthesis on it.

## ERRATA (append-only)

- Correction to earlier Track B prose (not rewriting old artifacts): the fixed
  `B+0xFA` count is eight alias-aware refs, not five [B-063]; block4/5 paths
  are `[B-206]`–`[B-213]`.
- Correction: Bank04 dirty mask is `0x20<<block` (bits 5..14), not `1<<block`
  [B-262] [B-263] [B-264]; Bank03 group3 remains `1<<block` [B-270] [B-144]
  [B-271]; UART1 blocks 4/5 OR `0x600` [B-220] [B-221].
- Correction: raw-byte whole-image search finds no delay/phase/distance/time
  or cm/ms/db strings [B-079] [B-080]; earlier printable-run>=4 scan was
  vacuous.
- Correction: `time-alignment-candidates.csv` is now a real CSV (was a
  Markdown table); CAND-07 Bank03 block stride is `0x120` [B-122] [B-123], not
  `0x128` [B-010] [B-011] (the Bank04 block stride).
- Further contradictions, if discovered, must be appended below this line by
  future workers; do not edit prior entries.

## Citation appendix

All synthesis citation ids appear below so the report is closure-complete.

### Citation index - Track A - DCP680_HOST_APP (schema-only host-app)
- PIN-EXE: [A-PIN-01]
- PIN-DISASM: [A-PIN-02]
- PIN-EXTRACT: [A-PIN-03] [A-PIN-04] [A-PIN-05] [A-PIN-06] [A-PIN-07] [A-PIN-08] [A-PIN-09] [A-PIN-10] [A-PIN-11] [A-PIN-12] [A-PIN-13] [A-PIN-14] [A-PIN-15]
- R31-ACCESS: [A-R31-01] [A-R31-02] [A-R31-03] [A-R31-04] [A-R31-05] [A-R31-06] [A-R31-03a] [A-R31-03b]
- R31-FORMAT: [A-R31-07] [A-R31-08] [A-R31-09] [A-R31-10] [A-R31-11] [A-R31-12] [A-R31-13] [A-R31-14] [A-R31-15]
- R31-CLAMP: [A-R31-16] [A-R31-17] [A-R31-18] [A-R31-19] [A-R31-20]
- R31-STEP: [A-R31-21] [A-R31-22] [A-R31-23] [A-R31-24] [A-R31-25] [A-R31-26] [A-R31-27] [A-R31-28] [A-R31-29] [A-R31-30] [A-R31-31] [A-R31-32] [A-R31-33] [A-R31-34] [A-R31-35]
- SAVE-CHAIN: [A-SAVE-01] [A-SAVE-02] [A-SAVE-03]
- PACKET: [A-PKT-01] [A-PKT-02] [A-PKT-03] [A-PKT-04] [A-PKT-05] [A-PKT-06] [A-PKT-07] [A-PKT-08] [A-PKT-09] [A-PKT-10] [A-PKT-11] [A-PKT-06a] [A-PKT-19] [A-PKT-23] [A-PKT-24] [A-PKT-25] [A-PKT-20] [A-PKT-21] [A-PKT-22]
- PACKET-FRAME: [A-PKT-12] [A-PKT-13] [A-PKT-14] [A-PKT-15] [A-PKT-16] [A-PKT-17] [A-PKT-18]
- T108-5620: [A-T108-M01] [A-T108-W01] [A-T108-S01]
- T108-5630: [A-T108-M02] [A-T108-W02] [A-T108-S02]
- T108-5700: [A-T108-M03] [A-T108-W03] [A-T108-S03]
- T108-9500: [A-T108-M04] [A-T108-W04] [A-T108-S07]
- T108-9510: [A-T108-M05] [A-T108-W05] [A-T108-S06]
- T108-9520: [A-T108-M06] [A-T108-W06] [A-T108-S04]
- T108-9530: [A-T108-M07] [A-T108-W07] [A-T108-S05]
- T108-WRITE: [A-T108-B01] [A-T108-B02] [A-T108-B03] [A-T108-B04] [A-T108-B05] [A-T108-B06] [A-T108-B07]
- NUMEDIT-MS: [A-NUM-01] [A-NUM-02] [A-NUM-03] [A-NUM-04] [A-NUM-05]
- NUMEDIT-DIST: [A-DIST-01] [A-DIST-02] [A-DIST-03] [A-DIST-04] [A-DIST-05] [A-DIST-06] [A-DIST-07]
- NUMEDIT-GEN: [A-EDIT-01] [A-EDIT-02] [A-EDIT-03] [A-EDIT-04] [A-EDIT-05]
- REPORT-DELAY: [A-HDR-01] [A-HDR-02] [A-HDR-03]
- DATA-CONST: [A-DAT-01] [A-DAT-02] [A-DAT-03] [A-DAT-04] [A-DAT-05] [A-DAT-06] [A-DAT-07] [A-DAT-08] [A-DAT-09] [A-DAT-21] [A-DAT-26] [A-DAT-27] [A-DAT-28]
- DATA-FMT: [A-DAT-10] [A-DAT-11] [A-DAT-12] [A-DAT-13] [A-DAT-14] [A-DAT-15] [A-DAT-16] [A-DAT-17] [A-DAT-18] [A-DAT-19] [A-DAT-20] [A-DAT-22] [A-DAT-23] [A-DAT-24] [A-DAT-25]
- STR-ABSENT: [A-STR-01] [A-STR-02] [A-STR-03] [A-STR-04] [A-STR-05]
- STR-HIT: [A-STR-06] [A-STR-07] [A-STR-08] [A-STR-09] [A-STR-10]
### Citation index - Track B - ZAC-009 static MCU closure
- PIN-LISTING: [B-PIN-01]
- PIN-FLASH: [B-PIN-02]
- PIN-GHIDRA-CSV: [B-PIN-03]
- PIN-DECOMP-SER: [B-PIN-04]
- PIN-DECOMP-A2: [B-PIN-05]
- PIN-DECOMP-A1: [B-PIN-06]
- PIN-DECOMP-UART1: [B-PIN-07]
- PIN-DECOMP-PUSH: [B-PIN-08]
- PIN-DECOMP-EEPROM: [B-PIN-09]
- PIN-DECOMP-MAIN: [B-PIN-10]
- PIN-EXPORT-B4: [B-PIN-11]
- PIN-EXPORT-B3: [B-PIN-12]
- PIN-PRESET-M4-B4: [B-PIN-13]
- B4-BASE-A2: [B-001]
- B4-BASE-SER: [B-002]
- B4-BASE-A1: [B-003]
- B3-BASE-A2: [B-004]
- B3-BASE-A1: [B-005]
- B3-TPL0: [B-006]
- B3-TPL1: [B-007]
- USART2-BASE: [B-008]
- B4-A2-FORMULA: [B-009]
- B4-A2-STRIDE: [B-010]
- B4-BLOCK-LEN: [B-011]
- SER-GATE-G1: [B-012]
- SER-GATE-G3: [B-013]
- SER-GATE-G3-RET: [B-014]
- SER-EARLY-RET: [B-015]
- SER-G4-BRANCH: [B-016]
- SER-G4-RAWBYTE: [B-017]
- SER-SEND-BYTE: [B-018]
- SER-8BYTE-LOOP: [B-019]
- SER-CHECKSUM-XOR: [B-020]
- SER-USART2-PARAM: [B-021]
- B4-TPL-R31: [B-022]
- B4-TPL-R32: [B-023]
- B4-TPL-R33: [B-024]
- B4-TPL-R34: [B-025]
- B4-TPL-R35: [B-026]
- B4-TPL-R36: [B-027]
- B4-EXPORT-R31-ALL: [B-028-0] [B-028-1] [B-028-2] [B-028-3] [B-028-4] [B-028-5] [B-028-6] [B-028-7] [B-028-8] [B-028-9]
- B4-EXPORT-R34-ALL: [B-029-0] [B-029-1] [B-029-2] [B-029-3] [B-029-4] [B-029-5] [B-029-6] [B-029-7] [B-029-8] [B-029-9]
- B4-EXPORT-R35-ALL: [B-030-0] [B-030-1] [B-030-2] [B-030-3] [B-030-4] [B-030-5] [B-030-6] [B-030-7] [B-030-8] [B-030-9]
- M4-B4-R31-ALL: [B-031-0] [B-031-1] [B-031-2] [B-031-3] [B-031-4] [B-031-5] [B-031-6] [B-031-7] [B-031-8] [B-031-9]
- M4-B4-R35-ALL: [B-032-0] [B-032-1] [B-032-2] [B-032-3] [B-032-4] [B-032-5] [B-032-6] [B-032-7] [B-032-8] [B-032-9]
- M4-B4-R32-B8: [B-033]
- B4-EXPORT-R33-ALL: [B-034-0] [B-034-1] [B-034-2] [B-034-3] [B-034-4] [B-034-5] [B-034-6] [B-034-7] [B-034-8] [B-034-9]
- B3-T0-R31: [B-035]
- B3-T1-R31: [B-036]
- B3-T0-R32: [B-037]
- B3-T0-R33: [B-038]
- B3-T0-R34: [B-039]
- B3-T0-R35: [B-040]
- B3-R00-R30-EQ-B4: [B-041-A] [B-041-B]
- B3-TPL0-VS-1: [B-042-A] [B-042-B]
- B3-EXPORT-ZERO: [B-043]
- UART1-B4-LIT1: [B-044]
- UART1-B4-LIT2: [B-045]
- UART1-R31-READ: [B-046]
- UART1-R31-CLAMP: [B-047]
- UART1-R31-WRITE: [B-048]
- UART1-DEC-ZERO: [B-049]
- UART1-R31-DEC: [B-050]
- UART1-R31-DECSTORE: [B-051]
- UART1-DIRECT-MUL5: [B-052]
- UART1-DIRECT-MUL10: [B-053]
- UART1-DIRECT-STORE: [B-054]
- UART1-DIV10: [B-055]
- UART1-READBACK: [B-056]
- UART1-DIVIDE: [B-057]
- UART1-SEND-REC: [B-058]
- UART1-SEND-CALL: [B-059]
- UART1-SET-REC: [B-060]
- UART1-SET-CALL: [B-061]
- UART1-0XFC-CHECKSUM: [B-062]
- SCAN-FA-MEM: [B-063]
- SCAN-FC-MEM: [B-064]
- SCAN-F8-F9-FB-FD-FE-FF: [B-065]
- SCAN-R32-FIELDS: [B-066]
- SCAN-R33-FIELDS: [B-067]
- SCAN-R34-FIELDS: [B-068]
- SCAN-R35-FIELDS: [B-069]
- MAIN-500-THRESH: [B-076]
- RESET-800-IMM: [B-078]
- SCAN-STRING-TIME: [B-079]
- SCAN-STRING-UNITS: [B-080]
- A1-SLOT-NORM: [B-081]
- A1-SLOT-ZERO: [B-082]
- A1-G4-BLOCK-BOUND: [B-083]
- A1-G4-REC-BOUND: [B-084]
- A1-G4-BASE: [B-085]
- A1-G4-BLOCK-ADD: [B-086]
- A1-G4-REC-ADD: [B-087]
- A1-G4-COPY-LOOP: [B-088]
- A1-G4-SKIP-R36: [B-089]
- A1-G4-SKIP-R36-JUMP: [B-090]
- A1-G4-N-LE-8: [B-091]
- A1-G4-N-LE-8-BRANCH: [B-092]
- A1-G4-PUSH-SINGLE: [B-093]
- A1-G4-PUSH-GATED: [B-094]
- A1-G4-BULK-CALL: [B-095]
- A1-G4-BULK-BOUND: [B-096]
- A1-G4-GATE-SET: [B-097]
- A1-G4-DIRTY-BULK: [B-098]
- A1-G4-DIRTY-SINGLE: [B-099]
- A1-DEFERRED-VAR: [B-100]
- MAIN-DEFER-TIMER: [B-101]
- MAIN-DEFER-PUSH: [B-102]
- A1-G4-EEPROM-BASE: [B-103]
- A1-G4-EEPROM-WRITE: [B-104]
- A2-G4-BLOCK-ADD-A: [B-105-1]
- A2-G4-BLOCK-ADD-B: [B-105-2]
- A2-G4-BLOCK-OFFSET: [B-105-3]
- A2-G4-READ-SELECTOR: [B-106]
- A2-G4-MIRROR-BASE: [B-107]
- A2-G4-MIRROR-ADDR: [B-108]
- A2-G4-MIRROR-WRITE: [B-109]
- A2-G4-PUSH-GATE: [B-110]
- A2-G4-PUSH-CALL: [B-111]
- A2-G4-PUSH-BOUND: [B-112]
- A2-G4-EEPROM-TO-LIVE: [B-113]
- A2-G4-SLOT-BASE: [B-114]
- A2-G4-TPL-REPLY: [B-115]
- A2-G4-TPL-LIVE: [B-116]
- PUSH-ROUTINE-CALL: [B-117]
- PUSH-ROUTINE-REC: [B-118]
- PUSH-ROUTINE-BLOCK: [B-119]
- PRESET-CALLS-PUSH: [B-120]
- B3-A2-BASE-LOAD: [B-121]
- B3-A2-STRIDE: [B-122]
- B3-A2-BLOCK-LEN: [B-123]
- B3-A2-READ-SEL: [B-124]
- B3-A2-READ-BRANCH: [B-125]
- B3-A2-READ-COPY: [B-126]
- B3-A2-TPL1-LOAD: [B-127]
- B3-A2-TPL1-COPY: [B-128]
- B3-A2-TPL0-COPY: [B-129]
- B3-A2-G0-CHECK: [B-130]
- B3-A2-GATE: [B-131]
- B3-A2-SEND-CALL: [B-132]
- B3-A2-SEND-BOUND: [B-133]
- B3-A1-BLOCK-BOUND: [B-134]
- B3-A1-REC-BOUND: [B-135]
- B3-A1-BASE: [B-136]
- B3-A1-BLOCK-ADD: [B-137]
- B3-A1-REC-ADD: [B-138]
- B3-A1-SKIP-R35: [B-139]
- B3-A1-G0-READ: [B-140]
- B3-A1-G0-CHECK: [B-141]
- B3-A1-SEND-CALL: [B-142]
- B3-A1-SEND-BOUND: [B-143]
- B3-A1-DIRTY-BIT: [B-144]
- B3-A1-DIRTY-OR: [B-145] [B-271]
- B3-A1-EEPROM-BASE: [B-146]
- B3-A1-EEPROM-WRITE: [B-147]
- B3-A2-EEPROM-WRITE: [B-148]
- SCAN-B3-REFS: [B-149]
- A2-G4-DISPATCH: [B-150]
- A2-G4-DISPATCH-BR: [B-151]
- A2-G3-DISPATCH: [B-152]
- A2-G3-DISPATCH-BR: [B-153]
- A1-G4-DISPATCH: [B-154]
- A1-G4-DISPATCH-BR: [B-155]
- A1-G3-DISPATCH: [B-156]
- A1-G3-DISPATCH-BR: [B-157]
- A2-SLOT-NORM: [B-158]
- A2-SLOT-ZERO: [B-159]
- A2-SLOT-STRIDE: [B-160]
- A2-SLOT-MUL: [B-161]
- A1-SLOT-STRIDE: [B-162]
- A1-SLOT-MUL: [B-163]
- B3-A1-BLOCK-LEN: [B-164]
- B3-A2-SLOT-STRIDE: [B-165]
- B3-A2-SLOT-MUL: [B-166]
- B3-A2-EEPROM-BASE: [B-167]
- UART1-B4-LIT-B0: [B-201]
- UART1-B4-LOAD-B0: [B-202]
- UART1-B4-LIT-B4: [B-203]
- UART1-B4-LIT-B45: [B-204]
- UART1-B4-LOAD-B4: [B-205]
- UART1-B4-DISPLAY-DIV: [B-206]
- UART1-B4-READ-B4: [B-207]
- UART1-B4-DISPLAY-DIV10: [B-208]
- UART1-B4-LOAD-B45: [B-209]
- UART1-B4-DIRECT-MUL5: [B-210]
- UART1-B4-DIRECT-MUL10: [B-211]
- UART1-B4-WRITE-B4: [B-212]
- UART1-B4-WRITE-B5: [B-213]
- UART1-B4-SEND-B4-GROUP: [B-214]
- UART1-B4-SEND-B4-REC: [B-215]
- UART1-B4-SEND-B4: [B-216]
- UART1-B4-SEND-B5-REC: [B-217]
- UART1-B4-SEND-B5-GROUP: [B-218]
- UART1-B4-SEND-B5: [B-219]
- UART1-B4-DIRTY-OR-B45: [B-220]
- UART1-B4-DIRTY-STORE-B45: [B-221]
- B4-BASE-EEPROM: [B-222]
- B4-BASE-EEPROM-READ: [B-223]
- EEPROM-WRITE-BASE: [B-224]
- EEPROM-WRITE-CALL: [B-225]
- EEPROM-READ-BASE: [B-226]
- EEPROM-READ-CALL: [B-227]
- B4-REVERSE-COPY-BASE: [B-228]
- B4-REVERSE-COPY-CALL: [B-229]
- EEPROM-SLOT-STRIDE: [B-230]
- EEPROM-BLOCK-STRIDE: [B-231]
- EEPROM-WHOLE-BLOCK-WRITE: [B-232]
- EEPROM-WHOLE-BLOCK-READ: [B-233]
- B4-BASE-A2-B1: [B-234]
- B4-BASE-A2-B2: [B-235]
- B4-BASE-A2-B3: [B-236]
- B4-BASE-A2-B4: [B-237]
- B4-BASE-A2-B5: [B-238]
- B4-BASE-A2-B6: [B-239]
- B4-BASE-A2-B7: [B-240]
- B4-BASE-A2-B8: [B-241]
- B4-BASE-A2-B9: [B-242]
- A2-B4-B1-BASE-LOAD: [B-243]
- A2-B4-B1-COPY-STORE: [B-244]
- A2-B4-B2-BASE-LOAD: [B-245]
- A2-B4-B2-COPY-STORE: [B-246]
- A2-B4-B3-BASE-LOAD: [B-247]
- A2-B4-B3-COPY-STORE: [B-248]
- A2-B4-B4-BASE-LOAD: [B-249]
- A2-B4-B4-COPY-STORE: [B-250]
- A2-B4-B5-BASE-LOAD: [B-251]
- A2-B4-B5-COPY-STORE: [B-252]
- A2-B4-B6-BASE-LOAD: [B-253]
- A2-B4-B6-COPY-STORE: [B-254]
- A2-B4-B7-BASE-LOAD: [B-255]
- A2-B4-B7-COPY-STORE: [B-256]
- A2-B4-B8-BASE-LOAD: [B-257]
- A2-B4-B8-COPY-STORE: [B-258]
- A2-B4-B9-BASE-LOAD: [B-259]
- A2-B4-B9-COPY-STORE: [B-260]
- A1-B4-DIRTY-SHIFT-BASE: [B-262]
- A1-B4-DIRTY-SHIFT: [B-263]
- A1-B4-DIRTY-OR-BULK: [B-264]
- A1-B4-DIRTY-OR-SINGLE: [B-265]
- UART1-B4-DIRTY-SHIFT-BASE: [B-266]
- UART1-B4-DIRTY-SHIFT: [B-267]
- UART1-B4-DIRTY-OR-B0: [B-268]
- UART1-B4-DIRTY-STORE-B0: [B-269]
- B3-A1-DIRTY-SHIFT-BASE: [B-270]
- A1-G4-EEPROM-LEN: [B-272]
- SCAN-IMM-500-OTHER: [B-273]
- SCAN-IMM-800-OTHER: [B-274]
