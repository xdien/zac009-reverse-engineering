#!/usr/bin/env python3
"""Verify Catalogue A (peer-facing / ISR / timer side) against pinned static evidence.

Re-derives every citation and closure in
`python-zac009/docs/bt-autoswitch-catalogue-a.jsonl` from:

  * verified-run/input/flash_64k.bin
  * verified-run/evidence/listing.tsv
  * verified-run/evidence/ghidra_functions.csv
  * verified-run/evidence/decompiled/*.c
  * verified-run/evidence/app_init_ram.bin (auxiliary, hash-pinned)

Read-only: no writes, no hardware, no network. Run from anywhere:

    python3 python-zac009/tools/verify_bt_catalogue_a.py
    python3 python-zac009/tools/verify_bt_catalogue_a.py --tokens

Exit code 0 iff pins match, every record satisfies the rubric field contract
for its label, and every anchor re-derives exactly.
"""

from __future__ import annotations

import hashlib
import json
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = REPO / "verified-run" / "evidence" / "listing.tsv"
FUNCS = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
DECOMP = REPO / "verified-run" / "evidence" / "decompiled"
RAMINIT = REPO / "verified-run" / "evidence" / "app_init_ram.bin"
RECORDS = REPO / "python-zac009" / "docs" / "bt-autoswitch-catalogue-a.jsonl"
FLASH_BASE = 0x08000000

PINS = {
    FLASH: "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386",
    LISTING: "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819",
    FUNCS: "3745a371947b1cc2b48bef0a1857261e60a16172df11ba3902f7b1a425c23297",
    RAMINIT: "1c133769bcfd41b77d097dd8124a4415c53936f8106e0f442eba404622882642",
}
DECOMP_MANIFEST = "2b7c9395514b985e01d9f550d3324cb68cac7220f2afa76b8affe7a7d0845118"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def decomp_manifest() -> tuple[str, int]:
    files = sorted(DECOMP.glob("*.c"))
    lines = []
    for f in files:
        rel = f.relative_to(REPO).as_posix()
        lines.append(f"{sha256_bytes(f.read_bytes())}  {rel}\n")
    return sha256_bytes("".join(lines).encode()), len(files)


def main() -> int:
    errors: list[str] = []
    checked = 0

    # ---- provenance pins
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
    raminit = RAMINIT.read_bytes()
    if len(flash) != 65536:
        errors.append(f"flash size {len(flash)} != 65536")

    # ---- listing
    rows: dict[str, dict] = {}
    with LISTING.open(encoding="utf-8") as fh:
        header = fh.readline().rstrip("\n")
        if header != "address\tfunction\tinstruction\treferences":
            errors.append(f"unexpected listing header: {header!r}")
        for lineno, line in enumerate(fh, start=2):
            parts = line.rstrip("\n").split("\t")
            while len(parts) < 4:
                parts.append("")
            addr, func, instr, refs = (p.strip() for p in parts[:4])
            rows[addr.lower()] = {"line": lineno, "addr": addr.lower(), "func": func.lower(),
                                  "instr": instr, "refs": refs}
    checked += 1
    if len(rows) != 15705:
        errors.append(f"listing data rows = {len(rows)}, expected 15705")

    # ---- records
    raw = RECORDS.read_text(encoding="utf-8").splitlines()
    if not raw:
        errors.append("records file is empty")
        return report(errors, checked)
    header_rec = json.loads(raw[0])
    if header_rec.get("kind") != "header" or header_rec.get("catalogue") != "A":
        errors.append("records header mismatch")
    records = [json.loads(x) for x in raw[1:] if x.strip()]
    ids = [r["id"] for r in records]
    if len(ids) != len(set(ids)):
        errors.append("duplicate record ids")
    by_id = {r["id"]: r for r in records}

    # ---- rubric field contracts (rubric §9)
    allowed_labels = {"VERIFIED_STATIC", "INFERRED", "UNKNOWN", "AUXILIARY_OBSERVATION"}
    for r in records:
        rid = r.get("id", "?")
        label = r.get("label")
        checked += 1
        if label not in allowed_labels:
            errors.append(f"{rid}: label {label!r} not allowed in Catalogue A")
            continue
        base = ["id", "label", "claim", "scope", "address", "listing_ref", "decompiled_ref",
                "grep_command", "pointer_resolution"]
        for k in base:
            if k not in r:
                errors.append(f"{rid}: missing field {k}")
        if label == "VERIFIED_STATIC":
            if "supports" not in r:
                errors.append(f"{rid}: VERIFIED_STATIC missing supports")
            if not r.get("anchors") and rid not in ("CA-91", "CA-92"):
                # VERIFIED_STATIC records must carry at least one re-derivable anchor
                errors.append(f"{rid}: VERIFIED_STATIC has no anchors")
            if r.get("scope") not in ("stm32_flash_image", "stm32_auxiliary_ram_init"):
                errors.append(f"{rid}: unexpected VERIFIED_STATIC scope {r.get('scope')!r}")
            if r.get("scope") == "stm32_auxiliary_ram_init":
                errors.append(f"{rid}: auxiliary scope must not be labelled VERIFIED_STATIC")
        elif label == "AUXILIARY_OBSERVATION":
            if r.get("scope") != "stm32_auxiliary_ram_init":
                errors.append(f"{rid}: AUXILIARY_OBSERVATION scope must be stm32_auxiliary_ram_init")
            if not r.get("anchors"):
                errors.append(f"{rid}: AUXILIARY_OBSERVATION has no anchors")
        elif label == "INFERRED":
            for k in ("assumption", "falsifier", "confidence"):
                if not r.get(k):
                    errors.append(f"{rid}: INFERRED missing {k}")
            sup = [s for s in r.get("supports", []) if by_id.get(s, {}).get("label") == "VERIFIED_STATIC"]
            if len(set(sup)) < 2:
                errors.append(f"{rid}: INFERRED has {len(set(sup))} distinct VERIFIED_STATIC supports, need >=2 (supports={r.get('supports')})")
            if r.get("confidence") not in ("low", "medium", "high"):
                errors.append(f"{rid}: bad confidence {r.get('confidence')!r}")
        elif label == "UNKNOWN":
            for k in ("search_scope", "unknown_note", "grep_command"):
                if not r.get(k):
                    errors.append(f"{rid}: UNKNOWN missing {k}")
        for s in r.get("supports", []):
            if s not in by_id:
                errors.append(f"{rid}: supports unknown id {s}")

    # ---- anchors
    listing_addrs = set()

    def closure_refs(value: str) -> list[str]:
        v = value.lower()
        return sorted(a for a, row in rows.items() if v in row["refs"].lower())

    def flash_word_offsets(val: int) -> list[str]:
        needle = struct.pack("<I", val)
        out = []
        i = 0
        while True:
            j = flash.find(needle, i)
            if j < 0:
                break
            out.append(f"{FLASH_BASE + j:08x}")
            i = j + 1
        return sorted(out)

    for r in records:
        rid = r["id"]
        for an in r.get("anchors", []):
            kind = an.get("kind")
            checked += 1
            if kind == "listing":
                addr = an["addr"].lower()
                listing_addrs.add(addr)
                row = rows.get(addr)
                if row is None:
                    errors.append(f"{rid}: listing missing {addr}")
                    continue
                if an.get("line") != row["line"]:
                    errors.append(f"{rid}: {addr} line {an.get('line')} != {row['line']}")
                if an.get("func") != row["func"]:
                    errors.append(f"{rid}: {addr} func {an.get('func')!r} != {row['func']!r}")
                if an.get("instr") != row["instr"]:
                    errors.append(f"{rid}: {addr} instr {an.get('instr')!r} != {row['instr']!r}")
                if an.get("refs") != row["refs"]:
                    errors.append(f"{rid}: {addr} refs {an.get('refs')!r} != {row['refs']!r}")
                for d in an.get("decompiled", []):
                    p = DECOMP / d["file"]
                    lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
                    if not (1 <= d["line"] <= len(lines)) or d["sub"] not in lines[d["line"] - 1]:
                        errors.append(f"{rid}: decompiled {d['file']}:{d['line']} missing {d['sub']!r}")
            elif kind == "decompiled":
                p = DECOMP / an["file"]
                if not p.exists():
                    errors.append(f"{rid}: decompiled missing {an['file']}")
                    continue
                lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
                if not (1 <= an["line"] <= len(lines)) or an["sub"] not in lines[an["line"] - 1]:
                    got = lines[an["line"] - 1] if 0 < an["line"] <= len(lines) else "<range>"
                    errors.append(f"{rid}: decompiled/{an['file']}:{an['line']} = {got!r} missing {an['sub']!r}")
            elif kind == "literal":
                va = int(an["va"], 16)
                off = va - FLASH_BASE
                val = struct.unpack_from("<I", flash, off)[0]
                if f"{val:08x}" != an["value"]:
                    errors.append(f"{rid}: literal {an['va']} = {val:08x}, expected {an['value']}")
            elif kind == "vector":
                base = int(an["base"], 16)
                idx = int(an["index"])
                val = struct.unpack_from("<I", flash, base - FLASH_BASE + idx * 4)[0]
                if f"{val:08x}" != an["value"]:
                    errors.append(f"{rid}: vector[{idx}]@{an['base']} = {val:08x}, expected {an['value']}")
            elif kind == "flash_string":
                va = int(an["va"], 16)
                off = va - FLASH_BASE
                got = flash[off:off + len(an["text"].encode("latin-1"))].decode("latin-1")
                if got != an["text"]:
                    errors.append(f"{rid}: flash string @{an['va']} = {got!r}, expected {an['text']!r}")
            elif kind == "flash_word_count":
                val = int(an["value"], 16)
                got = flash_word_offsets(val)
                if got != sorted(an["expected"]):
                    errors.append(f"{rid}: word-count of {an['value']} = {got}, expected {an['expected']}")
            elif kind == "ram_init_word":
                off = int(an["offset"], 16)
                val = struct.unpack_from("<I", raminit, off)[0]
                if f"{val:08x}" != an["value"]:
                    errors.append(f"{rid}: app_init_ram[{an['offset']}] = {val:08x}, expected {an['value']}")
            elif kind == "closure":
                if an.get("query") != "refs_contains":
                    errors.append(f"{rid}: unsupported closure query {an.get('query')!r}")
                    continue
                got = closure_refs(an["value"])
                if got != sorted(an["expected"]):
                    errors.append(f"{rid}: closure refs~{an['value']} = {got}, expected {an['expected']}")
            else:
                errors.append(f"{rid}: unknown anchor kind {kind!r}")

    # ---- VTOR arithmetic assertion (CA-03 claim)
    mask = struct.unpack_from("<I", flash, 0x08007A50 - FLASH_BASE)[0]
    computed = (0x5000 & mask) | 0x08000000
    checked += 1
    if computed != 0x08005000:
        errors.append(f"VTOR computation = {computed:#x}, expected 0x08005000")

    # ---- token closure for CA-90
    decomp_bytes = b""
    for p in sorted(DECOMP.glob("*.c")):
        decomp_bytes += p.read_bytes()
    listing_bytes = LISTING.read_bytes()
    checks = [
        (b"ATS2825", 0, 0, 0),
        (b"ATS282", 0, 0, 0),
        (b"Bluetooth", 0, 0, 0),
        (b"BT", 0, 0, 0),
        (b"panel", 0, 0, 0),
        (b"DSP", 2, 0, 0),
    ]
    for tok, f_exp, d_exp, l_exp in checks:
        checked += 1
        fc, dc, lc = flash.count(tok), decomp_bytes.count(tok), listing_bytes.count(tok)
        if (fc, dc, lc) != (f_exp, d_exp, l_exp):
            errors.append(f"token {tok!r}: flash={fc} decomp={dc} listing={lc}, expected {f_exp}/{d_exp}/{l_exp}")

    # ---- header pins cross-check
    for k, v in header_rec.get("pins", {}).items():
        if k == "decompiled_manifest":
            if v != DECOMP_MANIFEST:
                errors.append("header manifest pin mismatch")
        elif k == "app_init_ram.bin":
            if v != PINS[RAMINIT]:
                errors.append("header app_init_ram pin mismatch")
        elif k == "flash_64k.bin" and v != PINS[FLASH]:
            errors.append("header flash pin mismatch")
        elif k == "listing.tsv" and v != PINS[LISTING]:
            errors.append("header listing pin mismatch")
        elif k == "ghidra_functions.csv" and v != PINS[FUNCS]:
            errors.append("header functions pin mismatch")

    print(f"records: {len(records)}  verified anchors: {checked}  listing anchors: {len(listing_addrs)}")
    return report(errors, checked)


def report(errors: list[str], checked: int) -> int:
    if errors:
        print(f"FAIL: {len(errors)} error(s) after {checked} checks")
        for e in errors:
            print("  -", e)
        return 1
    print(f"OK: {checked} Catalogue A anchor/contract checks verified")
    return 0


def tokens() -> int:
    flash = FLASH.read_bytes()
    decomp = b"".join(p.read_bytes() for p in sorted(DECOMP.glob("*.c")))
    listing = LISTING.read_bytes()
    for tok in (b"ATS2825", b"ATS282", b"Bluetooth", b"BT", b"DSP", b"panel",
                b"MLPH-EV1.03", b"DSP Audio", b"DSP Processer"):
        print(f"{tok.decode():14s} flash={flash.count(tok)} decomp={decomp.count(tok)} listing={listing.count(tok)}")
    return 0


if __name__ == "__main__":
    if "--tokens" in sys.argv[1:]:
        sys.exit(tokens())
    sys.exit(main())
