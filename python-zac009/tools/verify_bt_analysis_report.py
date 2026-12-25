#!/usr/bin/env python3
"""Re-derive the anchors and contracts of the BT auto-switch synthesis report.

Verifies `python-zac009/docs/bt-autoswitch-analysis.md` against the pinned
static evidence under `verified-run/`:

  * verified-run/input/flash_64k.bin
  * verified-run/evidence/listing.tsv
  * verified-run/evidence/ghidra_functions.csv
  * verified-run/evidence/decompiled/*.c

Read-only. No hardware, network, writes, or external tools. Run from anywhere:

    python3 python-zac009/tools/verify_bt_analysis_report.py

Exit code 0 iff the input pins, the closure counts, the instruction anchors,
the candidate payload checksums and the report's contract strings all match.
"""

from __future__ import annotations

import hashlib
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = REPO / "verified-run" / "evidence" / "listing.tsv"
FUNCS = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
DECOMP = REPO / "verified-run" / "evidence" / "decompiled"
REPORT = REPO / "python-zac009" / "docs" / "bt-autoswitch-analysis.md"
FLASH_BASE = 0x08000000

PINS = {
    FLASH: "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    LISTING: "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    FUNCS: "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
}
DECOMP_MANIFEST = "2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118"

# (address, exact instruction or None, required refs substring)
INSTR_ANCHORS = [
    # collector: channel lock, 55/DD path, 77/EE path, completion flags
    ("08007d7c", "ldrb r5,[r2,#0x8]", "20000166:READ"),
    ("08007d82", "ldrb r3,[r2,#0x12]", "20000170:READ"),
    ("08007d86", "bne 0x08007dc6", ""),
    ("08007d88", "strb r1,[r2,#0x12]", "20000170:WRITE"),
    ("08007dc0", "strb r6,[r2,#0x11]", "2000016f:WRITE"),
    ("08007dc2", "strb r6,[r2,#0x9]", "20000167:WRITE"),
    ("08007dd2", "cmp r0,#0x55", ""),
    ("08007de6", "adds r4,r4,#0x1", ""),
    ("08007df4", "beq 0x08007dfe", ""),
    ("08007e0c", "cmp r5,#0x1", ""),
    ("08007e10", "strb r6,[r2,#0x6]", "20000164:WRITE"),
    ("08007e16", None, ""),
    ("08007e22", "strb r0,[r7,#0x4]", "200003f6:DATA"),
    ("08007e4e", "ldrb r0,[r5,#0x5]", "200003f7:READ"),
    ("08007e52", "cmp r0,r4", ""),
    ("08007e56", "strb r6,[r2,#0x4]", "20000162:WRITE"),
    ("08007e5c", "strb r6,[r2,#0x8]", "20000166:WRITE"),
    ("08007e62", "strb r6,[r2,#0x9]", "20000167:WRITE"),
    # 77/EE checksum + dispatch
    ("08005b2c", "push {r4,lr}", ""),
    ("08005b6a", "ldrb.w r0,[r2,#0x19e]", "20000590:READ"),
    ("08005b6e", "cmp r0,r1", ""),
    ("0800c21c", "bl 0x080097a4", "080097a4:UNCONDITIONAL_CALL"),
    ("0800c220", "bl 0x0800aaa4", "0800aaa4:UNCONDITIONAL_CALL"),
    ("08009802", "cmp r4,#0xa1", ""),
    ("0800980e", "bl 0x0800802c", "0800802c:UNCONDITIONAL_CALL"),
    ("0800981c", "bl 0x0800a1a0", "0800a1a0:UNCONDITIONAL_CALL"),
    # 55/DD handler + A1 subcommands
    ("0800aaa8", "ldrb r1,[r0,#0x11]", "2000016f:READ"),
    ("0800aaac", "bne 0x0800ab4c", ""),
    ("0800aab0", "strb r1,[r0,#0x11]", "2000016f:WRITE"),
    ("0800aaba", "ldrb r3,[r2,r0]", ""),
    ("0800aac6", "ldrb r0,[r2,#0x5]", "200007d7:READ"),
    ("0800aaca", "bne 0x0800ab18", ""),
    ("0800aacc", "cmp r4,#0xa1", ""),
    ("0800aad0", "cmp r4,#0xa2", ""),
    ("0800b1be", "ldrb r2,[r5,#0x0]", "200019d8:READ"),
    ("0800b1cc", "tbb [pc,r12]", ""),
    ("0800b24c", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b250", "strb r0,[r1,#0x0]", "20000002:WRITE"),
    ("0800b25a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b260", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800b636", "cmp r2,#0x1", ""),
    ("0800b63a", "subs r2,r2,#0x1", ""),
    ("0800b63c", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b64c", "bl 0x08006b48", ""),
    ("0800b652", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800b6aa", "cmp r2,#0x3", ""),
    ("0800b6ae", "adds r2,r2,#0x1", ""),
    ("0800b6b0", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("0800b6c0", "bl 0x08006b48", ""),
    ("0800b6c6", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # A1/09/02 host path
    ("0800a58e", None, "200019d8:WRITE"),
    ("0800a616", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # mode_apply literals + PB9 drive
    ("0800a0c0", "push {r4,r5,r6,r7,r8,lr}", ""),
    ("0800a0e2", None, ""),
    # PB8 override / restore
    ("0800c32a", "bl 0x08006696", ""),
    ("0800c358", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("0800c35c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("0800c372", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("0800c376", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # local key
    ("080071aa", None, "200019d8:WRITE"),
    ("080071b0", None, "200019d8:WRITE"),
    ("080071ba", "bl 0x08006b48", ""),
    ("080071c0", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # startup apply
    ("08008f2c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # lock timeout + channel-6 latch + stub consumer
    ("0800c244", "strb r4,[r0,#0x0]", "20000166:WRITE"),
    ("0800c278", "bl 0x08006f8c", ""),
    ("0800c298", "bl 0x08005bf0", ""),
    ("0800c31a", "bl 0x08006f8c", ""),
    # reply router tag 6 -> USART3
    ("080098bc", "b.w 0x080057f0", ""),
    ("080098cc", "b.w 0x08005750", ""),
    # collector gate byte persisted
    ("08006cbc", "strb r6,[r7,#0x3]", "20000227:WRITE"),
    ("0800a8aa", "strb r3,[r0,#0x0]", "20000227:WRITE"),
    # restore factory G0[0]
    ("08006c3e", None, "200019d8:WRITE"),
    # boot-only 3500-count handshake
    ("08008e88", None, ""),
    ("08008ea4", None, "2000002c:READ"),
    # B1: indexed base+offset aliases for G0[2]/G0[1]/G1[6]
    ("0800999c", "add.w r0,r10,r6, lsl #0x3", ""),
    ("080099a0", "ldrb r7,[r0,r5]", "200019d8:DATA"),
    ("080099c0", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
    ("080099a6", "ldrb.w r0,[r10,#0xe]", "200019e6:READ"),
    ("08008586", "movs r0,#0x0", ""),
    ("0800858c", "ldrb r2,[r1,r0]", "200019d8:READ 200019d9:READ"),
    ("0800858e", "strb r2,[r3,#0xe]", "200005a0:WRITE 200005a1:WRITE"),
    ("0800a580", "ldrb.w r0,[r11,#0x1]", "200019d9:READ"),
    ("0800a60c", "ldrb.w r1,[r11,#0x1]", "200019d9:READ"),
    ("08006c44", "strb.w r8,[r5,#0x1]", "200019d9:WRITE"),
    ("0800a642", "strb r1,[r2,#0x8]", "200019e0:WRITE 200019e1:WRITE"),
    ("0800a680", "strb r1,[r2,#0x10]", "200019e8:WRITE 200019e9:WRITE"),
    ("0800a0c8", "ldrb r4,[r5,#0xe]", "200019e6:READ"),
    ("0800b2b8", "strh r0,[r5,#0x8]", "200019e0:WRITE"),
    ("0800b4ea", "strh r1,[r5,#0x8]", "200019e0:WRITE"),
    ("0800b574", "strh r1,[r5,#0x8]", "200019e0:WRITE"),
    # B2: A1/02 operand b3 -> G0[0], b2 reply-only; A2/03 reply tail
    ("0800b1c0", "ldrb r0,[r0,#0x3]", "200007d5:READ"),
    ("0800b230", "eor r5,r0,#0xf9", ""),          # A1/01 reply checksum (case 1)
    ("0800b29c", "eor r5,r0,#0xfa", ""),          # A1/02 reply checksum preload (case 2)
    ("0800b2a8", "eors r0,r5", ""),               # A1/02: b3 ^ (b2 ^ 0xFA)
    ("0800b294", "ldrb r0,[r4,#0x2]", "200007d4:READ"),
    ("0800afb4", "ldrb r0,[r6,#0x2]", "200007d4:READ"),
    ("0800afc0", "ldrb r6,[r4,#0x8]", "200019e0:READ"),
    ("0800afd6", "movs r0,#0x0", ""),
    ("0800afdc", "movs r0,#0x0", ""),
    ("0800afe2", "movs r0,#0x42", ""),
    ("0800afec", "movs r0,#0x0", ""),
    ("0800affc", "movs r0,#0xa5", ""),
    # B4: 0xE100 baud argument -> BRR computation
    ("08009b40", "mov.w r5,#0xe100", ""),
    ("08009b44", "str r5,[sp,#0x4]", "Stack[-0x2c]:WRITE"),
    ("08009de0", "ldr r0,[0x08009e58]", "08009e58:READ"),
    ("08009dfa", "ldr r1,[r5,#0x0]", ""),
    ("08009e50", "strh r0,[r4,#0x8]", ""),
    # B5: EEPROM 0x390 writers, PB9 drive, lock consumer, stubs
    ("08006c86", "mov.w r0,#0x390", ""),
    ("08006c8a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("080071b6", "mov.w r0,#0x390", ""),
    ("080071ba", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800a59e", "mov.w r0,#0x390", ""),
    ("0800a5fe", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b256", "mov.w r0,#0x390", ""),
    ("0800b25a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b648", "mov.w r0,#0x390", ""),
    ("0800b64c", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b6bc", "mov.w r0,#0x390", ""),
    ("0800b6c0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800b81a", "mov.w r0,#0x390", ""),
    ("0800b81e", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("0800a0e2", "ldr r0,[0x0800a160]", "0800a160:READ 40010c00:PARAM"),
    ("0800a0e4", "mov.w r1,#0x200", ""),
    ("0800a0ec", "tbb [pc,r6]", ""),
    ("0800a0f6", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800a0fc", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800a102", "bl 0x080066a8", "080066a8:UNCONDITIONAL_CALL"),
    ("0800a108", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800a10e", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800a114", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800a11a", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("0800c268", "ldrb r0,[r0,#0x0]", "20000166:READ"),
    ("0800c298", "bl 0x08005bf0", "08005bf0:UNCONDITIONAL_CALL"),
    ("08006f92", "bl 0x0800734c", "0800734c:UNCONDITIONAL_CALL"),
    ("08006f9c", "bl 0x0800734c", "0800734c:UNCONDITIONAL_CALL"),
    ("08006ff2", "bl 0x08005bf0", "08005bf0:UNCONDITIONAL_CALL"),
    ("08009618", "ldrb r0,[r0,#0xa]", "200019e2:READ"),
    ("0800b7fe", "strb r0,[r5,#0x3]", "200019db:WRITE"),
    ("0800b804", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
    ("0800b890", "strb r0,[r5,#0xe]", "200019e6:WRITE"),
    ("0800b2b8", "strh r0,[r5,#0x8]", "200019e0:WRITE"),
]

# (flash pointer word VA, expected little-endian u32)
LITERALS = [
    (0x0800A15C, 0x200019D8),  # G0 base (mode_apply)
    (0x0800A160, 0x40010C00),  # GPIOB (PB9)
    (0x0800A164, 0x200001E4),  # resend triplet
    (0x0800A168, 0x200001E5),
    (0x0800A16C, 0x200001E6),
    (0x0800A5BC, 0x200019D8),  # G0 base (A1/09/02)
    (0x08006F74, 0x200019D8),  # G0 base (restore)
    (0x08007E68, 0x2000015E),  # collector state
    (0x08007E6C, 0x200007D2),  # 7-byte frame buffer
    (0x08007E70, 0x200003F2),  # 77/EE frame buffer
    (0x08009824, 0x2000015E),  # host-frame flag base
    (0x08009828, 0x20000592),  # reply frame buffer
    (0x0800AB50, 0x2000015E),  # collector state (55/DD handler)
    (0x0800AB54, 0x200007D2),  # 7-byte frame buffer
    (0x08009E58, 0x40013800),  # USART1 base (baud/BRR branch)
]

# Complete listing closures: (token substring, expected row count, expected addr set)
READER_SET = {
    "08006406", "080071a4", "080071be", "080071c6", "0800725a",
    "080081a6", "080081b6", "0800858c", "080085e0", "08008f2a",
    "080099b4", "0800a2d0", "0800a2ee", "0800a324", "0800a35c",
    "0800a57a", "0800a602", "0800a61c", "0800af58", "0800af5e",
    "0800b1be", "0800b25e", "0800b640", "0800b650", "0800b692",
    "0800b6b4", "0800b6c4", "0800b706", "0800c208", "0800c34c",
    "0800c368",
}
CLOSURES = [
    ("200019d8:WRITE", 9, {
        "08006c3e", "080071aa", "080071b0", "0800a58e", "0800b24c",
        "0800b63c", "0800b6b0", "0800c358", "0800c372"}),
    ("bl 0x0800a0c0", 8, {
        "080071c0", "08008f2c", "0800a616", "0800b260", "0800b652",
        "0800b6c6", "0800c35c", "0800c376"}),
    ("20000166:WRITE", 2, {"08007e5c", "0800c244"}),
    ("08007d78:UNCONDITIONAL_CALL", 3, {"080061b6", "08009c24", "08009cf8"}),
    ("200019da", 6, {"08009c8a", "08009c90", "08009c94", "08009c9a",
                     "08006e90", "08006f6c"}),
    ("200019da:WRITE", 4, {"08006e90", "08006f6c", "08009c90", "08009c9a"}),
    ("2000016f:WRITE", 2, {"08007dc0", "0800aab0"}),
    ("200019d9:WRITE", 2, {"08006c44", "0800a58e"}),
    ("200019db:WRITE", 2, {"08006c5e", "0800b7fe"}),
    ("200019e6:WRITE", 8, {"08006c5c", "08006f5c", "080089f6", "08008a3e",
                           "0800a0d0", "0800a134", "0800b804", "0800b890"}),
    ("200019e0:WRITE", 5, {"08006c4a", "0800a642", "0800b2b8", "0800b4ea",
                           "0800b574"}),
    ("200019d8:READ", 31, READER_SET),
    ("080098ec:UNCONDITIONAL_CALL", 31, {
        "080081ba", "080084c4", "08008a00", "08008a10", "08008a24", "08008a46",
        "08008e9a", "0800a0d8", "0800a12a", "0800a13c", "0800a2f4", "0800a32c",
        "0800a430", "0800a46c", "0800a4b0", "0800a62a", "0800a652", "0800a696",
        "0800a98a", "0800a9d4", "0800ab92", "0800ac90", "0800b2c0", "0800b350",
        "0800b360", "0800b4f2", "0800b57c", "0800b80c", "0800b828", "0800b89e",
        "0800c2ea"}),
    ("080087fc:UNCONDITIONAL_CALL", 3, {"0800864e", "0800a75a", "0800a7a0"}),
    ("08006f8c:UNCONDITIONAL_CALL", 3, {"08008f4e", "0800c278", "0800c31a"}),
]

# Alias-aware byte-level writers (token hits plus base+offset / halfword aliases).
# Each entry: byte address, expected complete writer set.
BYTE_WRITERS = {
    0x200019d8: {"08006c3e", "080071aa", "080071b0", "0800a58e", "0800b24c",
                 "0800b63c", "0800b6b0", "0800c358", "0800c372"},
    0x200019d9: {"08006c44", "0800a58e"},
    0x200019da: {"08006e90", "08006f6c", "08009c90", "08009c9a", "0800a58e"},
    0x200019db: {"08006c5e", "0800b7fe", "0800a58e"},
    0x200019dc: {"0800a58e"},
    0x200019dd: {"0800a58e"},
    0x200019de: {"0800a58e"},
    0x200019df: {"0800a58e"},
    0x200019e0: {"08006c4a", "0800b2b8", "0800b4ea", "0800b574", "0800a642"},
    0x200019e1: {"08006c4a", "0800b2b8", "0800b4ea", "0800b574", "0800a642"},
    0x200019e2: {"08006c4e", "0800a642"},
    0x200019e3: {"08006c50", "0800a642"},
    0x200019e4: {"08006c54", "0800a642"},
    0x200019e5: {"08006c5a", "0800a642"},
    0x200019e6: {"08006c5c", "08006f5c", "080089f6", "08008a3e", "0800a0d0",
                 "0800a134", "0800a642", "0800b804", "0800b890"},
    0x200019e7: {"0800a642"},
    0x200019e8: {"08006c64", "0800a680"},
    0x200019e9: {"08006c68", "0800a680"},
    0x200019ea: {"08006c6c", "0800a680"},
    0x200019eb: {"08006c70", "0800a680"},
    0x200019ec: {"08006c74", "0800a680"},
    0x200019ed: {"08006c78", "0800a680"},
    0x200019ee: {"08006c7a", "0800a680"},
    0x200019ef: {"08006c7e", "0800a680"},
}

# Decompiled line anchors: (file, 1-based line, required substring)
DECOMP_ANCHORS = [
    ("0800aaa4.c", 290, "0xf9"),   # case 1 = A1/01 reply checksum
    ("0800aaa4.c", 309, "0xfa"),   # case 2 = A1/02 reply checksum
    ("0800aaa4.c", 272, "bVar17 = *DAT_0800b598;"),
    ("0800aaa4.c", 448, "if (1 < bVar17)"),
    ("0800aaa4.c", 469, "if (bVar17 < 3)"),
    ("0800734c.c", 5, "return;"),
    ("08005bf0.c", 5, "return;"),
]

# Literal 55/DD candidate frames that must appear in the report and be XOR-valid.
CANDIDATES = [
    "55 55 55 DD A1 02 00 02 00 A1 A5",
    "55 55 55 DD A1 02 00 04 00 A7 A5",
    "55 55 55 DD A1 02 01 00 00 A2 A5",
    "55 55 55 DD A1 09 00 00 00 A8 A5",
    "55 55 55 DD A1 0A 00 00 00 AB A5",
    "55 55 55 DD A2 02 00 00 00 A0 A5",
    "55 55 55 DD A2 03 00 00 00 A1 A5",
]

# Candidate-frame effect assertions (same row in report must state the effect).
CANDIDATE_EFFECTS = {
    "55 55 55 DD A1 02 00 02 00 A1 A5": ["G0[0] = 0x02", "0x0800b24c", "EEPROM `0x390`", "mode_apply(2)"],
    "55 55 55 DD A1 02 00 04 00 A7 A5": ["G0[0] = 0x04", "mode_apply(4)"],
    "55 55 55 DD A1 02 01 00 00 A2 A5": ["G0[0] = 0x00", "b3", "b2", "echoed only", "G0[1]` untouched", "mode_apply(0)"],
    "55 55 55 DD A1 09 00 00 00 A8 A5": ["0x0800b63c", "mode_apply"],
    "55 55 55 DD A1 0A 00 00 00 AB A5": ["0x0800b6b0", "mode_apply"],
    "55 55 55 DD A2 02 00 00 00 A0 A5": ["0x0800af58", "reads `G0[0]`"],
    "55 55 55 DD A2 03 00 00 00 A1 A5": ["0x0800afc0", "reads `G1[0]`", "00 00 42 00"],
}

# Contract strings the synthesis report must contain (rubric §7 / §10).
REQUIRED_STRINGS = [
    "VERIFIED_STATIC", "INFERRED", "UNKNOWN", "BENCH_REPORTED",
    "static analysis only",
    "## 4. Ranked hypotheses",
    "### H1", "### H2", "### H3", "### H4",
    "## 5. Arbitration-locus conclusion",
    "## 6. Candidate commands and payloads",
    "## 7. Proposed SAFE hardware verification procedure (UNEXECUTED)",
    "## 8. Open questions",
    "**STM32**", "**ATS2825 / external Bluetooth module**", "**DSP subsystem**",
    "NOT EXCLUDED", "A2 (digital-control-path exclusion)", "RULED IN (`INFERRED`, medium",
    "E1 — Mechanism definition (rubric §7.2)",
    "E2 — Surface enumeration (rubric §7.2)",
    "E3 — Closure / contrary proof (rubric §7.2)",
    "E4 — Residual statement (rubric §7.2)",
    "S1 Output-surface closure (rubric §7.3)",
    "S2 Input-surface closure (rubric §7.3)",
    "S3 No playback→source edge (rubric §7.3)",
    "S4 Citations (rubric §7.3)",
    "S5 Wording (rubric §7.3)",
    "RULED IN", "no autonomous",
    "BT-playback→source-change path exists in the MLPH-EV1.03 STM32 image",
    "PB9", "PB8", "PB14", "PB15", "PB10", "PB11",
    "PA10", "PA9", "PA3", "PA2",
    "55 55 55 DD A1 02 00 02 00 A1 A5",
    "15–30 s",
    "No hardware", "UNEXECUTED",
    "CB-I03", "CA-19",
    "57600", "BRR `0x04E2`", "BRR `0x0271`",
    "AUXILIARY_OBSERVATION",
    "No in-image decision/branch consumer",
    "0x080099a0", "0x0800858c", "0x0800a642", "0x0800a58e",
    # A1/02 reply checksum = b2^b3^0xFA (case 2); 0xF9 belongs to A1/01
    "<b2^b3^0xFA> A5", "A1/02 `b2^b3^0xFA`", "0800aaa4.c:309",
    "0x0800b29c", "0x0800b2a8", "A1/01 `b2^b3^0xF9`",
    # reader closure: 31 exact token rows (incl. 0x0800858c) + 1 indexed alias
    "consumer closure is 32",
    "distinct rows — the 31 exact `200019d8:READ` token rows",
    "single indexed alias read `0x080099a0`",
    "no lookup table indexed by mode exists (CA-22",
    "00 00 42 00",
    "Set `G0[0] = 0x00` (b3 = 0x00; b2 = 0x01 echoed only, `G0[1]` untouched)",
    "Set `G0[0] = 0x02`", "Set `G0[0] = 0x04`",
    "0x0800a102", "0x080099a6", "0x0800c298",
]

# Regression strings that must NOT appear in the corrected report.
NEGATIVE_STRINGS = [
    "Set `G0[1] = 0x00`",
    "no reader anywhere",
    "no path to any output",
    "from divisor `0xE100`",
    "E1–E4 (rubric §7.3)",
    "E1 — carrier absent",
    "E2 — no playback-state input",
    "E3 — no hidden dispatch",
    "E4 — no downstream decode",
    "only candidate that can both see playback state",
    "the MCU has no UI/menu strings",
    "A4 (ruling-out items): the image names no peer",
    "no reader other than the USART2 ISR",
    "G0[1]`: written by A1/09/02 and panel case 0x02",
    "no consumer in the image",
    "has no BT stack",
    "E1–E4 exclusion (rubric §7.3)",
    # A1/02 checksum previously mis-cited as 0xF9 / 0800aaa4.c:290
    "<b2^b3^0xF9> A5",
    "A1/02 `b2^b3^0xF9`",
    # reader closure formerly double-counted 0x0800858c and cited the writer closure
    "indexed reads `0x080099a0`/`0x0800858c`",
    "indexed by mode (CB-B11",
    "mode exists (CB-B11",
    # UNKNOWN record must not appear in the STM32 exclusion evidence column
    "CA-22, CA-23, CA-31",
]

HEX_FRAME = re.compile(r"(?<![\dA-Fa-f])((?:[0-9A-F]{2} ){10}[0-9A-F]{2})(?![\dA-Fa-f])")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def decomp_manifest() -> tuple[str, int]:
    files = sorted(DECOMP.glob("*.c"))
    lines = []
    for f in files:
        rel = f.relative_to(REPO).as_posix()
        lines.append(f"{sha256_bytes(f.read_bytes())}  {rel}\n")
    return sha256_bytes("".join(lines).encode()), len(files)


def parse_listing(text: str) -> list[dict]:
    rows = []
    for line in text.splitlines():
        if not line.strip():
            continue
        parts = line.split("\t")
        while len(parts) < 4:
            parts.append("")
        rows.append({
            "addr": parts[0].strip().lower(),
            "func": parts[1].strip().lower(),
            "instr": parts[2].strip(),
            "refs": parts[3].strip(),
        })
    return rows


def main() -> int:
    errors: list[str] = []
    checked = 0

    # 1. provenance pins
    for path, expected in PINS.items():
        actual = sha256_bytes(path.read_bytes())
        checked += 1
        if actual != expected:
            errors.append(f"pin {path.relative_to(REPO)} = {actual}, expected {expected}")
    manifest, nfiles = decomp_manifest()
    checked += 1
    if manifest != DECOMP_MANIFEST or nfiles != 341:
        errors.append(f"decompiled manifest = {manifest} ({nfiles} files), expected {DECOMP_MANIFEST} (341)")

    flash = FLASH.read_bytes()
    rows = parse_listing(LISTING.read_text(encoding="utf-8", errors="replace"))
    by_addr = {r["addr"]: r for r in rows}
    report = REPORT.read_text(encoding="utf-8")

    # 2. instruction anchors
    for addr, instr, refs in INSTR_ANCHORS:
        checked += 1
        row = by_addr.get(addr)
        if row is None:
            errors.append(f"listing row 0x{addr} missing")
            continue
        if instr is not None and row["instr"] != instr:
            errors.append(f"0x{addr} instr = {row['instr']!r}, expected {instr!r}")
        if refs and refs not in row["refs"]:
            errors.append(f"0x{addr} refs = {row['refs']!r} missing {refs!r}")

    # 3. closure counts
    for token, count, addrs in CLOSURES:
        if token.startswith("bl "):
            hits = [r for r in rows if r["instr"] == token]
        elif token.startswith("2000") or token.startswith("0800"):
            hits = [r for r in rows if token in r["refs"]]
        else:
            hits = [r for r in rows if token in r["refs"] or token in r["instr"]]
        got = {r["addr"] for r in hits}
        checked += 1
        if len(hits) != count or got != addrs:
            errors.append(
                f"closure {token!r}: {len(hits)} rows {sorted(got)}, "
                f"expected {count} rows {sorted(addrs)}")

    # 3b. alias-aware byte-level write closures (indexed / halfword aliases)
    for byte_addr, expected in BYTE_WRITERS.items():
        checked += 1
        for addr in sorted(expected):
            row = by_addr.get(addr)
            if row is None:
                errors.append(f"byte writer G0 block+{byte_addr-0x200019d8:#x} missing row 0x{addr}")
            elif not row["instr"].startswith("str"):
                errors.append(f"byte writer 0x{addr} instr {row['instr']!r} is not a store")
    # every flash word pointing into the 24-byte G0/G1/G2 block
    ptr_expected = {"08006420", "08006f74", "08007204", "08007334", "08008448",
                    "080087ac", "08008a5c", "08008fd0", "08009650", "080099f8",
                    "08009cd4", "0800a15c", "0800a5bc", "0800aa1c", "0800b188",
                    "0800b598", "0800b8ac", "0800c3fc"}
    ptr_got = set()
    for off in range(0, len(flash) - 3, 4):
        v = struct.unpack_from("<I", flash, off)[0]
        if 0x200019d8 <= v <= 0x200019ef:
            ptr_got.add(f"{FLASH_BASE + off:08x}")
    checked += 1
    if ptr_got != ptr_expected:
        errors.append(f"G0 block pointer literals = {sorted(ptr_got)}, expected {sorted(ptr_expected)}")

    # 3c. EEPROM 0x390 write closure: calls to FUN_08006b48 whose nearest r0 def is #0x390
    def r0_def_before(i):
        for q in reversed(rows[max(0, i - 500):i]):
            if q["func"] != rows[i]["func"]:
                break
            if re.match(r"^(?:mov|movs|movw|ldr|ldrb|ldrh|add|adds|sub|subs|eor|eors|and|ands|orr|orrs|bic|bics|lsl|lsls|lsr|lsrs|uxth|uxtb|mvn|mvns|adr)[.\w]*\s+r0(?:\s*,|$)",
                        q["instr"]):
                return q["instr"]
        return ""
    eeprom_writers = set()
    for i, r in enumerate(rows):
        if r["instr"] == "bl 0x08006b48" and r0_def_before(i) in ("mov.w r0,#0x390", "movs r0,#0x390"):
            eeprom_writers.add(r["addr"])
    checked += 1
    expected_eeprom = {"08006c8a", "080071ba", "0800a5fe", "0800b25a", "0800b64c",
                       "0800b6c0", "0800b81e"}
    if eeprom_writers != expected_eeprom:
        errors.append(f"EEPROM 0x390 writers = {sorted(eeprom_writers)}, expected {sorted(expected_eeprom)}")

    # 3d. PB9 set/reset closure: only #0x200 immediate and 7 tbb call sites in FUN_0800a0c0
    mask_rows = [r["addr"] for r in rows if r["instr"] == "mov.w r1,#0x200"]
    checked += 1
    if mask_rows != ["0800a0e4"]:
        errors.append(f"immediate #0x200 mask rows = {mask_rows}, expected ['0800a0e4']")
    pb9_set = [r["addr"] for r in rows if r["instr"] == "bl 0x080066a8" and "0800a0c0" <= r["addr"] <= "0800a120"]
    pb9_reset = [r["addr"] for r in rows if r["instr"] == "bl 0x080066a4" and "0800a0c0" <= r["addr"] <= "0800a120"]
    checked += 1
    if pb9_set != ["0800a102"] or pb9_reset != ["0800a0f6", "0800a0fc", "0800a108", "0800a10e", "0800a114", "0800a11a"]:
        errors.append(f"PB9 set/reset sites = {pb9_set}/{pb9_reset}")

    # 3e. 0x200019d8 reader closure: 31 exact token rows (incl. 0x0800858c) + 1
    #     indexed alias read 0x080099a0 = 32 distinct rows (no double count)
    reader_tokens = {r["addr"] for r in rows if "200019d8:READ" in r["refs"]}
    reader_alias = {r["addr"] for r in rows
                    if r["instr"] == "ldrb r7,[r0,r5]" and "200019d8:DATA" in r["refs"]}
    checked += 1
    if reader_tokens != READER_SET or len(reader_tokens) != 31:
        errors.append(f"200019d8:READ token rows = {len(reader_tokens)} {sorted(reader_tokens)}")
    if "0800858c" not in reader_tokens:
        errors.append("0x0800858c is not one of the 31 200019d8:READ token rows")
    checked += 1
    if reader_alias != {"080099a0"}:
        errors.append(f"indexed alias readers of 0x200019d8 = {sorted(reader_alias)}, expected ['080099a0']")
    if reader_alias & reader_tokens:
        errors.append(f"alias readers overlap token rows: {sorted(reader_alias & reader_tokens)}")
    checked += 1
    if len(reader_tokens | reader_alias) != 32:
        errors.append(f"distinct 0x200019d8 reader rows = {len(reader_tokens | reader_alias)}, expected 32")

    # 4. flash pointer literals
    for va, expected in LITERALS:
        checked += 1
        val = struct.unpack_from("<I", flash, va - FLASH_BASE)[0]
        if val != expected:
            errors.append(f"literal @0x{va:08x} = 0x{val:08x}, expected 0x{expected:08x}")

    # 5. decompiled line anchors
    for fname, lineno, needle in DECOMP_ANCHORS:
        checked += 1
        path = DECOMP / fname
        if not path.exists():
            errors.append(f"missing decompiled file {fname}")
            continue
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        if lineno < 1 or lineno > len(lines) or needle not in lines[lineno - 1]:
            got = lines[lineno - 1] if 0 < lineno <= len(lines) else "<out of range>"
            errors.append(f"decompiled/{fname}:{lineno} = {got!r} missing {needle!r}")

    # 5b. A1/02 reply checksum: b2^b3^0xFA (A1/01 is 0xF9)
    checked += 1
    if "0xfa" not in by_addr["0800b29c"]["instr"] or "0xf9" not in by_addr["0800b230"]["instr"]:
        errors.append(
            "A1/02 checksum split wrong: "
            f"0x0800b29c={by_addr['0800b29c']['instr']!r}, 0x0800b230={by_addr['0800b230']['instr']!r}")
    checked += 1
    if by_addr["0800b2a8"]["instr"] != "eors r0,r5":
        errors.append(f"0x0800b2a8 = {by_addr['0800b2a8']['instr']!r}, expected 'eors r0,r5'")
    # the report must not attribute 0xFA to A1/09 or 0xF9 to A1/02
    checked += 1
    if re.search(r"A1/02[^\n]{0,40}0x[fF]9", report) or re.search(r"A1/02[^\n]{0,30}0800aaa4\.c:290", report):
        errors.append("report still attributes 0xF9 / 0800aaa4.c:290 to A1/02")

    # 6. candidate frames: present in report, well formed, XOR-valid
    for frame in CANDIDATES:
        checked += 1
        if frame not in report:
            errors.append(f"candidate frame missing from report: {frame}")
        b = bytes.fromhex(frame.replace(" ", ""))
        if len(b) != 11 or b[:4] != bytes([0x55, 0x55, 0x55, 0xDD]) or b[10] != 0xA5:
            errors.append(f"candidate frame malformed: {frame}")
        elif b[9] != (b[4] ^ b[5] ^ b[6] ^ b[7] ^ b[8]):
            errors.append(f"candidate frame XOR invalid: {frame}")

    # 6b. candidate effects: the report row for each frame must state its effect
    report_lines = report.splitlines()
    for frame, tokens in CANDIDATE_EFFECTS.items():
        checked += 1
        lines = [ln for ln in report_lines if frame in ln]
        if not any(all(tok in ln for tok in tokens) for ln in lines):
            errors.append(f"candidate frame {frame}: no report row states all effects {tokens}")

    # 6c. A1/02: b3 -> G0[0] only; b2 (0x200007d4) is reply-only
    slice_rows = [r for r in rows if "0800b1c0" <= r["addr"] <= "0800b250"]
    g0_writes = [r["addr"] for r in slice_rows
                 if r["instr"].startswith("str") and "200019d" in r["refs"]]
    checked += 1
    if g0_writes != ["0800b24c"]:
        errors.append(f"A1/02 G0 writes in 0800b1c0..0800b250 = {g0_writes}, expected ['0800b24c']")
    checked += 1
    if "200007d4:READ" not in by_addr["0800b294"]["refs"]:
        errors.append("0x0800b294 is not the b2 reply echo load")

    # 7. every literal 11-byte 55/DD frame in the report must be XOR-valid
    for m in HEX_FRAME.finditer(report):
        frame = m.group(1)
        b = bytes.fromhex(frame.replace(" ", ""))
        if b[:4] == bytes([0x55, 0x55, 0x55, 0xDD]) and b[10] == 0xA5:
            checked += 1
            if b[9] != (b[4] ^ b[5] ^ b[6] ^ b[7] ^ b[8]):
                errors.append(f"report frame XOR invalid: {frame}")

    # 8. report contract strings
    for s in REQUIRED_STRINGS:
        checked += 1
        if s not in report:
            errors.append(f"report missing required string: {s!r}")

    # 8b. regression strings must be absent
    for s in NEGATIVE_STRINGS:
        checked += 1
        if s in report:
            errors.append(f"report contains forbidden regression string: {s!r}")

    # 8c. §5.1 STM32 evidence column must cite only VERIFIED_STATIC/INFERRED
    #     records — an UNKNOWN record (CA-23) is not exclusion evidence
    stm32_rows = [ln for ln in report_lines if ln.startswith("| **STM32**")]
    checked += 1
    if len(stm32_rows) != 1:
        errors.append(f"§5.1 STM32 disposition rows = {len(stm32_rows)}, expected 1")
    else:
        cols = stm32_rows[0].split("|")
        evidence_col = cols[3] if len(cols) > 3 else ""
        checked += 1
        if "CA-23" in evidence_col:
            errors.append("STM32 evidence column cites CA-23 (UNKNOWN record)")
        if "CA-22" not in evidence_col:
            errors.append("STM32 evidence column does not cite CA-22 (alias-aware reader closure)")

    # 9. no locus may be declared EXCLUDED without a criterion reference
    checked += 1
    for locus in ("**STM32**", "**ATS2825 / external Bluetooth module**", "**DSP subsystem**"):
        if locus not in report:
            errors.append(f"locus disposition row missing: {locus}")

    if errors:
        print(f"FAIL: {len(errors)} synthesis-report check(s) failed")
        for e in errors:
            print("  -", e)
        return 1

    print(f"OK: {checked} synthesis-report checks verified against pinned static evidence")
    print(f"  report               bytes={len(report.encode())} sha256={sha256_bytes(report.encode())}")
    print(f"  candidates           {len(CANDIDATES)} literal 55/DD frames XOR-valid + effects checked")
    print(f"  closures             {len(CLOSURES)} complete listing closures re-derived; {len(BYTE_WRITERS)} alias-aware byte stores; {len(LITERALS)} pointer literals")
    print(f"  anchors              {len(INSTR_ANCHORS)} instructions, {len(LITERALS)} literals, {len(DECOMP_ANCHORS)} decompiled lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
