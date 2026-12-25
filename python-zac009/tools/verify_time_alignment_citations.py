#!/usr/bin/env python3
"""Verify Track B (ZAC-009 time-alignment closure) citations.

Strict static/offline verifier: it reads the pinned listing, firmware dump and
data artifacts only. No hardware, no USB/UART/HID traffic, no firmware/EEPROM
write, no network. Exit code 0 iff every assertion holds.

Track citation CSV columns (same shape as the other track verifiers):
  cite_id, claim_id, kind, source, locator, enclosing_function, expected,
  refs_or_note, label

Supported row kinds:
  sha        source file digest
  lit        little-endian u32 at flash address
  instr      exact listing instruction at address (+ listing function column)
  bytes      bytes at flash address
  filebytes  bytes at file offset
  filezero   whole file is N zero bytes
  bin_all    N stride-spaced block slices in a binary export file
  flashcmp   compare two flash ranges
  flashdiff  list differing offsets between two flash ranges
  scan       count matching listing rows (instr/refs, optional function filter)
             or printable flash strings when strings=1
  range_scan count matching listing instructions inside an address range

Usage:
  python3 python-zac009/tools/verify_time_alignment_citations.py
  python3 python-zac009/tools/verify_time_alignment_citations.py --check
  python3 python-zac009/tools/verify_time_alignment_citations.py --audit-tracks
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / "python-zac009" / "docs"
DEFAULT_CSV = DOCS / "time-alignment-track-b-citations.csv"
DEFAULT_DOC = DOCS / "time-alignment-track-b-evidence.md"
BASE = 0x08000000
FIELDS = ["cite_id", "claim_id", "kind", "source", "locator",
          "enclosing_function", "expected", "refs_or_note", "label"]

_listing = None
_sha_cache: dict[str, str] = {}


def sha256(path: Path) -> str:
    key = str(path)
    if key not in _sha_cache:
        h = hashlib.sha256()
        with path.open("rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        _sha_cache[key] = h.hexdigest()
    return _sha_cache[key]


def read_bytes(rel: str) -> bytes:
    return (ROOT / rel).read_bytes()


def load_listing():
    global _listing
    if _listing is not None:
        return _listing
    rows = []
    by_addr = {}
    path = ROOT / "verified-run" / "evidence" / "listing.tsv"
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.reader(fh, delimiter="\t")
        header = next(reader)
        if header[:4] != ["address", "function", "instruction", "references"]:
            raise SystemExit(f"unexpected listing.tsv header: {header}")
        for line_no, parts in enumerate(reader, 2):
            if not parts or not parts[0]:
                continue
            addr = parts[0].strip().lower()
            fn = parts[1].strip() if len(parts) > 1 else ""
            instr = parts[2] if len(parts) > 2 else ""
            refs = parts[3] if len(parts) > 3 else ""
            rec = {"line": line_no, "addr": addr, "fn": fn,
                   "instr": instr, "refs": refs}
            rows.append(rec)
            by_addr[addr] = rec
    _listing = (rows, by_addr)
    return _listing


def parse_locator(locator: str):
    kv: dict[str, str] = {}
    refs: list[str] = []
    for chunk in locator.split(";"):
        chunk = chunk.strip()
        if not chunk:
            continue
        if chunk.startswith("refs "):
            refs.append(chunk[5:].strip())
            continue
        m = re.match(r"^(\w+)\s*=\s*(.*)$", chunk)
        if not m:
            m = re.match(r"^(\w+)\s+(.*)$", chunk)
        if not m:
            raise ValueError(f"bad locator chunk: {chunk!r}")
        key, val = m.group(1), m.group(2).strip()
        if len(val) >= 2 and val[0] == '"' and val[-1] == '"':
            val = val[1:-1]
        kv[key] = val
    return kv, refs


def as_int(value: str) -> int:
    try:
        return int(value, 0)
    except ValueError:
        return int(value, 16)


def norm_hex(value: str) -> str:
    return re.sub(r"\s+", "", value).lower()


def load_csv(path: Path):
    if not path.exists():
        return None, [f"citations CSV missing: {path}"]
    errors = []
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        if reader.fieldnames != FIELDS:
            return None, [f"{path.name}: unexpected columns {reader.fieldnames!r}"]
        rows = []
        seen = set()
        for i, row in enumerate(reader, 2):
            if any(row.get(f) is None for f in FIELDS):
                errors.append(f"{path.name}:{i}: missing column(s)")
                continue
            cid = row["cite_id"].strip()
            if not cid:
                errors.append(f"{path.name}:{i}: empty cite_id")
                continue
            if cid in seen:
                errors.append(f"{path.name}:{i}: duplicate cite_id {cid}")
            seen.add(cid)
            row["_line"] = str(i)
            rows.append(row)
    return rows, errors


def verify_track(csv_path: Path, doc_path: Path | None, require_doc: bool = True):
    rows, errors = load_csv(csv_path)
    warnings: list[str] = []
    if rows is None:
        return errors, warnings, 0

    listing_rows, listing_by_addr = load_listing()
    flash_path = ROOT / "verified-run" / "input" / "flash_64k.bin"
    flash = flash_path.read_bytes()

    def err(row, msg):
        errors.append(f"{row['cite_id']} ({row['kind']}): {msg}")

    # ---- pass 1: sha pins ------------------------------------------------
    pinned: dict[str, str] = {}
    for row in rows:
        if row["kind"] != "sha":
            continue
        src = row["source"].strip()
        p = ROOT / src
        if not p.exists():
            err(row, f"pinned source missing: {src}")
            continue
        actual = sha256(p)
        expected = row["expected"].strip().lower()
        if actual != expected:
            err(row, f"sha256 mismatch for {src}: actual {actual} expected {expected}")
        pinned[src] = expected

    # ---- pass 2: verify everything else ---------------------------------
    verified_sources: set[str] = set()

    def check_source(row):
        src = row["source"].strip()
        if src not in pinned:
            err(row, f"source {src!r} is not pinned by a sha row")
            return False
        if src not in verified_sources:
            p = ROOT / src
            if not p.exists():
                err(row, f"source missing: {src}")
                return False
            if sha256(p) != pinned[src]:
                err(row, f"source sha drift: {src}")
                return False
            verified_sources.add(src)
        return True

    for row in rows:
        kind = row["kind"].strip()
        if kind == "sha":
            continue
        if not check_source(row):
            continue
        src = row["source"].strip()
        loc = row["locator"]
        exp = row["expected"]
        try:
            kv, req_refs = parse_locator(loc)
        except ValueError as exc:
            err(row, str(exc))
            continue

        if kind == "instr":
            addr = kv.get("addr", "").lower()
            rec = listing_by_addr.get(addr)
            if rec is None:
                err(row, f"listing address {addr} not found")
                continue
            if rec["fn"] != row["enclosing_function"].strip():
                err(row, f"{addr} json/function is {rec['fn']!r}, expected {row['enclosing_function']!r}")
            if rec["instr"] != exp:
                err(row, f"{addr} instruction {rec['instr']!r} != expected {exp!r}")
            for req in req_refs:
                if req not in rec["refs"]:
                    err(row, f"{addr} refs {rec['refs']!r} missing required {req!r}")
            continue

        if kind == "lit":
            addr = as_int(kv["addr"])
            if addr < BASE:
                err(row, "lit address below flash base")
                continue
            got = int.from_bytes(flash[addr - BASE:addr - BASE + 4], "little")
            want = as_int(exp)
            if got != want:
                err(row, f"u32 @ 0x{addr:08X} = 0x{got:08X} expected 0x{want:08X}")
            continue

        if kind == "bytes":
            addr = as_int(kv["addr"])
            n = as_int(kv["len"])
            if addr < BASE:
                err(row, "bytes address below flash base")
                continue
            got = flash[addr - BASE:addr - BASE + n].hex()
            if got != norm_hex(exp):
                err(row, f"bytes @ 0x{addr:08X} len {n} = {got} expected {norm_hex(exp)}")
            continue

        if kind == "filebytes":
            data = read_bytes(src)
            off = as_int(kv["offset"])
            n = as_int(kv["len"])
            got = data[off:off + n].hex()
            want = norm_hex(exp)
            if got != want:
                err(row, f"{src}[0x{off:x}:+{n}] = {got} expected {want}")
            continue

        if kind == "filezero":
            data = read_bytes(src)
            n = as_int(kv["len"])
            if len(data) != n:
                err(row, f"{src} length {len(data)} != expected {n}")
            if any(data):
                bad = next(i for i, b in enumerate(data) if b)
                err(row, f"{src} not all zero (first non-zero at 0x{bad:x})")
            continue

        if kind == "bin_all":
            data = read_bytes(src)
            blocks = as_int(kv.get("blocks", "10"))
            stride = as_int(kv["stride"])
            off = as_int(kv["offset"])
            width = as_int(kv["width"])
            vals = [norm_hex(v) for v in exp.split("|")]
            if len(vals) == 1:
                vals = vals * blocks
            if len(vals) != blocks:
                err(row, f"expected {blocks} block slices, got {len(vals)} in expected")
                continue
            for b in range(blocks):
                start = b * stride + off
                got = data[start:start + width].hex()
                if got != vals[b]:
                    err(row, f"block {b} @0x{start:x} = {got} expected {vals[b]}")
            continue

        if kind == "flashcmp":
            a = as_int(kv["a"])
            b = as_int(kv["b"])
            n = as_int(kv["len"])
            sa = flash[a - BASE:a - BASE + n]
            sb = flash[b - BASE:b - BASE + n]
            if exp.strip().lower() != "equal":
                err(row, "flashcmp expected must be 'equal'")
            elif sa != sb:
                diff = [hex(i) for i in range(n) if sa[i] != sb[i]]
                err(row, f"ranges differ at {diff[:12]} (total {len(diff)})")
            continue

        if kind == "flashdiff":
            a = as_int(kv["a"])
            b = as_int(kv["b"])
            n = as_int(kv["len"])
            sa = flash[a - BASE:a - BASE + n]
            sb = flash[b - BASE:b - BASE + n]
            diff = [i for i in range(n) if sa[i] != sb[i]]
            got = [f"0x{i:x}" for i in diff]
            want = [v.strip().lower() for v in exp.split(",") if v.strip()]
            if got != want:
                err(row, f"diff offsets {got} expected {want}")
            continue

        if kind == "range_scan":
            start = as_int(kv["start"])
            end = as_int(kv["end"])
            pattern = re.compile(kv["regex"])
            hits = [r for r in listing_rows
                    if start <= int(r["addr"], 16) < end and pattern.search(r["instr"])]
            want = as_int(exp)
            if len(hits) != want:
                err(row, f"range scan matched {len(hits)} rows, expected {want}: "
                         f"{[(h['addr'], h['instr']) for h in hits[:5]]}")
            continue

        if kind == "scan":
            pattern = re.compile(kv["regex"])
            want = as_int(exp)
            if kv.get("strings") == "1":
                data = read_bytes(src)
                runs = [m.group().decode("latin1")
                        for m in re.finditer(rb"[ -~]{4,}", data)]
                hits = [s for s in runs if pattern.search(s)]
                if len(hits) != want:
                    err(row, f"string scan matched {len(hits)} runs, expected {want}: {hits[:5]}")
                continue
            field = kv.get("field", "instr")
            if field not in ("instr", "refs"):
                err(row, f"unsupported scan field {field!r}")
                continue
            rows_to_scan = listing_rows
            if "funcs" in kv:
                funcs = {f.strip().lower() for f in kv["funcs"].split(",")}
                rows_to_scan = [r for r in rows_to_scan if r["fn"].lower() in funcs]
            hits = [r for r in rows_to_scan if pattern.search(r[field])]
            if len(hits) != want:
                err(row, f"scan matched {len(hits)} rows, expected {want}: "
                         f"{[(h['addr'], h['fn'], h[field]) for h in hits[:5]]}")
            continue

        err(row, f"unknown kind {kind!r}")

    # ---- doc coverage ----------------------------------------------------
    if doc_path is not None:
        if not doc_path.exists():
            msg = f"doc missing: {doc_path}"
            if require_doc:
                errors.append(msg)
            else:
                warnings.append(msg)
        else:
            text = doc_path.read_text(encoding="utf-8")
            ids = [r["cite_id"] for r in rows]
            missing = [cid for cid in ids if f"[{cid}]" not in text]
            if missing:
                errors.append(f"doc {doc_path.name} lacks citations: {', '.join(missing)}")
            for m in sorted(set(re.findall(r"\[([A-Z]+-\d+)\]", text))):
                if m not in set(ids):
                    errors.append(f"doc {doc_path.name} cites unknown id [{m}]")

    return errors, warnings, len(rows)


def audit_tracks():
    csvs = sorted(DOCS.glob("time-alignment-track-*-citations.csv"))
    if not csvs:
        print("FAIL: no time-alignment-track-*-citations.csv files found", file=sys.stderr)
        return 1
    overall = 0
    for csv_path in csvs:
        doc_path = csv_path.with_name(
            csv_path.name.replace("-citations.csv", "-evidence.md"))
        errors, warnings, n = verify_track(csv_path, doc_path, require_doc=False)
        tag = csv_path.name.removeprefix("time-alignment-track-")
        tag = tag.removesuffix("-citations.csv").upper()
        if errors:
            overall = 1
            print(f"TRACK {tag}: FAIL: {len(errors)} error(s); {n} rows", file=sys.stderr)
            for e in errors:
                print("  -", e, file=sys.stderr)
        else:
            print(f"TRACK {tag}: OK: {n} citations verified; {len(warnings)} warning(s)")
        for w in warnings:
            print(f"TRACK {tag} WARN: {w}", file=sys.stderr)
    return overall


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true",
                    help="verify the Track B CSV and evidence doc (default)")
    ap.add_argument("--audit-tracks", action="store_true",
                    help="verify every time-alignment-track-*-citations.csv present")
    args = ap.parse_args()

    if args.audit_tracks:
        return audit_tracks()

    errors, warnings, n = verify_track(DEFAULT_CSV, DEFAULT_DOC, require_doc=True)
    for w in warnings:
        print("WARN:", w, file=sys.stderr)
    if errors:
        print(f"FAIL: {len(errors)} error(s) in {n} rows", file=sys.stderr)
        for e in errors:
            print("  -", e, file=sys.stderr)
        return 1
    print(f"OK: {n} citations verified; {len(warnings)} warning(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
