#!/usr/bin/env python3
"""Track A (static-only) citation verifier for the ZAC-009 input-source analysis.

Re-derives every citation used by
`python-zac009/docs/input-source-track-a-evidence.md` directly from the
committed static evidence under `verified-run/`:

  * verified-run/evidence/listing.tsv          (instruction rows, addr/function/refs)
  * verified-run/input/flash_64k.bin           (literal pools, vector table, byte runs)
  * verified-run/evidence/decompiled/*.c       (Ghidra pseudo-C lines)
  * sha256 of the three primary inputs          (provenance pin)

Run from anywhere:  python3 python-zac009/tools/verify_track_a_citations.py
Options:
  --emit        rewrite python-zac009/docs/input-source-track-a-citations.csv
  --check-doc   also check that every cite id in the CSV is referenced by the doc
Exit code 0 iff every assertion matches.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EVID = REPO / "verified-run" / "evidence"
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = EVID / "listing.tsv"
DECOMP = EVID / "decompiled"
CSV_OUT = REPO / "python-zac009" / "docs" / "input-source-track-a-citations.csv"
DOC = REPO / "python-zac009" / "docs" / "input-source-track-a-evidence.md"
FLASH_BASE = 0x08000000

# (cite_id, claim_id, kind, a, b, c, d)
#   kind == "instr": a=addr  b=enclosing func  c=exact instruction  d=refs substring ("" = asserts refs empty)
#   kind == "lit":   a=flash addr  b=expected u32 hex  c=""  d=note
#   kind == "bytes": a=flash addr  b=length  c=expected hex  d=note
#   kind == "decomp":a=path under verified-run/evidence  b=line no  c=substring  d=note
#   kind == "sha":   a=path under verified-run  b=sha256  c=""  d=note
SPEC = [
    # ---------------- provenance ----------------
    ("P-01", "PROV", "sha", "evidence/listing.tsv", "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819", "", "listing.tsv pin"),
    ("P-02", "PROV", "sha", "input/flash_64k.bin", "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386", "", "flash_64k.bin pin"),
    ("P-03", "PROV", "sha", "evidence/ghidra_functions.csv", "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297", "", "ghidra_functions.csv pin"),

    # ---------------- startup / main-loop call chain ----------------
    ("C-001", "START", "instr", "080050f6", "080050f4", "bx r0", "0800c1ec:COMPUTED_CALL"),
    ("C-002", "START", "instr", "0800c1fe", "0800c1ec", "bl 0x08008cc4", "08008cc4:UNCONDITIONAL_CALL"),
    ("C-003", "START", "instr", "08008e78", "08008cc4", "bl 0x08006bc4", "08006bc4:UNCONDITIONAL_CALL"),
    ("C-004", "START", "instr", "0800c21c", "0800c1ec", "bl 0x080097a4", "080097a4:UNCONDITIONAL_CALL"),
    ("C-005", "START", "instr", "0800c220", "0800c1ec", "bl 0x0800aaa4", "0800aaa4:UNCONDITIONAL_CALL"),
    ("C-006", "START", "instr", "0800c27c", "0800c1ec", "bl 0x08007090", "08007090:UNCONDITIONAL_CALL"),

    # ---------------- restore/factory FUN_08006bc4 (0x08006bc4) ----------------
    ("R-01", "RESTORE", "instr", "08006bd2", "08006bc4", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ("R-02", "RESTORE", "instr", "08006bee", "08006bc4", "cmp r0,#0xba", ""),
    ("R-03", "RESTORE", "instr", "08006bf0", "08006bc4", "beq 0x08006cf0", "08006cf0:CONDITIONAL_JUMP"),
    ("R-04", "RESTORE", "instr", "08006bf8", "08006bc4", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ("R-05", "RESTORE", "instr", "08006c00", "08006bc4", "cmp r0,#0xbb", ""),
    ("R-06", "RESTORE", "instr", "08006c0a", "08006bc4", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ("R-07", "RESTORE", "instr", "08006c12", "08006bc4", "cmp r0,#0xbc", ""),
    ("R-08", "RESTORE", "instr", "08006c3c", "08006bc4", "movs r0,#0x4", ""),
    ("R-09", "RESTORE", "instr", "08006c3e", "08006bc4", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
    ("R-10", "RESTORE", "instr", "08006c44", "08006bc4", "strb.w r8,[r5,#0x1]", "200019d9:WRITE"),
    ("R-11", "RESTORE", "instr", "08006c48", "08006bc4", "movs r0,#0x3c", ""),
    ("R-12", "RESTORE", "instr", "08006c4a", "08006bc4", "strh r0,[r5,#0x8]", "200019e0:WRITE"),
    ("R-13", "RESTORE", "instr", "08006c4c", "08006bc4", "movs r4,#0x19", ""),
    ("R-14", "RESTORE", "instr", "08006c4e", "08006bc4", "strb r4,[r5,#0xa]", "200019e2:WRITE"),
    ("R-15", "RESTORE", "instr", "08006c50", "08006bc4", "strb.w r8,[r5,#0xb]", "200019e3:WRITE"),
    ("R-16", "RESTORE", "instr", "08006c54", "08006bc4", "strb.w r8,[r5,#0xc]", "200019e4:WRITE"),
    ("R-17", "RESTORE", "instr", "08006c58", "08006bc4", "movs r0,#0x32", ""),
    ("R-18", "RESTORE", "instr", "08006c5a", "08006bc4", "strb r0,[r5,#0xd]", "200019e5:WRITE"),
    ("R-19", "RESTORE", "instr", "08006c5c", "08006bc4", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
    ("R-20", "RESTORE", "instr", "08006c5e", "08006bc4", "strb.w r8,[r5,#0x3]", "200019db:WRITE"),
    ("R-21", "RESTORE", "instr", "08006c62", "08006bc4", "movs r0,#0x6", ""),
    ("R-22", "RESTORE", "instr", "08006c64", "08006bc4", "strb r0,[r5,#0x10]", "200019e8:WRITE"),
    ("R-23", "RESTORE", "instr", "08006c78", "08006bc4", "strb r0,[r5,#0x15]", "200019ed:WRITE"),
    ("R-24", "RESTORE", "instr", "08006c7e", "08006bc4", "strb.w r8,[r5,#0x17]", "200019ef:WRITE"),
    ("R-25", "RESTORE", "instr", "08006c82", "08006bc4", "movs r2,#0x18", ""),
    ("R-26", "RESTORE", "instr", "08006c84", "08006bc4", "ldr r1,[0x08006f74]", "200019d8:PARAM"),
    ("R-27", "RESTORE", "instr", "08006c86", "08006bc4", "mov.w r0,#0x390", ""),
    ("R-28", "RESTORE", "instr", "08006c8a", "08006bc4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("R-29", "RESTORE", "instr", "08006dcc", "08006bc4", "ldr r1,[0x08006f78]", "08006f78:READ"),
    ("R-30", "RESTORE", "instr", "08006dd0", "08006bc4", "adds r1,#0x40", "0800c55c:PARAM"),
    ("R-31", "RESTORE", "instr", "08006dd2", "08006bc4", "movw r0,#0x355", ""),
    ("R-32", "RESTORE", "instr", "08006dd6", "08006bc4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("R-33", "RESTORE", "instr", "08006dda", "08006bc4", "movs r0,#0xba", ""),
    ("R-34", "RESTORE", "instr", "08006de4", "08006bc4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("R-35", "RESTORE", "instr", "08006df6", "08006bc4", "movs r0,#0xbc", ""),
    ("R-36", "RESTORE", "instr", "08006e00", "08006bc4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("R-37", "RESTORE", "instr", "08006e0a", "08006bc4", "ldr r1,[0x08006f74]", "08006f74:READ"),
    ("R-38", "RESTORE", "instr", "08006e0c", "08006bc4", "movs r2,#0x32", ""),
    ("R-39", "RESTORE", "instr", "08006e0e", "08006bc4", "subs r1,#0x32", "200019a6:PARAM"),
    ("R-40", "RESTORE", "instr", "08006e10", "08006bc4", "movw r0,#0x355", ""),
    ("R-41", "RESTORE", "instr", "08006e14", "08006bc4", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ("R-42", "RESTORE", "instr", "08006e76", "08006bc4", "movs r2,#0x18", ""),
    ("R-43", "RESTORE", "instr", "08006e78", "08006bc4", "ldr r1,[0x08006f74]", "200019d8:PARAM"),
    ("R-44", "RESTORE", "instr", "08006e7a", "08006bc4", "mov.w r0,#0x390", ""),
    ("R-45", "RESTORE", "instr", "08006e7e", "08006bc4", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ("R-46", "RESTORE", "instr", "08006e86", "08006bc4", "ldr r0,[0x08006f7c]", "40010800:PARAM"),
    ("R-47", "RESTORE", "instr", "08006e88", "08006bc4", "bl 0x08006696", "08006696:UNCONDITIONAL_CALL"),
    ("R-48", "RESTORE", "instr", "08006e8e", "08006bc4", "beq 0x08006f6c", "08006f6c:CONDITIONAL_JUMP"),
    ("R-49", "RESTORE", "instr", "08006e90", "08006bc4", "strb r6,[r5,#0x2]", "200019da:WRITE"),
    ("R-50", "RESTORE", "instr", "08006f6c", "08006bc4", "strb r6,[r5,#0x2]", "200019da:WRITE"),
    ("R-51", "RESTORE", "instr", "08006f5c", "08006bc4", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
    ("D-R01", "RESTORE", "decomp", "decompiled/08006bc4.c", "53", "FUN_08006b48(0x390,DAT_08006f74,0x18);", "factory/restore EEPROM 0x390 24 B write"),
    ("D-R02", "RESTORE", "decomp", "decompiled/08006bc4.c", "92", "FUN_08006b48(0x355,DAT_08006f78 + 0x40,0x32);", "factory 50-byte blob template write"),
    ("D-R03", "RESTORE", "decomp", "decompiled/08006bc4.c", "101", "FUN_08006a10(0x355,DAT_08006f74 + -0x32,0x32);", "restore 50-byte blob read"),
    ("D-R04", "RESTORE", "decomp", "decompiled/08006bc4.c", "117", "FUN_08006a10(0x390,DAT_08006f74,0x18);", "restore 24-byte G0/G1/G2 read"),
    ("D-R05", "RESTORE", "decomp", "decompiled/08006bc4.c", "120", "puVar2[2] = 1;", "G0[2] bit0 = 1 (PA15 branch)"),
    ("D-R06", "RESTORE", "decomp", "decompiled/08006bc4.c", "146", "puVar2[0xe] = 1;", "G1[6] = 1 after restore"),

    # ---------------- USB command dispatcher FUN_080097a4 ----------------
    ("U-01", "USB-DISP", "instr", "080097aa", "080097a4", "ldrb r1,[r0,#0x4]", "20000162:READ"),
    ("U-02", "USB-DISP", "instr", "08009800", "080097a4", "ldrb r4,[r5,#0x4]", "200003f6:READ"),
    ("U-03", "USB-DISP", "instr", "08009804", "080097a4", "beq 0x08009816", "08009816:CONDITIONAL_JUMP"),
    ("U-04", "USB-DISP", "instr", "08009808", "080097a4", "bne 0x08009812", "08009812:CONDITIONAL_JUMP"),
    ("U-05", "USB-DISP", "instr", "0800980e", "080097a4", "bl 0x0800802c", "0800802c:UNCONDITIONAL_CALL"),
    ("U-06", "USB-DISP", "instr", "0800981c", "080097a4", "bl 0x0800a1a0", "0800a1a0:UNCONDITIONAL_CALL"),

    # ---------------- A1 handler FUN_0800a1a0 dispatch ----------------
    ("A1-01", "A1-DISP", "instr", "0800a1ae", "0800a1a0", "cmp r0,#0x6", ""),
    ("A1-02", "A1-DISP", "instr", "0800a1da", "0800a1a0", "cmp.w r12,#0x9", ""),
    ("A1-03", "A1-DISP", "instr", "0800a1de", "0800a1a0", "bne 0x0800a252", "0800a252:CONDITIONAL_JUMP"),
    ("A1-04", "A1-DISP", "instr", "0800a204", "0800a1a0", "cmp r6,#0x2", ""),
    ("A1-05", "A1-DISP", "instr", "0800a206", "0800a1a0", "bne 0x0800a2de", "0800a2de:CONDITIONAL_JUMP"),
    ("A1-06", "A1-DISP", "instr", "0800a208", "0800a1a0", "b 0x0800a57a", "0800a57a:UNCONDITIONAL_JUMP"),
    ("A1-07", "A1-DISP", "instr", "0800a4b8", "0800a1a0", "cmp r6,#0x5", ""),
    ("A1-08", "A1-DISP", "instr", "0800a4ba", "0800a1a0", "beq 0x0800a5a4", "0800a5a4:CONDITIONAL_JUMP"),
    ("A1-09", "A1-DISP", "instr", "0800a4bc", "0800a1a0", "cmp r6,#0x6", ""),
    ("A1-10", "A1-DISP", "instr", "0800a4be", "0800a1a0", "beq 0x0800a5a6", "0800a5a6:CONDITIONAL_JUMP"),
    ("A1-11", "A1-DISP", "instr", "0800a5a4", "0800a1a0", "b 0x0800a636", "0800a636:UNCONDITIONAL_JUMP"),
    ("A1-12", "A1-DISP", "instr", "0800a5a6", "0800a1a0", "b 0x0800a674", "0800a674:UNCONDITIONAL_JUMP"),
    ("A1-13", "A1-DISP", "instr", "0800a51a", "0800a1a0", "cmp r6,#0x40", ""),
    ("A1-14", "A1-DISP", "instr", "0800a51c", "0800a1a0", "beq 0x0800a5fc", "0800a5fc:CONDITIONAL_JUMP"),
    ("A1-15", "A1-DISP", "instr", "0800a5fc", "0800a1a0", "b 0x0800a95e", "0800a95e:UNCONDITIONAL_JUMP"),
    ("A1-16", "A1-DISP", "instr", "0800a506", "0800a1a0", "cmp r6,#0x36", ""),
    ("A1-17", "A1-DISP", "instr", "0800a50a", "0800a1a0", "b 0x0800a936", "0800a936:UNCONDITIONAL_JUMP"),
    ("A1-18", "A1-DISP", "instr", "0800a936", "0800a1a0", "ldr r0,[0x0800aa84]", "0800aa84:READ"),
    ("A1-19", "A1-DISP", "instr", "0800a93a", "0800a1a0", "str.w r9,[r0,#0x0]", "20000018:WRITE"),
    ("A1-20", "A1-DISP", "instr", "0800a95a", "0800a1a0", "bl 0x08007a58", "08007a58:UNCONDITIONAL_CALL"),

    # ---------------- A1 09/02 : G0 write ----------------
    ("A1G0-01", "A1-0902", "instr", "0800a57a", "0800a1a0", "ldrb.w r0,[r11,#0x0]", "200019d8:READ"),
    ("A1G0-02", "A1-0902", "instr", "0800a57e", "0800a1a0", "strb r0,[r7,#0xb]", "20000169:WRITE"),
    ("A1G0-03", "A1-0902", "instr", "0800a580", "0800a1a0", "ldrb.w r0,[r11,#0x1]", "200019d9:READ"),
    ("A1G0-04", "A1-0902", "instr", "0800a584", "0800a1a0", "strb r0,[r7,#0xc]", "2000016a:WRITE"),
    ("A1G0-05", "A1-0902", "instr", "0800a58e", "0800a1a0", "strb.w r1,[r11,r0,lsl #0x0]", "200019d8:WRITE"),
    ("A1G0-06", "A1-0902", "instr", "0800a596", "0800a1a0", "cmp r0,#0x8", ""),
    ("A1G0-07", "A1-0902", "instr", "0800a59a", "0800a1a0", "movs r2,#0x8", ""),
    ("A1G0-08", "A1-0902", "instr", "0800a59c", "0800a1a0", "ldr r1,[0x0800a5bc]", "200019d8:PARAM"),
    ("A1G0-09", "A1-0902", "instr", "0800a59e", "0800a1a0", "mov.w r0,#0x390", ""),
    ("A1G0-10", "A1-0902", "instr", "0800a5a2", "0800a1a0", "b 0x0800a5fe", "0800a5fe:UNCONDITIONAL_JUMP"),
    ("A1G0-11", "A1-0902", "instr", "0800a5fe", "0800a1a0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("A1G0-12", "A1-0902", "instr", "0800a602", "0800a1a0", "ldrb.w r0,[r11,#0x0]", "200019d8:READ"),
    ("A1G0-13", "A1-0902", "instr", "0800a60a", "0800a1a0", "bne 0x0800a616", "0800a616:CONDITIONAL_JUMP"),
    ("A1G0-14", "A1-0902", "instr", "0800a614", "0800a1a0", "beq 0x0800a624", "0800a624:CONDITIONAL_JUMP"),
    ("A1G0-15", "A1-0902", "instr", "0800a616", "0800a1a0", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("A1G0-16", "A1-0902", "instr", "0800a620", "0800a1a0", "strb r0,[r1,#0x0]", "20000003:WRITE"),
    ("A1G0-17", "A1-0902", "instr", "0800a62a", "0800a1a0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("A1G0-18", "A1-0902", "instr", "0800a60c", "0800a1a0", "ldrb.w r1,[r11,#0x1]", "200019d9:READ"),

    # ---------------- A1 09/05 : G1 write ----------------
    ("A1G1-01", "A1-0905", "instr", "0800a642", "0800a1a0", "strb r1,[r2,#0x8]", "200019e0:WRITE"),
    ("A1G1-02", "A1-0905", "instr", "0800a648", "0800a1a0", "cmp r0,#0x8", ""),
    ("A1G1-03", "A1-0905", "instr", "0800a652", "0800a1a0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("A1G1-04", "A1-0905", "instr", "0800a658", "0800a1a0", "ldr r1,[0x0800aa1c]", "200019e0:PARAM"),
    ("A1G1-05", "A1-0905", "instr", "0800a65a", "0800a1a0", "mov.w r0,#0x398", ""),
    ("A1G1-06", "A1-0905", "instr", "0800a65e", "0800a1a0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("A1G1-07", "A1-0905", "instr", "0800a666", "0800a1a0", "strb r0,[r1,#0x0]", "200001e4:WRITE"),
    ("A1G1-08", "A1-0905", "instr", "0800a66e", "0800a1a0", "strb.w r9,[r0,#0x0]", "200001e6:WRITE"),

    # ---------------- A1 09/06 : G2 write ----------------
    ("A1G2-01", "A1-0906", "instr", "0800a680", "0800a1a0", "strb r1,[r2,#0x10]", "200019e8:WRITE"),
    ("A1G2-02", "A1-0906", "instr", "0800a68c", "0800a1a0", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
    ("A1G2-03", "A1-0906", "instr", "0800a696", "0800a1a0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("A1G2-04", "A1-0906", "instr", "0800a69a", "0800a1a0", "ldr r1,[0x0800aa1c]", "0800aa1c:READ"),
    ("A1G2-05", "A1-0906", "instr", "0800a69e", "0800a1a0", "adds r1,#0x8", "200019e8:PARAM"),
    ("A1G2-06", "A1-0906", "instr", "0800a6a0", "0800a1a0", "mov.w r0,#0x3a0", ""),
    ("A1G2-07", "A1-0906", "instr", "0800a6a4", "0800a1a0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("D-A1-01", "A1-DISP", "decomp", "decompiled/0800a1a0.c", "343", "else if (param_3 == 2)", "G0 write branch"),
    ("D-A1-02", "A1-DISP", "decomp", "decompiled/0800a1a0.c", "363", "if (param_3 == 5)", "G1 write branch"),
    ("D-A1-03", "A1-DISP", "decomp", "decompiled/0800a1a0.c", "376", "if (param_3 == 6)", "G2 write branch"),
    ("D-A1-04", "A1-DISP", "decomp", "decompiled/0800a1a0.c", "477", "if (param_3 == 0x40)", "50-byte blob write branch"),
    ("D-A1-05", "A1-DISP", "decomp", "decompiled/0800a1a0.c", "506", "FUN_08006b48(0x355,DAT_0800aa8c,0x32);", "blob EEPROM flush 0x355"),

    # ---------------- A1 09/40 : 50-byte blob write ----------------
    ("B1-01", "BLOB-A1", "instr", "0800a95e", "0800a1a0", "movs r0,#0x0", ""),
    ("B1-02", "BLOB-A1", "instr", "0800a962", "0800a1a0", "add.w r2,r8,r0", ""),
    ("B1-03", "BLOB-A1", "instr", "0800a966", "0800a1a0", "ldrb r2,[r2,#0xe]", "20000400:READ"),
    ("B1-04", "BLOB-A1", "instr", "0800a968", "0800a1a0", "strb r2,[r1,r0]", "200019a6:WRITE"),
    ("B1-05", "BLOB-A1", "instr", "0800a96e", "0800a1a0", "cmp r0,#0x32", ""),
    ("B1-06", "BLOB-A1", "instr", "0800a970", "0800a1a0", "bcc 0x0800a962", "0800a962:CONDITIONAL_JUMP"),
    ("B1-07", "BLOB-A1", "instr", "0800a972", "0800a1a0", "movs r4,#0x0", ""),
    ("B1-08", "BLOB-A1", "instr", "0800a974", "0800a1a0", "ldr.w r11,[0x0800aa90]", "0800aa90:READ"),
    ("B1-09", "BLOB-A1", "instr", "0800a978", "0800a1a0", "ldr r7,[0x0800aa94]", "0800aa94:READ"),
    ("B1-10", "BLOB-A1", "instr", "0800a97a", "0800a1a0", "mov.w r8,#0x4", ""),
    ("B1-11", "BLOB-A1", "instr", "0800a97e", "0800a1a0", "ldr r0,[sp,#0x6c]", "Stack[0x4]:READ"),
    ("B1-12", "BLOB-A1", "instr", "0800a980", "0800a1a0", "cmp r0,#0x1", ""),
    ("B1-13", "BLOB-A1", "instr", "0800a982", "0800a1a0", "beq 0x0800a9c8", "0800a9c8:CONDITIONAL_JUMP"),
    ("B1-14", "BLOB-A1", "instr", "0800a98a", "0800a1a0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("B1-15", "BLOB-A1", "instr", "0800a98e", "0800a1a0", "strb.w r9,[r11,#0x0]", "200001d9:WRITE"),
    ("B1-16", "BLOB-A1", "instr", "0800a992", "0800a1a0", "strh r5,[r7,#0x0]", "200001f6:WRITE"),
    ("B1-17", "BLOB-A1", "instr", "0800a996", "0800a1a0", "strb.w r8,[r0,#0x0]", "200001e4:WRITE"),
    ("B1-18", "BLOB-A1", "instr", "0800a99c", "0800a1a0", "strb r4,[r0,#0x0]", "200001e5:WRITE"),
    ("B1-19", "BLOB-A1", "instr", "0800a9a2", "0800a1a0", "strb r0,[r1,#0x0]", "200001e6:WRITE"),
    ("B1-20", "BLOB-A1", "instr", "0800a9a8", "0800a1a0", "cmp r4,#0x6", ""),
    ("B1-21", "BLOB-A1", "instr", "0800a9ac", "0800a1a0", "movs r2,#0x32", ""),
    ("B1-22", "BLOB-A1", "instr", "0800a9ae", "0800a1a0", "ldr r1,[0x0800aa8c]", "200019a6:PARAM"),
    ("B1-23", "BLOB-A1", "instr", "0800a9b0", "0800a1a0", "movw r0,#0x355", ""),
    ("B1-24", "BLOB-A1", "instr", "0800a9b4", "0800a1a0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("B1-25", "BLOB-A1", "instr", "0800a9b8", "0800a1a0", "movs r0,#0x51", ""),
    ("B1-26", "BLOB-A1", "instr", "0800a9ba", "0800a1a0", "strb.w r0,[r10,#0x4]", "20000596:WRITE"),
    ("B1-27", "BLOB-A1", "instr", "0800a9c2", "0800a1a0", "bl 0x0800982c", "0800982c:UNCONDITIONAL_CALL"),
    ("B1-28", "BLOB-A1", "instr", "0800a9c8", "0800a1a0", "ldr r6,[0x0800aa98]", "0800aa98:READ"),
    ("B1-29", "BLOB-A1", "instr", "0800a9ca", "0800a1a0", "strb.w r9,[r6,#0x0]", "200001c1:WRITE"),
    ("B1-30", "BLOB-A1", "instr", "0800a9d4", "0800a1a0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("B1-31", "BLOB-A1", "instr", "0800a9de", "0800a1a0", "strb r5,[r6,#0x0]", "200001c1:WRITE"),
    ("B1-32", "BLOB-A1", "instr", "0800a9e0", "0800a1a0", "b 0x0800a98e", "0800a98e:UNCONDITIONAL_JUMP"),

    # ---------------- A2 handler FUN_0800802c dispatch + G0/G1/G2 reads ----------------
    ("A2-01", "A2-DISP", "instr", "08008056", "0800802c", "cmp r1,#0x9", ""),
    ("A2-02", "A2-DISP", "instr", "08008058", "0800802c", "bne 0x08008150", "08008150:CONDITIONAL_JUMP"),
    ("A2-03", "A2-DISP", "instr", "08008068", "0800802c", "tbb [pc,r4]", "08008262:COMPUTED_JUMP"),
    ("A2-04", "A2-DISP", "instr", "0800825a", "0800802c", "b 0x080085b4", "080085b4:UNCONDITIONAL_JUMP"),
    ("A2-05", "A2-DISP", "instr", "0800825c", "0800802c", "b 0x0800859c", "0800859c:UNCONDITIONAL_JUMP"),
    ("A2-06", "A2-DISP", "instr", "08008262", "0800802c", "b 0x08008586", "08008586:UNCONDITIONAL_JUMP"),
    ("A2-07", "A2-DISP", "instr", "08008508", "0800802c", "cmp r4,#0x27", ""),
    ("A2-08", "A2-DISP", "instr", "0800850c", "0800802c", "bgt 0x08008520", "08008520:CONDITIONAL_JUMP"),
    ("A2-09", "A2-DISP", "instr", "08008520", "0800802c", "ldr r6,[0x080087a4]", "080087a4:READ"),
    ("A2-10", "A2-DISP", "instr", "0800852c", "0800802c", "cmp r4,#0x40", ""),
    ("A2-11", "A2-DISP", "instr", "0800852e", "0800802c", "bne 0x0800853a", "0800853a:CONDITIONAL_JUMP"),
    ("A2-12", "A2-DISP", "instr", "08008530", "0800802c", "b 0x08008774", "08008774:UNCONDITIONAL_JUMP"),
    ("A2-13", "A2-DISP", "instr", "0800853e", "0800802c", "strb.w r11,[r5,#0x4]", "20000596:WRITE"),
    ("A2-14", "A2-DISP", "instr", "08008546", "0800802c", "b.w 0x0800982c", "0800982c:UNCONDITIONAL_CALL"),
    ("A2G0-01", "A2-0902", "instr", "08008586", "0800802c", "movs r0,#0x0", ""),
    ("A2G0-02", "A2-0902", "instr", "08008588", "0800802c", "ldr r1,[0x080087ac]", "080087ac:READ"),
    ("A2G0-03", "A2-0902", "instr", "0800858c", "0800802c", "ldrb r2,[r1,r0]", "200019d8:READ"),
    ("A2G0-04", "A2-0902", "instr", "08008594", "0800802c", "cmp r0,#0x8", ""),
    ("A2G0-05", "A2-0902", "instr", "08008598", "0800802c", "strh r0,[r5,#0xc]", "2000059e:WRITE"),
    ("A2G1-01", "A2-0905", "instr", "0800859c", "0800802c", "movs r0,#0x0", ""),
    ("A2G1-02", "A2-0905", "instr", "0800859e", "0800802c", "ldr r1,[0x080087ac]", "080087ac:READ"),
    ("A2G1-03", "A2-0905", "instr", "080085a4", "0800802c", "ldrb r2,[r2,#0x8]", "200019e0:READ"),
    ("A2G1-04", "A2-0905", "instr", "080085b0", "0800802c", "strh r0,[r5,#0xc]", "2000059e:WRITE"),
    ("A2G2-01", "A2-0906", "instr", "080085b4", "0800802c", "movs r0,#0x0", ""),
    ("A2G2-02", "A2-0906", "instr", "080085b6", "0800802c", "ldr r1,[0x080087ac]", "080087ac:READ"),
    ("A2G2-03", "A2-0906", "instr", "080085bc", "0800802c", "ldrb r2,[r2,#0x10]", "200019e8:READ"),
    ("A2G2-04", "A2-0906", "instr", "080085c8", "0800802c", "strh r0,[r5,#0xc]", "2000059e:WRITE"),
    ("A2G3-01", "A2-0903", "instr", "080085e0", "0800802c", "ldrb r0,[r0,#0x0]", "200019d8:READ"),
    ("A2G3-02", "A2-0903", "instr", "080085e2", "0800802c", "strb r0,[r5,#0x1c]", "200005ae:WRITE"),

    # ---------------- A2 09/40 : 50-byte blob read ----------------
    ("B2-01", "BLOB-A2", "instr", "08008774", "0800802c", "movs r0,#0x0", ""),
    ("B2-02", "BLOB-A2", "instr", "08008776", "0800802c", "ldr r1,[0x080087f8]", "080087f8:READ"),
    ("B2-03", "BLOB-A2", "instr", "0800877a", "0800802c", "ldrb r2,[r1,r0]", "200019a6:READ"),
    ("B2-04", "BLOB-A2", "instr", "08008782", "0800802c", "cmp r0,#0x32", ""),
    ("B2-05", "BLOB-A2", "instr", "08008784", "0800802c", "bcc 0x08008778", "08008778:CONDITIONAL_JUMP"),
    ("B2-06", "BLOB-A2", "instr", "08008786", "0800802c", "strh r0,[r5,#0xc]", "2000059e:WRITE"),
    ("B2-07", "BLOB-A2", "instr", "08008788", "0800802c", "b 0x0800853e", "0800853e:UNCONDITIONAL_JUMP"),
    ("D-A2-01", "A2-DISP", "decomp", "decompiled/0800802c.c", "284", "if (param_2 != 9)", "group-9 gate"),
    ("D-A2-02", "A2-DISP", "decomp", "decompiled/0800802c.c", "487", "if (param_3 == 0x40)", "A2 09/40 read branch"),
    ("D-A2-03", "A2-DISP", "decomp", "decompiled/0800802c.c", "493", "} while (uVar11 < 0x32);", "50-byte reply copy"),

    # ---------------- USART2 serializer FUN_080098ec ----------------
    ("S-01", "SERIALIZER", "instr", "080098fc", "080098ec", "cmp r4,#0x1", ""),
    ("S-02", "SERIALIZER", "instr", "080098fe", "080098ec", "beq 0x080099ec", "080099ec:CONDITIONAL_JUMP"),
    ("S-03", "SERIALIZER", "instr", "0800990c", "080098ec", "strb r0,[r1,#0x0]", "200001d9:WRITE"),
    ("S-04", "SERIALIZER", "instr", "0800996c", "080098ec", "ldr.w r10,[0x080099f8]", "080099f8:READ"),
    ("S-05", "SERIALIZER", "instr", "08009980", "080098ec", "cmp r4,#0x9", ""),
    ("S-06", "SERIALIZER", "instr", "08009982", "080098ec", "beq 0x0800999c", "0800999c:CONDITIONAL_JUMP"),
    ("S-07", "SERIALIZER", "instr", "0800999c", "080098ec", "add.w r0,r10,r6, lsl #0x3", ""),
    ("S-08", "SERIALIZER", "instr", "080099a0", "080098ec", "ldrb r7,[r0,r5]", "200019d8:DATA"),
    ("S-09", "SERIALIZER", "instr", "080099a2", "080098ec", "cmp r6,#0x1", ""),
    ("S-10", "SERIALIZER", "instr", "080099a6", "080098ec", "ldrb.w r0,[r10,#0xe]", "200019e6:READ"),
    ("S-11", "SERIALIZER", "instr", "080099ac", "080098ec", "cbnz r5,0x080099b0", "080099b0:CONDITIONAL_JUMP"),
    ("S-12", "SERIALIZER", "instr", "080099ae", "080098ec", "movs r7,#0x0", ""),
    ("S-13", "SERIALIZER", "instr", "080099b0", "080098ec", "cbnz r6,0x080099ba", "080099ba:CONDITIONAL_JUMP"),
    ("S-14", "SERIALIZER", "instr", "080099b4", "080098ec", "ldrb.w r0,[r10,#0x0]", "200019d8:READ"),
    ("S-15", "SERIALIZER", "instr", "080099b8", "080098ec", "strb r0,[r1,#0x0]", "200001d7:WRITE"),
    ("D-S-01", "SERIALIZER", "decomp", "decompiled/080098ec.c", "34", "param_1 == 9", "group 9 serve branch"),
    ("D-S-02", "SERIALIZER", "decomp", "decompiled/080098ec.c", "36", "puVar2[0xe] == '\\0'", "G1[6] gate forces byte0=0"),

    # ---------------- USART1 vector + IRQ handler 0x08009c04 ----------------
    ("V-01", "USART1-VEC", "lit", "08005000", "20001e10", "", "initial MSP (vector word 0)"),
    ("V-02", "USART1-VEC", "lit", "08005004", "08005101", "", "reset vector (word 1)"),
    ("V-03", "USART1-VEC", "lit", "080050d4", "08009c05", "", "vector index 53 = IRQ37 USART1 -> 0x08009c04"),
    ("V-04", "USART1-VEC", "lit", "080050d8", "08009c31", "", "vector index 54 = IRQ38 USART2 -> 0x08009c30"),
    ("V-05", "USART1-VEC", "lit", "080050dc", "08009cd9", "", "vector index 55 = IRQ39 USART3 -> 0x08009cd8"),
    ("I-01", "USART1-IRQ", "instr", "08009c04", "08009c04", "push {r4,lr}", ""),
    ("I-02", "USART1-IRQ", "instr", "08009c06", "08009c04", "ldr r4,[0x08009c2c]", "08009c2c:READ"),
    ("I-03", "USART1-IRQ", "instr", "08009c0e", "08009c04", "bl 0x08009d2a", "08009d2a:UNCONDITIONAL_CALL"),
    ("I-04", "USART1-IRQ", "instr", "08009c12", "08009c04", "cmp r0,#0x0", ""),
    ("I-05", "USART1-IRQ", "instr", "08009c14", "08009c04", "beq 0x08009c28", "08009c28:CONDITIONAL_JUMP"),
    ("I-06", "USART1-IRQ", "instr", "08009c18", "08009c04", "bl 0x08009e5c", "08009e5c:UNCONDITIONAL_CALL"),
    ("I-07", "USART1-IRQ", "instr", "08009c1c", "08009c04", "uxtb r0,r0", ""),
    ("I-08", "USART1-IRQ", "instr", "08009c22", "08009c04", "movs r1,#0x2", ""),
    ("I-09", "USART1-IRQ", "instr", "08009c24", "08009c04", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
    ("D-I-01", "USART1-IRQ", "decomp", "decompiled/08009c04.c", "10", "FUN_08009d2a(DAT_08009c2c,0x525);", "status check on USART1"),
    ("D-I-02", "USART1-IRQ", "decomp", "decompiled/08009c04.c", "13", "FUN_08007d78(uVar2,2);", "byte handed to collector with tag 2"),
    ("D-I-03", "USART1-IRQ", "decomp", "decompiled/08009e5c.c", "5", "return *(ushort *)(param_1 + 4) & 0x1ff;", "USART DR read, 9 bits"),
    ("D-I-04", "USART1-IRQ", "decomp", "decompiled/08009d2a.c", "2", "undefined4 FUN_08009d2a(ushort *param_1,uint param_2)", "peripheral status-bit probe"),

    # ---------------- USART2 IRQ app_vector_54 (0x08009c30) : G0[2] bit1 ----------------
    ("U2-01", "USART2-IRQ", "instr", "08009c30", "08009c30", "push {r4,r5,r6,lr}", ""),
    ("U2-02", "USART2-IRQ", "instr", "08009c3a", "08009c30", "bl 0x08009d2a", "08009d2a:UNCONDITIONAL_CALL"),
    ("U2-03", "USART2-IRQ", "instr", "08009c44", "08009c30", "bl 0x08009e5c", "08009e5c:UNCONDITIONAL_CALL"),
    ("U2-04", "USART2-IRQ", "instr", "08009c5e", "08009c30", "strb r2,[r3,#0x8]", "200007ea:DATA"),
    ("U2-05", "USART2-IRQ", "instr", "08009c66", "08009c30", "cmp r0,#0x11", ""),
    ("U2-06", "USART2-IRQ", "instr", "08009c6a", "08009c30", "ldrb.w r0,[r1,#0x16]!", "200007f8:READ"),
    ("U2-07", "USART2-IRQ", "instr", "08009c78", "08009c30", "ldrb r1,[r4,#0x6]", "200001c2:READ"),
    ("U2-08", "USART2-IRQ", "instr", "08009c7e", "08009c30", "strb r0,[r4,#0x6]", "200001c2:WRITE"),
    ("U2-09", "USART2-IRQ", "instr", "08009c82", "08009c30", "tst r0,#0x30", ""),
    ("U2-10", "USART2-IRQ", "instr", "08009c8a", "08009c30", "ldrb r1,[r0,#0x2]", "200019da:READ"),
    ("U2-11", "USART2-IRQ", "instr", "08009c8c", "08009c30", "orr r1,r1,#0x2", ""),
    ("U2-12", "USART2-IRQ", "instr", "08009c90", "08009c30", "strb r1,[r0,#0x2]", "200019da:WRITE"),
    ("U2-13", "USART2-IRQ", "instr", "08009c94", "08009c30", "ldrb r1,[r0,#0x2]", "200019da:READ"),
    ("U2-14", "USART2-IRQ", "instr", "08009c96", "08009c30", "bic r1,r1,#0x2", ""),
    ("U2-15", "USART2-IRQ", "instr", "08009c9a", "08009c30", "strb r1,[r0,#0x2]", "200019da:WRITE"),
    ("D-U2-01", "USART2-IRQ", "decomp", "decompiled/08009c30.c", "35", "if ((bVar1 & 0x30) == 0)", "peer status bits 0x30"),
    ("D-U2-02", "USART2-IRQ", "decomp", "decompiled/08009c30.c", "36", "& 0xfd", "G0[2] bit1 clear"),
    ("D-U2-03", "USART2-IRQ", "decomp", "decompiled/08009c30.c", "39", "| 2", "G0[2] bit1 set"),

    # ---------------- USART1 byte collector FUN_08007d78 ----------------
    ("K-01", "COLLECTOR", "instr", "08007d78", "08007d78", "push {r4,r5,r6,r7,lr}", ""),
    ("K-02", "COLLECTOR", "instr", "08007d82", "08007d78", "ldrb r3,[r2,#0x12]", "20000170:READ"),
    ("K-03", "COLLECTOR", "instr", "08007d84", "08007d78", "cmp r3,r1", ""),
    ("K-04", "COLLECTOR", "instr", "08007da8", "08007d78", "ldr r4,[0x08007e6c]", "08007e6c:READ"),
    ("K-05", "COLLECTOR", "instr", "08007dac", "08007d78", "strb r0,[r4,r1]", "200007d2:DATA"),
    ("K-06", "COLLECTOR", "instr", "08007db4", "08007d78", "cmp r1,#0x7", ""),
    ("K-07", "COLLECTOR", "instr", "08007dbc", "08007d78", "cmp r0,#0xa5", ""),
    ("K-08", "COLLECTOR", "instr", "08007dc0", "08007d78", "strb r6,[r2,#0x11]", "2000016f:WRITE"),
    ("K-09", "COLLECTOR", "instr", "08007dca", "08007d78", "cmp r0,#0x77", ""),
    ("K-10", "COLLECTOR", "instr", "08007dd2", "08007d78", "cmp r0,#0x55", ""),
    ("K-11", "COLLECTOR", "instr", "08007dd8", "08007d78", "cmp r0,#0xee", ""),
    ("K-12", "COLLECTOR", "instr", "08007dee", "08007d78", "cmp r1,#0x3", ""),
    ("K-13", "COLLECTOR", "instr", "08007df2", "08007d78", "cmp r0,#0xdd", ""),
    ("K-14", "COLLECTOR", "instr", "08007dfe", "08007d78", "cmp r4,#0x3", ""),
    ("D-K-01", "COLLECTOR", "decomp", "decompiled/08007d78.c", "20", "if (param_1 == 0x77)", "77 77 77 EE payload branch"),
    ("D-K-02", "COLLECTOR", "decomp", "decompiled/08007d78.c", "24", "else if (param_1 == 0x55)", "55 55 55 DD header branch"),
    ("D-K-03", "COLLECTOR", "decomp", "decompiled/08007d78.c", "62", "if (param_1 != 0xa5)", "frame must end 0xA5"),

    # ---------------- panel parser FUN_0800aaa4 ----------------
    ("PP-01", "PANEL-PARSE", "instr", "0800aaa4", "0800aaa4", "push {r4,lr}", ""),
    ("PP-02", "PANEL-PARSE", "instr", "0800aaa6", "0800aaa4", "ldr r0,[0x0800ab50]", "2000015e:DATA"),
    ("PP-03", "PANEL-PARSE", "instr", "0800aaa8", "0800aaa4", "ldrb r1,[r0,#0x11]", "2000016f:READ"),
    ("PP-04", "PANEL-PARSE", "instr", "0800aaaa", "0800aaa4", "cmp r1,#0x1", ""),
    ("PP-05", "PANEL-PARSE", "instr", "0800aaac", "0800aaa4", "bne 0x0800ab4c", "0800ab4c:CONDITIONAL_JUMP"),
    ("PP-06", "PANEL-PARSE", "instr", "0800aacc", "0800aaa4", "cmp r4,#0xa1", ""),
    ("PP-07", "PANEL-PARSE", "instr", "0800aad0", "0800aaa4", "cmp r4,#0xa2", ""),
    ("PP-08", "PANEL-PARSE", "instr", "0800ae0a", "0800aaa4", "tbb [pc,r0]", "0800ae38:COMPUTED_JUMP"),
    ("PP-09", "PANEL-PARSE", "instr", "0800b1cc", "0800aaa4", "tbb [pc,r12]", "0800b24c:COMPUTED_JUMP"),
    ("PP-10", "PANEL-PARSE", "instr", "0800b19e", "0800aaa4", "ldrb.w r12,[r4,#0x1]", "200007d3:READ"),
    ("PP-11", "PANEL-PARSE", "instr", "0800b1c0", "0800aaa4", "ldrb r0,[r0,#0x3]", "200007d5:READ"),
    ("PP-12", "PANEL-PARSE", "instr", "0800b1c6", "0800aaa4", "cmp.w r12,#0x24", ""),
    ("PP-13", "PANEL-PARSE", "instr", "0800b1ca", "0800aaa4", "bcs 0x0800b2c8", "0800b2c8:CONDITIONAL_JUMP"),
    # A1 sub 2 -> G0[0] = frame byte at offset +3
    ("PM2-01", "PANEL-A1-02", "instr", "0800b24c", "0800aaa4", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
    ("PM2-02", "PANEL-A1-02", "instr", "0800b250", "0800aaa4", "strb r0,[r1,#0x0]", "20000002:WRITE"),
    ("PM2-03", "PANEL-A1-02", "instr", "0800b25a", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("PM2-04", "PANEL-A1-02", "instr", "0800b260", "0800aaa4", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # A1 sub 3 -> G1 word0
    ("PM3-01", "PANEL-A1-03", "instr", "0800b2b8", "0800aaa4", "strh r0,[r5,#0x8]", "200019e0:WRITE"),
    ("PM3-02", "PANEL-A1-03", "instr", "0800b2c0", "0800aaa4", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("PM3-03", "PANEL-A1-03", "instr", "0800b2ca", "0800aaa4", "mov.w r0,#0x398", ""),
    ("PM3-04", "PANEL-A1-03", "instr", "0800b2d0", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    # A1 sub 7 -> G1 word0 +1, clamp 0x42
    ("PM7-01", "PANEL-A1-07", "instr", "0800b4e4", "0800aaa4", "cmp r1,#0x42", ""),
    ("PM7-02", "PANEL-A1-07", "instr", "0800b4e6", "0800aaa4", "bcs 0x0800b4ec", "0800b4ec:CONDITIONAL_JUMP"),
    ("PM7-03", "PANEL-A1-07", "instr", "0800b4e8", "0800aaa4", "adds r1,r1,#0x1", ""),
    ("PM7-04", "PANEL-A1-07", "instr", "0800b4ea", "0800aaa4", "strh r1,[r5,#0x8]", "200019e0:WRITE"),
    ("PM7-05", "PANEL-A1-07", "instr", "0800b4f2", "0800aaa4", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("PM7-06", "PANEL-A1-07", "instr", "0800b4f8", "0800aaa4", "mov.w r0,#0x398", ""),
    ("PM7-07", "PANEL-A1-07", "instr", "0800b4fe", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    # A1 sub 8 -> G1 word0 -1, floor 0
    ("PM8-01", "PANEL-A1-08", "instr", "0800b570", "0800aaa4", "cbz r1,0x0800b576", "0800b576:CONDITIONAL_JUMP"),
    ("PM8-02", "PANEL-A1-08", "instr", "0800b572", "0800aaa4", "subs r1,r1,#0x1", ""),
    ("PM8-03", "PANEL-A1-08", "instr", "0800b574", "0800aaa4", "strh r1,[r5,#0x8]", "200019e0:WRITE"),
    ("PM8-04", "PANEL-A1-08", "instr", "0800b57c", "0800aaa4", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    # A1 sub 9 -> G0[0] -1, floor 1
    ("PM9-01", "PANEL-A1-09", "instr", "0800b636", "0800aaa4", "cmp r2,#0x1", ""),
    ("PM9-02", "PANEL-A1-09", "instr", "0800b638", "0800aaa4", "bls 0x0800b63e", "0800b63e:CONDITIONAL_JUMP"),
    ("PM9-03", "PANEL-A1-09", "instr", "0800b63a", "0800aaa4", "subs r2,r2,#0x1", ""),
    ("PM9-04", "PANEL-A1-09", "instr", "0800b63c", "0800aaa4", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("PM9-05", "PANEL-A1-09", "instr", "0800b64c", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("PM9-06", "PANEL-A1-09", "instr", "0800b652", "0800aaa4", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # A1 sub 0x0A -> G0[0] +1, ceiling 3
    ("PMA-01", "PANEL-A1-0A", "instr", "0800b6aa", "0800aaa4", "cmp r2,#0x3", ""),
    ("PMA-02", "PANEL-A1-0A", "instr", "0800b6ac", "0800aaa4", "bcs 0x0800b6b2", "0800b6b2:CONDITIONAL_JUMP"),
    ("PMA-03", "PANEL-A1-0A", "instr", "0800b6ae", "0800aaa4", "adds r2,r2,#0x1", ""),
    ("PMA-04", "PANEL-A1-0A", "instr", "0800b6b0", "0800aaa4", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
    ("PMA-05", "PANEL-A1-0A", "instr", "0800b6c0", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("PMA-06", "PANEL-A1-0A", "instr", "0800b6c6", "0800aaa4", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    # A1 sub 0x23 -> G0[3] write + G1[6] gate pulse
    ("PM23-01", "PANEL-A1-23", "instr", "0800b7fe", "0800aaa4", "strb r0,[r5,#0x3]", "200019db:WRITE"),
    ("PM23-02", "PANEL-A1-23", "instr", "0800b800", "0800aaa4", "ldrb r0,[r5,#0xe]", "200019e6:READ"),
    ("PM23-03", "PANEL-A1-23", "instr", "0800b804", "0800aaa4", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
    ("PM23-04", "PANEL-A1-23", "instr", "0800b80c", "0800aaa4", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("PM23-05", "PANEL-A1-23", "instr", "0800b81e", "0800aaa4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("PM23-06", "PANEL-A1-23", "instr", "0800b828", "0800aaa4", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("PM23-07", "PANEL-A1-23", "instr", "0800b890", "0800aaa4", "strb r0,[r5,#0xe]", "200019e6:WRITE"),
    ("PM23-08", "PANEL-A1-23", "instr", "0800b89e", "0800aaa4", "b.w 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("PM23R-01", "PANEL-A2-23", "instr", "0800b10e", "0800aaa4", "ldrb r4,[r4,#0x3]", "200019db:READ"),

    # ---------------- mode apply FUN_0800a0c0 ----------------
    ("MA-01", "MODE-APPLY", "instr", "0800a0c8", "0800a0c0", "ldrb r4,[r5,#0xe]", "200019e6:READ"),
    ("MA-02", "MODE-APPLY", "instr", "0800a0d0", "0800a0c0", "strb r7,[r5,#0xe]", "200019e6:WRITE"),
    ("MA-03", "MODE-APPLY", "instr", "0800a0d8", "0800a0c0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("MA-04", "MODE-APPLY", "instr", "0800a0e8", "0800a0c0", "cmp r6,#0x6", ""),
    ("MA-05", "MODE-APPLY", "instr", "0800a0ec", "0800a0c0", "tbb [pc,r6]", "0800a102:COMPUTED_JUMP"),
    ("MA-06", "MODE-APPLY", "instr", "0800a102", "0800a0c0", "bl 0x080066a8", "080066a8:UNCONDITIONAL_CALL"),
    ("MA-07", "MODE-APPLY", "instr", "0800a0f6", "0800a0c0", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("MA-08", "MODE-APPLY", "instr", "0800a11a", "0800a0c0", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ("MA-09", "MODE-APPLY", "instr", "0800a12a", "0800a0c0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("MA-10", "MODE-APPLY", "instr", "0800a134", "0800a0c0", "strb r4,[r5,#0xe]", "200019e6:WRITE"),
    ("MA-11", "MODE-APPLY", "instr", "0800a13c", "0800a0c0", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ("MA-12", "MODE-APPLY", "instr", "0800a14a", "0800a0c0", "strb r0,[r1,#0x0]", "200001e4:WRITE"),
    ("MA-13", "MODE-APPLY", "instr", "0800a14e", "0800a0c0", "strb r7,[r0,#0x0]", "200001e5:WRITE"),
    ("MA-14", "MODE-APPLY", "instr", "0800a154", "0800a0c0", "strb r0,[r1,#0x0]", "200001e6:WRITE"),
    ("D-MA-01", "MODE-APPLY", "decomp", "decompiled/080066a8.c", "5", "*(undefined4 *)(param_1 + 0x10) = param_2;", "GPIO BSRR write"),
    ("D-MA-02", "MODE-APPLY", "decomp", "decompiled/080066a4.c", "5", "*(undefined4 *)(param_1 + 0x14) = param_2;", "GPIO BRR write"),
    ("D-MA-03", "MODE-APPLY", "decomp", "decompiled/08006696.c", "5", "*(uint *)(param_1 + 8) & param_2", "GPIO IDR bit test"),

    # ---------------- main loop PB8 override (FUN_0800c1ec) ----------------
    ("PB8-01", "MAINLOOP-PB8", "instr", "0800c324", "0800c1ec", "mov.w r1,#0x100", ""),
    ("PB8-02", "MAINLOOP-PB8", "instr", "0800c328", "0800c1ec", "ldr r0,[0x0800c450]", "40010c00:PARAM"),
    ("PB8-03", "MAINLOOP-PB8", "instr", "0800c32a", "0800c1ec", "bl 0x08006696", "08006696:UNCONDITIONAL_CALL"),
    ("PB8-04", "MAINLOOP-PB8", "instr", "0800c34c", "0800c1ec", "ldrb.w r0,[r9,#0x0]", "200019d8:READ"),
    ("PB8-05", "MAINLOOP-PB8", "instr", "0800c356", "0800c1ec", "movs r0,#0x2", ""),
    ("PB8-06", "MAINLOOP-PB8", "instr", "0800c358", "0800c1ec", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("PB8-07", "MAINLOOP-PB8", "instr", "0800c35c", "0800c1ec", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
    ("PB8-08", "MAINLOOP-PB8", "instr", "0800c368", "0800c1ec", "ldrb.w r1,[r9,#0x0]", "200019d8:READ"),
    ("PB8-09", "MAINLOOP-PB8", "instr", "0800c372", "0800c1ec", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
    ("PB8-10", "MAINLOOP-PB8", "instr", "0800c376", "0800c1ec", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),

    # ---------------- local key FUN_08007090 ----------------
    ("LK-00", "LOCAL-KEY", "instr", "08007098", "08007090", "movs r2,#0x1", ""),
    ("LK-01", "LOCAL-KEY", "instr", "080071a4", "08007090", "ldrb r0,[r6,#0x0]", "200019d8:READ"),
    ("LK-02", "LOCAL-KEY", "instr", "080071aa", "08007090", "strb r2,[r6,#0x0]", "200019d8:WRITE"),
    ("LK-03", "LOCAL-KEY", "instr", "080071ae", "08007090", "movs r0,#0x3", ""),
    ("LK-04", "LOCAL-KEY", "instr", "080071b0", "08007090", "strb r0,[r6,#0x0]", "200019d8:WRITE"),
    ("LK-05", "LOCAL-KEY", "instr", "080071b6", "08007090", "mov.w r0,#0x390", ""),
    ("LK-06", "LOCAL-KEY", "instr", "080071ba", "08007090", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ("LK-07", "LOCAL-KEY", "instr", "080071c0", "08007090", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),

    # ---------------- startup bulk gate pulse FUN_080089e0 ----------------
    ("BK-01", "BULK", "instr", "080089f0", "080089e0", "ldrb r6,[r7,#0xe]", "200019e6:READ"),
    ("BK-02", "BULK", "instr", "080089f6", "080089e0", "strb.w r9,[r7,#0xe]", "200019e6:WRITE"),
    ("BK-03", "BULK", "instr", "08008a3e", "080089e0", "strb r6,[r7,#0xe]", "200019e6:WRITE"),

    # ---------------- literal pool resolutions ----------------
    ("L-001", "LITS", "lit", "08006f74", "200019d8", "", "base pointer used by restore/factory"),
    ("L-002", "LITS", "lit", "08006f70", "2000024c", "", "scratch buffer pointer"),
    ("L-003", "LITS", "lit", "08006f78", "0800c51c", "", "flash template base (+0x40 = 0x0800c55c)"),
    ("L-004", "LITS", "lit", "08006f7c", "40010800", "", "GPIOA"),
    ("L-005", "LITS", "lit", "0800a5bc", "200019d8", "", "G0 base pointer"),
    ("L-006", "LITS", "lit", "0800a5c0", "2000015e", "", "USB cmd context block"),
    ("L-007", "LITS", "lit", "0800aa1c", "200019e0", "", "G1 base pointer"),
    ("L-008", "LITS", "lit", "0800aa20", "200001e4", "", "dirty group byte"),
    ("L-009", "LITS", "lit", "0800aa24", "200001e5", "", "dirty block byte"),
    ("L-010", "LITS", "lit", "0800aa28", "200001e6", "", "dirty record byte"),
    ("L-011", "LITS", "lit", "0800aa18", "20000003", "", "saved mode shadow"),
    ("L-012", "LITS", "lit", "0800aa8c", "200019a6", "", "50-byte blob base pointer"),
    ("L-013", "LITS", "lit", "0800aa90", "200001d9", "", "aux flag byte"),
    ("L-014", "LITS", "lit", "0800aa94", "200001f6", "", "aux u16"),
    ("L-015", "LITS", "lit", "0800aa98", "200001c1", "", "USART2 peer gate byte"),
    ("L-016", "LITS", "lit", "080087a4", "2000015e", "", "USB cmd context block"),
    ("L-017", "LITS", "lit", "080087a8", "20001936", "", "preset-name buffer"),
    ("L-018", "LITS", "lit", "080087ac", "200019d8", "", "G0 base pointer (A2 reads)"),
    ("L-019", "LITS", "lit", "080087f8", "200019a6", "", "50-byte blob base pointer (A2 read)"),
    ("L-020", "LITS", "lit", "080087a0", "200001c1", "", "USART2 peer gate byte"),
    ("L-021", "LITS", "lit", "080099f0", "200001d9", "", "aux flag byte (serializer clears)"),
    ("L-022", "LITS", "lit", "080099f4", "200001bc", "", "USART2 RX/context block"),
    ("L-023", "LITS", "lit", "080099f8", "200019d8", "", "G0 base pointer (serializer group 9)"),
    ("L-024", "LITS", "lit", "080099fc", "20000da6", "", "Bank04 live block base"),
    ("L-025", "LITS", "lit", "08009a00", "200001d7", "", "G0[0] shadow byte"),
    ("L-026", "LITS", "lit", "080098e4", "20000592", "", "USB reply frame buffer"),
    ("L-027", "LITS", "lit", "08009c2c", "40013800", "", "USART1 base"),
    ("L-028", "LITS", "lit", "08009cc8", "40004400", "", "USART2 base"),
    ("L-029", "LITS", "lit", "08009d00", "40004800", "", "USART3 base"),
    ("L-030", "LITS", "lit", "08009ccc", "200001bc", "", "USART2 RX/context block"),
    ("L-031", "LITS", "lit", "08009cd0", "200007e2", "", "USART2 peer frame buffer"),
    ("L-032", "LITS", "lit", "08009cd4", "200019d8", "", "G0 base pointer (USART2 IRQ)"),
    ("L-033", "LITS", "lit", "0800a15c", "200019d8", "", "G0 base pointer (mode apply)"),
    ("L-034", "LITS", "lit", "0800a160", "40010c00", "", "GPIOB"),
    ("L-035", "LITS", "lit", "0800a164", "200001e4", "", "dirty group byte"),
    ("L-036", "LITS", "lit", "0800a168", "200001e5", "", "dirty block byte"),
    ("L-037", "LITS", "lit", "0800a16c", "200001e6", "", "dirty record byte"),
    ("L-038", "LITS", "lit", "0800b594", "200007d2", "", "panel request frame buffer"),
    ("L-039", "LITS", "lit", "0800b598", "200019d8", "", "G0 base pointer (panel parser)"),
    ("L-040", "LITS", "lit", "0800b59c", "200001e4", "", "dirty group byte"),
    ("L-041", "LITS", "lit", "0800b5a0", "200001e5", "", "dirty block byte"),
    ("L-042", "LITS", "lit", "0800b5a4", "200001e6", "", "dirty record byte"),
    ("L-043", "LITS", "lit", "0800b5a8", "2000022f", "", "shadow byte read by panel parser"),
    ("L-044", "LITS", "lit", "0800b5ac", "20000002", "", "live mode shadow"),
    ("L-045", "LITS", "lit", "0800b8a8", "20000002", "", "live mode shadow"),
    ("L-046", "LITS", "lit", "0800b8ac", "200019d8", "", "G0 base pointer (panel subs 9/0A/23)"),
    ("L-047", "LITS", "lit", "0800ab50", "2000015e", "", "panel parser context block"),
    ("L-048", "LITS", "lit", "0800c3fc", "200019d8", "", "G0 base pointer (main loop)"),
    ("L-049", "LITS", "lit", "0800c400", "20000000", "", "main loop context block"),
    ("L-050", "LITS", "lit", "0800c450", "40010c00", "", "GPIOB"),
    ("L-051", "LITS", "lit", "0800c454", "40011000", "", "GPIOC"),
    ("L-052", "LITS", "lit", "08007200", "200001c6", "", "local-key state u16"),
    ("L-053", "LITS", "lit", "08007204", "200019d8", "", "G0 base pointer (local key)"),
    ("L-054", "LITS", "lit", "08007208", "20000003", "", "saved mode shadow"),
    ("L-055", "LITS", "lit", "08007e68", "2000015e", "", "collector context block"),
    ("L-056", "LITS", "lit", "08007e6c", "200007d2", "", "collected request frame buffer"),
    ("L-057", "LITS", "lit", "08007e70", "200003f2", "", "received payload buffer"),
    ("L-058", "LITS", "lit", "08009824", "2000015e", "", "USB cmd context block"),
    ("L-059", "LITS", "lit", "08009828", "20000592", "", "USB reply frame buffer"),
    ("L-060", "LITS", "lit", "08008fe4", "200001e6", "", "dirty record byte (startup)"),
    ("L-061", "LITS", "lit", "0800ad40", "200001d9", "", "aux flag byte (A2 panel)"),

    # ---------------- serializer argument registers at the G0/G1/G2 call sites ----------------
    ("SG-01", "A1-0902", "instr", "0800a624", "0800a1a0", "movs r2,#0x0", ""),
    ("SG-02", "A1-0902", "instr", "0800a626", "0800a1a0", "mov r1,r2", ""),
    ("SG-03", "A1-0902", "instr", "0800a628", "0800a1a0", "movs r0,#0x9", ""),
    ("SG-04", "A1-0905", "instr", "0800a64c", "0800a1a0", "movs r2,#0x1", ""),
    ("SG-05", "A1-0905", "instr", "0800a64e", "0800a1a0", "movs r1,#0x0", ""),
    ("SG-06", "A1-0905", "instr", "0800a650", "0800a1a0", "movs r0,#0x9", ""),
    ("SG-07", "A1-0906", "instr", "0800a690", "0800a1a0", "movs r2,#0x2", ""),
    ("SG-08", "A1-0906", "instr", "0800a692", "0800a1a0", "movs r1,#0x0", ""),
    ("SG-09", "A1-0906", "instr", "0800a694", "0800a1a0", "movs r0,#0x9", ""),
    ("SG-10", "BLOB-A1", "instr", "0800a984", "0800a1a0", "uxtb r1,r4", ""),
    ("SG-11", "BLOB-A1", "instr", "0800a986", "0800a1a0", "movs r2,#0x1f", ""),
    ("SG-12", "BLOB-A1", "instr", "0800a988", "0800a1a0", "movs r0,#0x4", ""),
    ("SG-13", "BLOB-A1", "instr", "0800a9ce", "0800a1a0", "uxtb r1,r4", ""),
    ("SG-14", "BLOB-A1", "instr", "0800a9d0", "0800a1a0", "movs r2,#0x1f", ""),
    ("SG-15", "BLOB-A1", "instr", "0800a9d2", "0800a1a0", "movs r0,#0x4", ""),
    ("SG-16", "MODE-APPLY", "instr", "0800a0d2", "0800a0c0", "movs r2,#0x1", ""),
    ("SG-17", "MODE-APPLY", "instr", "0800a0d4", "0800a0c0", "movs r1,#0x0", ""),
    ("SG-18", "MODE-APPLY", "instr", "0800a0d6", "0800a0c0", "movs r0,#0x9", ""),
    ("SG-19", "MODE-APPLY", "instr", "0800a124", "0800a0c0", "movs r2,#0x0", ""),
    ("SG-20", "MODE-APPLY", "instr", "0800a126", "0800a0c0", "mov r1,r2", ""),
    ("SG-21", "MODE-APPLY", "instr", "0800a128", "0800a0c0", "movs r0,#0x9", ""),
    ("SG-22", "MODE-APPLY", "instr", "0800a136", "0800a0c0", "movs r2,#0x1", ""),
    ("SG-23", "MODE-APPLY", "instr", "0800a138", "0800a0c0", "movs r1,#0x0", ""),
    ("SG-24", "MODE-APPLY", "instr", "0800a13a", "0800a0c0", "movs r0,#0x9", ""),
    ("SG-25", "PANEL-A1-03", "instr", "0800b2ba", "0800aaa4", "movs r2,#0x1", ""),
    ("SG-26", "PANEL-A1-03", "instr", "0800b2bc", "0800aaa4", "movs r1,#0x0", ""),
    ("SG-27", "PANEL-A1-03", "instr", "0800b2be", "0800aaa4", "movs r0,#0x9", ""),
    ("SG-28", "PANEL-A1-07", "instr", "0800b4ec", "0800aaa4", "movs r2,#0x1", ""),
    ("SG-29", "PANEL-A1-07", "instr", "0800b4ee", "0800aaa4", "movs r1,#0x0", ""),
    ("SG-30", "PANEL-A1-07", "instr", "0800b4f0", "0800aaa4", "movs r0,#0x9", ""),
    ("SG-31", "PANEL-A1-08", "instr", "0800b576", "0800aaa4", "movs r2,#0x1", ""),
    ("SG-32", "PANEL-A1-08", "instr", "0800b578", "0800aaa4", "movs r1,#0x0", ""),
    ("SG-33", "PANEL-A1-08", "instr", "0800b57a", "0800aaa4", "movs r0,#0x9", ""),
    ("SG-34", "PANEL-A1-23", "instr", "0800b806", "0800aaa4", "movs r2,#0x1", ""),
    ("SG-35", "PANEL-A1-23", "instr", "0800b808", "0800aaa4", "movs r1,#0x0", ""),
    ("SG-36", "PANEL-A1-23", "instr", "0800b80a", "0800aaa4", "movs r0,#0x9", ""),
    ("SG-37", "PANEL-A1-23", "instr", "0800b822", "0800aaa4", "movs r2,#0x0", ""),
    ("SG-38", "PANEL-A1-23", "instr", "0800b824", "0800aaa4", "mov r1,r2", ""),
    ("SG-39", "PANEL-A1-23", "instr", "0800b826", "0800aaa4", "movs r0,#0x9", ""),
    ("SG-40", "PANEL-A1-23", "instr", "0800b894", "0800aaa4", "movs r2,#0x1", ""),
    ("SG-41", "PANEL-A1-23", "instr", "0800b89a", "0800aaa4", "movs r1,#0x0", ""),
    ("SG-42", "PANEL-A1-23", "instr", "0800b89c", "0800aaa4", "movs r0,#0x9", ""),
    ("D-S-03", "SERIALIZER", "decomp", "decompiled/080098ec.c", "17", "FUN_08009a4c(0xee);", "frame prefix 5A 5A 5A EE"),
    ("D-S-04", "SERIALIZER", "decomp", "decompiled/080098ec.c", "18", "FUN_08009a4c(0x51);", "frame byte 0x51"),
    ("D-S-05", "SERIALIZER", "decomp", "decompiled/080098ec.c", "26", "FUN_08009a4c(8);", "8 payload bytes"),
    ("D-I-05", "USART1-IRQ", "decomp", "decompiled/08009c04.c", "2", "void app_vector_53(void)", "Ghidra name for 0x08009c04"),

    # ---------------- IRQ trio context: USART3 vector handler (classification is Track B) ----------------
    ("IRQ-01", "IRQ-TRIO", "instr", "08009cd8", "08009cd8", "push {r4,lr}", ""),
    ("IRQ-02", "IRQ-TRIO", "instr", "08009ce2", "08009cd8", "bl 0x08009d2a", "08009d2a:UNCONDITIONAL_CALL"),
    ("IRQ-03", "IRQ-TRIO", "instr", "08009cf6", "08009cd8", "movs r1,#0x6", ""),
    ("IRQ-04", "IRQ-TRIO", "instr", "08009cf8", "08009cd8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),

    # ---------------- whole-listing xref closures (negative claims) ----------------
    ("X-01", "BLOB-XREF", "xref", "200019a6", "08006e0e,0800877a,0800a968,0800a9ae", "", "every listing row referencing 0x200019a6"),
    ("X-02", "G2-XREF", "xref", "200019e8", "08006c64,080085bc,0800a680,0800a69e", "", "every listing row referencing 0x200019e8"),
    ("X-03", "G0FLAGS-XREF", "xref", "200019da", "08006e90,08006f6c,08009c8a,08009c90,08009c94,08009c9a", "", "every listing row referencing 0x200019da (G0[2])"),
    ("X-04", "G0B3-XREF", "xref", "200019db", "08006c5e,0800b10e,0800b7fe", "", "every listing row referencing 0x200019db (G0[3])"),
    ("X-05", "G0B1-XREF", "xref", "200019d9", "08006c44,0800858c,0800a580,0800a58e,0800a60c", "", "every listing row referencing 0x200019d9 (G0[1])"),
    ("X-06", "G1GATE-XREF", "xref", "200019e6", "08006c5c,08006f5c,080089f0,080089f6,08008a3e,080099a6,0800a0c8,0800a0d0,0800a134,0800b800,0800b804,0800b890", "", "every listing row referencing 0x200019e6 (G1[6])"),

    # ---------------- flash byte runs ----------------
    ("M-01", "FLASH-RUN", "bytes", "0800c55c", "50", "00" * 50, "factory 50-byte blob template (all zero)"),
]

# Expected claim labels (every claim gets exactly one label in the doc tables)
# label vocabulary: VERIFIED_STATIC | HYPOTHESIS | UNKNOWN-name


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def norm(s: str) -> str:
    return " ".join(s.split())


class Listing:
    def __init__(self, path: Path):
        self.rows = []
        self.by_addr = {}
        with path.open(encoding="utf-8") as fh:
            header = fh.readline()
            assert header.startswith("address\tfunction\tinstruction\treferences"), header
            for lineno, line in enumerate(fh, start=2):
                parts = line.rstrip("\n").split("\t")
                while len(parts) < 4:
                    parts.append("")
                addr, func, instr, refs = parts[:4]
                row = {"line": lineno, "addr": addr, "func": func, "instr": instr.strip(), "refs": refs.strip()}
                self.rows.append(row)
                self.by_addr[addr] = row


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--emit", action="store_true")
    ap.add_argument("--check-doc", action="store_true")
    args = ap.parse_args()

    data = FLASH.read_bytes()
    listing = Listing(LISTING)

    def flash_u32(addr_hex: str):
        off = int(addr_hex, 16) - FLASH_BASE
        return int.from_bytes(data[off:off + 4], "little")

    errors = []
    out_rows = []
    claim_counts = {}
    seen_ids = set()

    for spec in SPEC:
        cid, claim, kind, a, b, c, d = spec
        if cid in seen_ids:
            errors.append(f"duplicate cite id {cid}")
            continue
        seen_ids.add(cid)
        claim_counts[claim] = claim_counts.get(claim, 0) + 1
        label = "VERIFIED_STATIC"

        if kind == "instr":
            row = listing.by_addr.get(a)
            if row is None:
                errors.append(f"{cid}: listing.tsv has no address {a}")
                continue
            if row["func"] != b:
                errors.append(f"{cid}: {a} enclosing function {row['func']} != {b}")
            if norm(row["instr"]) != norm(c):
                errors.append(f"{cid}: {a} instruction {row['instr']!r} != {c!r}")
            if d == "":
                if row["refs"] != "":
                    errors.append(f"{cid}: {a} expected empty refs, got {row['refs']!r}")
            elif d not in row["refs"]:
                errors.append(f"{cid}: {a} refs {row['refs']!r} missing {d!r}")
            if not row["addr"].startswith("080"):
                errors.append(f"{cid}: unexpected addr {a}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": "verified-run/evidence/listing.tsv",
                "locator": f"line {row['line']}; addr {row['addr']}",
                "enclosing_function": row["func"],
                "expected": row["instr"],
                "refs_or_note": row["refs"],
                "label": label,
            })

        elif kind == "lit":
            expected = int(b, 16)
            actual = flash_u32(a)
            if actual != expected:
                errors.append(f"{cid}: flash literal @{a} = {actual:08x}, expected {expected:08x}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": "verified-run/input/flash_64k.bin",
                "locator": f"offset 0x{int(a,16)-FLASH_BASE:x}; addr {a}",
                "enclosing_function": "",
                "expected": f"u32 = 0x{expected:08x}",
                "refs_or_note": d,
                "label": label,
            })

        elif kind == "bytes":
            addr = int(a, 16)
            off = addr - FLASH_BASE
            length = int(b)
            actual = data[off:off + length].hex()
            if actual != c:
                errors.append(f"{cid}: flash bytes @{a} [{length}] = {actual}, expected {c}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": "verified-run/input/flash_64k.bin",
                "locator": f"offset 0x{off:x}; addr {a}; len {length}",
                "enclosing_function": "",
                "expected": actual,
                "refs_or_note": d,
                "label": label,
            })

        elif kind == "xref":
            expected_addrs = sorted(x.strip() for x in b.split(",") if x.strip())
            got = sorted(row["addr"] for row in listing.rows if a in row["refs"])
            if got != expected_addrs:
                errors.append(f"{cid}: refs containing {a!r} = {got}, expected {expected_addrs}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": "verified-run/evidence/listing.tsv",
                "locator": f"all rows; refs contains {a}",
                "enclosing_function": "",
                "expected": ",".join(expected_addrs),
                "refs_or_note": d,
                "label": label,
            })

        elif kind == "decomp":
            path = EVID / a
            lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
            lineno = int(b)
            if lineno < 1 or lineno > len(lines):
                errors.append(f"{cid}: {a} has no line {lineno}")
                continue
            text = lines[lineno - 1]
            if c not in text:
                errors.append(f"{cid}: {a}:{lineno} = {text!r} does not contain {c!r}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": f"verified-run/evidence/{a}",
                "locator": f"line {lineno}",
                "enclosing_function": "",
                "expected": text.strip(),
                "refs_or_note": d,
                "label": label,
            })

        elif kind == "sha":
            path = REPO / "verified-run" / a
            actual = sha256(path)
            if actual != b:
                errors.append(f"{cid}: sha256({a}) = {actual}, expected {b}")
            out_rows.append({
                "cite_id": cid, "claim_id": claim, "kind": kind,
                "source": f"verified-run/{a}",
                "locator": "sha256",
                "enclosing_function": "",
                "expected": actual,
                "refs_or_note": d,
                "label": label,
            })
        else:
            errors.append(f"{cid}: unknown kind {kind}")

    if errors:
        print(f"FAIL: {len(errors)} citation error(s)")
        for e in errors:
            print("  -", e)
        return 1

    print(f"OK: {len(out_rows)} citations verified against listing.tsv / flash_64k.bin / decompiled/*.c")
    for claim in sorted(claim_counts):
        print(f"  {claim:14s} {claim_counts[claim]:3d}")
    print("input sha256:")
    print("  listing.tsv        ", sha256(LISTING))
    print("  flash_64k.bin      ", sha256(FLASH))
    print("  ghidra_functions.csv", sha256(EVID / "ghidra_functions.csv"))

    if args.emit:
        CSV_OUT.parent.mkdir(parents=True, exist_ok=True)
        with CSV_OUT.open("w", newline="", encoding="utf-8") as fh:
            w = csv.DictWriter(
                fh,
                fieldnames=["cite_id", "claim_id", "kind", "source", "locator",
                            "enclosing_function", "expected", "refs_or_note", "label"],
            )
            w.writeheader()
            for r in out_rows:
                w.writerow(r)
        print(f"wrote {CSV_OUT.relative_to(REPO)} ({len(out_rows)} rows)")

    if args.check_doc:
        if not DOC.exists():
            print(f"WARN: doc {DOC} not found; skipping --check-doc")
        else:
            doc = DOC.read_text(encoding="utf-8")
            import re
            refs = set(re.findall(r"\[([A-Z0-9]+(?:-[A-Z0-9]+)+)\]", doc))
            missing = sorted(i for i in seen_ids if i not in refs)
            unknown = sorted(r for r in refs if r not in seen_ids and r.startswith(("C-", "R-", "A1", "A2", "B1", "B2", "S-", "I-", "U2-", "K-", "PP-", "PM", "MA-", "PB8", "LK-", "BK-", "V-", "L-", "M-", "D-", "U-", "P-")))
            if missing:
                errors.append(f"doc does not reference cite ids: {', '.join(missing)}")
            if unknown:
                errors.append(f"doc references unknown cite ids: {', '.join(unknown)}")
            if errors:
                print("FAIL --check-doc:")
                for e in errors:
                    print("  -", e)
                return 1
            print(f"OK --check-doc: all {len(seen_ids)} cite ids appear in {DOC.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
