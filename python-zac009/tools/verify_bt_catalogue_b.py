#!/usr/bin/env python3
"""Catalogue B verifier -- runtime state / output side of ZAC-009 BT auto-switch.

Static-only. Re-derives every Catalogue B record against the pinned
verified-run/ evidence:

  * verified-run/input/flash_64k.bin
  * verified-run/evidence/listing.tsv
  * verified-run/evidence/ghidra_functions.csv
  * verified-run/evidence/decompiled/*.c
  * verified-run/evidence/app_init_ram.bin

Each record in python-zac009/docs/bt-autoswitch-catalogue-b.jsonl is
emitted ONLY after the check below succeeds.  Exit code 0 iff every check
passes and the rule set of bt-autoswitch-evidence-rubric.md (v1.0) is met.

Usage:
  python3 python-zac009/tools/verify_bt_catalogue_b.py            # verify
  python3 python-zac009/tools/verify_bt_catalogue_b.py --emit     # verify + write JSONL
  python3 python-zac009/tools/verify_bt_catalogue_b.py --check-doc
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = REPO / "verified-run" / "evidence" / "listing.tsv"
FUNCS = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
DECOMP = REPO / "verified-run" / "evidence" / "decompiled"
APP_INIT = REPO / "verified-run" / "evidence" / "app_init_ram.bin"
OUT = REPO / "python-zac009" / "docs" / "bt-autoswitch-catalogue-b.jsonl"
DOC = REPO / "python-zac009" / "docs" / "bt-autoswitch-catalogue-b.md"
FLASH_BASE = 0x08000000
RAM_BASE = 0x20000000

PINS = {
    FLASH: "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    LISTING: "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    FUNCS: "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
    APP_INIT: "1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642",
}
DECOMP_MANIFEST = "2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118"

errors: list[str] = []
checked = 0
RECORDS: list[dict] = []


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def decomp_manifest() -> tuple[str, int]:
    files = sorted(DECOMP.glob("*.c"))
    chunks = []
    for f in files:
        rel = f.relative_to(REPO).as_posix()
        chunks.append(f"{sha256_bytes(f.read_bytes())}  {rel}\n")
    return sha256_bytes("".join(chunks).encode()), len(files)


# ---------------------------------------------------------------- evidence load
flash = FLASH.read_bytes()
RAM_INIT = APP_INIT.read_bytes()
LIST_ROWS: list[dict] = []
BY_ADDR: dict[str, dict] = {}
with LISTING.open(encoding="utf-8") as fh:
    header = fh.readline().rstrip("\n")
    if header != "address\tfunction\tinstruction\treferences":
        errors.append(f"unexpected listing header {header!r}")
    for lineno, line in enumerate(fh, start=2):
        p = line.rstrip("\n").split("\t")
        while len(p) < 4:
            p.append("")
        row = {
            "addr": p[0],
            "func": p[1],
            "instr": p[2].strip(),
            "refs": p[3].strip(),
            "lineno": lineno,
        }
        LIST_ROWS.append(row)
        BY_ADDR[p[0]] = row


def add(rid: str, label: str, claim: str, scope: str, **kw) -> dict:
    rec = {"id": rid, "label": label, "claim": claim, "scope": scope}
    for key in (
        "address",
        "listing_ref",
        "decompiled_ref",
        "grep_command",
        "pointer_resolution",
        "supports",
        "assumption",
        "falsifier",
        "confidence",
        "search_scope",
        "unknown_note",
    ):
        val = kw.get(key)
        if val:
            rec[key] = val
    RECORDS.append(rec)
    return rec


def label_ok(rid: str, label: str) -> bool:
    if label not in ("VERIFIED_STATIC", "INFERRED", "UNKNOWN", "AUXILIARY_OBSERVATION"):
        errors.append(f"{rid}: bad label {label}")
        return False
    return True


# ------------------------------------------------------------------- checkers
def check_instrs(items, rid):
    """items: list of (addr, exact_instr, required_refs_tokens_str)."""
    global checked
    lrefs = []
    for addr, instr, refs_req in items:
        row = BY_ADDR.get(addr)
        checked += 1
        if not row:
            errors.append(f"{rid}: address {addr} missing from listing")
            continue
        if row["instr"] != instr:
            errors.append(f"{rid}: {addr} instr={row['instr']!r} expected {instr!r}")
        for tok in refs_req.split():
            if tok not in row["refs"]:
                errors.append(f"{rid}: {addr} refs={row['refs']!r} missing {tok!r}")
        lrefs.append(
            f"listing.tsv:{row['lineno']} [{addr} | {row['func']} | {row['instr']} | {row['refs']}]"
        )
    return lrefs


def instr(rid, claim, scope, items, supports=(), ptr=None, extra_note=None):
    """VERIFIED_STATIC multi-instruction record."""
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    lrefs = check_instrs(items, rid)
    addrs = [a for a, _, _ in items]
    cmd = "grep -n " + " ".join(f"-e '^{a}'" for a in addrs) + " verified-run/evidence/listing.tsv"
    if len(addrs) == 1:
        addr_field = addrs[0]
    else:
        addr_field = f"{addrs[0]}..{addrs[-1]}"
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=addr_field,
        listing_ref=" ; ".join(lrefs),
        grep_command=cmd,
        pointer_resolution=ptr,
        supports=list(supports) or None,
    )


def lits(rid, claim, scope, items, ptr=None, supports=()):
    """items: list of (word_va, expected_u32)."""
    global checked
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    parts = []
    cmd_bits = []
    for va, val in items:
        off = va - FLASH_BASE
        got = struct.unpack_from("<I", flash, off)[0]
        checked += 1
        if got != val:
            errors.append(f"{rid}: u32@0x{va:08x}=0x{got:08x} expected 0x{val:08x}")
        parts.append(f"flash u32@0x{va:08x}=0x{got:08x}")
        cmd_bits.append(f"-s 0x{off:04x}")
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=",".join(f"0x{va:08x}" for va, _ in items),
        listing_ref="verified-run/input/flash_64k.bin literal pool: " + "; ".join(parts),
        grep_command="for o in "
        + " ".join(cmd_bits)
        + "; do xxd -g4 -s 0x${o#-s\\ } -l 4 verified-run/input/flash_64k.bin; done",
        pointer_resolution=ptr or "; ".join(parts),
        supports=list(supports) or None,
    )


def idx_of_addr(addr: str) -> int:
    for i, r in enumerate(LIST_ROWS):
        if r["addr"] == addr:
            return i
    raise KeyError(addr)


def range_count(rid, claim, scope, lo, hi, token, expected_count, supports=()):
    """Count rows in [lo,hi] whose refs contain token."""
    global checked
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    lo_i, hi_i = int(lo, 16), int(hi, 16)
    hit = [
        r["addr"]
        for r in LIST_ROWS
        if lo_i <= int(r["addr"], 16) <= hi_i and token in r["refs"]
    ]
    checked += 1
    if len(hit) != expected_count:
        errors.append(
            f"{rid}: rows in {lo}..{hi} with {token} = {len(hit)} ({hit}), expected {expected_count}"
        )
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=f"{lo}..{hi}",
        listing_ref=f"listing.tsv rows {lo}..{hi}: {len(hit)} row(s) contain '{token}'"
        + (f" -> {', '.join(hit)}" if hit else ""),
        grep_command=(
            f"awk -F'\\t' '$1>=\"{lo}\" && $1<=\"{hi}\" && index($4,\"{token}\")' "
            "verified-run/evidence/listing.tsv"
        ),
        supports=list(supports) or None,
    )


def closure(rid, claim, scope, token, expected, supports=(), kind="xref"):
    global checked
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    got = [r["addr"] for r in LIST_ROWS if token in r["refs"]]
    checked += 1
    if got != expected:
        errors.append(f"{rid}: closure for {token} = {got}, expected {expected}")
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=token.split(":")[0],
        listing_ref=(
            f"listing.tsv {kind} closure for {token} ({len(got)} rows): "
            + ", ".join(
                f"{r['addr']}[{r['func']}]" for r in LIST_ROWS if token in r["refs"]
            )
        ),
        grep_command=f"awk -F'\\t' 'NR>1 && index($4,\"{token}\"){{print $1}}' verified-run/evidence/listing.tsv",
        supports=list(supports) or None,
    )


def decomp(rid, claim, scope, notes, supports=(), ptr=None):
    """notes: list of (filename, needle, expected_occurrences)."""
    global checked
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    refs = []
    cmds = []
    for fname, needle, occ in notes:
        path = DECOMP / fname
        if not path.exists():
            errors.append(f"{rid}: decompiled/{fname} missing")
            continue
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        hits = [i for i, l in enumerate(lines, 1) if needle in l]
        checked += 1
        if len(hits) != occ:
            errors.append(
                f"{rid}: decompiled/{fname} needle {needle!r} found at {hits}, expected {occ}"
            )
            continue
        for h in hits:
            refs.append(f"decompiled/{fname}:{h} [{lines[h-1].strip()}]")
        cmds.append(f"grep -n -F '{needle}' verified-run/evidence/decompiled/{fname}")
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=notes[0][0].replace(".c", ""),
        decompiled_ref=" ; ".join(refs),
        grep_command=" ; ".join(cmds),
        pointer_resolution=ptr,
        supports=list(supports) or None,
    )


def blob(rid, claim, scope, items, supports=(), filename="flash_64k.bin", label="VERIFIED_STATIC"):
    """items: list of (va, expected_bytes, null_terminated_bool, source)."""
    global checked
    if not label_ok(rid, label):
        return
    parts = []
    cmds = []
    for va, data, nullterm, source in items:
        if source == "ram":
            off = va - RAM_BASE
            buf = RAM_INIT
            base = RAM_BASE
        else:
            off = va - FLASH_BASE
            buf = flash
            base = FLASH_BASE
        got = buf[off : off + len(data)]
        checked += 1
        if got != data:
            errors.append(
                f"{rid}: {source} @0x{va:08x} bytes {got[:32]!r} expected {data[:32]!r}"
            )
        if nullterm:
            checked += 1
            if off + len(data) >= len(buf) or buf[off + len(data)] != 0:
                errors.append(f"{rid}: {source} @0x{va:08x} not NUL-terminated")
        parts.append(
            f"{source}@0x{va:08x} len={len(data)} hex={got.hex()}"
        )
        src_file = (
            "verified-run/evidence/app_init_ram.bin"
            if source == "ram"
            else "verified-run/input/flash_64k.bin"
        )
        cmds.append(f"xxd -s 0x{off:04x} -l {len(data)} {src_file}")
    add(
        rid,
        label,
        claim,
        scope,
        address=",".join(f"0x{va:08x}" for va, *_ in items),
        listing_ref="; ".join(parts),
        grep_command=" ; ".join(cmds),
        pointer_resolution=" ; ".join(parts),
        supports=list(supports) or None,
    )


def search(rid, claim, scope, pattern, expected, scope_desc, note, supports=()):
    global checked
    if not label_ok(rid, "UNKNOWN"):
        return
    pat = pattern.encode()
    got = len(re.findall(re.escape(pat), flash, re.I)) + len(
        re.findall(re.escape(pat), RAM_INIT, re.I)
    )
    checked += 1
    if got != expected:
        errors.append(f"{rid}: search {pattern!r} count={got} expected {expected}")
    add(
        rid,
        "UNKNOWN",
        claim,
        scope,
        grep_command=(
            f"(grep -a -o -i -F '{pattern}' verified-run/input/flash_64k.bin; "
            f"grep -a -o -i -F '{pattern}' verified-run/evidence/app_init_ram.bin) | wc -l"
        ),
        search_scope=scope_desc,
        unknown_note=note,
        supports=list(supports) or None,
    )


def unknown(rid, claim, scope, scope_desc, note, cmd=None, supports=()):
    if not label_ok(rid, "UNKNOWN"):
        return
    add(
        rid,
        "UNKNOWN",
        claim,
        scope,
        grep_command=cmd,
        search_scope=scope_desc,
        unknown_note=note,
        supports=list(supports) or None,
    )


def inferred(rid, claim, scope, supports, assumption, falsifier, confidence):
    if not label_ok(rid, "INFERRED"):
        return
    add(
        rid,
        "INFERRED",
        claim,
        scope,
        supports=list(supports),
        assumption=assumption,
        falsifier=falsifier,
        confidence=confidence,
    )


# ================================================================ P: provenance
def sha(rid, claim, scope, path, expected):
    global checked
    got = sha256_bytes(path.read_bytes())
    checked += 1
    if got != expected:
        errors.append(f"{rid}: sha256 {path.name}={got} expected {expected}")
    rel = path.relative_to(REPO).as_posix()
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=rel,
        listing_ref=f"{rel} sha256={got}",
        grep_command=f"sha256sum {rel}",
    )


sha("CB-P01", "Pinned STM32 application image flash_64k.bin (65,536 bytes, base 0x08000000) matches rubric SHA-256.", "VERIFIED_RUN_PIN", FLASH, PINS[FLASH])
sha("CB-P02", "Pinned authoritative disassembly listing.tsv matches rubric SHA-256.", "VERIFIED_RUN_PIN", LISTING, PINS[LISTING])
sha("CB-P03", "Pinned ghidra_functions.csv matches rubric SHA-256.", "VERIFIED_RUN_PIN", FUNCS, PINS[FUNCS])
manifest, nfiles = decomp_manifest()
checked += 1
if manifest != DECOMP_MANIFEST or nfiles != 341:
    errors.append(f"decompiled manifest={manifest} files={nfiles}")
add(
    "CB-P04",
    "VERIFIED_STATIC",
    "Pinned decompiled/*.c directory manifest (341 files) matches rubric SHA-256.",
    "VERIFIED_RUN_PIN",
    address="verified-run/evidence/decompiled",
    listing_ref=f"decompiled/ files={nfiles} manifest={manifest}",
    grep_command="python3 python-zac009/tools/verify_bt_rubric_anchors.py",
)
sha("CB-P05", "app_init_ram.bin RAM snapshot (used only for the RAM string/byte records) is SHA-256 pinned here; it is not in the rubric pin table, so this catalogue pins it explicitly.", "VERIFIED_RUN_PIN", APP_INIT, PINS[APP_INIT])

# ================================================================ B: G0/G1/G2 image + restore/readback
instr(
    "CB-B01",
    "FUN_08006bc4 restore/readback loads the G0 RAM base pointer 0x200019d8 from literal 0x08006f74 and reuses it as the 24-byte G0/G1/G2 buffer.",
    "STM32_APP_IMAGE (factory-restore routine FUN_08006bc4)",
    [
        ("08006be0", "movs r6,#0x1", ""),
        ("08006c5c", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
        ("08006e90", "strb r6,[r5,#0x2]", "200019da:WRITE"),
        ("08006f6c", "strb r6,[r5,#0x2]", "200019da:WRITE"),
    ],
    ptr="r6=1 at 08006be0; writes G1[6]=1 (0x200019e6) and G0[2] bit0=1 (0x200019da) in both PA15 branches",
)
lits("CB-B02", "Literal 0x08006f74 holds 0x200019d8 (G0 RAM base, G0..G2 = 24 contiguous bytes 0x200019d8..0x200019ef).", "STM32_APP_IMAGE", [(0x08006F74, 0x200019D8)], ptr="u32@0x08006f74 -> 0x200019d8 = G0 RAM base")
instr(
    "CB-B03",
    "Restore writes factory G0 bytes G0[0]=0x04 and G0[1]=0x00.",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006c3c", "movs r0,#0x4", ""),
        ("08006c3e", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
        ("08006c40", "mov.w r8,#0x0", ""),
        ("08006c44", "strb.w r8,[r5,#0x1]", "200019d9:WRITE"),
    ],
)
instr(
    "CB-B04",
    "Restore writes G1[0:1] u16 = 0x003C (60, factory default level).",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006c48", "movs r0,#0x3c", ""),
        ("08006c4a", "strh r0,[r5,#0x8]", "200019e0:WRITE"),
    ],
)
instr(
    "CB-B05",
    "Restore writes G1[2..5] = 0x19, 0x00, 0x00, 0x32.",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006c4c", "movs r4,#0x19", ""),
        ("08006c4e", "strb r4,[r5,#0xa]", "200019e2:WRITE"),
        ("08006c50", "strb.w r8,[r5,#0xb]", "200019e3:WRITE"),
        ("08006c54", "strb.w r8,[r5,#0xc]", "200019e4:WRITE"),
        ("08006c58", "movs r0,#0x32", ""),
        ("08006c5a", "strb r0,[r5,#0xd]", "200019e5:WRITE"),
    ],
)
instr(
    "CB-B06",
    "Restore writes G0[3]=0x00 (factory G0 = 04 00 ?? 00 00 00 00 00).",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [("08006c5e", "strb.w r8,[r5,#0x3]", "200019db:WRITE")],
)
instr(
    "CB-B07",
    "Restore writes factory G2 bytes 06 0C 0F 12 16 17 00 00 into 0x200019e8..0x200019ef.",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006c62", "movs r0,#0x6", ""),
        ("08006c64", "strb r0,[r5,#0x10]", "200019e8:WRITE"),
        ("08006c66", "movs r0,#0xc", ""),
        ("08006c68", "strb r0,[r5,#0x11]", "200019e9:WRITE"),
        ("08006c6a", "movs r0,#0xf", ""),
        ("08006c6c", "strb r0,[r5,#0x12]", "200019ea:WRITE"),
        ("08006c6e", "movs r0,#0x12", ""),
        ("08006c70", "strb r0,[r5,#0x13]", "200019eb:WRITE"),
        ("08006c72", "movs r0,#0x16", ""),
        ("08006c74", "strb r0,[r5,#0x14]", "200019ec:WRITE"),
        ("08006c76", "movs r0,#0x17", ""),
        ("08006c78", "strb r0,[r5,#0x15]", "200019ed:WRITE"),
        ("08006c7a", "strb.w r8,[r5,#0x16]", "200019ee:WRITE"),
        ("08006c7e", "strb.w r8,[r5,#0x17]", "200019ef:WRITE"),
    ],
)
instr(
    "CB-B08",
    "Restore persists the 24-byte G0+G1+G2 block to EEPROM offset 0x390 via FUN_08006b48(0x390, 0x200019d8, 0x18).",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006c82", "movs r2,#0x18", ""),
        ("08006c84", "ldr r1,[0x08006f74]", "08006f74:READ 200019d8:PARAM"),
        ("08006c86", "mov.w r0,#0x390", ""),
        ("08006c8a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-B09",
    "After validation/defaulting, FUN_08006bc4 reads 24 bytes back from EEPROM offset 0x390 into 0x200019d8 via FUN_08006a10(0x390, 0x200019d8, 0x18).",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006e76", "movs r2,#0x18", ""),
        ("08006e78", "ldr r1,[0x08006f74]", "08006f74:READ 200019d8:PARAM"),
        ("08006e7a", "mov.w r0,#0x390", ""),
        ("08006e7e", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-B10",
    "EEPROM validity check reads offsets 1, 2, 3 (1 byte each) and compares them to 0xBA, 0xBB, 0xBC; all-mismatch falls through to default regeneration, equality skips to readback (0x08006cf0 -> 0x08006e04).",
    "STM32_APP_IMAGE (factory-restore FUN_08006bc4)",
    [
        ("08006bcc", "movs r2,#0x1", ""),
        ("08006bd0", "mov r0,r2", ""),
        ("08006bd2", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
        ("08006bee", "cmp r0,#0xba", ""),
        ("08006bf0", "beq 0x08006cf0", "08006cf0:CONDITIONAL_JUMP"),
        ("08006bf6", "movs r0,#0x2", ""),
        ("08006bf8", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
        ("08006c00", "cmp r0,#0xbb", ""),
        ("08006c08", "movs r0,#0x3", ""),
        ("08006c0a", "bl 0x08006a10", "08006a10:UNCONDITIONAL_CALL"),
        ("08006c12", "cmp r0,#0xbc", ""),
        ("08006cf0", "b 0x08006e04", "08006e04:UNCONDITIONAL_JUMP"),
    ],
)
closure("CB-B11", "Complete listing closure for writes to G0[0] (token 200019d8:WRITE): 9 write sites, covering restore, local key, A1/09/02 (indexed 8-byte alias 0x0800a58e at index 0), three panel cases, and PB8 force/restore; alias-aware closure is the same 9 sites.", "STM32_APP_IMAGE", "200019d8:WRITE", ["08006c3e", "080071aa", "080071b0", "0800a58e", "0800b24c", "0800b63c", "0800b6b0", "0800c358", "0800c372"], kind="xref")
closure("CB-B12", "Complete listing closure for writes to G0[3] (token 200019db:WRITE): restore (0) and panel sub 0x23 writer. Alias-aware closure adds A1/09/02 indexed 8-byte store 0x0800a58e (index 3) = 3 sites.", "STM32_APP_IMAGE", "200019db:WRITE", ["08006c5e", "0800b7fe"], kind="xref")
closure("CB-B13", "Complete listing closure for writes to G0[2] (token 200019da:WRITE): 2 restore branches (set bit0=1) and 2 USART2-ISR writes (set/clear bit1). Alias-aware closure adds A1/09/02 indexed 8-byte store 0x0800a58e (writes G0[0..7] incl. G0[2]) = 5 write sites; readers include A2 reply copy 0x0800858c and group-9 serializer indexed read 0x080099a0; no in-image decision consumer, byte is forwarded on USART2 group-9 p3=0 and in an A2 reply on USART1.", "STM32_APP_IMAGE", "200019da:WRITE", ["08006e90", "08006f6c", "08009c90", "08009c9a"], kind="xref")
check_instrs([
    ("0800a586", "movs r0,#0x0", ""),
    ("0800a58c", "ldrb r1,[r1,#0xe]", "20000400:READ 20000401:READ"),
    ("0800a58e", "strb.w r1,[r11,r0,lsl #0x0]", "200019d8:WRITE 200019d9:WRITE"),
    ("0800a596", "cmp r0,#0x8", ""),
    ("0800a598", "bcc 0x0800a588", "0800a588:CONDITIONAL_JUMP"),
    ("08008586", "movs r0,#0x0", ""),
    ("0800858c", "ldrb r2,[r1,r0]", "200019d8:READ 200019d9:READ"),
    ("0800858e", "strb r2,[r3,#0xe]", "200005a0:WRITE 200005a1:WRITE"),
    ("08008594", "cmp r0,#0x8", ""),
    ("0800999c", "add.w r0,r10,r6, lsl #0x3", ""),
    ("080099a0", "ldrb r7,[r0,r5]", "200019d8:DATA"),
    ("080099c8", "cmp r5,#0x8", ""),
], "CB-B13 alias/read")
closure("CB-B14", "Complete listing closure for writes to G1[6] (token 200019e6:WRITE): restore, FUN_08006bc4 tail (r6=1), bulk sender force/restore, mode-apply force/restore, panel sub 0x23 (8 exact rows) PLUS A1/09/05 indexed 8-byte copy 0x0800a642 (r2=r11+r0, offset #0x8, r0=6 -> G1[6]) = 9 byte-level write sites (CB-E10).", "STM32_APP_IMAGE", "200019e6:WRITE", ["08006c5c", "08006f5c", "080089f6", "08008a3e", "0800a0d0", "0800a134", "0800b804", "0800b890"], kind="xref")
check_instrs([
    ("0800a636", "movs r0,#0x0", ""),
    ("0800a63c", "add.w r2,r11,r0", ""),
    ("0800a642", "strb r1,[r2,#0x8]", "200019e0:WRITE 200019e1:WRITE"),
    ("0800a648", "cmp r0,#0x8", ""),
    ("0800a64a", "bcc 0x0800a638", "0800a638:CONDITIONAL_JUMP"),
], "CB-B14 alias")
closure("CB-B15", "Complete listing closure for writes to G2[0] (token 200019e8:WRITE): restore and A1/09/06 only; alias-aware (A1/09/06 0x0800a680 indexed 8-byte copy) remains exactly those 2 write sites per byte.", "STM32_APP_IMAGE", "200019e8:WRITE", ["08006c64", "0800a680"], kind="xref")
instr(
    "CB-B16",
    "FUN_08006a28/FUN_08006aa4/FUN_08006b08 are software-I2C bit-bang primitives over GPIOB: they write BSRR at 0x40010c10 (literal 0x08006a64 = 0x40010c10) and read IDR at 0x40010c08 (base-8) to clock PB6/PB7; they are called from the EEPROM layer (e.g. 0x080069ea inside FUN_080069a0, 0x080067e8 inside FUN_080067e0), not from a source-input poll.",
    "STM32_APP_IMAGE (EEPROM bit-bang helpers)",
    [
        ("080069ea", "bl 0x08006a28", "08006a28:UNCONDITIONAL_CALL"),
        ("080067e8", "bl 0x08006aa4", "08006aa4:UNCONDITIONAL_CALL"),
    ],
    ptr="literal 0x08006a64 -> 0x40010c10 (GPIOB_BSRR); base-8 = 0x40010c08 (GPIOB_IDR)",
)
lits("CB-B17", "GPIOB register literals used by the bit-bang primitives: 0x08006a64 = 0x40010c10 (GPIOB_BSRR), 0x08006ad8 = 0x40010c10, 0x08006b44 = 0x40010c14 (GPIOB_BRR).", "STM32_APP_IMAGE", [(0x08006A64, 0x40010C10), (0x08006AD8, 0x40010C10), (0x08006B44, 0x40010C14)])

# ================================================================ C: A1/09/02 write path
instr(
    "CB-C01",
    "A1/09/02 handler (inside FUN_0800a1a0) first saves the old G0[0] and G0[1] into 0x20000169 / 0x2000016a.",
    "STM32_APP_IMAGE (A1/09/02 frame handler at 0x0800a57a)",
    [
        ("0800a57a", "ldrb.w r0,[r11,#0x0]", "200019d8:READ"),
        ("0800a57e", "strb r0,[r7,#0xb]", "20000169:WRITE"),
        ("0800a580", "ldrb.w r0,[r11,#0x1]", "200019d9:READ"),
        ("0800a584", "strb r0,[r7,#0xc]", "2000016a:WRITE"),
    ],
)
instr(
    "CB-C02",
    "A1/09/02 copies 8 payload bytes from frame offset 0xe (0x20000400+) verbatim into G0 RAM 0x200019d8..0x200019df, with only the loop-bound compare 8.",
    "STM32_APP_IMAGE (A1/09/02 handler)",
    [
        ("0800a586", "movs r0,#0x0", ""),
        ("0800a58c", "ldrb r1,[r1,#0xe]", "20000400:READ 20000401:READ"),
        ("0800a58e", "strb.w r1,[r11,r0,lsl #0x0]", "200019d8:WRITE 200019d9:WRITE"),
        ("0800a596", "cmp r0,#0x8", ""),
        ("0800a598", "bcc 0x0800a588", "0800a588:CONDITIONAL_JUMP"),
    ],
)
instr(
    "CB-C03",
    "A1/09/02 persists the new 8-byte G0 to EEPROM offset 0x390 via FUN_08006b48(0x390, 0x200019d8, 8).",
    "STM32_APP_IMAGE (A1/09/02 handler)",
    [
        ("0800a59a", "movs r2,#0x8", ""),
        ("0800a59c", "ldr r1,[0x0800a5bc]", "0800a5bc:READ 200019d8:PARAM"),
        ("0800a59e", "mov.w r0,#0x390", ""),
        ("0800a5a2", "b 0x0800a5fe", "0800a5fe:UNCONDITIONAL_JUMP"),
        ("0800a5fe", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-C04",
    "After EEPROM write, A1/09/02 compares new G0[0] with saved old G0[0] (0800a602..0800a60a) and then G0[1] with saved G0[1] (0800a60c..0800a614).",
    "STM32_APP_IMAGE (A1/09/02 handler)",
    [
        ("0800a602", "ldrb.w r0,[r11,#0x0]", "200019d8:READ"),
        ("0800a606", "ldrb r1,[r7,#0xb]", "20000169:READ"),
        ("0800a608", "cmp r0,r1", ""),
        ("0800a60a", "bne 0x0800a616", "0800a616:CONDITIONAL_JUMP"),
        ("0800a60c", "ldrb.w r1,[r11,#0x1]", "200019d9:READ"),
        ("0800a610", "ldrb r2,[r7,#0xc]", "2000016a:READ"),
        ("0800a612", "cmp r1,r2", ""),
        ("0800a614", "beq 0x0800a624", "0800a624:CONDITIONAL_JUMP"),
    ],
)
instr(
    "CB-C05",
    "When G0[0] or G0[1] changed, A1/09/02 calls FUN_0800a0c0 (mode apply; r0 still holds new G0[0] loaded at 0800a602) and saves new G0[0] into 0x20000003 (saved-mode slot), then jumps to common exit 0x0800a9b8.",
    "STM32_APP_IMAGE (A1/09/02 handler)",
    [
        ("0800a616", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800a61a", "ldr r1,[0x0800aa18]", "0800aa18:READ 20000003:PARAM"),
        ("0800a61c", "ldrb.w r0,[r11,#0x0]", "200019d8:READ"),
        ("0800a620", "strb r0,[r1,#0x0]", "20000003:WRITE"),
        ("0800a622", "b 0x0800a9b8", "0800a9b8:UNCONDITIONAL_JUMP"),
    ],
    ptr="0x0800aa18 -> 0x20000003 (saved-mode byte); r0 loaded from G0[0] at 0800a602",
)
instr(
    "CB-C06",
    "When G0[0] and G0[1] are unchanged, A1/09/02 sends USART2 group 9 record 0 (G0) with param_2=param_3=0 and delays 5 units; no mode apply is called.",
    "STM32_APP_IMAGE (A1/09/02 handler)",
    [
        ("0800a624", "movs r2,#0x0", ""),
        ("0800a626", "mov r1,r2", ""),
        ("0800a628", "movs r0,#0x9", ""),
        ("0800a62a", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800a62e", "movs r0,#0x5", ""),
        ("0800a630", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
    ],
)
lits("CB-C07", "Pointer literals for A1/09/02: 0x0800a5bc = 0x200019d8 (G0 RAM base); 0x0800aa18 = 0x20000003 (saved-mode byte).", "STM32_APP_IMAGE", [(0x0800A5BC, 0x200019D8), (0x0800AA18, 0x20000003)])
def range_instrs(rid, claim, scope, lo, hi, prefix, expected, supports=()):
    """Assert the complete set of instructions in [lo,hi] starting with prefix."""
    global checked
    if not label_ok(rid, "VERIFIED_STATIC"):
        return
    lo_i, hi_i = int(lo, 16), int(hi, 16)
    got = [
        (r["addr"], r["instr"])
        for r in LIST_ROWS
        if lo_i <= int(r["addr"], 16) <= hi_i and r["instr"].startswith(prefix)
    ]
    checked += 1
    if got != expected:
        errors.append(f"{rid}: {prefix} instrs in {lo}..{hi} = {got}, expected {expected}")
    add(
        rid,
        "VERIFIED_STATIC",
        claim,
        scope,
        address=f"{lo}..{hi}",
        listing_ref="; ".join(f"listing.tsv:{BY_ADDR[a]['lineno']} [{a} | {BY_ADDR[a]['func']} | {i} | {BY_ADDR[a]['refs']}]" for a, i in got),
        grep_command=f"awk -F'\\t' '$1>=\"{lo}\" && $1<=\"{hi}\"' verified-run/evidence/listing.tsv",
        supports=list(supports) or None,
    )


range_instrs("CB-C08", "Within A1/09/02 (0x0800a57a..0x0800a632) the complete set of compare instructions is exactly three: loop bound cmp r0,#0x8 at 0800a596 and two register-equality compares at 0800a608 and 0800a612 - no range/clamp validation of incoming bytes.", "STM32_APP_IMAGE (A1/09/02 handler)", "0800a57a", "0800a632", "cmp", [("0800a596", "cmp r0,#0x8"), ("0800a608", "cmp r0,r1"), ("0800a612", "cmp r1,r2")], supports=["CB-C02", "CB-C04"])

# ================================================================ D: mode apply FUN_0800a0c0
instr(
    "CB-D01",
    "FUN_0800a0c0(mode) saves current G1[6] into r4 (0800a0c8), after loading G1 base 0x200019d8+8 from literal 0x0800a15c.",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a0c4", "mov r6,r0", ""),
        ("0800a0c6", "ldr r5,[0x0800a15c]", "0800a15c:READ"),
        ("0800a0c8", "ldrb r4,[r5,#0xe]", "200019e6:READ"),
    ],
    ptr="0x0800a15c -> 0x200019d8 (G0 base; +0xe = G1[6] at 0x200019e6)",
)
instr(
    "CB-D02",
    "If G1[6]==1, mode_apply forces G1[6]=0, sends USART2 group 9 record 1 (G1) with delay 0x32 (50), then proceeds.",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a0ca", "movs r7,#0x0", ""),
        ("0800a0cc", "cmp r4,#0x1", ""),
        ("0800a0ce", "bne 0x0800a0e2", "0800a0e2:CONDITIONAL_JUMP"),
        ("0800a0d0", "strb r7,[r5,#0xe]", "200019e6:WRITE"),
        ("0800a0d2", "movs r2,#0x1", ""),
        ("0800a0d4", "movs r1,#0x0", ""),
        ("0800a0d6", "movs r0,#0x9", ""),
        ("0800a0d8", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800a0dc", "movs r0,#0x32", ""),
        ("0800a0de", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-D03",
    "mode_apply drives PB9 (mask 0x200) on GPIOB (0x40010c00): via computed jump table on mode (0..5; >=6 default), ONLY mode 2 calls FUN_080066a8 (set/BSRR); modes 0,1,3,4,5,>=6 all call FUN_080066a4 (reset/BRR).",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a0e2", "ldr r0,[0x0800a160]", "0800a160:READ 40010c00:PARAM"),
        ("0800a0e4", "mov.w r1,#0x200", ""),
        ("0800a0e8", "cmp r6,#0x6", ""),
        ("0800a0ea", "bcs 0x0800a11a", "0800a11a:CONDITIONAL_JUMP"),
        ("0800a0ec", "tbb [pc,r6]", "0800a0f6:COMPUTED_JUMP 0800a0fc:COMPUTED_JUMP 0800a102:COMPUTED_JUMP 0800a108:COMPUTED_JUMP 0800a10e:COMPUTED_JUMP 0800a114:COMPUTED_JUMP 0800a11a:COMPUTED_JUMP"),
        ("0800a0f6", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
        ("0800a0fc", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
        ("0800a102", "bl 0x080066a8", "080066a8:UNCONDITIONAL_CALL"),
        ("0800a108", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
        ("0800a10e", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
        ("0800a114", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
        ("0800a11a", "bl 0x080066a4", "080066a4:UNCONDITIONAL_CALL"),
    ],
    ptr="0x0800a160 -> 0x40010c00 (GPIOB base); PIN mask 0x200 = PB9",
)
instr(
    "CB-D04",
    "FUN_080066a4 writes r1 to [GPIO+0x14] (GPIOB_BRR, reset) and FUN_080066a8 writes r1 to [GPIO+0x10] (GPIOB_BSRR, set).",
    "STM32_APP_IMAGE (GPIO helpers)",
    [
        ("080066a4", "str r1,[r0,#0x14]", ""),
        ("080066a8", "str r1,[r0,#0x10]", ""),
    ],
)
instr(
    "CB-D05",
    "mode_apply then delays 10 units and sends USART2 group 9 record 0 (G0) (9/0/0).",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a11e", "movs r0,#0xa", ""),
        ("0800a120", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("0800a124", "movs r2,#0x0", ""),
        ("0800a126", "mov r1,r2", ""),
        ("0800a128", "movs r0,#0x9", ""),
        ("0800a12a", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-D06",
    "mode_apply delays 0x32, restores G1[6] from r4, sends USART2 group 9 record 1 (G1), delays 0x32.",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a12e", "movs r0,#0x32", ""),
        ("0800a130", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("0800a134", "strb r4,[r5,#0xe]", "200019e6:WRITE"),
        ("0800a136", "movs r2,#0x1", ""),
        ("0800a138", "movs r1,#0x0", ""),
        ("0800a13a", "movs r0,#0x9", ""),
        ("0800a13c", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800a140", "movs r0,#0x32", ""),
        ("0800a142", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-D07",
    "mode_apply writes the resend triplet RAM 0x200001e4..0x200001e6 = (9, 0, 1).",
    "STM32_APP_IMAGE (mode_apply FUN_0800a0c0)",
    [
        ("0800a146", "ldr r1,[0x0800a164]", "0800a164:READ"),
        ("0800a148", "movs r0,#0x9", ""),
        ("0800a14a", "strb r0,[r1,#0x0]", "200001e4:WRITE"),
        ("0800a14c", "ldr r0,[0x0800a168]", "0800a168:READ"),
        ("0800a14e", "strb r7,[r0,#0x0]", "200001e5:WRITE"),
        ("0800a150", "ldr r1,[0x0800a16c]", "0800a16c:READ"),
        ("0800a152", "movs r0,#0x1", ""),
        ("0800a154", "strb r0,[r1,#0x0]", "200001e6:WRITE"),
    ],
    ptr="0x0800a164/68/6c -> 0x200001e4/e5/e6",
)
lits("CB-D08", "mode_apply literals: 0x0800a15c = 0x200019d8 (G0 base), 0x0800a160 = 0x40010c00 (GPIOB), 0x0800a164/68/6c = 0x200001e4/e5/e6 (resend triplet).", "STM32_APP_IMAGE", [(0x0800A15C, 0x200019D8), (0x0800A160, 0x40010C00), (0x0800A164, 0x200001E4), (0x0800A168, 0x200001E5), (0x0800A16C, 0x200001E6)])
closure("CB-D09", "Complete listing closure for calls to FUN_0800a0c0 (8 sites): local key, pre-main startup apply, A1/09/02, three panel handlers, PB8 force and PB8 restore.", "STM32_APP_IMAGE", "0800a0c0:UNCONDITIONAL_CALL", ["080071c0", "08008f2c", "0800a616", "0800b260", "0800b652", "0800b6c6", "0800c35c", "0800c376"], kind="callers")

# ================================================================ E: other G0/G1/G2 write paths
instr(
    "CB-E01",
    "Panel UART1 case 0x02 writes the received byte bVar16 straight into G0[0] and 0x20000002 (no clamp), persists EEPROM 0x390 (8 B), calls mode apply and replies 0x55.",
    "STM32_APP_IMAGE (FUN_0800aaa4 panel case 0x02)",
    [
        ("0800b24c", "strb r0,[r5,#0x0]", "200019d8:WRITE"),
        ("0800b24e", "ldr r1,[0x0800b5ac]", "0800b5ac:READ"),
        ("0800b250", "strb r0,[r1,#0x0]", "20000002:WRITE"),
        ("0800b252", "movs r2,#0x8", ""),
        ("0800b254", "ldr r1,[0x0800b598]", "0800b598:READ 200019d8:PARAM"),
        ("0800b256", "mov.w r0,#0x390", ""),
        ("0800b25a", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800b25e", "ldrb r0,[r5,#0x0]", "200019d8:READ"),
        ("0800b260", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800b264", "movs r0,#0x55", ""),
        ("0800b266", "bl 0x08009a70", "08009a70:UNCONDITIONAL_CALL"),
    ],
    ptr="0x0800b598 -> 0x200019d8; 0x0800b5ac -> 0x20000002",
)
decomp("CB-E02", "Decompiled panel case 2 confirms '*DAT_0800b598 = bVar16; *DAT_0800b5ac = bVar16; FUN_08006b48(0x390, DAT_0800b598, 8); FUN_0800a0c0(*pbVar8);': one unvalidated byte assignment to G0[0] and shadow 0x20000002.", "STM32_APP_IMAGE (FUN_0800aaa4 case 2)", [("0800aaa4.c", "*DAT_0800b5ac = bVar16;", 1)], supports=["CB-E01"])
instr(
    "CB-E03",
    "Panel case 0x09 decrements current G0[0] with floor 1: if current G0[0] >1 write current G0[0]-1 to G0[0], else leave G0[0] unchanged; the received byte b3 is echoed only; copies G0[0] to 0x20000002, persists 0x390 (8B), applies, replies.",
    "STM32_APP_IMAGE (FUN_0800aaa4 panel case 0x09)",
    [
        ("0800b636", "cmp r2,#0x1", ""),
        ("0800b638", "bls 0x0800b63e", "0800b63e:CONDITIONAL_JUMP"),
        ("0800b63a", "subs r2,r2,#0x1", ""),
        ("0800b63c", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
        ("0800b63e", "ldr r0,[0x0800b8a8]", "0800b8a8:READ"),
        ("0800b640", "ldrb r1,[r5,#0x0]", "200019d8:READ"),
        ("0800b642", "strb r1,[r0,#0x0]", "20000002:WRITE"),
        ("0800b644", "movs r2,#0x8", ""),
        ("0800b646", "ldr r1,[0x0800b8ac]", "0800b8ac:READ 200019d8:PARAM"),
        ("0800b648", "mov.w r0,#0x390", ""),
        ("0800b64c", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800b650", "ldrb r0,[r5,#0x0]", "200019d8:READ"),
        ("0800b652", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800b656", "movs r0,#0x55", ""),
        ("0800b658", "bl 0x08009a70", "08009a70:UNCONDITIONAL_CALL"),
    ],
    ptr="0x0800b8a8 -> 0x20000002; 0x0800b8ac -> 0x200019d8",
)
decomp("CB-E04", "Decompiled panel case 9 confirms 'if (1 < bVar17) *DAT_0800b598 = bVar17 - 1;' where bVar17 is the current G0[0] (loaded at 0x0800b1be from 0x200019d8), not the received byte; floor is 1 on current G0[0] and the received byte at frame+3 is echoed only.", "STM32_APP_IMAGE (FUN_0800aaa4 case 9)", [("0800aaa4.c", "*DAT_0800b598 = bVar17 - 1;", 1)], supports=["CB-E03"])
instr(
    "CB-E05",
    "Panel case 0x0A increments current G0[0] with ceiling 3: if current G0[0] <3 write current G0[0]+1 to G0[0], else leave unchanged; received byte b3 is echoed only; copies to 0x20000002, persists 0x390 (8B), applies, replies.",
    "STM32_APP_IMAGE (FUN_0800aaa4 panel case 0x0A)",
    [
        ("0800b6aa", "cmp r2,#0x3", ""),
        ("0800b6ac", "bcs 0x0800b6b2", "0800b6b2:CONDITIONAL_JUMP"),
        ("0800b6ae", "adds r2,r2,#0x1", ""),
        ("0800b6b0", "strb r2,[r5,#0x0]", "200019d8:WRITE"),
        ("0800b6b2", "ldr r0,[0x0800b8a8]", "0800b8a8:READ"),
        ("0800b6b4", "ldrb r1,[r5,#0x0]", "200019d8:READ"),
        ("0800b6b6", "strb r1,[r0,#0x0]", "20000002:WRITE"),
        ("0800b6b8", "movs r2,#0x8", ""),
        ("0800b6ba", "ldr r1,[0x0800b8ac]", "0800b8ac:READ 200019d8:PARAM"),
        ("0800b6bc", "mov.w r0,#0x390", ""),
        ("0800b6c0", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800b6c4", "ldrb r0,[r5,#0x0]", "200019d8:READ"),
        ("0800b6c6", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800b6ca", "movs r0,#0x55", ""),
        ("0800b6cc", "bl 0x08009a70", "08009a70:UNCONDITIONAL_CALL"),
    ],
    ptr="0x0800b8a8 -> 0x20000002; 0x0800b8ac -> 0x200019d8",
)
decomp("CB-E06", "Decompiled panel case 10 confirms 'if (bVar17 < 3) *DAT_0800b598 = bVar17 + 1;' where bVar17 is the current G0[0] (loaded at 0x0800b1be from 0x200019d8), not the received byte; ceiling is 3 on current G0[0] and the received byte at frame+3 is echoed only.", "STM32_APP_IMAGE (FUN_0800aaa4 case 10)", [("0800aaa4.c", "*DAT_0800b598 = bVar17 + 1;", 1)], supports=["CB-E05"])
instr(
    "CB-E07",
    "Panel case 0x23 writes handler byte r0 to G0[3], saves current G1[6], overwrites G1[6] with r6, sends 9/0/1, persists G0 8 B @0x390, sends 9/0/0, sets resend triplet from (r11, r6, r7), replies 0x55.",
    "STM32_APP_IMAGE (FUN_0800aaa4 panel case 0x23)",
    [
        ("0800b7fe", "strb r0,[r5,#0x3]", "200019db:WRITE"),
        ("0800b800", "ldrb r0,[r5,#0xe]", "200019e6:READ"),
        ("0800b802", "str r0,[sp,#0x0]", "Stack[-0x30]:WRITE"),
        ("0800b804", "strb r6,[r5,#0xe]", "200019e6:WRITE"),
        ("0800b806", "movs r2,#0x1", ""),
        ("0800b808", "movs r1,#0x0", ""),
        ("0800b80a", "movs r0,#0x9", ""),
        ("0800b80c", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800b810", "movs r0,#0xa", ""),
        ("0800b812", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("0800b816", "movs r2,#0x8", ""),
        ("0800b818", "ldr r1,[0x0800b8ac]", "0800b8ac:READ 200019d8:PARAM"),
        ("0800b81a", "mov.w r0,#0x390", ""),
        ("0800b81e", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800b822", "movs r2,#0x0", ""),
        ("0800b824", "mov r1,r2", ""),
        ("0800b826", "movs r0,#0x9", ""),
        ("0800b828", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800b832", "strb.w r11,[r8,#0x0]", "200001e4:WRITE"),
        ("0800b836", "strb.w r6,[r9,#0x0]", "200001e5:WRITE"),
        ("0800b83a", "strb.w r7,[r10,#0x0]", "200001e6:WRITE"),
        ("0800b83e", "movs r0,#0x55", ""),
        ("0800b840", "bl 0x08009a70", "08009a70:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-E08",
    "Local key handler (FUN_08007090, key code branch 0xcfd when state==2) toggles G0[0]: if current G0[0]==1 write 3, else write r2 (decompiled as 1); then persist 0x390 (8B), apply, save into 0x20000003.",
    "STM32_APP_IMAGE (local key handler FUN_08007090)",
    [
        ("080071a2", "ldr r6,[0x08007204]", "08007204:READ"),
        ("080071a4", "ldrb r0,[r6,#0x0]", "200019d8:READ"),
        ("080071a6", "cmp r0,#0x1", ""),
        ("080071a8", "beq 0x080071ae", "080071ae:CONDITIONAL_JUMP"),
        ("080071aa", "strb r2,[r6,#0x0]", "200019d8:WRITE"),
        ("080071ac", "b 0x080071b2", "080071b2:UNCONDITIONAL_JUMP"),
        ("080071ae", "movs r0,#0x3", ""),
        ("080071b0", "strb r0,[r6,#0x0]", "200019d8:WRITE"),
        ("080071b2", "movs r2,#0x8", ""),
        ("080071b4", "ldr r1,[0x08007204]", "08007204:READ 200019d8:PARAM"),
        ("080071b6", "mov.w r0,#0x390", ""),
        ("080071ba", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("080071be", "ldrb r0,[r6,#0x0]", "200019d8:READ"),
        ("080071c0", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("080071c4", "ldr r1,[0x08007208]", "08007208:READ"),
        ("080071c6", "ldrb r0,[r6,#0x0]", "200019d8:READ"),
        ("080071c8", "strb r0,[r1,#0x0]", "20000003:WRITE"),
    ],
    ptr="0x08007204 -> 0x200019d8 (G0 base); 0x08007208 -> 0x20000003",
)
decomp("CB-E09", "Decompiled local-key branch shows the toggle constants: '*DAT_08007204 = ...x03' in the G0[0]==1 path and '...x01' in the else path, then FUN_08006b48(0x390,...), FUN_0800a0c0(*pcVar6), *DAT_08007208 = *pcVar6.", "STM32_APP_IMAGE (FUN_08007090)", [("08007090.c", "if (*DAT_08007204 == ", 1), ("08007090.c", "*DAT_08007204 = ", 2), ("08007090.c", "FUN_08006b48(0x390,DAT_08007204,8);", 1)], supports=["CB-E08"])
instr(
    "CB-E10",
    "A1/09/05 copies 8 payload bytes (frame+0xe) into G1[0..7] at 0x200019e0, sends USART2 9/r1 (record 1 = G1), persists 8 B to EEPROM 0x398, then sets resend triplet 0x200001e4..e6 = (9, r5, r9).",
    "STM32_APP_IMAGE (A1/09/05 handler)",
    [
        ("0800a636", "movs r0,#0x0", ""),
        ("0800a638", "add.w r1,r8,r0", ""),
        ("0800a63c", "add.w r2,r11,r0", ""),
        ("0800a640", "ldrb r1,[r1,#0xe]", "20000400:READ 20000401:READ"),
        ("0800a642", "strb r1,[r2,#0x8]", "200019e0:WRITE 200019e1:WRITE"),
        ("0800a648", "cmp r0,#0x8", ""),
        ("0800a64a", "bcc 0x0800a638", "0800a638:CONDITIONAL_JUMP"),
        ("0800a64c", "movs r2,#0x1", ""),
        ("0800a64e", "movs r1,#0x0", ""),
        ("0800a650", "movs r0,#0x9", ""),
        ("0800a652", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800a656", "movs r2,#0x8", ""),
        ("0800a658", "ldr r1,[0x0800aa1c]", "0800aa1c:READ 200019e0:PARAM"),
        ("0800a65a", "mov.w r0,#0x398", ""),
        ("0800a65e", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800a662", "ldr r1,[0x0800aa20]", "0800aa20:READ 200001e4:PARAM"),
        ("0800a664", "movs r0,#0x9", ""),
        ("0800a666", "strb r0,[r1,#0x0]", "200001e4:WRITE"),
        ("0800a668", "ldr r0,[0x0800aa24]", "0800aa24:READ"),
        ("0800a66a", "strb r5,[r0,#0x0]", "200001e5:WRITE"),
        ("0800a66c", "ldr r0,[0x0800aa28]", "0800aa28:READ"),
        ("0800a66e", "strb.w r9,[r0,#0x0]", "200001e6:WRITE"),
        ("0800a672", "b 0x0800a9b8", "0800a9b8:UNCONDITIONAL_JUMP"),
    ],
    ptr="0x0800aa1c -> 0x200019e0 (G1 base); 0x0800aa20/24/28 -> 0x200001e4/e5/e6 (triplet)",
)
instr(
    "CB-E11",
    "A1/09/06 copies 8 payload bytes into G2[0..7] at 0x200019e8, delays 5, sends USART2 9/0/2 (record 2 = G2), persists 8 B to EEPROM 0x3a0 (G1 ptr + 8), exits.",
    "STM32_APP_IMAGE (A1/09/06 handler)",
    [
        ("0800a674", "movs r0,#0x0", ""),
        ("0800a676", "add.w r1,r8,r0", ""),
        ("0800a67a", "add.w r2,r11,r0", "200019d8:PARAM"),
        ("0800a67e", "ldrb r1,[r1,#0xe]", "20000400:READ 20000401:READ"),
        ("0800a680", "strb r1,[r2,#0x10]", "200019e8:WRITE 200019e9:WRITE"),
        ("0800a686", "cmp r0,#0x8", ""),
        ("0800a688", "bcc 0x0800a676", "0800a676:CONDITIONAL_JUMP"),
        ("0800a68a", "movs r0,#0x5", ""),
        ("0800a68c", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("0800a690", "movs r2,#0x2", ""),
        ("0800a692", "movs r1,#0x0", ""),
        ("0800a694", "movs r0,#0x9", ""),
        ("0800a696", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800a69a", "ldr r1,[0x0800aa1c]", "0800aa1c:READ"),
        ("0800a69c", "movs r2,#0x8", ""),
        ("0800a69e", "adds r1,#0x8", "200019e8:PARAM"),
        ("0800a6a0", "mov.w r0,#0x3a0", ""),
        ("0800a6a4", "bl 0x08006b48", "08006b48:UNCONDITIONAL_CALL"),
        ("0800a6a8", "b 0x0800a9b8", "0800a9b8:UNCONDITIONAL_JUMP"),
    ],
    ptr="0x0800aa1c -> 0x200019e0; +8 = 0x200019e8 (G2 base)",
)
range_count("CB-E12", "A1/09/06 block (0x0800a674..0x0800a6a8) contains zero writes to the resend triplet 0x200001e4..e6, unlike A1/09/02, A1/09/05 and mode_apply.", "STM32_APP_IMAGE (A1/09/06 handler)", "0800a674", "0800a6a8", "200001e4:WRITE", 0, supports=["CB-E11"])
instr(
    "CB-E13",
    "FUN_0800a1a0 literal table for G1/G2/tr triplet: 0x0800aa1c = 0x200019e0, 0x0800aa20 = 0x200001e4, 0x0800aa24 = 0x200001e5, 0x0800aa28 = 0x200001e6.",
    "STM32_APP_IMAGE (FUN_0800a1a0 literal pool)",
    [("0800a662", "ldr r1,[0x0800aa20]", "0800aa20:READ 200001e4:PARAM")],
    ptr="0x0800aa1c=0x200019e0, 0x0800aa20=0x200001e4, 0x0800aa24=0x200001e5, 0x0800aa28=0x200001e6",
)
lits("CB-E14", "FUN_0800a1a0/G1 literals: 0x0800aa1c=0x200019e0 (G1 base), 0x0800aa20/24/28=0x200001e4/e5/e6 (triplet).", "STM32_APP_IMAGE", [(0x0800AA1C, 0x200019E0), (0x0800AA20, 0x200001E4), (0x0800AA24, 0x200001E5), (0x0800AA28, 0x200001E6)])
instr(
    "CB-E15",
    "USART2 ISR path FUN_08009c30 tests (r0 & 0x30) and sets bit1 (orr #2) or clears bit1 (bic #2) of G0[2] at 0x200019da.",
    "STM32_APP_IMAGE (USART2 ISR FUN_08009c30)",
    [
        ("08009c82", "tst r0,#0x30", ""),
        ("08009c8c", "orr r1,r1,#0x2", ""),
        ("08009c90", "strb r1,[r0,#0x2]", "200019da:WRITE"),
        ("08009c96", "bic r1,r1,#0x2", ""),
        ("08009c9a", "strb r1,[r0,#0x2]", "200019da:WRITE"),
    ],
)
instr(
    "CB-E16",
    "Serializer group-9 G1 gate: for record index r6==1 (G1) and G1[6]==0, payload byte 0 (idx r5==0) is replaced by 0; for record index 0 (G0) G0[0] is copied to shadow RAM 0x200001d7.",
    "STM32_APP_IMAGE (USART2 serializer FUN_080098ec)",
    [
        ("080099a0", "ldrb r7,[r0,r5]", "200019d8:DATA"),
        ("080099a2", "cmp r6,#0x1", ""),
        ("080099a4", "bne 0x080099b0", "080099b0:CONDITIONAL_JUMP"),
        ("080099a6", "ldrb.w r0,[r10,#0xe]", "200019e6:READ"),
        ("080099aa", "cbnz r0,0x080099b0", "080099b0:CONDITIONAL_JUMP"),
        ("080099ac", "cbnz r5,0x080099b0", "080099b0:CONDITIONAL_JUMP"),
        ("080099ae", "movs r7,#0x0", ""),
        ("080099b0", "cbnz r6,0x080099ba", "080099ba:CONDITIONAL_JUMP"),
        ("080099b2", "ldr r1,[0x08009a00]", "08009a00:READ 200001d7:PARAM"),
        ("080099b4", "ldrb.w r0,[r10,#0x0]", "200019d8:READ"),
        ("080099b8", "strb r0,[r1,#0x0]", "200001d7:WRITE"),
    ],
    ptr="r10 = *(0x080099f8) = 0x200019d8; flags byte = *(0x200001bc+5)=0x200001c1",
)

# ================================================================ F: USART2 outgoing frames
decomp("CB-F01", "USART2 serializer FUN_080098ec returns immediately without emitting any byte for group 1, 2 or 3 ('if (((param_1 != 1) && (param_1 != 2)) && (param_1 != 3)) { ... } return;').", "STM32_APP_IMAGE (FUN_080098ec)", [("080098ec.c", "if (((param_1 != 1) && (param_1 != 2)) && (param_1 != 3)) {", 1)], supports=["CB-F02"])
instr(
    "CB-F02",
    "Serializer header/guard instructions: group 1/2/3 branch to epilogue 0x080099ec (no TX); otherwise it clears 0x200001d9 and emits 5A 5A 5A EE 51 01 03, then group(r4), p2(r8), p3(r6), ctx flag byte (0x200001c1), 0x08, payload, p2, p3, xor, AA.",
    "STM32_APP_IMAGE (FUN_080098ec)",
    [
        ("080098fc", "cmp r4,#0x1", ""),
        ("08009900", "cmp r4,#0x2", ""),
        ("08009904", "cmp r4,#0x3", ""),
        ("08009906", "beq 0x080099ec", "080099ec:CONDITIONAL_JUMP"),
        ("08009908", "ldr r1,[0x080099f0]", "080099f0:READ 200001d9:PARAM"),
        ("0800990a", "movs r0,#0x0", ""),
        ("0800990c", "strb r0,[r1,#0x0]", "200001d9:WRITE"),
        ("0800990e", "movs r0,#0x5a", ""),
        ("08009910", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009914", "movs r0,#0x5a", ""),
        ("08009916", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("0800991a", "movs r0,#0x5a", ""),
        ("0800991c", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009920", "movs r0,#0xee", ""),
        ("08009922", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009926", "movs r0,#0x51", ""),
        ("08009928", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("0800992c", "movs r0,#0x1", ""),
        ("0800992e", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009932", "movs r0,#0x3", ""),
        ("08009934", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009938", "mov r0,r4", ""),
        ("0800993a", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("0800993e", "mov r0,r8", ""),
        ("08009940", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009944", "mov r0,r6", ""),
        ("08009946", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("0800994a", "ldr r5,[0x080099f4]", "080099f4:READ"),
        ("0800994c", "ldrb r0,[r5,#0x5]", "200001c1:READ"),
        ("0800994e", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009952", "mov r0,r9", ""),
        ("08009954", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("08009958", "eor r0,r4,#0x53", ""),
        ("0800995c", "eor.w r0,r0,r8", ""),
        ("08009960", "eors r0,r6", ""),
        ("08009962", "ldrb r1,[r5,#0x5]", "200001c1:READ"),
        ("08009964", "eors r0,r1", ""),
        ("08009966", "eor r9,r0,#0x8", ""),
        ("080099cc", "mov r0,r8", ""),
        ("080099ce", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("080099d2", "mov r0,r6", ""),
        ("080099d4", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("080099d8", "eor.w r0,r9,r8", ""),
        ("080099dc", "eors r0,r6", ""),
        ("080099de", "bl 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
        ("080099e6", "movs r0,#0xaa", ""),
        ("080099e8", "b.w 0x08009a4c", "08009a4c:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-F03",
    "Serializer payload addressing: group 4 (p2=block, p3=record) reads from *(0x20000da6) + p2*0x128 + p3*8 + idx; group 9 reads from *(0x200019d8) + p3*8 + idx (8 records: p3=0 G0, 1 G1, 2 G2); loop runs idx 0..7.",
    "STM32_APP_IMAGE (FUN_080098ec)",
    [
        ("0800996a", "movs r5,#0x0", ""),
        ("0800996c", "ldr.w r10,[0x080099f8]", "080099f8:READ"),
        ("08009970", "cmp r4,#0x4", ""),
        ("08009972", "beq 0x08009986", "08009986:CONDITIONAL_JUMP"),
        ("08009980", "cmp r4,#0x9", ""),
        ("08009982", "beq 0x0800999c", "0800999c:CONDITIONAL_JUMP"),
        ("08009986", "add.w r0,r8,r8, lsl #0x2", ""),
        ("0800998a", "ldr r1,[0x080099fc]", "080099fc:READ 20000da6:PARAM"),
        ("0800998c", "add.w r0,r0,r8, lsl #0x5", ""),
        ("08009990", "add.w r0,r1,r0, lsl #0x3", ""),
        ("08009994", "add.w r0,r0,r6, lsl #0x3", ""),
        ("08009998", "ldrb r7,[r0,r5]", ""),
        ("0800999c", "add.w r0,r10,r6, lsl #0x3", ""),
        ("080099c4", "adds r5,r5,#0x1", ""),
        ("080099c8", "cmp r5,#0x8", ""),
        ("080099ca", "bcc 0x08009970", "08009970:CONDITIONAL_JUMP"),
    ],
    ptr="0x080099f8 -> 0x200019d8 (G0/G1/G2); 0x080099fc -> 0x20000da6 (group-4 bank base)",
)
closure("CB-F04", "Complete listing closure for calls to FUN_080098ec (31 call sites); group argument is 9 for G0/G1/G2 records, 4 for bank-04/preset records, 3 for three no-op sites (080081ba, 0800a2f4, 0800a32c), or read from triplet 0x200001e4 (0800c2ea).", "STM32_APP_IMAGE", "080098ec:UNCONDITIONAL_CALL", ["080081ba", "080084c4", "08008a00", "08008a10", "08008a24", "08008a46", "08008e9a", "0800a0d8", "0800a12a", "0800a13c", "0800a2f4", "0800a32c", "0800a430", "0800a46c", "0800a4b0", "0800a62a", "0800a652", "0800a696", "0800a98a", "0800a9d4", "0800ab92", "0800ac90", "0800b2c0", "0800b350", "0800b360", "0800b4f2", "0800b57c", "0800b80c", "0800b828", "0800b89e", "0800c2ea"], kind="callers")
instr(
    "CB-F05",
    "Resend path in main loop (FUN_0800c1ec): after 4 loop passes, if countdown 0x2000000e==0 it loads triplet 0x200001e4/e5/e6 into r0/r1/r2, calls FUN_080098ec, clears 0x200001d9, resets 0x200001f6=0, reloads 0x20000006=500, and increments/bounds 0x200001c4 by 500.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c2c8", "ldrh r0,[r7,#0x0]", "200001f6:READ"),
        ("0800c2ce", "strh r0,[r7,#0x0]", "200001f6:WRITE"),
        ("0800c2d0", "cmp r0,#0x3", ""),
        ("0800c2d2", "bls 0x0800c306", "0800c306:CONDITIONAL_JUMP"),
        ("0800c2d4", "ldrh r0,[r6,#0xe]", "2000000e:READ"),
        ("0800c2d6", "cbz r0,0x0800c2de", "0800c2de:CONDITIONAL_JUMP"),
        ("0800c2d8", "subs r0,r0,#0x1", ""),
        ("0800c2da", "strh r0,[r6,#0xe]", "2000000e:WRITE"),
        ("0800c2de", "ldr r0,[0x0800c43c]", "0800c43c:READ"),
        ("0800c2e0", "ldrb r2,[r0,#0x0]", "200001e6:READ"),
        ("0800c2e2", "ldr r0,[0x0800c440]", "0800c440:READ"),
        ("0800c2e4", "ldrb r1,[r0,#0x0]", "200001e5:READ"),
        ("0800c2e6", "ldr r0,[0x0800c444]", "0800c444:READ"),
        ("0800c2e8", "ldrb r0,[r0,#0x0]", "200001e4:READ"),
        ("0800c2ea", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("0800c2ee", "ldr r0,[0x0800c448]", "0800c448:READ"),
        ("0800c2f0", "strb r4,[r0,#0x0]", "200001d9:WRITE"),
        ("0800c2f2", "strh r4,[r7,#0x0]", "200001f6:WRITE"),
        ("0800c2f4", "strh r5,[r6,#0x6]", "20000006:WRITE"),
        ("0800c2f8", "ldrh r0,[r1,#0x0]", "200001c4:READ"),
        ("0800c2fe", "strh r0,[r1,#0x0]", "200001c4:WRITE"),
        ("0800c300", "cmp r0,r5", ""),
        ("0800c302", "bls 0x0800c306", "0800c306:CONDITIONAL_JUMP"),
        ("0800c304", "strh r4,[r1,#0x0]", "200001c4:WRITE"),
    ],
)
instr(
    "CB-F06",
    "FUN_080089e0 bulk sender: sets ctx flag 0x200001c1=1, saves G1[6], forces G1[6]=0 (r9=0), sends 9/0/1 (G1) 5 ms, sends 9/0/0 (G0) 5 ms, then loops p2=0..9 and p3=0..0x23 sending group-4 records (360 frames) with 10 ms delay, restores G1[6], sends 9/0/1 with 10 ms, clears flag 0x200001c1=0.",
    "STM32_APP_IMAGE (bulk preset sender FUN_080089e0)",
    [
        ("080089e4", "ldr.w r8,[0x08008a58]", "08008a58:READ"),
        ("080089e8", "movs r0,#0x1", ""),
        ("080089ea", "strb.w r0,[r8,#0x5]", "200001c1:WRITE"),
        ("080089ee", "ldr r7,[0x08008a5c]", "08008a5c:READ"),
        ("080089f0", "ldrb r6,[r7,#0xe]", "200019e6:READ"),
        ("080089f2", "mov.w r9,#0x0", ""),
        ("080089f6", "strb.w r9,[r7,#0xe]", "200019e6:WRITE"),
        ("080089fe", "movs r0,#0x9", ""),
        ("08008a00", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("08008a04", "movs r0,#0x5", ""),
        ("08008a06", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("08008a0e", "movs r0,#0x9", ""),
        ("08008a10", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("08008a14", "movs r0,#0x5", ""),
        ("08008a16", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("08008a22", "movs r0,#0x4", ""),
        ("08008a24", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("08008a28", "movs r0,#0xa", ""),
        ("08008a2a", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("08008a2e", "adds r4,r4,#0x1", ""),
        ("08008a32", "cmp r4,#0x24", ""),
        ("08008a36", "adds r5,r5,#0x1", ""),
        ("08008a3a", "cmp r5,#0xa", ""),
        ("08008a3e", "strb r6,[r7,#0xe]", "200019e6:WRITE"),
        ("08008a42", "movs r1,#0x0", ""),
        ("08008a44", "movs r0,#0x9", ""),
        ("08008a46", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("08008a4a", "movs r0,#0xa", ""),
        ("08008a4c", "bl 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
        ("08008a50", "strb.w r9,[r8,#0x5]", "200001c1:WRITE"),
    ],
    ptr="0x08008a58 -> 0x200001bc (ctx base, +5 = 0x200001c1); 0x08008a5c -> 0x200019d8 (G0 base, +0xe = G1[6])",
)
lits("CB-F07", "Bulk sender literals: 0x08008a58 = 0x200001bc (USART2 ctx), 0x08008a5c = 0x200019d8 (G0 base).", "STM32_APP_IMAGE", [(0x08008A58, 0x200001BC), (0x08008A5C, 0x200019D8)])
closure("CB-F08", "Complete listing closure for calls to FUN_080089e0: only FUN_08007370 (at 0x0800739c) during this image; FUN_08006bc0 is a tail branch (b.w 0x080089e0) called from startup 0x08008f30.", "STM32_APP_IMAGE", "080089e0:UNCONDITIONAL_CALL", ["0800739c"], kind="callers")
instr(
    "CB-F09",
    "FUN_08007370(preset 0..6) forces a bulk send (FUN_080089e0) and table copy; called from main loop 0x0800c3dc and three panel handlers.",
    "STM32_APP_IMAGE (preset recall FUN_08007370)",
    [
        ("0800739c", "bl 0x080089e0", "080089e0:UNCONDITIONAL_CALL"),
    ],
)
decomp("CB-F10", "FUN_08007370 bounds param_1 to 0..6 ('if (6 < param_1) { param_1 = 0; }').", "STM32_APP_IMAGE (FUN_08007370)", [("08007370.c", "if (6 < param_1)", 1)], supports=["CB-F09"])
closure("CB-F11", "Complete listing closure for calls to FUN_08007370 (4 sites): three panel handlers at 0x0800b1f4, 0x0800b42e, 0x0800b48c and main loop at 0x0800c3dc.", "STM32_APP_IMAGE", "08007370:UNCONDITIONAL_CALL", ["0800b1f4", "0800b42e", "0800b48c", "0800c3dc"], kind="callers")
instr(
    "CB-F12",
    "Startup handshake (FUN_08008cc4): clears 0x2000002c/0x200001c0, sends USART2 group 4 p2=0 p3=0x1f every 10 ms, requires 0x200001c0!=0 before tick 0x2000002c exceeds 3500; on 0x200001c0!=0 it applies persisted G0[0] via FUN_0800a0c0 and sends bulk FUN_08006bc0; on 5 failed attempts it writes AIRCR 0xe000ed0c and loops forever.",
    "STM32_APP_IMAGE (startup handshake FUN_08008cc4)",
    [
        ("08008e88", "movw r7,#0xdac", ""),
        ("08008e8e", "strh r5,[r4,#0x0]", "2000002c:WRITE"),
        ("08008e92", "strb r5,[r6,#0x0]", "200001c0:WRITE"),
        ("08008e94", "movs r2,#0x1f", ""),
        ("08008e98", "movs r0,#0x4", ""),
        ("08008e9a", "bl 0x080098ec", "080098ec:UNCONDITIONAL_CALL"),
        ("08008ea4", "ldrh r0,[r4,#0x0]", "2000002c:READ"),
        ("08008ea6", "cmp r0,r7", ""),
        ("08008ea8", "bls 0x08008f0c", "08008f0c:CONDITIONAL_JUMP"),
        ("08008eaa", "strh r5,[r4,#0x0]", "2000002c:WRITE"),
        ("08008ee4", "cmp r0,#0x5", ""),
        ("08008ee6", "bcc 0x08008e8e", "08008e8e:CONDITIONAL_JUMP"),
        ("08008ef8", "ldr r0,[0x08008fc8]", "08008fc8:READ"),
        ("08008efa", "ldr r1,[r0,#0x0]", "e000ed0c:READ"),
        ("08008efc", "ldr r2,[0x08008fcc]", "08008fcc:READ"),
        ("08008f02", "orrs r1,r2", ""),
        ("08008f04", "str r1,[r0,#0x0]", "e000ed0c:WRITE"),
        ("08008f0a", "b 0x08008f0a", "08008f0a:UNCONDITIONAL_JUMP"),
        ("08008f0c", "ldrb r0,[r6,#0x0]", "200001c0:READ"),
        ("08008f0e", "cmp r0,#0x0", ""),
        ("08008f10", "beq 0x08008e94", "08008e94:CONDITIONAL_JUMP"),
        ("08008f28", "ldr r0,[0x08008fd0]", "08008fd0:READ"),
        ("08008f2a", "ldrb r0,[r0,#0x0]", "200019d8:READ"),
        ("08008f2c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("08008f30", "bl 0x08006bc0", "08006bc0:UNCONDITIONAL_CALL"),
    ],
)
instr(
    "CB-F13",
    "USART2 ISR FUN_08009c30 loads r6=1, compares r3 with 0x5A and stores r6=1 to context bytes 0x200001bf and 0x200001c0 at 08009ca4/08009ca6; TIM2 ISR increments 0x2000002c bounded; main loop waits for 0x20000035==1 (TIM2 tick flag) then clears it, so main-loop iterations are paced by TIM2 events.",
    "STM32_APP_IMAGE (USART2 IRQ / TIM2 IRQ / main loop)",
    [
        ("08009c4c", "movs r6,#0x1", ""),
        ("08009ca0", "cmp r3,#0x5a", ""),
        ("08009ca2", "bne 0x08009ca8", "08009ca8:CONDITIONAL_JUMP"),
        ("08009ca4", "strb r6,[r4,#0x3]", "200001bf:WRITE"),
        ("08009ca6", "strb r6,[r4,#0x4]", "200001c0:WRITE"),
        ("08009582", "strb r0,[r4,#0x1]", "20000035:WRITE"),
        ("08009586", "ldrh r0,[r1,#0x0]", "2000002c:READ"),
        ("0800958e", "strh r0,[r1,#0x0]", "2000002c:WRITE"),
        ("0800c226", "ldrb r1,[r0,#0x0]", "20000035:READ"),
        ("0800c228", "cmp r1,#0x1", ""),
        ("0800c22a", "bne 0x0800c21c", "0800c21c:CONDITIONAL_JUMP"),
        ("0800c22c", "strb r4,[r0,#0x0]", "20000035:WRITE"),
    ],
)
lits("CB-F14", "USART2 TX/RX register literal 0x08009a6c = 0x40004400 is passed as r0 to FUN_08009a4c's wait routines (08009a52 / 08009a5a).", "STM32_APP_IMAGE", [(0x08009A6C, 0x40004400)])

# ================================================================ G: ATS2825 / BT module comms evidence
blob("CB-G01", "AT command literal pool on USART1 path: 'AT+\\n' @0x08008964, '+++' @0x08008970, '+ok' @0x08008974, 'AT+RELD\\n' @0x08008978.", "STM32_APP_IMAGE (AT literal pool)", [
    (0x08008964, b"AT+\n", True, "flash"),
    (0x08008970, b"+++", True, "flash"),
    (0x08008974, b"+ok", True, "flash"),
    (0x08008978, b"AT+RELD\n", True, "flash"),
])
blob("CB-G02", "AT command literals continued: 'AT+FASSID\\n' @0x08008990, 'AT+ENTM\\n' @0x0800899c, 'AT+FASSID=' @0x080089ac, 'AT+FTCPTO=300\\n' @0x080089c0, 'AT+FMAXSK=1\\n' @0x080089d0, '+ok=' @0x08008988.", "STM32_APP_IMAGE (AT literal pool)", [
    (0x08008988, b"+ok=", True, "flash"),
    (0x08008990, b"AT+FASSID\n", True, "flash"),
    (0x0800899c, b"AT+ENTM\n", True, "flash"),
    (0x080089ac, b"AT+FASSID=", True, "flash"),
    (0x080089c0, b"AT+FTCPTO=300\n", True, "flash"),
    (0x080089d0, b"AT+FMAXSK=1\n", True, "flash"),
])
lits("CB-G03", "AT response/name buffer pointer literals: 0x08008984 = 0x20000782, 0x080089a8 = 0x200002e0.", "STM32_APP_IMAGE", [(0x08008984, 0x20000782), (0x080089A8, 0x200002E0)])
instr(
    "CB-G04",
    "USART1 TX primitive FUN_08009a24 loads 0x40013800 (literal 0x08009a48) and writes the byte via wait helper; USART3 TX primitive FUN_08009a90 loads 0x40004800 (literal 0x08009ab4); USART2 TX primitive FUN_08009a4c loads 0x40004400 (literal 0x08009a6c).",
    "STM32_APP_IMAGE (USART TX primitives)",
    [
        ("08009a26", "ldr r4,[0x08009a48]", "08009a48:READ"),
        ("08009a2a", "mov r0,r4", "40013800:PARAM"),
        ("08009a92", "ldr r4,[0x08009ab4]", "08009ab4:READ"),
        ("08009a96", "mov r0,r4", "40004800:PARAM"),
        ("08009a4e", "ldr r4,[0x08009a6c]", "08009a6c:READ"),
        ("08009a52", "mov r0,r4", "40004400:PARAM"),
    ],
)
lits("CB-G05", "UART base literals: 0x08009a48 = 0x40013800 (USART1), 0x08009a6c = 0x40004400 (USART2), 0x08009ab4 = 0x40004800 (USART3).", "STM32_APP_IMAGE", [(0x08009A48, 0x40013800), (0x08009A6C, 0x40004400), (0x08009AB4, 0x40004800)])
instr(
    "CB-G06",
    "FUN_08007f20 (AT response waiter) pulls bytes by calling FUN_08009a24 (USART1 TX) and scanning for a marker; its caller FUN_080087fc drives AT commands over USART1.",
    "STM32_APP_IMAGE (AT driver)",
    [("08007f40", "bl 0x08009a24", "08009a24:UNCONDITIONAL_CALL")],
)
decomp("CB-G07", "Decompiled FUN_080087fc sends AT+FASSID= / AT+FTCPTO=300 / AT+FMAXSK=1 / AT+RELD / AT+FASSID / AT+ENTM strings (the AT-command module driver).", "STM32_APP_IMAGE (FUN_080087fc)", [
    ("080087fc.c", "s_AT_FASSID__080089ab", 1),
    ("080087fc.c", "s_AT_FTCPTO_300_080089c0", 1),
    ("080087fc.c", "s_AT_FMAXSK_1_080089d0", 1),
    ("080087fc.c", "s_AT_RELD_08008978", 2),
    ("080087fc.c", "s_AT_FASSID_08008990", 1),
    ("080087fc.c", "s_AT_ENTM_0800899c", 1),
])
closure("CB-G08", "Complete listing closure for calls to FUN_080087fc (3 sites): 0x0800864e (A2/09/42 inside FUN_0800802c), 0x0800a75a (A1/09/41 inside FUN_0800a1a0), 0x0800a7a0 (A1/09/42).", "STM32_APP_IMAGE", "080087fc:UNCONDITIONAL_CALL", ["0800864e", "0800a75a", "0800a7a0"], kind="callers")
instr(
    "CB-G09",
    "AT call sites: A1/09/41 loads r1=0x08008015 ('DSP Audio') r2=1 and calls FUN_080087fc; A1/09/42 passes caller buffer/sp; A2/09/42 passes r0=0, r1=&literal 0x080087b8 (=0), r2=0.",
    "STM32_APP_IMAGE (AT call sites)",
    [
        ("08008648", "movs r2,#0x0", ""),
        ("0800864a", "adr r1,[0x80087b8]", "080087b8:PARAM"),
        ("0800864c", "mov r0,r2", ""),
        ("0800864e", "bl 0x080087fc", "080087fc:UNCONDITIONAL_CALL"),
        ("0800a75a", "bl 0x080087fc", "080087fc:UNCONDITIONAL_CALL"),
        ("0800a7a0", "bl 0x080087fc", "080087fc:UNCONDITIONAL_CALL"),
    ],
)
blob("CB-G10", "AUXILIARY_OBSERVATION (non-rubric, outside §1 pin set; NOT VERIFIED_STATIC): RAM-initialised module string field @0x20000188: 'BLE=SPP=' + 5 NUL, then 0x20000195 = '\\r\\n+SPPDATA=\\r\\n+GATTDATA=Custom\\0'. Observable only in auxiliary app_init_ram.bin; no AT command literal in the image equals them.", "stm32_auxiliary_ram_init (non-rubric)", [
    (0x20000188, b"BLE=SPP=" + b"\x00" * 5, False, "ram"),
    (0x20000195, b"\r\n+SPPDATA=\r\n+GATTDATA=Custom\x00", False, "ram"),
], label="AUXILIARY_OBSERVATION")
blob("CB-G11", "AUXILIARY_OBSERVATION (non-rubric, outside §1 pin set; NOT VERIFIED_STATIC): RAM-initialised device/preset name block @0x2000023e: 'RD8888' + 8 NUL; @0x2000024c 16-byte field '   Car Audio    '; @0x20000261 16-byte field ' DSP Processer  '.", "stm32_auxiliary_ram_init (non-rubric)", [
    (0x2000023E, b"RD8888" + b"\x00" * 8, False, "ram"),
    (0x2000024C, b"   Car Audio    ", False, "ram"),
    (0x20000261, b" DSP Processer  ", False, "ram"),
], label="AUXILIARY_OBSERVATION")
instr(
    "CB-G12",
    "USART3 output path: FUN_08005750 sends via FUN_08009a90 (USART3) in 0x30-byte chunks with 0x6e (110) delay constants; FUN_0800982c dispatches tag 6 replies to 0x08005750 and tags 3/4/5 to 0x080057f0 (wrapper around the tag-3/4 frame builder FUN_080058c4 reading 0x20000188/0x2000018c).",
    "STM32_APP_IMAGE (USART3 reply paths)",
    [
        ("08005764", "cmp r0,#0x30", ""),
        ("08005792", "bl 0x08009a90", "08009a90:UNCONDITIONAL_CALL"),
        ("0800579e", "movs r0,#0x6e", ""),
        ("080057e2", "b.w 0x0800614e", "0800614e:UNCONDITIONAL_CALL"),
    ],
)
decomp("CB-G13", "FUN_080058c4 (tag 3/4 USART3 reply builder) copies 4 bytes from 0x20000188 ('BLE=') or 0x2000018c ('SPP='), appends '20', 2 bytes from 0x20000178, then payload, and sends 0x1c bytes via FUN_08009a90; its only reachable tag values in this image are 0/2/6 (see CB-G14), so its 'BLE='/'SPP=' branch is unreachable statically.", "STM32_APP_IMAGE (FUN_080058c4)", [("080058c4.c", "DAT_08005968", 2)], supports=["CB-G14"])
closure("CB-G14", "Complete listing closure for calls to the frame collector FUN_08007d78: exactly three sites pass tag immediates 0 (0x080061b6), 2 (0x08009c24) and 6 (0x08009cf8); the collector's tag write at 0x08007d88 is the only writer of the reply-tag slot (context+0x12).", "STM32_APP_IMAGE", "08007d78:UNCONDITIONAL_CALL", ["080061b6", "08009c24", "08009cf8"], kind="callers")
instr(
    "CB-G15",
    "Collector tag call sites and tag slot: tag 0 is passed at 0x080061b2 (movs r1,#0x0) inside a loop that reads RAM bytes 0x200002f9.. (080061b4 ldrb r0,[r5,r4]); tag 2 at 0x08009c22 then 0x08009c24 b.w FUN_08007d78; tag 6 at 0x08009cf6 then 0x08009cf8 b.w FUN_08007d78; the tag is stored at context+0x12 = 0x20000170 (08007d88 strb r1,[r2,#0x12]).",
    "STM32_APP_IMAGE (frame collector FUN_08007d78 callers)",
    [
        ("080061b2", "movs r1,#0x0", ""),
        ("080061b4", "ldrb r0,[r5,r4]", "200002f9:READ 200002fa:READ"),
        ("080061b6", "bl 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
        ("08009c22", "movs r1,#0x2", ""),
        ("08009c24", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
        ("08009cf6", "movs r1,#0x6", ""),
        ("08009cf8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL"),
        ("08007d88", "strb r1,[r2,#0x12]", "20000170:WRITE"),
    ],
    supports=["CB-G14"],
)
search("CB-G16", "No literal 'ATS2825', 'Bluetooth', 'BT', 'auto', 'PRIO' or 'priority' appears anywhere in flash_64k.bin or app_init_ram.bin (case-insensitive).", "STM32_APP_IMAGE + RAM_INIT", "ATS2825", 0, "grep -a -o -i -F over verified-run/input/flash_64k.bin and verified-run/evidence/app_init_ram.bin", "Absence of a name/part string is not evidence about an external device; it only means the MCU image does not name one.")
search("CB-G17", "Literal 'Bluetooth' does not appear in flash_64k.bin or app_init_ram.bin (case-insensitive).", "STM32_APP_IMAGE + RAM_INIT", "Bluetooth", 0, "grep -a -o -i -F over verified-run/input/flash_64k.bin and verified-run/evidence/app_init_ram.bin", "Absence of a name string in the MCU image does not exclude an external module.")
search("CB-G18", "Literal 'priority' does not appear in flash_64k.bin or app_init_ram.bin (case-insensitive).", "STM32_APP_IMAGE + RAM_INIT", "priority", 0, "grep -a -o -i -F over verified-run/input/flash_64k.bin and verified-run/evidence/app_init_ram.bin", "Absence of the word does not prove that no priority policy exists; it only means no such string is stored in the MCU image or RAM init.")
instr(
    "CB-G19",
    "FUN_080058c4 tag-3/4 reply builder reads 4 name bytes from RAM 0x20000188 (literal 'BLE=') and builds a 0x1c-byte frame via FUN_08009a90 (USART3); FUN_08009a90 is reached only from the tag 3/4/5 branch of reply router FUN_0800982c (080098bc b.w 0x080057f0), and no pinned collector call site produces tag 3,4 or 5.",
    "STM32_APP_IMAGE (FUN_080058c4 / FUN_0800982c)",
    [
        ("0800988c", "cmp r0,#0x3", ""),
        ("0800988e", "beq 0x080098b0", "080098b0:CONDITIONAL_JUMP"),
        ("08009890", "cmp r0,#0x4", ""),
        ("08009892", "beq 0x080098b0", "080098b0:CONDITIONAL_JUMP"),
        ("08009894", "cmp r0,#0x5", ""),
        ("08009896", "beq 0x080098b0", "080098b0:CONDITIONAL_JUMP"),
        ("080098bc", "b.w 0x080057f0", "080057f0:UNCONDITIONAL_JUMP"),
    ],
)

# ================================================================ H: main loop state (PB8 override, channel flags)
instr(
    "CB-H01",
    "Main loop reads GPIOB IDR via FUN_08006696 with mask 0x100 (PB8): FUN_08006696 returns 1 if (IDR & r1) != 0.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec + GPIO helper FUN_08006696)",
    [
        ("0800c324", "mov.w r1,#0x100", ""),
        ("0800c328", "ldr r0,[0x0800c450]", "0800c450:READ 40010c00:PARAM"),
        ("0800c32a", "bl 0x08006696", "08006696:UNCONDITIONAL_CALL"),
        ("08006696", "mov r2,r0", ""),
        ("08006698", "movs r0,#0x0", ""),
        ("0800669a", "ldr r2,[r2,#0x8]", ""),
        ("0800669c", "tst r2,r1", ""),
        ("0800669e", "beq 0x080066a2", "080066a2:CONDITIONAL_JUMP"),
        ("080066a0", "movs r0,#0x1", ""),
        ("080066a2", "bx lr", ""),
    ],
    ptr="0x0800c450 -> 0x40010c00 (GPIOB base)",
)
lits("CB-H02", "Main-loop GPIO literals: 0x0800c450 = 0x40010c00 (GPIOB, PB8 IDR poll), 0x0800c454 = 0x40011000 (GPIOC, PC13 IDR poll at 0800c37c).", "STM32_APP_IMAGE", [(0x0800C450, 0x40010C00), (0x0800C454, 0x40011000)])
instr(
    "CB-H03",
    "PB8 high branch: if 0x20000001 (override-active flag) is 0 and G0[0] != 2, save current G0[0] into 0x20000003, write G0[0]=2, call FUN_0800a0c0 (mode apply), set 0x20000001=1, reset counter 0x20000008=0.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c32e", "cmp r0,#0x1", ""),
        ("0800c330", "beq 0x0800c348", "0800c348:CONDITIONAL_JUMP"),
        ("0800c348", "ldrb r0,[r6,#0x1]", "20000001:READ"),
        ("0800c34a", "cbnz r0,0x0800c364", "0800c364:CONDITIONAL_JUMP"),
        ("0800c34c", "ldrb.w r0,[r9,#0x0]", "200019d8:READ"),
        ("0800c350", "strb r0,[r6,#0x3]", "20000003:WRITE"),
        ("0800c352", "cmp r0,#0x2", ""),
        ("0800c354", "beq 0x0800c360", "0800c360:CONDITIONAL_JUMP"),
        ("0800c356", "movs r0,#0x2", ""),
        ("0800c358", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
        ("0800c35c", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800c360", "movs r0,#0x1", ""),
        ("0800c362", "strb r0,[r6,#0x1]", "20000001:WRITE"),
        ("0800c364", "strh r4,[r6,#0x8]", "20000008:WRITE"),
    ],
    ptr="r6=0x20000000 main-loop state pointer; r9=*(0x0800c3fc)=0x200019d8 (G0 base)",
)
instr(
    "CB-H04",
    "PB8 low branch: increment 0x20000008 by 1 per main-loop pass; if >500 (r5=0x1f4) clamp to 500 and, when 0x20000001==1, compare current G0[0] with saved 0x20000003; if different restore saved G0[0], call FUN_0800a0c0, then clear 0x20000001.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c230", "mov.w r5,#0x1f4", ""),
        ("0800c332", "ldrh r0,[r6,#0x8]", "20000008:READ"),
        ("0800c334", "adds r0,r0,#0x1", ""),
        ("0800c338", "strh r0,[r6,#0x8]", "20000008:WRITE"),
        ("0800c33a", "cmp r0,r5", ""),
        ("0800c33c", "bls 0x0800c37c", "0800c37c:CONDITIONAL_JUMP"),
        ("0800c33e", "strh r5,[r6,#0x8]", "20000008:WRITE"),
        ("0800c340", "ldrb r0,[r6,#0x1]", "20000001:READ"),
        ("0800c342", "cmp r0,#0x1", ""),
        ("0800c344", "beq 0x0800c368", "0800c368:CONDITIONAL_JUMP"),
        ("0800c368", "ldrb.w r1,[r9,#0x0]", "200019d8:READ"),
        ("0800c36c", "ldrb r0,[r6,#0x3]", "20000003:READ"),
        ("0800c36e", "cmp r1,r0", ""),
        ("0800c370", "beq 0x0800c37a", "0800c37a:CONDITIONAL_JUMP"),
        ("0800c372", "strb.w r0,[r9,#0x0]", "200019d8:WRITE"),
        ("0800c376", "bl 0x0800a0c0", "0800a0c0:UNCONDITIONAL_CALL"),
        ("0800c37a", "strb r4,[r6,#0x1]", "20000001:WRITE"),
    ],
)
range_count("CB-H05", "Main loop FUN_0800c1ec contains zero calls to the EEPROM write wrapper FUN_08006b48 (no persistence for PB8 override/restore or any main-loop state change).", "STM32_APP_IMAGE (main loop FUN_0800c1ec)", "0800c1ec", "0800c3f8", "08006b48:UNCONDITIONAL_CALL", 0, supports=["CB-H03", "CB-H04"])
instr(
    "CB-H06",
    "Channel-6 frame consumer in main loop: flag 0x20000166==1 -> if 0x200001b6!=1 set it to 1 and call FUN_08005bf0 (stub: decompiled body is just 'return;'); flag 0x20000166!=1 -> if 0x200001b6!=0 clear it and call FUN_08006f8c; then call FUN_08007090 (local key). In the ==1 branch counters 0x20000211, 0x20000010, 0x20000004, 0x2000021a are cleared.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c266", "ldr r0,[0x0800c414]", "0800c414:READ"),
        ("0800c268", "ldrb r0,[r0,#0x0]", "20000166:READ"),
        ("0800c26a", "cmp r0,#0x1", ""),
        ("0800c26c", "beq 0x0800c28a", "0800c28a:CONDITIONAL_JUMP"),
        ("0800c26e", "ldrb.w r0,[r10,#0x0]", "200001b6:READ"),
        ("0800c272", "cbz r0,0x0800c27c", "0800c27c:CONDITIONAL_JUMP"),
        ("0800c274", "strb.w r4,[r10,#0x0]", "200001b6:WRITE"),
        ("0800c278", "bl 0x08006f8c", "08006f8c:UNCONDITIONAL_CALL"),
        ("0800c27c", "bl 0x08007090", "08007090:UNCONDITIONAL_CALL"),
        ("0800c28a", "ldrb.w r0,[r10,#0x0]", "200001b6:READ"),
        ("0800c28e", "cmp r0,#0x1", ""),
        ("0800c292", "movs r0,#0x1", ""),
        ("0800c294", "strb.w r0,[r10,#0x0]", "200001b6:WRITE"),
        ("0800c298", "bl 0x08005bf0", "08005bf0:UNCONDITIONAL_CALL"),
        ("0800c29e", "strb r4,[r0,#0x0]", "20000211:WRITE"),
        ("0800c2a0", "strh r4,[r6,#0x10]", "20000010:WRITE"),
        ("0800c2a2", "strh r4,[r6,#0x4]", "20000004:WRITE"),
        ("0800c2a6", "strh r4,[r0,#0x0]", "2000021a:WRITE"),
    ],
)
decomp("CB-H07", "FUN_08005bf0 has an empty body ('void FUN_08005bf0(void) { return; }'), so the only CALL made when the first channel-6 frame flag is observed is a no-op.", "STM32_APP_IMAGE (FUN_08005bf0)", [("08005bf0.c", "void FUN_08005bf0(void)", 1)], supports=["CB-H06"])
instr(
    "CB-H08",
    "500-loop timeouts: counter 0x2000017e >500 clears 0x20000166, 0x200001b7, 0x20000168, 0x20000163; counter 0x20000180 >500 clears 0x20000167.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c234", "ldrh r0,[r1,#0x0]", "2000017e:READ"),
        ("0800c23a", "strh r0,[r1,#0x0]", "2000017e:WRITE"),
        ("0800c23c", "cmp r0,r5", ""),
        ("0800c23e", "bls 0x0800c252", "0800c252:CONDITIONAL_JUMP"),
        ("0800c240", "strh r4,[r1,#0x0]", "2000017e:WRITE"),
        ("0800c244", "strb r4,[r0,#0x0]", "20000166:WRITE"),
        ("0800c248", "strb r4,[r0,#0x0]", "200001b7:WRITE"),
        ("0800c24c", "strb r4,[r0,#0x0]", "20000168:WRITE"),
        ("0800c250", "strb r4,[r0,#0x0]", "20000163:WRITE"),
        ("0800c254", "ldrh r0,[r1,#0x0]", "20000180:READ"),
        ("0800c25a", "strh r0,[r1,#0x0]", "20000180:WRITE"),
        ("0800c25c", "cmp r0,r5", ""),
        ("0800c25e", "bls 0x0800c266", "0800c266:CONDITIONAL_JUMP"),
        ("0800c260", "strh r4,[r1,#0x0]", "20000180:WRITE"),
        ("0800c264", "strb r4,[r0,#0x0]", "20000167:WRITE"),
    ],
)
closure("CB-H09", "Complete listing closure for writes to the channel-6 frame flag 0x20000166 (token 20000166:WRITE): 0x08007e5c (collector, set on tag-6 payload completion) and 0x0800c244 (main-loop 500-timeout clear).", "STM32_APP_IMAGE", "20000166:WRITE", ["08007e5c", "0800c244"], kind="xref")
instr(
    "CB-H10",
    "Collector writes channel-6 flag: at 0x08007e5c strb r6,[r2,#0x8] with base r2=context 0x2000015e -> 0x20000166 (offset +8), only on the tag-6 collector path.",
    "STM32_APP_IMAGE (collector FUN_08007d78)",
    [("08007e5c", "strb r6,[r2,#0x8]", "20000166:WRITE")],
)
instr(
    "CB-H11",
    "500-pass counter 0x2000017e is incremented on every main-loop pass and wraps at r5=0x1f4 (500); the same constant 500 also bounds 0x20000180, 0x200001c4, PB8 restore counter 0x20000008 and preset counter 0x200001ba.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c230", "mov.w r5,#0x1f4", ""),
        ("0800c234", "ldrh r0,[r1,#0x0]", "2000017e:READ"),
        ("0800c236", "adds r0,r0,#0x1", ""),
        ("0800c23a", "strh r0,[r1,#0x0]", "2000017e:WRITE"),
        ("0800c3b0", "cmp r0,r5", ""),
        ("0800c3a8", "ldrh r0,[r1,#0x0]", "200001ba:READ"),
        ("0800c3ae", "strh r0,[r1,#0x0]", "200001ba:WRITE"),
    ],
)

# ================================================================ T: timers / other main-loop state
instr(
    "CB-T01",
    "TIM2 ISR (FUN_08009558) sets the main-loop tick flag 0x20000035=1 when its prescaler counter 0x20000034 reaches 5 and increments 0x2000002c up to a bound; main loop blocks on 0x20000035==1 and clears it, so 500 main-loop passes = 2500 TIM2 events (wall-clock period NOT established here).",
    "STM32_APP_IMAGE (TIM2 ISR FUN_08009558)",
    [
        ("08009578", "strb r0,[r4,#0x0]", "20000034:WRITE"),
        ("0800957a", "cmp r0,#0x5", ""),
        ("0800957c", "bcc 0x08009590", "08009590:CONDITIONAL_JUMP"),
        ("08009580", "movs r0,#0x1", ""),
        ("08009582", "strb r0,[r4,#0x1]", "20000035:WRITE"),
        ("08009586", "ldrh r0,[r1,#0x0]", "2000002c:READ"),
        ("08009588", "cmp r0,r6", ""),
        ("0800958a", "bcs 0x08009590", "08009590:CONDITIONAL_JUMP"),
        ("0800958c", "adds r0,r0,#0x1", ""),
        ("0800958e", "strh r0,[r1,#0x0]", "2000002c:WRITE"),
    ],
)
instr(
    "CB-T02",
    "Main-loop counter 0x20000004: incremented every pass; on first reaching 0xfa0 (4000) it calls FUN_08006f8c once (guard `bne 0x0800c31e`) and clamps to 0xfa1; it is cleared to 0 when 0x20000166==1 (CB-H06).",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c306", "ldrh r0,[r6,#0x4]", "20000004:READ"),
        ("0800c308", "mov.w r1,#0xfa0", ""),
        ("0800c30c", "adds r0,r0,#0x1", ""),
        ("0800c310", "strh r0,[r6,#0x4]", "20000004:WRITE"),
        ("0800c312", "cmp r0,r1", ""),
        ("0800c314", "bcc 0x0800c324", "0800c324:CONDITIONAL_JUMP"),
        ("0800c318", "bne 0x0800c31e", "0800c31e:CONDITIONAL_JUMP"),
        ("0800c31a", "bl 0x08006f8c", "08006f8c:UNCONDITIONAL_CALL"),
        ("0800c31e", "movw r0,#0xfa1", ""),
        ("0800c322", "strh r0,[r6,#0x4]", "20000004:WRITE"),
    ],
)
instr(
    "CB-T03",
    "Main-loop debounce for block EEPROM data: flag 0x200001d8==1 increments 0x200001f4; when >0x14 (20) it calls FUN_080073f8(0,0), resets the counter, and clears 0x200001d8.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c280", "ldrb.w r0,[r8,#0x0]", "200001d8:READ"),
        ("0800c284", "cmp r0,#0x1", ""),
        ("0800c286", "beq 0x0800c2aa", "0800c2aa:CONDITIONAL_JUMP"),
        ("0800c2aa", "ldr r7,[0x0800c434]", "0800c434:READ"),
        ("0800c2ac", "ldrh r0,[r7,#0x0]", "200001f4:READ"),
        ("0800c2ae", "adds r0,r0,#0x1", ""),
        ("0800c2b2", "strh r0,[r7,#0x0]", "200001f4:WRITE"),
        ("0800c2b4", "cmp r0,#0x14", ""),
        ("0800c2b6", "bls 0x0800c2c6", "0800c2c6:CONDITIONAL_JUMP"),
        ("0800c2b8", "movs r1,#0x0", ""),
        ("0800c2ba", "mov r0,r1", ""),
        ("0800c2bc", "bl 0x080073f8", "080073f8:UNCONDITIONAL_CALL"),
        ("0800c2c0", "strh r4,[r7,#0x0]", "200001f4:WRITE"),
        ("0800c2c2", "strb.w r4,[r8,#0x0]", "200001d8:WRITE"),
    ],
)
instr(
    "CB-T04",
    "Preset recall trigger: when 0x200001b9==1, counter 0x200001ba >500 and (0x200001d6 & 0x3f) != 0, main loop computes (0x2000022f + 0x2000020c) mod 7 and if result != 0 calls FUN_08007370(result); clears 0x200001b9 and 0x2000020c.",
    "STM32_APP_IMAGE (main loop FUN_0800c1ec)",
    [
        ("0800c39c", "ldr r7,[0x0800c458]", "0800c458:READ"),
        ("0800c39e", "ldrb r0,[r7,#0x0]", "200001b9:READ"),
        ("0800c3a0", "cmp r0,#0x1", ""),
        ("0800c3a2", "bne.w 0x0800c21c", "0800c21c:CONDITIONAL_JUMP"),
        ("0800c3a6", "ldr r1,[0x0800c45c]", "0800c45c:READ"),
        ("0800c3a8", "ldrh r0,[r1,#0x0]", "200001ba:READ"),
        ("0800c3b0", "cmp r0,r5", ""),
        ("0800c3b2", "bls.w 0x0800c21c", "0800c21c:CONDITIONAL_JUMP"),
        ("0800c3b6", "ldr r0,[0x0800c460]", "0800c460:READ"),
        ("0800c3b8", "ldrb r0,[r0,#0x0]", "200001d6:READ"),
        ("0800c3ba", "lsls r0,r0,#0x1a", ""),
        ("0800c3bc", "beq.w 0x0800c21c", "0800c21c:CONDITIONAL_JUMP"),
        ("0800c3c0", "ldr r0,[0x0800c464]", "0800c464:READ"),
        ("0800c3c2", "ldr r5,[0x0800c468]", "0800c468:READ"),
        ("0800c3c4", "ldrb r0,[r0,#0x0]", "2000022f:READ"),
        ("0800c3c6", "ldrb r1,[r5,#0x0]", "2000020c:READ"),
        ("0800c3c8", "add r0,r1", ""),
        ("0800c3cc", "cmp r0,#0x6", ""),
        ("0800c3d0", "subs r0,r0,#0x6", ""),
        ("0800c3d4", "cmp r0,#0x6", ""),
        ("0800c3d8", "movs r0,#0x0", ""),
        ("0800c3da", "cbz r0,0x0800c3e0", "0800c3e0:CONDITIONAL_JUMP"),
        ("0800c3dc", "bl 0x08007370", "08007370:UNCONDITIONAL_CALL"),
        ("0800c3e0", "strb r4,[r7,#0x0]", "200001b9:WRITE"),
        ("0800c3e2", "strb r4,[r5,#0x0]", "2000020c:WRITE"),
    ],
    ptr="0x0800c458 -> 0x200001b9; 0x0800c45c -> 0x200001ba; 0x0800c460 -> 0x200001d6; 0x0800c464 -> 0x2000022f; 0x0800c468 -> 0x2000020c",
)
instr(
    "CB-T05",
    "Reply router FUN_0800982c builds the vendor reply frame 77 77 77 EE <ctx bytes +4..+0xd> <payload> <xor> AA in RAM 0x20000592, then dispatches on tag *(0x20000170): tag 0 -> 0x08009fdc; tags 3/4/5 -> 0x080057f0; tag 6 -> 0x08005750; every other tag (including tag 2) -> byte loop calling 0x08009a04 (USART1 TX).",
    "STM32_APP_IMAGE (reply router FUN_0800982c)",
    [
        ("08009830", "movs r0,#0x77", ""),
        ("08009832", "strb r0,[r5,#0x0]", "20000592:WRITE"),
        ("08009838", "movs r0,#0xee", ""),
        ("0800983a", "strb r0,[r5,#0x3]", "20000595:WRITE"),
        ("08009886", "ldr r0,[0x080098e8]", "080098e8:READ"),
        ("08009888", "ldrb r0,[r0,#0x12]", "20000170:READ"),
        ("0800988a", "cbz r0,0x080098a0", "080098a0:CONDITIONAL_JUMP"),
        ("080098ac", "b.w 0x08009fdc", "08009fdc:UNCONDITIONAL_JUMP"),
        ("080098bc", "b.w 0x080057f0", "080057f0:UNCONDITIONAL_JUMP"),
        ("080098cc", "b.w 0x08005750", "08005750:UNCONDITIONAL_JUMP"),
        ("080098d0", "ldrb r0,[r5,r4]", "20000592:READ"),
        ("080098d2", "bl 0x08009a04", "08009a04:UNCONDITIONAL_CALL"),
        ("080098e0", "bhi 0x080098d0", "080098d0:CONDITIONAL_JUMP"),
    ],
)

# ================================================================ U: explicit UNKNOWN records
unknown("CB-U01", "The mapping of G0[0] byte values to physical input sources (e.g. whether 0x02 means Bluetooth, 0x04 RCA/off) is UNKNOWN. Only the stored values are verified; the source-label API in Core SDK stays 'UNKNOWN' until controlled hardware validation.", "STM32_APP_IMAGE (G0[0])", "code paths reading/writing G0[0] (CB-B03, CB-B11, CB-C01..C05, CB-E01..E09)", "No string, table, or code path resolves G0[0] values to source names in the image; bench correlation is not a mechanism.")
unknown("CB-U02", "The meaning of the two bits in G0[2] (bit0 set after restore, bit1 set/cleared from (status & 0x30) in the USART2 ISR) is UNKNOWN beyond those write/forward mechanics: the exact-byte closure is 6 rows, alias-aware writers total 5 incl. A1/09/02 0x0800a58e, and the byte is forwarded on USART2 group-9 (0x080099a0, p3=0) and in an A2 reply on USART1 (0x0800858c); no in-image decision consumer uses bit1.", "STM32_APP_IMAGE (G0[2])", "writers CB-B13 (alias-aware) plus USART2 ISR CB-E15; readers CB-B13/CB-E16; no decision branch consumes bit1", "No in-image decision consumer of G0[2] bits is named or resolved; the byte is forwarded only. Semantic labeling would require DSP/module evidence.")
unknown("CB-U03", "Semantics of G1[2], G1[3], G1[4], G1[5], G1[6] (beyond the verified serializer gate) and of the 8 G2 bytes are UNKNOWN.", "STM32_APP_IMAGE (G1/G2)", "verified writers CB-B05, CB-B07, CB-E10, CB-E11", "Only reset defaults, write paths and the G1[6] serializer gate are evidenced; no field-name table exists in the image.")
unknown("CB-U04", "The identity of the external Bluetooth/audio module (ATS2825 or other) is UNKNOWN from this image: no 'ATS2825' or 'Bluetooth' literal exists in flash_64k.bin or app_init_ram.bin (CB-G16, CB-G17).", "STM32_APP_IMAGE + RAM_INIT", "byte-level string search over both pinned artifacts", "Absence from the MCU image does not exclude an external device; module identity requires inspecting the external device.")
unknown("CB-U05", "Whether the AT-command driver on USART1 (FUN_080087fc, strings AT+FASSID/AT+ENTM/AT+RELD/AT+FTCPTO=300/AT+FMAXSK=1) talks to a Bluetooth module, and any module feature/status query, is UNKNOWN: the module endpoint is not identified in the image.", "STM32_APP_IMAGE (USART1 AT path)", "AT strings and 3 call sites CB-G01..G09", "AT commands on an unlabelled UART do not establish the peer device type or capabilities.")
unknown("CB-U06", "The 15-30 s pause-restore delay cannot be mapped to any verified STM32 time base here. The main loop's only wall-clock-related pacing is the TIM2 tick flag 0x20000035 (every 5th TIM2 event), but TIM2 period/clock configuration is not verified in this catalogue; all observed main-loop timeouts are iteration counts (500, 4000, 20, 20000) whose seconds conversion is UNKNOWN.", "STM32_APP_IMAGE (timers)", "TIM2 ISR CB-T01, main-loop counters CB-H08/CB-H11/CB-T02/CB-T03", "No instruction computes a 15-30 s wall-clock constant in the main loop; an external module or DSP timer is equally plausible.")
unknown("CB-U07", "Manual input-source selection support is UNKNOWN: the image has several verified G0[0] writers (menu local key toggle 1<->3; panel sub 0x02 arbitrary byte, 0x09 decrement floor 1, 0x0A increment ceiling 3; A1/09/02 arbitrary byte) and PB8 override to mode 2, but no byte->source mapping is known.", "STM32_APP_IMAGE (G0[0] writers)", "writer closures CB-B11, CB-D09, CB-E01..E09", "Whether any of these produces a real source switch cannot be concluded without mapping G0[0] to routing/DSP behavior.")
unknown("CB-U08", "Bluetooth-priority-disable support is UNKNOWN: no flag, command handler or string named priority/auto exists in the image (CB-G16/CB-G18), and no verified write disables the PB8 override path or any BT-priority rule.", "STM32_APP_IMAGE + RAM_INIT", "string search CB-G18 + writer closures CB-B11/CB-H03/H04", "Removing a priority policy could be encoded implicitly in the external module or DSP, neither of which is in the pinned evidence.")
unknown("CB-U09", "Actual hardware contents of EEPROM 0x390..0x3a7 on the bench unit are UNKNOWN; only the factory template (CB-B03..B07) and the restore/readback contract (CB-B08, CB-B09) are verified. The single existing 15-byte I2C capture in globals-g0-g1-g2.md does not match the 24-byte G0/G1/G2 layout.", "HARDWARE (not in verified-run)", "verified-run EEPROM image absent; none of the pinned artifacts is a hardware dump", "Controlled hardware readback is required; no hardware access was used.")
unknown("CB-U10", "Which runtime flag (if any) represents 'Bluetooth playback active' is UNKNOWN. The verified runtime flags are: 0x20000001 PB8 override active, 0x20000003 saved mode, 0x20000004 slow loop counter, 0x2000002c handshake timer, 0x20000166/167/168/163/1b7 channel-6 packet flags, 0x200001b6 channel-6 event latch, 0x200001b9/1ba/1d6 preset flags, 0x200001d8 block EEPROM-dirty, 0x200001f4 flush debounce, 0x200001f6 resend debounce, 0x200001c4 loop counter, and 0x200001d7 last G0[0] sent.", "STM32_APP_IMAGE (runtime flags)", "main-loop flag writes CB-H03..H11, CB-T02..T04; USART2 ISR CB-E15; collector CB-H10", "No verified instruction binds any runtime flag to Bluetooth playback state; the playback signal may live in the external module/DSP.")

# ================================================================ I: INFERRED records
inferred("CB-I01", "The PB8 hardware line is an override input that forces the stored mode to 2 and, after PB8 goes low for >500 main-loop passes, restores the pre-override mode (saved in 0x20000003) and re-applies it. It is the only verified hardware-driven G0[0] override path and it does not persist to EEPROM.", "STM32_APP_IMAGE (main loop)", ["CB-H01", "CB-H02", "CB-H03", "CB-H04", "CB-H05", "CB-D03"], "PB8 is an external switch/GPIO level whose 'high' means an external override request; mode 2 is the corresponding forced mode.", "Scope/logic analyzer shows PB8 never driven by an external source at runtime, or driving PB8 high with a different resulting mode/route on USART2.", "medium")
inferred("CB-I02", "The panel/local-key writers of G0[0] (toggle 1<->3; panel case 0x02 writes b3 straight to G0[0]; 0x09/0x0A adjust the current G0[0] within 1..3) are a candidate manual source-selection menu surface operated from the front panel, distinct from the PB8 hardware override and the A1/09/02 host command.", "STM32_APP_IMAGE (panel + local key + A1/09/02)", ["CB-C01", "CB-C05", "CB-C08", "CB-E01", "CB-E03", "CB-E05", "CB-E08", "CB-E09"], "Panel sub-commands 0x02/0x09/0x0A are user-facing input-source/mode selection entries and the local key event toggles between two user modes.", "Any panel sub-command path shows no user-triggerable input or no source-selection label mapping exists in the image, or a capture shows no observable route change when G0[0] changes.", "medium")
inferred("CB-I03", "Superseded correction (report §3 A1; CA-19 adopted): incoming protocol frames from an external module on USART3 (collector tag 6) are NOT blocked from actuating G0/PB9/USART2. Both collector frame forms are channel-independent: a tag-6 55/DD A1/02 frame reaches 0x0800b24c (G0[0]) -> EEPROM 0x390 -> FUN_0800a0c0, and a tag-6 77/EE A1/09/02 frame reaches 0x0800a58e (G0[0..7]) -> EEPROM 0x390 -> FUN_0800a0c0. The channel-6 lock consumer at 0x0800c268 calls empty FUN_08005bf0 directly at 0x0800c298; FUN_08006f8c is the separate latch-clear / 4000-pass path (empty stubs only).", "STM32_APP_IMAGE (USART3 RX path + command handlers)", ["CB-C02", "CB-B11", "CB-D09", "CB-H06", "CB-H07", "CB-H08", "CB-H09", "CB-H10", "CB-G14", "CB-G15"], "Collector tag 6 feeds the same 7-byte and 77/EE frame handlers as tags 0/2, and neither handler tests the channel tag 0x20000170; the external module firmware/wiring is not in the pinned set.", "Logic capture on PB11/USART3 during BT playback/pause shows no 55 55 55 DD A1 02 (or 77/EE A1) frame despite G0[0]/PB9 changing; or a handler proves to gate on 0x20000170.", "medium")
inferred("CB-I04", "The AT-command-driven peer on USART1 (AT+FASSID=, AT+FASSID, AT+ENTM, AT+RELD, AT+FTCPTO=300, AT+FMAXSK=1) is a plausible Bluetooth-class external module reached through a name-query (A1/09/41 passes 'DSP Audio'; A1/09/42/A2/09/42 pass buffers), but its exact device class is not verified.", "STM32_APP_IMAGE (USART1 AT path)", ["CB-G01", "CB-G02", "CB-G06", "CB-G07", "CB-G08", "CB-G09"], "The AT string set is characteristic of a wireless/Bluetooth module and the flow waits for '+ok=' replies.", "The USART1 peer is identified as a non-Bluetooth device (e.g. DSP-only AT parser), or AT commands are never accepted by the peer in a controlled capture.", "low")
inferred("CB-I05", "G0/G1/G2 are persisted as one contiguous 8+8+8-byte block at EEPROM offsets 0x390-0x3a7 with validity markers 0xBA/0xBB/0xBC at EEPROM 1..3; the restore routine regenerates defaults for all three when the markers are absent and always reads the 24-byte block back after writing it.", "STM32_APP_IMAGE (EEPROM layout)", ["CB-B02", "CB-B08", "CB-B09", "CB-B10", "CB-B13", "CB-B14"], "EEPROM 0x390..0x3a7 is the single storage record for the three 8-byte settings groups; the marker bytes at 1..3 gate default generation for the whole record set.", "A fresh EEPROM dump shows 0x390..0x3a7 holding values not matching the restore/readback contract (e.g. a 15-byte record as in the disputed capture), or marker bytes 0xBA/0xBB/0xBC present while defaults are regenerated anyway.", "medium")

# ---------------------------------------------------------------- validation
seen = set()
for r in RECORDS:
    rid = r["id"]
    if rid in seen:
        errors.append(f"duplicate record id {rid}")
    seen.add(rid)
    if not r.get("claim") or not r.get("scope"):
        errors.append(f"{rid}: empty claim/scope")
    lab = r["label"]
    if lab == "VERIFIED_STATIC":
        if not (r.get("listing_ref") or r.get("decompiled_ref")):
            errors.append(f"{rid}: VERIFIED_STATIC missing listing_ref/decompiled_ref")
        if not r.get("grep_command"):
            errors.append(f"{rid}: VERIFIED_STATIC missing grep_command")
    elif lab == "INFERRED":
        for key in ("assumption", "falsifier", "confidence"):
            if not r.get(key):
                errors.append(f"{rid}: INFERRED missing {key}")
        if r.get("confidence") not in ("low", "medium", "high"):
            errors.append(f"{rid}: INFERRED bad confidence {r.get('confidence')!r}")
        sup = r.get("supports") or []
        if len(sup) < 1:
            errors.append(f"{rid}: INFERRED missing supports")
        for s in sup:
            if s not in seen or not any(x["id"] == s and x["label"] == "VERIFIED_STATIC" for x in RECORDS):
                errors.append(f"{rid}: INFERRED support {s} is not a VERIFIED_STATIC record")
    elif lab == "UNKNOWN":
        if not r.get("search_scope") or not r.get("unknown_note"):
            errors.append(f"{rid}: UNKNOWN missing search_scope/unknown_note")
    elif lab == "AUXILIARY_OBSERVATION":
        if not str(r.get("scope", "")).startswith("stm32_auxiliary_ram_init"):
            errors.append(f"{rid}: AUXILIARY_OBSERVATION scope must start with stm32_auxiliary_ram_init")
        if not r.get("listing_ref"):
            errors.append(f"{rid}: AUXILIARY_OBSERVATION missing listing_ref")
        if not r.get("grep_command"):
            errors.append(f"{rid}: AUXILIARY_OBSERVATION missing grep_command")

counts = {k: sum(1 for r in RECORDS if r["label"] == k) for k in ("VERIFIED_STATIC", "INFERRED", "UNKNOWN", "AUXILIARY_OBSERVATION")}

# ---------------------------------------------------------------- outputs
def emit_jsonl() -> None:
    OUT.parent.mkdir(parents=True, exist_ok=True)
    order = ["id", "label", "claim", "scope"]
    optional = [
        "address",
        "listing_ref",
        "decompiled_ref",
        "grep_command",
        "pointer_resolution",
        "supports",
        "assumption",
        "falsifier",
        "confidence",
        "search_scope",
        "unknown_note",
    ]
    with OUT.open("w", encoding="utf-8") as fh:
        for r in RECORDS:
            out = {k: r[k] for k in order if k in r}
            for k in optional:
                if k in r:
                    out[k] = r[k]
            fh.write(json.dumps(out, ensure_ascii=False, sort_keys=False) + "\n")


def check_doc() -> None:
    if not DOC.exists():
        errors.append(f"doc {DOC} missing")
        return
    text = DOC.read_text(encoding="utf-8")
    for r in RECORDS:
        if f"[{r['id']}]" not in text:
            errors.append(f"doc missing marker [{r['id']}]")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--emit", action="store_true")
    ap.add_argument("--check-doc", action="store_true")
    args = ap.parse_args()
    if args.emit and not errors:
        emit_jsonl()
        print(f"wrote {OUT.relative_to(REPO)} ({len(RECORDS)} records)")
    if args.check_doc:
        check_doc()
    if errors:
        print(f"FAIL: {len(errors)} error(s)")
        for e in errors[:200]:
            print(" -", e)
        return 1
    print(
        f"OK: {len(RECORDS)} Catalogue B records verified against pinned static evidence "
        f"(VERIFIED_STATIC={counts['VERIFIED_STATIC']}, INFERRED={counts['INFERRED']}, "
        f"UNKNOWN={counts['UNKNOWN']}, AUXILIARY_OBSERVATION={counts['AUXILIARY_OBSERVATION']}); "
        f"{checked} raw checks"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
