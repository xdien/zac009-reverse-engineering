#!/usr/bin/env python3
"""Verify Track B (USART3 + remaining input-source candidates) citations.

All evidence is static: verified-run/evidence/listing.tsv,
verified-run/input/flash_64k.bin, verified-run/evidence/ghidra_functions.csv and
verified-run/evidence/decompiled/*.c. No hardware is touched.

Usage:
  python3 python-zac009/tools/verify_track_b_citations.py --write
  python3 python-zac009/tools/verify_track_b_citations.py --check
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VR = ROOT / "verified-run"
LISTING = VR / "evidence" / "listing.tsv"
FLASH = VR / "input" / "flash_64k.bin"
GHIDRA = VR / "evidence" / "ghidra_functions.csv"
DOC = ROOT / "python-zac009" / "docs" / "input-source-track-b-evidence.md"
CSV_OUT = ROOT / "python-zac009" / "docs" / "input-source-track-b-citations.csv"
BASE = 0x08000000

# ---------------------------------------------------------------- evidence load
FLASH_BYTES = FLASH.read_bytes()


def u32(vaddr: int) -> int:
    return struct.unpack_from("<I", FLASH_BYTES, vaddr - BASE)[0]


def bytes_at(vaddr: int, n: int) -> str:
    return FLASH_BYTES[vaddr - BASE:vaddr - BASE + n].hex()


ROWS: dict[str, tuple[int, str, str, str]] = {}
ALL_ROWS: list[tuple[int, str, str, str, str]] = []
for lineno, line in enumerate(LISTING.read_text().splitlines(), 1):
    if lineno == 1:
        continue
    parts = line.split("\t")
    if len(parts) < 4:
        parts += [""] * (4 - len(parts))
    addr, fn, instr, refs = parts[:4]
    ROWS[addr] = (lineno, fn, instr, refs)
    ALL_ROWS.append((lineno, addr, fn, instr, refs))

REF_ADDRS: dict[str, set[str]] = {}
for _ln, _addr, _fn, _instr, _refs in ALL_ROWS:
    for tok in _refs.replace(";", " ").split():
        REF_ADDRS.setdefault(tok.split(":")[0], set()).add(_addr)

GHIDRA_ROWS: dict[str, list[str]] = {}
for i, line in enumerate(GHIDRA.read_text().splitlines()):
    if i == 0:
        continue
    p = line.split(",")
    GHIDRA_ROWS[p[0]] = p


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def lines_of(rel: str) -> list[str]:
    return (VR / "evidence" / "decompiled" / rel).read_text().splitlines()

# ----------------------------------------------------------------------- specs
# (cite_id, claim_id, relpath, expected_sha256, note)
SHA_SPEC = [
    ("P-01", "PROV", "evidence/listing.tsv",
     "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
     "primary listing; 15706 lines; md5 6d06a791b563bf010f8f73779cb587e0"),
    ("P-02", "PROV", "input/flash_64k.bin",
     "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
     "flash image"),
    ("P-03", "PROV", "evidence/ghidra_functions.csv",
     "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
     "function table"),
    ("P-04", "PROV", "evidence/decompiled/0800569c.c",
     "aaf4f1ea6aa08e4fddb92ffc98938906b136a56e8e328512ea5c224a39241c36",
     "bad-instruction decompilation file pinned for warning citations"),
    ("P-05", "PROV", "evidence/decompiled/08007d78.c",
     "437d52aa57fe1783d089cc938cd70fc4ebcdac18d3d81680c4d8a89704af91a5",
     "shared frame collector pinned for tag/lock citations"),
]

# (cite_id, claim_id, addr, expect_fn, corrected_enclosing_or_None, refs_substr_or_None, note)
INSTR_SPEC = [
    # --- USART3 initialization wiring
    ("I-01", "US3-INIT", "08008e68", "08008cc4", None, "08009ab8:UNCONDITIONAL_CALL",
     "app_init calls USART3/peripheral init"),
    ("I-02", "US3-INIT", "08009ab8", "08009ab8", None, None, "init entry"),
    ("I-03", "US3-INIT", "08009acc", "08009ab8", None, "08009bf0:READ", "GPIOA base"),
    ("I-04", "US3-INIT", "08009ad2", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-05", "US3-INIT", "08009ae0", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-06", "US3-INIT", "08009aea", "08009ab8", None, "08009bf4:READ", "GPIOB base"),
    ("I-07", "US3-INIT", "08009af0", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-08", "US3-INIT", "08009b0a", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-09", "US3-INIT", "08009b18", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-10", "US3-INIT", "08009b24", "08009ab8", None, "0800658c:UNCONDITIONAL_CALL", "GPIO config"),
    ("I-11", "US3-INIT", "08009b3a", "08009ab8", None, None, "control bits 0x000c (RE|TE) into CR1 OR"),
    ("I-12", "US3-INIT", "08009b3c", "08009ab8", None, None, "store 0x000c at param_2+0xa"),
    ("I-13", "US3-INIT", "08009b40", "08009ab8", None, None, "baud 57600 = 0xE100"),
    ("I-14", "US3-INIT", "08009b44", "08009ab8", None, None, "store baud in init struct"),
    ("I-15", "US3-INIT", "08009b46", "08009ab8", None, "08009bf8:READ", "USART1 base 0x40013800"),
    ("I-16", "US3-INIT", "08009b4c", "08009ab8", None, "08009da0:UNCONDITIONAL_CALL", "init USART1"),
    ("I-17", "US3-INIT", "08009b52", "08009ab8", None, "08009bfc:READ", "USART2 base 0x40004400"),
    ("I-18", "US3-INIT", "08009b58", "08009ab8", None, "08009da0:UNCONDITIONAL_CALL", "init USART2"),
    ("I-19", "US3-INIT", "08009b5e", "08009ab8", None, "08009c00:READ", "USART3 base 0x40004800"),
    ("I-20", "US3-INIT", "08009b64", "08009ab8", None, "08009da0:UNCONDITIONAL_CALL", "init USART3"),
    ("I-21", "US3-INIT", "08009b68", "08009ab8", None, None, "flag descriptor 0x525 = CR1 bit5 (RXNEIE) + SR bit5 (RXNE)"),
    ("I-22", "US3-INIT", "08009b72", "08009ab8", None, "08009d6a:UNCONDITIONAL_CALL", "set RXNEIE USART1"),
    ("I-23", "US3-INIT", "08009b7c", "08009ab8", None, "08009d6a:UNCONDITIONAL_CALL", "set RXNEIE USART2"),
    ("I-24", "US3-INIT", "08009b86", "08009ab8", None, "08009d6a:UNCONDITIONAL_CALL", "set RXNEIE USART3"),
    ("I-25", "US3-INIT", "08009b8e", "08009ab8", None, "08009d04:UNCONDITIONAL_CALL", "enable UE USART1"),
    ("I-26", "US3-INIT", "08009b96", "08009ab8", None, "08009d04:UNCONDITIONAL_CALL", "enable UE USART2"),
    ("I-27", "US3-INIT", "08009b9e", "08009ab8", None, "08009d04:UNCONDITIONAL_CALL", "enable UE USART3"),
    ("I-28", "US3-INIT", "08009ba2", "08009ab8", None, None, "IRQ number 0x25 = 37 (USART1)"),
    ("I-29", "US3-INIT", "08009bb6", "08009ab8", None, "080079cc:UNCONDITIONAL_CALL", "NVIC enable IRQ37"),
    ("I-30", "US3-INIT", "08009bba", "08009ab8", None, None, "IRQ number 0x26 = 38 (USART2)"),
    ("I-31", "US3-INIT", "08009bce", "08009ab8", None, "080079cc:UNCONDITIONAL_CALL", "NVIC enable IRQ38"),
    ("I-32", "US3-INIT", "08009bd2", "08009ab8", None, None, "IRQ number 0x27 = 39 (USART3)"),
    ("I-33", "US3-INIT", "08009be6", "08009ab8", None, "080079cc:UNCONDITIONAL_CALL", "NVIC enable IRQ39"),
    # --- USART3 RX handler and tag 6
    ("I-40", "US3-RX", "08009cd8", "08009cd8", None, None, "USART3 handler entry"),
    ("I-41", "US3-RX", "08009cda", "08009cd8", None, "08009d00:READ", "USART3 base 0x40004800"),
    ("I-42", "US3-RX", "08009cdc", "08009cd8", None, None, "0x525 flag descriptor"),
    ("I-43", "US3-RX", "08009ce2", "08009cd8", None, "08009d2a:UNCONDITIONAL_CALL", "probe RXNE"),
    ("I-44", "US3-RX", "08009ce6", "08009cd8", None, None, "branch if no RXNE"),
    ("I-45", "US3-RX", "08009cec", "08009cd8", None, "08009e5c:UNCONDITIONAL_CALL", "read DR"),
    ("I-46", "US3-RX", "08009cf0", "08009cd8", None, None, "mask byte"),
    ("I-47", "US3-RX", "08009cf6", "08009cd8", None, None, "source tag = 6"),
    ("I-48", "US3-RX", "08009cf8", "08009cd8", None, "08007d78:UNCONDITIONAL_CALL", "feed shared collector"),
    ("I-49", "US3-RX", "08009cfc", "08009cd8", None, None, "return when no RXNE"),
    # --- shared collector tag/lock/flag edges
    ("I-50", "US3-RX", "08007d7c", "08007d78", None, "20000166:READ", "read lock flag state+8"),
    ("I-51", "US3-RX", "08007d82", "08007d78", None, "20000170:READ", "read current source tag state+0x12"),
    ("I-52", "US3-RX", "08007d88", "08007d78", None, "20000170:WRITE", "only writer of source tag state+0x12"),
    ("I-53", "US3-RX", "08007dc2", "08007d78", None, "20000167:WRITE", "sets ready flag state+9"),
    ("I-54", "US3-RX", "08007e5c", "08007d78", None, "20000166:WRITE", "sets state+8 for non-USART1 tags"),
    ("I-55", "US3-RX", "08007e62", "08007d78", None, "20000167:WRITE", "sets state+9 for USART1 tag"),
    # --- USART3 TX primitive
    ("I-56", "US3-TX", "08009a90", "08009a90", None, None, "USART3 TX entry"),
    ("I-57", "US3-TX", "08009a92", "08009a90", None, "08009ab4:READ", "USART3 base from literal 0x08009ab4"),
    ("I-58", "US3-TX", "08009a96", "08009a90", None, "40004800:PARAM", "base passed as USART3"),
    ("I-59", "US3-TX", "08009a98", "08009a90", None, "08009e64:UNCONDITIONAL_CALL", "write DR"),
    ("I-60", "US3-TX", "08009a9c", "08009a90", None, None, "test mask 0x40 = TC"),
    ("I-61", "US3-TX", "08009aa0", "08009a90", None, "08009d1c:UNCONDITIONAL_CALL", "poll SR"),
    ("I-62", "US3-TX", "08009aa6", "08009a90", None, None, "loop until TC"),
    ("I-63", "US3-TX", "08009aac", "08009a90", None, None, "delay argument 100"),
    ("I-64", "US3-TX", "08009aae", "08009a90", None, "08006168:UNCONDITIONAL_JUMP", "tail delay; 08006168 has no decompile file"),
    ("I-65", "US3-TX", "08009e64", "08009e64", None, None, "DR write helper entry"),
    ("I-66", "US3-TX", "08009e68", "08009e64", None, None, "lower 9 bits to offset +4 (DR)"),
    ("I-67", "US3-TX", "08009d1c", "08009d1c", None, None, "SR poll helper entry"),
    ("I-68", "US3-TX", "08009d20", "08009d1c", None, None, "read SR at offset 0"),
    ("I-69", "US3-TX", "08009d22", "08009d1c", None, None, "tst SR with mask"),
    # --- USART3 TX callers / corrected enclosing functions
    ("I-70", "US3-TX", "08005750", "", None, None, "true function start; listing function column blank; corrected enclosing = 08005750"),
    ("I-71", "US3-TX", "08005792", "0800569c", "08005750", "08009a90:UNCONDITIONAL_CALL", "corrected enclosing 08005750"),
    ("I-72", "US3-TX", "080057d0", "0800569c", "08005750", "08009a90:UNCONDITIONAL_CALL", "corrected enclosing 08005750"),
    ("I-73", "US3-TX", "080057e2", "0800569c", "08005750", "0800614e:UNCONDITIONAL_CALL", "0x6e (110) ms delay after 0x30-byte chunk"),
    ("I-74", "US3-TX", "080057f0", "", None, None, "second unlisted function start; dead branch target"),
    ("I-75", "US3-TX", "08005836", "", "080057f0", "080058c4:UNCONDITIONAL_CALL", "corrected enclosing 080057f0"),
    ("I-76", "US3-TX", "08005892", "", "080057f0", "080058c4:UNCONDITIONAL_CALL", "corrected enclosing 080057f0"),
    ("I-77", "US3-TX", "080058c4", "080058c4", None, None, "real function 080058c4 entry"),
    ("I-78", "US3-TX", "080058ce", "080058c4", None, "20000170:READ", "reads source tag state+0x12"),
    ("I-79", "US3-TX", "080058e2", "080058c4", None, "08009a90:UNCONDITIONAL_CALL", "USART3 TX via 08009a90"),
    ("I-80", "US3-TX", "08005954", "080058c4", None, "08009a90:UNCONDITIONAL_CALL", "USART3 TX via 08009a90"),
    # --- response dispatch by source tag
    ("I-81", "US3-TX", "08009888", "0800982c", None, "20000170:READ", "reads source tag state+0x12"),
    ("I-82", "US3-TX", "080098a0", "0800982c", None, None, "case tag=0 -> USB path"),
    ("I-83", "US3-TX", "080098ac", "0800982c", None, "08009fdc:UNCONDITIONAL_JUMP", "tag0 tail-call USB sender"),
    ("I-84", "US3-TX", "080098b0", "0800982c", None, None, "case tag=3,4,5 -> 080057f0 path"),
    ("I-85", "US3-TX", "080098bc", "0800982c", None, "080057f0:UNCONDITIONAL_JUMP", "dead tag3/4/5 tail-call to 080057f0"),
    ("I-86", "US3-TX", "080098c0", "0800982c", None, None, "case tag=6 -> USART3 path"),
    ("I-87", "US3-TX", "080098cc", "0800982c", None, "08005750:UNCONDITIONAL_JUMP", "tag6 tail-call to USART3 chunk sender 08005750"),
    ("I-88", "US3-TX", "080098d2", "0800982c", None, "08009a04:UNCONDITIONAL_CALL", "default path (incl tag2) uses 08009a04 (USART1 TX)"),
    ("I-88B", "US3-TX", "0800988c", "0800982c", None, None, "tag3 check (would route to 080057f0)"),
    ("I-88C", "US3-TX", "08009890", "0800982c", None, None, "tag4 check (would route to 080057f0)"),
    ("I-88D", "US3-TX", "08009894", "0800982c", None, None, "tag5 check (would route to 080057f0)"),
    ("I-88E", "US3-TX", "08009898", "0800982c", None, None, "tag6 check (routes to 08005750 = USART3)"),
    ("I-88F", "US3-TX", "0800989c", "0800982c", None, None, "fallthrough default tag class (incl 2)"),
    # --- shared response/reply helpers and buffers
    ("I-89", "US3-TX", "08009a06", "08009a04", None, "08009a20:READ", "08009a04 USART1 base literal 0x40013800"),
    ("I-90", "US3-TX", "08009a0c", "08009a04", None, "08009e64:UNCONDITIONAL_CALL", "08009a04 writes via 08009e64"),
    ("I-91", "US3-TX", "08009a4e", "08009a4c", None, "08009a6c:READ", "08009a4c USART2 base"),
    ("I-92", "US3-TX", "08009a72", "08009a70", None, "08009a8c:READ", "08009a70 USART1 base used by panel A1/A2 reply"),
    ("I-93", "US3-TX", "08009a54", "08009a4c", None, "08009e64:UNCONDITIONAL_CALL", "08009a4c writes via 08009e64 (USART2 poll also uses 08009d1c at 08009a5c)"),
    ("I-94", "US3-TX", "08009a78", "08009a70", None, "08009e64:UNCONDITIONAL_CALL", "08009a70 writes via 08009e64"),
    # --- init helper semantics
    ("I-95", "US3-INIT", "08009d08", "08009d04", None, None, "load CR1"),
    ("I-96", "US3-INIT", "08009d0a", "08009d04", None, None, "OR 0x2000 = UE"),
    ("I-97", "US3-INIT", "08009d6c", "08009d6a", None, None, "0x96a constant unused/return"),
    ("I-98", "US3-INIT", "08009d70", "08009d6a", None, None, "register selector bits 5..7"),
    ("I-99", "US3-INIT", "08009d74", "08009d6a", None, None, "bit index = low 5 bits"),
    ("I-100", "US3-INIT", "08009d7a", "08009d6a", None, None, "mask = 1 << low5"),
    ("I-101", "US3-INIT", "08009d90", "08009d6a", None, None, "selector 1 -> CR1 (+0xc)"),
    # --- DA/BRR helper param offsets and USART1 special case
    ("I-102", "US3-INIT", "08009db0", "08009da0", None, None, "load CR1/CR2/CR3 OR inputs"),
    ("I-103", "US3-INIT", "08009ddc", "08009da0", None, None, "compare against USART1 base (DAT_08009e58)"),
    ("I-104", "US3-INIT", "08009dea", "08009da0", None, None, "BRR integer computation uses 25/100 scale"),
    # --- AT path trigger sites / USART1 TX
    ("I-110", "AT", "0800a75a", "0800a1a0", None, "080087fc:UNCONDITIONAL_CALL", "A1 field3=0x41 calls AT helper"),
    ("I-111", "AT", "0800a756", "0800a1a0", None, "0800aa3c:READ", "AT name literal pointer = 0x08008015 ['DSP Audio']"),
    ("I-112", "AT", "0800a7a0", "0800a1a0", None, "080087fc:UNCONDITIONAL_CALL", "A1 field3=0x42 calls AT helper"),
    ("I-113", "AT", "0800a75e", "0800a1a0", None, "2000016d:READ", "checks AT success flag state+0xf == 1"),
    ("I-114", "AT", "0800864e", "0800802c", None, "080087fc:UNCONDITIONAL_CALL", "A2 handler calls AT helper"),
    ("I-115", "AT", "08007f40", "08007f20", None, "08009a24:UNCONDITIONAL_CALL", "sends bytes via USART1 TX helper 08009a24"),
    ("I-116", "AT", "08007f38", "08007f20", None, "08005156:UNCONDITIONAL_CALL", "memset 0x20000732, 0x50"),
    ("I-117", "AT", "08007f36", "08007f20", None, "20000732:PARAM", "echo buffer base read (symbol DAT_08007fd4)"),
    ("I-118", "AT", "08007f8c", "08007f20", None, "08005192:UNCONDITIONAL_CALL", "memcmp echo buffer at running offset"),
    ("I-119", "AT", "08009a26", "08009a24", None, "08009a48:READ", "USART1 TX 08009a24 base literal 0x40013800"),
    ("I-120", "AT", "0800a754", "0800a1a0", None, None, "A1 0x41 branch loads params r2=1 r1=[aa3c] r0=0"),
    ("I-121", "AT", "0800a79c", "0800a1a0", None, None, "A1 0x42 branch loads params r2=1 r1=buffer r0=0"),
    ("I-122", "AT", "080095dc", "08009558", None, "20000182:WRITE", "TIM2 stores incremented 0x20000182 timeout counter"),
    ("I-122B", "AT", "080095d6", "08009558", None, "20000182:READ", "TIM2 loads timeout counter 0x20000182"),
    ("I-123", "AT", "08007f68", "08007f20", None, "20000182:READ", "reads TIM2 timeout counter"),
    # --- local key hardware source + preset branch
    ("I-130", "KEYS", "0800720c", "0800720c", None, None, "key scan entry"),
    ("I-131", "KEYS", "08007216", "0800720c", None, "40010c00:PARAM", "GPIOB base for IDR"),
    ("I-132", "KEYS", "08007218", "0800720c", None, "08006690:UNCONDITIONAL_CALL", "read GPIOB IDR"),
    ("I-133", "KEYS", "08007226", "0800720c", None, "0800617e:UNCONDITIONAL_CALL", "20 ms re-read compare"),
    ("I-134", "KEYS", "08007238", "0800720c", None, None, "and r0,r0,#0xc000 (PB15/PB14 mask)"),
    ("I-135", "KEYS", "08007090", "08007090", None, None, "key decoder entry"),
    ("I-136", "KEYS", "0800709a", "08007090", None, "080071e8:READ", "state base load"),
    ("I-137", "KEYS", "08007190", "08007090", None, None, "test key == 0x8000"),
    ("I-138", "KEYS", "080071a4", "08007090", None, "200019d8:READ", "read G0[0] for local toggle"),
    ("I-139", "KEYS", "080071a6", "08007090", None, None, "if G0[0]==1 set 3 else set 1"),
    ("I-140", "KEYS", "080071aa", "08007090", None, "200019d8:WRITE", "write G0[0]=1 or 3"),
    ("I-141", "KEYS", "080071b0", "08007090", None, "200019d8:WRITE", "persist path begins store G0[0]"),
    ("I-142", "KEYS", "080071ba", "08007090", None, "08006b48:UNCONDITIONAL_CALL", "write EEPROM offset 0x390 length 8"),
    ("I-143", "KEYS", "080071c0", "08007090", None, "0800a0c0:UNCONDITIONAL_CALL", "apply mode switch"),
    ("I-144", "KEYS", "080071c8", "08007090", None, "20000003:WRITE", "save applied mode shadow"),
    ("I-145", "KEYS", "08007166", "08007090", None, "2000020c:WRITE", "key 0x4000 writes preset index"),
    ("I-146", "KEYS", "080071d2", "08007090", None, "2000020c:READ", "preset index read in key branch"),
    ("I-147", "KEYS", "0800c3dc", "0800c1ec", None, "08007370:UNCONDITIONAL_CALL", "main calls preset loader"),
    # --- PC13 polling input (no consumer)
    ("I-148", "PC13", "0800c37c", "0800c1ec", None, "0800c454:READ", "literal 0x40011000 = GPIOC"),
    ("I-149", "PC13", "0800c37e", "0800c1ec", None, "08006690:UNCONDITIONAL_CALL", "read GPIOC IDR"),
    ("I-150", "PC13", "0800c386", "0800c1ec", None, "2000000c:READ", "PC13 high branch reads counter"),
    ("I-151", "PC13", "0800c38c", "0800c1ec", None, "2000000c:WRITE", "increment high counter"),
    ("I-151B", "PC13", "0800c392", "0800c1ec", None, "2000000c:WRITE", "clamp high counter"),
    ("I-152", "PC13", "0800c396", "0800c1ec", None, "2000000a:WRITE", "clear low counter"),
    ("I-153", "PC13", "0800c398", "0800c1ec", None, "08007250:UNCONDITIONAL_CALL", "only side effect: LED/preset pattern update"),
    ("I-154", "PC13", "0800c3e6", "0800c1ec", None, "2000000c:WRITE", "clear high counter"),
    ("I-155", "PC13", "0800c3e8", "0800c1ec", None, "2000000a:READ", "PC13 low branch reads counter"),
    ("I-156", "PC13", "0800c3ee", "0800c1ec", None, "2000000a:WRITE", "increment low counter"),
    ("I-156B", "PC13", "0800c3f4", "0800c1ec", None, "2000000a:WRITE", "clamp low counter"),
    # --- local key -> main preset load path
    ("I-157", "KEYS", "0800c3c6", "0800c1ec", None, "2000020c:READ", "main reads preset index"),
    ("I-158", "KEYS", "0800c3e2", "0800c1ec", None, "2000020c:WRITE", "main resets preset index after load"),
    ("I-159", "KEYS", "0800c3c4", "0800c1ec", None, "2000022f:READ", "main combines 0x2000022f with preset index"),
    # --- EXTI input handlers (shared boot/app state)
    ("I-160", "EXTI", "080061e0", "080061e0", None, None, "EXTI0 (IRQ6) handler entry"),
    ("I-161", "EXTI", "0800620a", "080061e0", None, "20000036:WRITE", "writes shared state at 0x20000036"),
    ("I-162", "EXTI", "08006216", "080061e0", None, "2000003c:READ", "updates shared counter 0x2000003c"),
    ("I-163", "EXTI", "0800621a", "080061e0", None, "2000003c:WRITE", "writes counter"),
    ("I-164", "EXTI", "080061f8", "080061e0", None, "2000003e:READ", "reads 0x2000003e"),
    ("I-165", "EXTI", "080062a2", "0800628c", None, "08006696:UNCONDITIONAL_CALL", "EXTI1 handler reads GPIOA pin via 08006696"),
    ("I-165B", "EXTI", "080062a0", "0800628c", None, "40010800:PARAM", "GPIOA base"),
    ("I-166", "EXTI", "08006320", "08006320", None, None, "EXTI2 handler entry"),
    ("I-167", "EXTI", "0800634a", "08006320", None, "20000036:WRITE", "writes shared state 0x20000036"),
    ("I-168", "EXTI", "08006338", "08006320", None, "2000003c:READ", "updates 0x2000003c"),
    ("I-169", "EXTI", "0800638c", "0800638c", None, None, "EXTI4 handler entry"),
    ("I-170", "EXTI", "080063b6", "0800638c", None, "20000036:WRITE", "writes shared state 0x20000036"),
    ("I-171", "EXTI", "080063f8", "080063f8", None, None, "EXTI9_5 handler entry (reads G0[0])"),
    ("I-172", "EXTI", "0800624c", "0800624c", None, None, "EXTI15_10 handler entry"),
    ("I-173", "EXTI", "0800625c", "0800624c", None, "08006428:UNCONDITIONAL_CALL", "clear pending helper"),
    ("I-174", "EXTI", "08006404", "080063f8", None, "08006420:READ", "EXTI9_5 reads pointer to G0[0]"),
    ("I-175", "EXTI", "08006406", "080063f8", None, "200019d8:READ", "ONLY EXTI handler that reads G0[0]"),
    ("I-176", "EXTI", "08006408", "080063f8", None, None, "compares G0[0] with 2"),
    ("I-177", "EXTI", "0800640a", "080063f8", None, None, "if G0[0] <= 2 skip"),
    ("I-178", "EXTI", "08006410", "080063f8", None, "20000024:WRITE", "sets RAM flag 0x20000024 when G0[0]>2"),
    ("I-179", "EXTI", "08006418", "080063f8", None, "08006428:UNCONDITIONAL_CALL", "clear EXTI line 5 pending"),
    # --- PB9 mode outputs (cross refs Track A but cited for source->line mechanism)
    ("I-180", "PB9", "0800a0e2", "0800a0c0", None, "0800a160:READ", "GPIOB base for PB9"),
    ("I-181", "PB9", "0800a0e4", "0800a0c0", None, None, "mask 0x200 (PB9)"),
    ("I-182", "PB9", "0800a0e8", "0800a0c0", None, None, "compare mode with 6 (switch range)"),
    ("I-183", "PB9", "0800a0ec", "0800a0c0", None, "0800a102:COMPUTED_JUMP", "tbb jump table on mode"),
    ("I-184", "PB9", "0800a102", "0800a0c0", None, "080066a8:UNCONDITIONAL_CALL", "mode 2 path sets PB9"),
    ("I-185", "PB9", "0800a0f6", "0800a0c0", None, "080066a4:UNCONDITIONAL_CALL", "other modes clear PB9"),
    ("I-186", "PB9", "080066a8", "080066a8", None, None, "set helper: store to GPIOB BSRR (+0x10)"),
    ("I-187", "PB9", "080066a4", "080066a4", None, None, "clear helper: store to GPIOB BRR (+0x14)"),
    ("I-188", "PB9", "080066aa", "080066a8", None, None, "tail return in set helper"),
    # --- I2C bit-bang EEPROM-only
    ("I-190", "I2C", "080067ee", "080067e0", None, None, "address byte 0xa0 (EEPROM write, 7-bit 0x50)"),
    ("I-191", "I2C", "080067f0", "080067e0", None, "08006a68:UNCONDITIONAL_CALL", "send address byte"),
    ("I-192", "I2C", "080069d2", "080069a0", None, None, "address byte 0xa1 (EEPROM read)"),
    ("I-193", "I2C", "080069d4", "080069a0", None, "08006a68:UNCONDITIONAL_CALL", "send address byte"),
    ("I-194", "I2C", "08006a6e", "08006a68", None, "08006aa0:READ", "GPIOB BRR (+0x14) used for bit-bang"),
    ("I-195", "I2C", "08006aa4", "08006aa4", None, None, "bit-bang helper entry"),
    ("I-196", "I2C", "08006aa6", "08006aa4", None, "40010c10:PARAM", "load GPIOB ODR (+0x10) via literal 0x08006ad8; set 0x80 then 0x40"),
    # --- unreachable USB PMA feeder feeding tag 0
    ("I-200", "USB-FEED", "08006198", "08006198", None, None, "08006198 entry; no callers in ghidra CSV"),
    ("I-201", "USB-FEED", "080061b6", "08006198", None, "08007d78:UNCONDITIONAL_CALL", "feeds collector with tag 0"),
    ("I-202", "USB-FEED", "080061a0", "08006198", None, "08007ba0:UNCONDITIONAL_CALL", "reads 0x40 bytes from USB PMA 0x40006000"),
    ("I-203", "USB-FEED", "080061aa", "08006198", None, "08008b0c:UNCONDITIONAL_CALL", "USB helper 08008b0c"),
    # --- bad-instruction decompilation evidence
    ("I-210", "DECOMP-BAD", "0800569c", "0800569c", None, None, "Ghidra-listed function start of merged block"),
    ("I-212", "DECOMP-BAD", "080056bc", "0800569c", None, None, "pointer-table init in 0800569c region"),
    ("I-213", "DECOMP-BAD", "080058c4", "080058c4", None, None, "separately recognized function after unlisted 08005750/080057f0 blocks"),
]

# (cite_id, claim_id, vaddr, expected_hex_u32, note)
LIT_SPEC = [
    ("L-01", "US3-LIT", 0x08009AB4, "0x40004800", "DAT_08009ab4 -> USART3 base 0x40004800 (used in 08009a92)"),
    ("L-02", "US3-LIT", 0x08009BF0, "0x40010800", "GPIOA base in 08009ab8"),
    ("L-03", "US3-LIT", 0x08009BF4, "0x40010C00", "GPIOB base in 08009ab8"),
    ("L-04", "US3-LIT", 0x08009BF8, "0x40013800", "USART1 base in 08009ab8"),
    ("L-05", "US3-LIT", 0x08009BFC, "0x40004400", "USART2 base in 08009ab8"),
    ("L-06", "US3-LIT", 0x08009C00, "0x40004800", "USART3 base in 08009ab8"),
    ("L-07", "US3-LIT", 0x08009D00, "0x40004800", "DAT_08009d00 -> USART3 base in 08009cd8"),
    ("L-08", "US3-LIT", 0x08009E58, "0x40013800", "DAT_08009e58 -> USART1 special case in 08009da0"),
    ("L-09", "US3-LIT", 0x08009A20, "0x40013800", "USART1 base in 08009a04"),
    ("L-10", "US3-LIT", 0x08009A48, "0x40013800", "USART1 base in 08009a24 (AT TX)"),
    ("L-11", "US3-LIT", 0x08009A6C, "0x40004400", "USART2 base in 08009a4c"),
    ("L-12", "US3-LIT", 0x08009A8C, "0x40013800", "USART1 base in 08009a70 (panel reply TX)"),
    ("L-13", "US3-LIT", 0x08007E68, "0x2000015E", "collector state base"),
    ("L-14", "US3-LIT", 0x08007E6C, "0x200007D2", "DD request buffer"),
    ("L-15", "US3-LIT", 0x08007E70, "0x200003F2", "EE (77) request buffer"),
    ("L-16", "AT-LIT", 0x08007FD4, "0x20000732", "AT echo buffer; only literal in flash"),
    ("L-17", "US3-LIT", 0x08007FD8, "0x2000015E", "collector context base"),
    ("L-18", "US3-LIT", 0x080098E4, "0x20000592", "response header buffer base"),
    ("L-19", "US3-LIT", 0x080098E8, "0x2000015E", "collector state base in response sender"),
    ("L-20", "KEYS", 0x08007248, "0x20000202", "key state base"),
    ("L-21", "KEYS", 0x080071E8, "0x20000202", "key state base"),
    ("L-22", "KEYS", 0x0800724C, "0x40010C00", "GPIOB base in 0800720c"),
    ("L-23", "PC13", 0x0800C454, "0x40011000", "GPIOC base in main"),
    ("L-24", "PB9", 0x0800A160, "0x40010C00", "GPIOB base in 0800a0c0"),
    ("L-25", "I2C", 0x08006AA0, "0x40010C14", "GPIOB BRR for I2C bit-bang"),
    ("L-26", "AT-LIT", 0x0800AA3C, "0x08008015", "pointer to ASCII 'DSP Audio'"),
    ("L-27", "AT-LIT", 0x0800AA40, "0x20000186", "A1 field3=0x42 buffer/state pointer"),
    ("L-28", "KEYS", 0x08007348, "0x2000020C", "preset index"),
    ("L-29", "KEYS", 0x08007340, "0x200001B9", "key/LED shadow flag"),
    ("L-30", "KEYS", 0x08007344, "0x2000022F", "preset mix field"),
    ("L-31", "KEYS", 0x080071F4, "0x200001BA", "local key flag"),
    ("L-32", "AT-LIT", 0x080058BC, "0x200003AD", "buffer used by USART3 0x14 chunk loop"),
]

# (cite_id, claim_id, vaddr, nbytes, expected_hex, note)
BYTES_SPEC = [
    ("V-01", "VEC", 0x080050D4, 4, "059c0008", "IRQ37 (USART1) vector -> 0x08009c05"),
    ("V-02", "VEC", 0x080050D8, 4, "319c0008", "IRQ38 (USART2) vector -> 0x08009c31"),
    ("V-03", "VEC", 0x080050DC, 4, "d99c0008", "IRQ39 (USART3) vector -> 0x08009cd9"),
    ("V-04", "VEC", 0x08005058, 4, "e1610008", "IRQ6 (EXTI0) vector -> 0x080061e1"),
    ("V-05", "VEC", 0x0800505C, 4, "8d620008", "IRQ7 (EXTI1) vector -> 0x0800628d"),
    ("V-06", "VEC", 0x08005060, 4, "21630008", "IRQ8 (EXTI2) vector -> 0x08006321"),
    ("V-07", "VEC", 0x08005068, 4, "8d630008", "IRQ10 (EXTI4) vector -> 0x0800638d"),
    ("V-08", "VEC", 0x0800509C, 4, "f9630008", "IRQ23 (EXTI9_5) vector -> 0x080063f9"),
    ("V-09", "VEC", 0x080050B0, 4, "59950008", "IRQ28 (TIM2) vector -> 0x08009559"),
    ("V-10", "VEC", 0x080050E0, 4, "4d620008", "IRQ40 (EXTI15_10) vector -> 0x0800624d"),
    ("S-01", "AT-STR", 0x08008964, 4, "41542b0a", "AT+\\n"),
    ("S-02", "AT-STR", 0x0800896C, 1, "61", "a"),
    ("S-03", "AT-STR", 0x08008970, 3, "2b2b2b", "+++"),
    ("S-04", "AT-STR", 0x08008974, 4, "2b6f6b00", "+ok\\0"),
    ("S-05", "AT-STR", 0x08008978, 8, "41542b52454c440a", "AT+RELD\\n"),
    ("S-06", "AT-STR", 0x08008990, 10, "41542b4641535349440a", "AT+FASSID\\n"),
    ("S-07", "AT-STR", 0x0800899C, 8, "41542b454e544d0a", "AT+ENTM\\n"),
    ("S-08", "AT-STR", 0x080089AC, 11, "41542b4641535349443d00", "AT+FASSID=\\0"),
    ("S-09", "AT-STR", 0x080089B8, 1, "2d", "-"),
    ("S-10", "AT-STR", 0x080089BC, 1, "0a", "\\n"),
    ("S-11", "AT-STR", 0x080089C0, 14, "41542b46544350544f3d3330300a", "AT+FTCPTO=300\\n"),
    ("S-12", "AT-STR", 0x080089D0, 12, "41542b464d4158534b3d310a", "AT+FMAXSK=1\\n"),
    ("S-13", "AT-STR", 0x08008015, 10, "44535020417564696f00", "DSP Audio\\0"),
]

DECOMP_FILE_SHA = {
    "08009da0.c": "05e8acd68d26e11a98fa69618a436423fa8f114a4a18075a2f7701e79e4849bd",
    "08009a90.c": "26d080e800e72637263aaf88f85b9d71e2a5ca7713f0d6cba30fd7b8c1f6dde2",
    "08009e64.c": "2c04792a87ca0bbc7cd573e4e634b0e13863013a22895f15e36b91a07f7d2da1",
    "08009d1c.c": "12f283fe6a525a8fa5e11d3511a3fa89737a7de0d90891973ef42cbf1492b91b",
    "08009cd8.c": "bf1b34926dac02ad725f81b6773ac976681da8148a7c59db32a62c97e7e85f29",
    "08007d78.c": "437d52aa57fe1783d089cc938cd70fc4ebcdac18d3d81680c4d8a89704af91a5",
    "0800569c.c": "aaf4f1ea6aa08e4fddb92ffc98938906b136a56e8e328512ea5c224a39241c36",
    "0800982c.c": "b8aed45ceb5adce3988455ad0871aa67fb0c6830a1495548640351e25922d436",
    "08007f20.c": "e55a961d71efb15674e4e8491700241a9914f0454bf903f7256261caf7b2d198",
    "080087fc.c": "5ab30f05ff6eebf92c00b7af432bfb2fba9ab238828cf1f84bec167fc5c710c4",
    "08006198.c": "6c13f671f316869ac77c8d547c25d60b13fa46012b8d84dc3d3ed707fb96c8ef",
    "0800720c.c": "5f9ad7db298b2a1fc2a62a3ae59bf1b30322a08eb32d188028c160f6acac76ac",
    "0800c1ec.c": "93adfbbbe37cc49e08bd203a19402fa9a3d27562ea55f70d7c4e1a0795561ea1",
    "080067e0.c": "e3f5cbc8b3f8d6d605c57ecf7eccdf65ba518420a60cd8fa66c3508676bb89a3",
    "080069a0.c": "206e5be7feff26b226b9b9d5fcfa2d169dd941ec53cf815bff35bd819fe7d32b",
    "08007090.c": "230f9b156c8900edb56b103c3c9f1e73edc90a4fbb9891c71e2b81aad1fa8653",
    "080063f8.c": "995d190e556592dfc330d924a922949d3814310d29c7955a65ed3a98adbce200",
    "08009c04.c": "d5cf40ee9ed9f66e28312f018ce9bc551d197acc4eb71ba802c632271052d810",
}

# (cite_id, claim_id, relfile, unique substring (first occurrence), enclosing_fn)
DECOMP_SPEC = [
    ("D-01", "US3-INIT", "08009da0.c", "param_1 + 0x10) = *(ushort *)((int)param_2 + 6) |", "08009da0"),
    ("D-02", "US3-INIT", "08009da0.c", "*(ushort *)(param_1 + 0xc) =", "08009da0"),
    ("D-03", "US3-INIT", "08009da0.c", "*(ushort *)(param_2 + 1) | *(ushort *)(param_2 + 2) |", "08009da0"),
    ("D-04", "US3-INIT", "08009da0.c", "*(ushort *)((int)param_2 + 10) | *(ushort *)(param_1 + 0xc) & 0xe9f3", "08009da0"),
    ("D-05", "US3-INIT", "08009da0.c", "*(ushort *)(param_1 + 0x14) = *(ushort *)(param_2 + 3)", "08009da0"),
    ("D-06", "US3-INIT", "08009da0.c", "if (param_1 == DAT_08009e58)", "08009da0"),
    ("D-07", "US3-INIT", "08009da0.c", "uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 1);", "08009da0"),
    ("D-08", "US3-INIT", "08009da0.c", "uVar2 = (uint)(local_18 * 0x19) / (uint)(*param_2 << 2);", "08009da0"),
    ("D-09", "US3-INIT", "08009da0.c", "uVar1 = (ushort)(((uVar2 % 100) * 8 + 0x32) / 100) & 7;", "08009da0"),
    ("D-10", "US3-INIT", "08009da0.c", "*(ushort *)(param_1 + 8) = uVar1 | (ushort)(uVar2 / 100 << 4);", "08009da0"),
    ("D-11", "US3-TX", "08009a90.c", "uVar1 = DAT_08009ab4;", "08009a90"),
    ("D-12", "US3-TX", "08009a90.c", "FUN_08009e64(DAT_08009ab4,param_1);", "08009a90"),
    ("D-13", "US3-TX", "08009a90.c", "iVar3 = FUN_08009d1c(uVar1,0x40);", "08009a90"),
    ("D-14", "US3-TX", "08009a90.c", "for (sVar2 = 100; sVar2 != 0; sVar2 = sVar2 + -1)", "08009a90"),
    ("D-15", "US3-TX", "08009e64.c", "*(ushort *)(param_1 + 4) = (ushort)((uint)(param_2 << 0x17) >> 0x17);", "08009e64"),
    ("D-16", "US3-TX", "08009d1c.c", "return (*param_1 & param_2) != 0;", "08009d1c"),
    ("D-17", "US3-RX", "08009cd8.c", "iVar3 = FUN_08009d2a(DAT_08009d00,0x525);", "08009cd8"),
    ("D-18", "US3-RX", "08009cd8.c", "uVar2 = FUN_08009e5c(uVar1);", "08009cd8"),
    ("D-19", "US3-RX", "08009cd8.c", "FUN_08007d78(uVar2,6);", "08009cd8"),
    ("D-20", "US3-RX", "08009c04.c", "FUN_08007d78(uVar2,2);", "08009c04"),
    ("D-21", "US3-RX", "08007d78.c", "if ((*pcVar1 == '\\x01') && (*(byte *)(DAT_08007e68 + 0x12) != param_2))", "08007d78"),
    ("D-22", "US3-RX", "08007d78.c", "*(char *)(DAT_08007e68 + 0x12) = (char)param_2;", "08007d78"),
    ("D-23", "US3-RX", "08007d78.c", "if (param_1 == 0x77)", "08007d78"),
    ("D-24", "US3-RX", "08007d78.c", "else if (param_1 == 0x55)", "08007d78"),
    ("D-25", "US3-RX", "08007d78.c", "else if ((param_1 == 0xee)", "08007d78"),
    ("D-26", "US3-RX", "08007d78.c", "else if ((param_1 == 0xdd)", "08007d78"),
    ("D-27", "US3-RX", "08007d78.c", "*(undefined *)(iVar4 + 0x11) = 1;", "08007d78"),
    ("D-28", "US3-RX", "08007d78.c", "*(undefined *)(iVar4 + 9) = 1;", "08007d78"),
    ("D-29", "US3-RX", "08007d78.c", "*(undefined *)(iVar4 + 8) = 1;", "08007d78"),
    ("D-30", "US3-TX", "0800569c.c", "/* WARNING: Control flow encountered bad instruction data */", "0800569c"),
    ("D-31", "US3-TX", "0800569c.c", "/* WARNING: Bad instruction - Truncating control flow here */", "0800569c"),
    ("D-32", "US3-TX", "0800569c.c", "halt_baddata();", "0800569c"),
    ("D-33", "US3-TX", "0800569c.c", "unaff_r6 + uVar5", "08005750 merged into 0800569c.c"),
    ("D-34", "US3-TX", "0800569c.c", "uVar5 < 0x30", "08005750 merged into 0800569c.c"),
    ("D-35", "US3-TX", "0800982c.c", "*DAT_080098e4 = 0x77;", "0800982c"),
    ("D-36", "US3-TX", "0800982c.c", "puVar13[3] = 0xee;", "0800982c"),
    ("D-37", "US3-TX", "0800982c.c", "cVar1 = *(char *)(DAT_080098e8 + 0x12);", "0800982c"),
    ("D-38", "US3-TX", "0800982c.c", "FUN_080058c4(0x14,DAT_080058bc);", "0800982c (merged tail-call target code)"),
    ("D-39", "AT", "08007f20.c", "FUN_08005156(DAT_08007fd4,0x50);", "08007f20"),
    ("D-40", "AT", "08007f20.c", "FUN_08009a24();", "08007f20"),
    ("D-41", "AT", "08007f20.c", "FUN_08005192(iVar1 + uVar5,param_2,uVar6);", "08007f20"),
    ("D-42", "AT", "08007f20.c", "FUN_0800614e(200);", "08007f20"),
    ("D-43", "AT", "08007f20.c", "iVar1 = DAT_08007fd4;", "08007f20"),
    ("D-44", "AT", "080087fc.c", "*(undefined *)(DAT_08008960 + 0xf) = 1;", "080087fc"),
    ("D-45", "AT", "080087fc.c", "FUN_08007f20(&DAT_08008964", "080087fc"),
    ("D-46", "AT", "080087fc.c", "FUN_08007f20(&DAT_08008970", "080087fc"),
    ("D-47", "AT", "080087fc.c", "FUN_08007f20(s_AT_FTCPTO_300_080089c0", "080087fc"),
    ("D-48", "AT", "080087fc.c", "FUN_08007f20(s_AT_FMAXSK_1_080089d0", "080087fc"),
    ("D-49", "AT", "080087fc.c", "FUN_08007f20(s_AT_RELD_08008978", "080087fc"),
    ("D-50", "AT", "080087fc.c", "FUN_08007f20(s_AT_FASSID_08008990", "080087fc"),
    ("D-51", "AT", "080087fc.c", "FUN_08007f20(s_AT_ENTM_0800899c", "080087fc"),
    ("D-52", "USB-FEED", "08006198.c", "FUN_08007d78(*(undefined *)(iVar1 + uVar2),0);", "08006198"),
    ("D-53", "USB-FEED", "08006198.c", "FUN_08007ba0(DAT_080061c4,0x98,0x40);", "08006198"),
    ("D-54", "KEYS", "0800720c.c", "0xc000", "0800720c"),
    ("D-55", "KEYS", "08007090.c", "FUN_08006b48(0x390,DAT_08007204,8);", "08007090"),
    ("D-56", "KEYS", "08007090.c", "FUN_0800a0c0(*pcVar6);", "08007090"),
    ("D-57", "KEYS", "08007090.c", "uVar8 - 0x7303 == 0xcfd", "08007090"),
    ("D-58", "KEYS", "08007090.c", "0x2000 && (uVar8 == 0x4000)", "08007090"),
    ("D-59", "PC13", "0800c1ec.c", "uVar12 = FUN_08006690(DAT_0800c454);", "0800c1ec"),
    ("D-60", "KEYS", "0800c1ec.c", "FUN_08007370();", "0800c1ec"),
    ("D-61", "EXTI", "080063f8.c", "if (2 < *DAT_08006420)", "080063f8"),
    ("D-62", "EXTI", "080063f8.c", "*DAT_08006424 = 1;", "080063f8"),
    ("D-63", "I2C", "080067e0.c", "FUN_08006a68(0xa0);", "080067e0"),
    ("D-64", "I2C", "080069a0.c", "FUN_08006a68(0xa1);", "080069a0"),
    ("D-65", "I2C", "080069a0.c", "FUN_08006a68(param_3 >> 8);", "080069a0"),
    ("D-66", "I2C", "080067e0.c", "FUN_08006a68(param_3 >> 8);", "080067e0"),
]

# (cite_id, claim_id, token, expected_sorted_addrs, note)
XREF_SPEC = [
    ("X-01", "US3-TX", "20000170", None,
     "writer closure: 08007d88 is the only write of state+0x12; other hits are reads/compares"),
    ("X-02", "AT", "20000732", None,
     "AT echo buffer: only two refs in whole listing, both in 08007f20; no writer anywhere"),
    ("X-03", "PC13", "2000000a", None,
     "PC13 low counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region"),
    ("X-04", "PC13", "2000000c", None,
     "PC13 high counter refs: app refs only in main 0800c1ec; bootloader refs exist in boot region"),
    ("X-05", "EXTI", "2000003c", None,
     "shared EXTI counter refs: handlers + bootloader only"),
    ("X-06", "EXTI", "2000003e", None,
     "shared EXTI flag refs: handlers + bootloader only"),
    ("X-07", "EXTI", "20000036", None,
     "shared EXTI status refs: handlers + bootloader only"),
    ("X-08", "EXTI", "20000024", None,
     "EXTI9_5 flag refs: bootloader main 08002f58 reads/writes + app handler 08006410 writes; no app reader"),
]

# exact expected sets filled at runtime from current listing only for xref above?
# To keep the verifier strict, expected sets are pinned in a separate CSV-like dict.
XREF_EXPECTED = {
    "20000170": "0800583a 08005848 08005896 080058a4 080058ce 08007d82 08007d88 08009888",
    "20000732": "08007f36 08007f84",
    "2000000a": "08000ef6 08000ff6 08001062 08003d0c 0800c396 0800c3e8 0800c3ee 0800c3f4",
    "2000000c": "08000ef2 08000ff2 0800105e 08003d0a 0800c386 0800c38c 0800c392 0800c3e6",
    "2000003c": "08000ee8 08000eec 08001006 0800100a 08001072 08001076 080015c6 08006216 0800621a 08006338 0800633c 080063a4 080063a8 08006fb8",
    "2000003e": "080061f8 080061fc 08006356 0800635a 080063c2 080063c6 08006fbc",
    "20000036": "08000efa 08000ffa 08001066 0800620a 0800634a 080063b6",
    "20000024": "08003018 08003044 0800304e 08003066 0800306e 08003080 08003088 080030a2 080030a8 0800311a 0800640c 08006410",
}

# --------------------------------------------------------------- verify helpers
entries: dict[str, dict[str, str]] = {}
errors: list[str] = []
warnings: list[str] = []


def add_entry(cid: str, claim: str, kind: str, source: str, locator: str,
              enclosing: str, expected: str, refs_note: str, label: str):
    if cid in entries:
        errors.append(f"duplicate cite id {cid}")
    entries[cid] = {
        "cite_id": cid, "claim_id": claim, "kind": kind, "source": source,
        "locator": locator, "enclosing_function": enclosing,
        "expected": expected, "refs_or_note": refs_note, "label": label,
    }


for cid, claim, rel, exp, note in SHA_SPEC:
    actual = sha256(VR / rel)
    if actual != exp:
        errors.append(f"{cid}: sha256 mismatch {rel}: actual {actual} expected {exp}")
    add_entry(cid, claim, "sha", f"verified-run/{rel}", "sha256", "", actual, note, "VERIFIED_STATIC")

for cid, claim, addr, expect_fn, corrected, refs_sub, note in INSTR_SPEC:
    if addr not in ROWS:
        errors.append(f"{cid}: address {addr} missing from listing")
        continue
    ln, fn, instr, refs = ROWS[addr]
    if fn != expect_fn:
        errors.append(f"{cid}: {addr} function col is {fn!r}, expected {expect_fn!r}")
    if refs_sub is not None and refs_sub not in refs:
        errors.append(f"{cid}: {addr} refs {refs!r} missing expected {refs_sub!r}")
    enclosing = corrected if corrected is not None else fn
    rn = note
    if refs:
        rn = f"{note}; refs={refs}" if note else refs
    if corrected is not None:
        rn = f"corrected enclosing={corrected}; listing fn col={fn or '(blank)'}; {rn}"
    add_entry(cid, claim, "instr", "verified-run/evidence/listing.tsv",
              f"line {ln}; addr {addr}", enclosing, instr, rn, "VERIFIED_STATIC")

for cid, claim, addr, exp_val, note in LIT_SPEC:
    val = u32(addr)
    got = f"0x{val:08X}"
    if got.lower() != exp_val.lower():
        errors.append(f"{cid}: flash u32 @ 0x{addr:08X} = {got}, expected {exp_val}")
    add_entry(cid, claim, "lit", "verified-run/input/flash_64k.bin",
              f"offset 0x{addr - BASE:04X}; addr 0x{addr:08X}", "", got, note, "VERIFIED_STATIC")

for cid, claim, addr, n, exp_hex, note in BYTES_SPEC:
    got = bytes_at(addr, n)
    if got != exp_hex:
        errors.append(f"{cid}: flash bytes @ 0x{addr:08X} len {n} = {got}, expected {exp_hex}")
    txt = bytes.fromhex(exp_hex).decode("latin1")
    add_entry(cid, claim, "bytes", "verified-run/input/flash_64k.bin",
              f"offset 0x{addr - BASE:04X}; len {n}; addr 0x{addr:08X}", "",
              got, f"{note}; text={txt!r}", "VERIFIED_STATIC")

for cid, claim, rel, sub, enclosing in DECOMP_SPEC:
    want_sha = DECOMP_FILE_SHA.get(rel)
    if want_sha is None:
        errors.append(f"{cid}: no pinned sha256 for {rel}")
        continue
    got_sha = sha256(VR / "evidence" / "decompiled" / rel)
    if got_sha != want_sha:
        errors.append(f"{cid}: sha256 drift for decompiled/{rel}: {got_sha} != {want_sha}")
    ls = lines_of(rel)
    hits = [(i + 1, l) for i, l in enumerate(ls) if sub in l]
    if not hits:
        errors.append(f"{cid}: substring {sub!r} not found in decompiled/{rel}")
        continue
    line_no, actual = hits[0]
    add_entry(cid, claim, "decomp", f"verified-run/evidence/decompiled/{rel}",
              f"line {line_no}", enclosing, sub, actual.strip(), "VERIFIED_STATIC")

for cid, claim, token, _unused, note in XREF_SPEC:
    got = " ".join(sorted(REF_ADDRS.get(token, set())))
    exp = XREF_EXPECTED[token]
    if got != exp:
        errors.append(f"{cid}: xref {token} actual={got!r} expected={exp!r}")
    add_entry(cid, claim, "xref", "verified-run/evidence/listing.tsv", f"xref {token}",
              "", exp, note, "VERIFIED_STATIC")

# unreachable feeder closure: no refs to 08006198/08006199 anywhere, no callers in ghidra csv
for tok in ("08006198", "08006199"):
    hits = sorted(REF_ADDRS.get(tok, set()))
    if hits:
        errors.append(f"USB-FEED closure: refs to {tok} exist: {hits}")
if GHIDRA_ROWS.get("08006198", ["", "", "", "?"])[3] != "":
    errors.append(f"USB-FEED closure: ghidra callers for 08006198 = {GHIDRA_ROWS['08006198'][3]!r}")

# No function rows in the listed EXTI handlers reference G0/G0-writers.
# 080063f8 is checked separately: it is the ONLY handler with a G0[0] read
# (200019d8:READ) and writes 0x20000024; it must not call G0/mode writers.
exti_fns = {"080061e0", "0800628c", "08006320", "0800638c", "0800624c"}
forbidden = ["200019d8", "200019e0", "200019e8", "0800a0c0", "080098ec", "08009a90", "0800a1a0"]
for ln, addr, fn, instr, refs in ALL_ROWS:
    if fn in exti_fns:
        for bad in forbidden:
            if bad in refs:
                errors.append(f"EXTI closure: {addr} in {fn} references forbidden {bad}")
    if fn == "080063f8":
        for bad in forbidden:
            if bad == "200019d8":
                continue  # intentional read
            if bad in refs:
                errors.append(f"EXTI9_5 closure: {addr} references forbidden {bad}")
        for tok in refs.replace(";", " ").split():
            base = tok.split(":")[0]
            if base.startswith("2000") and base not in ("200019d8", "20000024"):
                errors.append(f"EXTI9_5 unexpected RAM ref {tok} at {addr}")

# ---------------------------------------------------------------- CSV / doc I/O
FIELDS = ["cite_id", "claim_id", "kind", "source", "locator",
          "enclosing_function", "expected", "refs_or_note", "label"]


def write_csv():
    with CSV_OUT.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=FIELDS, lineterminator="\r\n")
        w.writeheader()
        for cid in entries:
            w.writerow(entries[cid])
    print(f"wrote {CSV_OUT} ({len(entries)} rows)")


def check_doc():
    if not DOC.exists():
        errors.append(f"doc missing: {DOC}")
        return
    text = DOC.read_text()
    # every CSV id must be used in doc exactly as [ID]
    missing = [cid for cid in entries if f"[{cid}]" not in text]
    if missing:
        errors.append(f"doc does not cite ids: {', '.join(missing)}")
    # every [X-..] token in doc must exist in CSV
    for m in sorted(set(re.findall(r"\[([A-Z]+(?:-\d+)?-\d+|[A-Z]+-\d+)\]", text))):
        if m not in entries:
            errors.append(f"doc cites unknown id [{m}]")
    # source-name red lines: prose must not assert 2=BT / 4=RCA; check 'Bluetooth' occurrences
    # are only in explicitly negated/unknown sentences (manual review helper)
    for i, line in enumerate(text.splitlines(), 1):
        if "Bluetooth" in line and not any(w in line.lower() for w in
                ["not ", "do not", "unknown", "unverified", "hypothesis", "reject", "forbid", "bench"]):
            warnings.append(f"doc line {i} mentions Bluetooth without negation marker: {line.strip()[:120]}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true", help="write citations CSV")
    ap.add_argument("--check", action="store_true", help="check doc references and CSV rows")
    ap.add_argument("--emit", action="store_true", help="print CSV rows to stdout")
    ap.add_argument("--sync-register", action="store_true", help="rewrite appendix register in doc")
    args = ap.parse_args()

    if args.write:
        write_csv()
    if args.sync_register:
        sync_register()
    if args.check or not (args.write or args.emit):
        check_doc()
        # verify existing CSV matches generated entries when present
        if CSV_OUT.exists():
            with CSV_OUT.open(newline="") as fh:
                got = list(csv.DictReader(fh))
            if got != list(entries.values()):
                errors.append("existing CSV differs from verifier output; rerun --write")
        else:
            errors.append("citations CSV missing; rerun --write")

    if args.emit:
        for cid in entries:
            print(entries[cid])

    for w in warnings:
        print("WARN:", w, file=sys.stderr)
    if errors:
        print(f"FAIL: {len(errors)} error(s)", file=sys.stderr)
        for e in errors:
            print("  -", e, file=sys.stderr)
        return 1
    print(f"OK: {len(entries)} citations verified; {len(warnings)} warning(s)")
    return 0


def sync_register():
    if not DOC.exists():
        errors.append(f"doc missing: {DOC}")
        return
    text = DOC.read_text()
    start = "<!-- BEGIN CITATION REGISTER -->"
    end = "<!-- END CITATION REGISTER -->"
    if start not in text or end not in text:
        errors.append("doc lacks citation register markers")
        return
    lines = ["| cite | claim | kind | source | locator | enclosing | expected | refs/note | label |",
             "|---|---|---|---|---|---|---|---|---|"]
    for cid in entries:
        e = entries[cid]
        vals = [e[k].replace("|", "\\|").replace("\n", " ") for k in FIELDS]
        # Render the cite id in bracket form so every CSV row is traceable from
        # the appendix by the same [ID] token used in the prose.
        vals[0] = f"[{cid}]"
        lines.append("| " + " | ".join(vals) + " |")
    block = start + "\n" + "\n".join(lines) + "\n" + end
    head, rest = text.split(start, 1)
    _old, tail = rest.split(end, 1)
    DOC.write_text(head + block + tail)
    print(f"synced citation register ({len(entries)} rows) in {DOC}")


if __name__ == "__main__":
    raise SystemExit(main())
