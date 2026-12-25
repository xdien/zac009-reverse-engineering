#!/usr/bin/env python3
"""Shared citation verifier for ZAC-009 Phase-1 Time Alignment deliverables.

Implements the pinned contract in
python-zac009/docs/time-alignment-citation-contract.md (commit 5c16c0e).

Modes
  (default / --check)   verify the synthesis citation CSV and re-derive every
                        row from the pinned raw artefacts
  --check-doc           row verification plus the synthesis report/doc guards
  --audit-tracks [SPEC] partition audit of per-track citation sets (default
                        SPEC = A,B; accepted A, B, C, all)
  --emit                compose the synthesis CSV from the per-track CSVs

Strictly static/offline: no hardware, USB, UART, network, EEPROM or firmware
mutation.  Exit codes: 0 pass, 1 verification failure, 2 usage error.
"""
from __future__ import annotations

import argparse
import csv
import glob
import hashlib
import io
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DOCS = REPO / "python-zac009" / "docs"
TRACK_A_CSV = DOCS / "time-alignment-track-a-citations.csv"
TRACK_B_CSV = DOCS / "time-alignment-track-b-citations.csv"
SYNTH_CSV = DOCS / "time-alignment-citations.csv"
ANALYSIS_DOC = DOCS / "time-alignment-analysis.md"
HARDWARE_PLAN = DOCS / "time-alignment-hardware-validation-plan.md"

DCP680 = "/home/xdien/zac-chs-re-ghidra/DCP680.exe"
DISASM = "/home/xdien/zac-chs-re-ghidra/out/full_disasm.txt"

PINNED_OUT_OF_REPO = {
    DCP680: {
        "sha256": "b5aead0e6ddb2e84e63ea9a4abeeaa9a2862ca1dd1bb285b364b3313efa92f29",
        "bytes": 39510065,
        "lines": None,
        "image_base": 0x400000,
        "pe_magic": 0x10B,
    },
    DISASM: {
        "sha256": "80da44cbe110b1d0a0d7fe37c2e9fdc5ffda23e9727e1d421bc2946c3235ac2b",
        "bytes": 59391747,
        "lines": 1333073,
    },
}

FIELDS = [
    "cite_id", "claim_id", "kind", "source", "locator",
    "enclosing_function", "expected", "refs_or_note", "label",
]
SYNTH_FIELDS = FIELDS + ["track"]

FLASH_BASE = 0x08000000
LABELS = {"VERIFIED_STATIC", "HYPOTHESIS", "UNKNOWN"}

ALLOWED_KINDS = {
    "A": {"pe", "str", "sha"},
    "B": {
        "instr", "lit", "bytes", "decomp", "xref", "sha", "absent_refs",
        "strings_absent", "ghidra", "ghidra_absent",
    },
    "C": {"absent_refs", "strings_absent", "xref", "ghidra", "ghidra_absent", "sha"},
}
REQUIRED_SOURCE = {
    "instr": "verified-run/evidence/listing.tsv",
    "lit": "verified-run/input/flash_64k.bin",
    "xref": "verified-run/evidence/listing.tsv",
    "absent_refs": "verified-run/evidence/listing.tsv",
    "strings_absent": "verified-run/input/flash_64k.bin",
    "ghidra": "verified-run/evidence/ghidra_functions.csv",
    "ghidra_absent": "verified-run/evidence/ghidra_functions.csv",
}

# ---------------------------------------------------------------------------
# GROUPS: explicit ordered composition table for the synthesis CSV.
# Every member is (track, cite_id); flattening yields Track A rows in file
# order followed by Track B rows in file order (pinned merge order).
# ---------------------------------------------------------------------------
GROUPS: list[tuple[str, list[tuple[str, str]]]] = [
    ("A", [
        ("A", "A-PIN-01"), ("A", "A-PIN-02"), ("A", "A-PIN-03"), ("A", "A-PIN-04"), ("A", "A-PIN-05"),
        ("A", "A-PIN-06"), ("A", "A-PIN-07"), ("A", "A-PIN-08"), ("A", "A-PIN-09"), ("A", "A-PIN-10"),
        ("A", "A-PIN-11"), ("A", "A-PIN-12"), ("A", "A-PIN-13"), ("A", "A-PIN-14"), ("A", "A-PIN-15"),
        ("A", "A-R31-01"), ("A", "A-R31-02"), ("A", "A-R31-03"), ("A", "A-R31-04"), ("A", "A-R31-05"),
        ("A", "A-R31-06"), ("A", "A-R31-07"), ("A", "A-R31-08"), ("A", "A-R31-09"), ("A", "A-R31-10"),
        ("A", "A-R31-11"), ("A", "A-R31-12"), ("A", "A-R31-13"), ("A", "A-R31-14"), ("A", "A-R31-15"),
        ("A", "A-R31-16"), ("A", "A-R31-17"), ("A", "A-R31-18"), ("A", "A-R31-19"), ("A", "A-R31-20"),
        ("A", "A-R31-21"), ("A", "A-R31-22"), ("A", "A-R31-23"), ("A", "A-R31-24"), ("A", "A-R31-25"),
        ("A", "A-R31-26"), ("A", "A-R31-27"), ("A", "A-R31-28"), ("A", "A-SAVE-01"), ("A", "A-SAVE-02"),
        ("A", "A-SAVE-03"), ("A", "A-PKT-01"), ("A", "A-PKT-02"), ("A", "A-PKT-03"), ("A", "A-PKT-04"),
        ("A", "A-PKT-05"), ("A", "A-PKT-06"), ("A", "A-PKT-07"), ("A", "A-PKT-08"), ("A", "A-PKT-09"),
        ("A", "A-PKT-10"), ("A", "A-PKT-11"), ("A", "A-PKT-12"), ("A", "A-PKT-13"), ("A", "A-PKT-14"),
        ("A", "A-PKT-15"), ("A", "A-PKT-16"), ("A", "A-PKT-17"), ("A", "A-PKT-18"), ("A", "A-T108-M01"),
        ("A", "A-T108-M02"), ("A", "A-T108-M03"), ("A", "A-T108-M04"), ("A", "A-T108-M05"), ("A", "A-T108-M06"),
        ("A", "A-T108-M07"), ("A", "A-T108-W01"), ("A", "A-T108-W02"), ("A", "A-T108-W03"), ("A", "A-T108-W04"),
        ("A", "A-T108-W05"), ("A", "A-T108-W06"), ("A", "A-T108-W07"), ("A", "A-T108-S01"), ("A", "A-T108-S02"),
        ("A", "A-T108-S03"), ("A", "A-T108-S04"), ("A", "A-T108-S05"), ("A", "A-T108-S06"), ("A", "A-T108-B01"),
        ("A", "A-T108-B02"), ("A", "A-T108-B03"), ("A", "A-T108-B04"), ("A", "A-T108-B05"), ("A", "A-T108-B06"),
        ("A", "A-T108-B07"), ("A", "A-NUM-01"), ("A", "A-NUM-02"), ("A", "A-NUM-03"), ("A", "A-NUM-04"),
        ("A", "A-NUM-05"), ("A", "A-DIST-01"), ("A", "A-DIST-02"), ("A", "A-DIST-03"), ("A", "A-DIST-04"),
        ("A", "A-DIST-05"), ("A", "A-DIST-06"), ("A", "A-DIST-07"), ("A", "A-EDIT-01"), ("A", "A-EDIT-02"),
        ("A", "A-EDIT-03"), ("A", "A-EDIT-04"), ("A", "A-EDIT-05"), ("A", "A-HDR-01"), ("A", "A-DAT-01"),
        ("A", "A-DAT-02"), ("A", "A-DAT-03"), ("A", "A-DAT-04"), ("A", "A-DAT-05"), ("A", "A-DAT-06"),
        ("A", "A-DAT-07"), ("A", "A-DAT-08"), ("A", "A-DAT-09"), ("A", "A-DAT-21"), ("A", "A-DAT-10"),
        ("A", "A-DAT-11"), ("A", "A-DAT-12"), ("A", "A-DAT-13"), ("A", "A-DAT-14"), ("A", "A-DAT-15"),
        ("A", "A-DAT-16"), ("A", "A-DAT-17"), ("A", "A-DAT-18"), ("A", "A-DAT-19"), ("A", "A-DAT-20"),
        ("A", "A-DAT-22"), ("A", "A-DAT-23"), ("A", "A-DAT-24"), ("A", "A-DAT-25"), ("A", "A-STR-01"),
        ("A", "A-STR-02"), ("A", "A-STR-03"), ("A", "A-STR-04"), ("A", "A-STR-05"), ("A", "A-STR-06"),
        ("A", "A-STR-07"), ("A", "A-STR-08"), ("A", "A-STR-09"), ("A", "A-STR-10"), ("A", "A-R31-03a"),
        ("A", "A-R31-03b"), ("A", "A-PKT-06a"), ("A", "A-R31-29"), ("A", "A-R31-30"), ("A", "A-R31-31"),
        ("A", "A-R31-32"), ("A", "A-R31-33"), ("A", "A-R31-34"), ("A", "A-R31-35"), ("A", "A-DAT-26"),
        ("A", "A-DAT-27"), ("A", "A-DAT-28"), ("A", "A-PKT-19"), ("A", "A-PKT-23"), ("A", "A-PKT-24"),
        ("A", "A-PKT-25"), ("A", "A-PKT-20"), ("A", "A-PKT-21"), ("A", "A-PKT-22"), ("A", "A-HDR-02"),
        ("A", "A-HDR-03"), ("A", "A-T108-S07"),
    ]),
    ("B", [
        ("B", "B-PIN-01"), ("B", "B-PIN-02"), ("B", "B-PIN-03"), ("B", "B-PIN-04"), ("B", "B-PIN-05"),
        ("B", "B-PIN-06"), ("B", "B-PIN-07"), ("B", "B-PIN-08"), ("B", "B-PIN-09"), ("B", "B-PIN-10"),
        ("B", "B-PIN-11"), ("B", "B-PIN-12"), ("B", "B-PIN-13"), ("B", "B-001"), ("B", "B-002"),
        ("B", "B-003"), ("B", "B-004"), ("B", "B-005"), ("B", "B-006"), ("B", "B-007"),
        ("B", "B-008"), ("B", "B-009"), ("B", "B-010"), ("B", "B-011"), ("B", "B-012"),
        ("B", "B-013"), ("B", "B-014"), ("B", "B-015"), ("B", "B-016"), ("B", "B-017"),
        ("B", "B-018"), ("B", "B-019"), ("B", "B-020"), ("B", "B-021"), ("B", "B-022"),
        ("B", "B-023"), ("B", "B-024"), ("B", "B-025"), ("B", "B-026"), ("B", "B-027"),
        ("B", "B-028-0"), ("B", "B-028-1"), ("B", "B-028-2"), ("B", "B-028-3"), ("B", "B-028-4"),
        ("B", "B-028-5"), ("B", "B-028-6"), ("B", "B-028-7"), ("B", "B-028-8"), ("B", "B-028-9"),
        ("B", "B-029-0"), ("B", "B-029-1"), ("B", "B-029-2"), ("B", "B-029-3"), ("B", "B-029-4"),
        ("B", "B-029-5"), ("B", "B-029-6"), ("B", "B-029-7"), ("B", "B-029-8"), ("B", "B-029-9"),
        ("B", "B-030-0"), ("B", "B-030-1"), ("B", "B-030-2"), ("B", "B-030-3"), ("B", "B-030-4"),
        ("B", "B-030-5"), ("B", "B-030-6"), ("B", "B-030-7"), ("B", "B-030-8"), ("B", "B-030-9"),
        ("B", "B-031-0"), ("B", "B-031-1"), ("B", "B-031-2"), ("B", "B-031-3"), ("B", "B-031-4"),
        ("B", "B-031-5"), ("B", "B-031-6"), ("B", "B-031-7"), ("B", "B-031-8"), ("B", "B-031-9"),
        ("B", "B-032-0"), ("B", "B-032-1"), ("B", "B-032-2"), ("B", "B-032-3"), ("B", "B-032-4"),
        ("B", "B-032-5"), ("B", "B-032-6"), ("B", "B-032-7"), ("B", "B-032-8"), ("B", "B-032-9"),
        ("B", "B-033"), ("B", "B-034-0"), ("B", "B-034-1"), ("B", "B-034-2"), ("B", "B-034-3"),
        ("B", "B-034-4"), ("B", "B-034-5"), ("B", "B-034-6"), ("B", "B-034-7"), ("B", "B-034-8"),
        ("B", "B-034-9"), ("B", "B-035"), ("B", "B-036"), ("B", "B-037"), ("B", "B-038"),
        ("B", "B-039"), ("B", "B-040"), ("B", "B-041-A"), ("B", "B-041-B"), ("B", "B-042-A"),
        ("B", "B-042-B"), ("B", "B-043"), ("B", "B-044"), ("B", "B-045"), ("B", "B-046"),
        ("B", "B-047"), ("B", "B-048"), ("B", "B-049"), ("B", "B-050"), ("B", "B-051"),
        ("B", "B-052"), ("B", "B-053"), ("B", "B-054"), ("B", "B-055"), ("B", "B-056"),
        ("B", "B-057"), ("B", "B-058"), ("B", "B-059"), ("B", "B-060"), ("B", "B-061"),
        ("B", "B-062"), ("B", "B-063"), ("B", "B-064"), ("B", "B-065"), ("B", "B-066"),
        ("B", "B-067"), ("B", "B-068"), ("B", "B-069"), ("B", "B-076"), ("B", "B-078"),
        ("B", "B-079"), ("B", "B-080"), ("B", "B-081"), ("B", "B-082"), ("B", "B-083"),
        ("B", "B-084"), ("B", "B-085"), ("B", "B-086"), ("B", "B-087"), ("B", "B-088"),
        ("B", "B-089"), ("B", "B-090"), ("B", "B-091"), ("B", "B-092"), ("B", "B-093"),
        ("B", "B-094"), ("B", "B-095"), ("B", "B-096"), ("B", "B-097"), ("B", "B-098"),
        ("B", "B-099"), ("B", "B-100"), ("B", "B-101"), ("B", "B-102"), ("B", "B-103"),
        ("B", "B-104"), ("B", "B-105-1"), ("B", "B-105-2"), ("B", "B-105-3"), ("B", "B-106"),
        ("B", "B-107"), ("B", "B-108"), ("B", "B-109"), ("B", "B-110"), ("B", "B-111"),
        ("B", "B-112"), ("B", "B-113"), ("B", "B-114"), ("B", "B-115"), ("B", "B-116"),
        ("B", "B-117"), ("B", "B-118"), ("B", "B-119"), ("B", "B-120"), ("B", "B-121"),
        ("B", "B-122"), ("B", "B-123"), ("B", "B-124"), ("B", "B-125"), ("B", "B-126"),
        ("B", "B-127"), ("B", "B-128"), ("B", "B-129"), ("B", "B-130"), ("B", "B-131"),
        ("B", "B-132"), ("B", "B-133"), ("B", "B-134"), ("B", "B-135"), ("B", "B-136"),
        ("B", "B-137"), ("B", "B-138"), ("B", "B-139"), ("B", "B-140"), ("B", "B-141"),
        ("B", "B-142"), ("B", "B-143"), ("B", "B-144"), ("B", "B-145"), ("B", "B-146"),
        ("B", "B-147"), ("B", "B-148"), ("B", "B-149"), ("B", "B-150"), ("B", "B-151"),
        ("B", "B-152"), ("B", "B-153"), ("B", "B-154"), ("B", "B-155"), ("B", "B-156"),
        ("B", "B-157"), ("B", "B-158"), ("B", "B-159"), ("B", "B-160"), ("B", "B-161"),
        ("B", "B-162"), ("B", "B-163"), ("B", "B-164"), ("B", "B-165"), ("B", "B-166"),
        ("B", "B-167"), ("B", "B-201"), ("B", "B-202"), ("B", "B-203"), ("B", "B-204"),
        ("B", "B-205"), ("B", "B-206"), ("B", "B-207"), ("B", "B-208"), ("B", "B-209"),
        ("B", "B-210"), ("B", "B-211"), ("B", "B-212"), ("B", "B-213"), ("B", "B-214"),
        ("B", "B-215"), ("B", "B-216"), ("B", "B-217"), ("B", "B-218"), ("B", "B-219"),
        ("B", "B-220"), ("B", "B-221"), ("B", "B-222"), ("B", "B-223"), ("B", "B-224"),
        ("B", "B-225"), ("B", "B-226"), ("B", "B-227"), ("B", "B-228"), ("B", "B-229"),
        ("B", "B-230"), ("B", "B-231"), ("B", "B-232"), ("B", "B-233"), ("B", "B-234"),
        ("B", "B-235"), ("B", "B-236"), ("B", "B-237"), ("B", "B-238"), ("B", "B-239"),
        ("B", "B-240"), ("B", "B-241"), ("B", "B-242"), ("B", "B-243"), ("B", "B-244"),
        ("B", "B-245"), ("B", "B-246"), ("B", "B-247"), ("B", "B-248"), ("B", "B-249"),
        ("B", "B-250"), ("B", "B-251"), ("B", "B-252"), ("B", "B-253"), ("B", "B-254"),
        ("B", "B-255"), ("B", "B-256"), ("B", "B-257"), ("B", "B-258"), ("B", "B-259"),
        ("B", "B-260"), ("B", "B-262"), ("B", "B-263"), ("B", "B-264"), ("B", "B-265"),
        ("B", "B-266"), ("B", "B-267"), ("B", "B-268"), ("B", "B-269"), ("B", "B-270"),
        ("B", "B-271"), ("B", "B-272"), ("B", "B-273"), ("B", "B-274"),
    ]),
]


# ---------------------------------------------------------------------------
# Caches / raw artefact loaders
# ---------------------------------------------------------------------------
_SHA_CACHE: dict[str, str] = {}
_LISTING_CACHE = None
_FLASH_CACHE: bytes | None = None
_GHIDRA_CACHE = None
_SYM_INDEX = None
_PE_CACHE: dict[str, bytes] = {}
_PE_RES_CACHE: dict[str, list] = {}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    key = str(path)
    if key not in _SHA_CACHE:
        h = hashlib.sha256()
        with path.open("rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h.update(chunk)
        _SHA_CACHE[key] = h.hexdigest()
    return _SHA_CACHE[key]


def norm_ws(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def norm_addr(s: str) -> str:
    s = s.strip().lower().replace("0x", "")
    if not s:
        return s
    return s.zfill(8)


def parse_int_any(s: str) -> int:
    s = s.strip()
    try:
        return int(s, 0)
    except ValueError:
        return int(s, 16)


def load_listing():
    global _LISTING_CACHE
    if _LISTING_CACHE is not None:
        return _LISTING_CACHE
    path = REPO / "verified-run" / "evidence" / "listing.tsv"
    rows = []
    by_addr = {}
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.reader(fh, delimiter="\t")
        header = next(reader)
        if header[:4] != ["address", "function", "instruction", "references"]:
            raise SystemExit(f"unexpected listing.tsv header: {header}")
        for line_no, parts in enumerate(reader, 2):
            if not parts or not parts[0]:
                continue
            parts = parts + [""] * (4 - len(parts))
            rec = {
                "line": line_no,
                "addr": norm_addr(parts[0]),
                "fn": parts[1].strip(),
                "instr": parts[2],
                "refs": parts[3],
            }
            rows.append(rec)
            by_addr[rec["addr"]] = rec
    _LISTING_CACHE = (rows, by_addr)
    return _LISTING_CACHE


def flash_bytes() -> bytes:
    global _FLASH_CACHE
    if _FLASH_CACHE is None:
        _FLASH_CACHE = (REPO / "verified-run" / "input" / "flash_64k.bin").read_bytes()
    return _FLASH_CACHE


def load_ghidra():
    global _GHIDRA_CACHE
    if _GHIDRA_CACHE is None:
        path = REPO / "verified-run" / "evidence" / "ghidra_functions.csv"
        lines = path.read_text(errors="replace").splitlines()
        header = [h.strip() for h in lines[0].split(",")]
        by_entry: dict[str, list[str]] = {}
        for line in lines[1:]:
            parts = line.split(",")
            if parts:
                by_entry[norm_addr(parts[0].strip())] = parts
        _GHIDRA_CACHE = (header, by_entry)
    return _GHIDRA_CACHE


def _read_bytes_for_source(source: str) -> tuple[bytes | None, str | None]:
    """Resolve a row source; returns (data, error)."""
    if source.startswith("/"):
        if source not in PINNED_OUT_OF_REPO:
            return None, f"absolute source is not a pinned artifact: {source}"
        p = Path(source)
        if not p.exists():
            return None, f"pinned artifact missing: {source}"
        return p.read_bytes(), None
    if ".." in Path(source).parts:
        return None, f"source escapes repo: {source}"
    p = (REPO / source).resolve()
    try:
        p.relative_to(REPO.resolve())
    except ValueError:
        return None, f"source escapes repo: {source}"
    if not p.exists():
        return None, f"source missing: {source}"
    return p.read_bytes(), None


# ---------------------------------------------------------------------------
# Preflight §2.1
# ---------------------------------------------------------------------------
def preflight() -> list[str]:
    errors: list[str] = []
    for path_str, pin in PINNED_OUT_OF_REPO.items():
        p = Path(path_str)
        if not p.exists() or not p.is_file():
            errors.append(f"pinned artifact missing: {path_str}")
            continue
        try:
            data = p.read_bytes()
        except OSError as exc:
            errors.append(f"pinned artifact unreadable: {path_str}: {exc}")
            continue
        actual_sha = sha256_bytes(data)
        if len(data) != pin["bytes"]:
            errors.append(
                f"pinned artifact {path_str}: size {len(data)} != {pin['bytes']}"
            )
        if actual_sha != pin["sha256"]:
            errors.append(
                f"pinned artifact {path_str}: sha256 {actual_sha} != {pin['sha256']}"
            )
        if pin.get("lines") is not None:
            lines = data.count(b"\n")
            if lines != pin["lines"]:
                errors.append(
                    f"pinned artifact {path_str}: lines {lines} != {pin['lines']}"
                )
    return errors


# ---------------------------------------------------------------------------
# CSV loading
# ---------------------------------------------------------------------------
def _strip_row(row: dict[str, str], fields: list[str]) -> dict[str, str]:
    return {f: (row.get(f) or "").strip() for f in fields}


def load_csv_rows(path: Path, fields: list[str]) -> tuple[list[dict[str, str]] | None, list[str]]:
    errors: list[str] = []
    if not path.exists():
        return None, [f"CSV missing: {path.relative_to(REPO) if path.is_relative_to(REPO) else path}"]
    with path.open(encoding="utf-8", newline="") as fh:
        reader = csv.DictReader(fh)
        if reader.fieldnames != fields:
            return None, [f"{path.name}: unexpected columns {reader.fieldnames!r}"]
        rows = []
        seen: set[str] = set()
        for i, raw in enumerate(reader, 2):
            if any(raw.get(f) is None for f in fields):
                errors.append(f"{path.name}:{i}: missing column(s)")
                continue
            row = _strip_row(raw, fields)
            cid = row["cite_id"]
            if not cid:
                errors.append(f"{path.name}:{i}: empty cite_id")
                continue
            if cid in seen:
                errors.append(f"{path.name}:{i}: duplicate cite_id {cid}")
            seen.add(cid)
            row["_line"] = str(i)
            rows.append(row)
    return rows, errors


def validate_track_rows(rows: list[dict[str, str]], track: str, fname: str) -> list[str]:
    errors: list[str] = []
    prefix = f"{track}-"
    id_re = re.compile(rf"^{track}-[A-Za-z0-9._-]+$")
    for row in rows:
        cid = row["cite_id"]
        if not id_re.match(cid):
            errors.append(f"{fname}: cite_id {cid!r} must match ^{track}-[A-Za-z0-9._-]+$")
        if row["label"] not in LABELS:
            errors.append(f"{fname}: {cid}: invalid label {row['label']!r}")
        kind = row["kind"]
        if kind not in ALLOWED_KINDS[track]:
            errors.append(f"{fname}: {cid}: kind {kind!r} not allowed in partition {track}")
            continue
        src = row["source"]
        if track in ("B", "C"):
            if src.startswith("/"):
                errors.append(f"{fname}: {cid}: partition {track} rejects absolute source {src!r}")
                continue
            if ".." in Path(src).parts:
                errors.append(f"{fname}: {cid}: source escapes repo: {src!r}")
                continue
        else:  # A
            if kind in ("pe", "str") and src != DCP680:
                errors.append(f"{fname}: {cid}: {kind} source must be {DCP680}")
            if kind == "sha" and src.startswith("/") and src not in PINNED_OUT_OF_REPO:
                errors.append(f"{fname}: {cid}: absolute sha source is not pinned: {src}")
        req = REQUIRED_SOURCE.get(kind)
        if req and src != req:
            # bytes on an in-repo extract is allowed for B/C (export/preset
            # captures pinned in repo); other kinds have fixed sources.
            if not (kind == "bytes" and track in ("B", "C")):
                errors.append(f"{fname}: {cid}: kind {kind} requires source {req}, got {src}")
        if kind == "decomp":
            if not (src.startswith("verified-run/evidence/decompiled/") and src.endswith(".c")):
                errors.append(f"{fname}: {cid}: decomp source must be verified-run/evidence/decompiled/<file>.c")
    return errors


# ---------------------------------------------------------------------------
# PE parsing (DCP680) for pe / str rows
# ---------------------------------------------------------------------------
def pe_bytes() -> bytes:
    if DCP680 not in _PE_CACHE:
        _PE_CACHE[DCP680] = Path(DCP680).read_bytes()
    return _PE_CACHE[DCP680]


def pe_sections(data: bytes):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\x00\x00":
        raise ValueError("missing PE signature")
    nsec = struct.unpack_from("<H", data, pe + 6)[0]
    size_opt = struct.unpack_from("<H", data, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", data, opt)[0]
    image_base = struct.unpack_from("<I", data, opt + 28)[0]
    sections = []
    for i in range(nsec):
        o = opt + size_opt + i * 40
        name = data[o:o + 8].rstrip(b"\x00")
        vsize, vaddr, rsize, rptr = struct.unpack_from("<IIII", data, o + 8)
        chars = struct.unpack_from("<I", data, o + 36)[0]
        sections.append({
            "name": name, "vsize": vsize, "vaddr": vaddr,
            "rsize": rsize, "rptr": rptr, "chars": chars,
        })
    return pe, opt, magic, image_base, sections


def rva_to_off(sections, rva: int) -> int:
    for sec in sections:
        lo = sec["vaddr"]
        hi = lo + max(sec["vsize"], sec["rsize"])
        if lo <= rva < hi:
            if rva - lo >= sec["rsize"]:
                raise ValueError(f"RVA {rva:#x} outside raw data of section {sec['name']!r}")
            return sec["rptr"] + (rva - lo)
    raise ValueError(f"RVA {rva:#x} unmapped")


def section_for_rva(sections, rva: int):
    hits = []
    for sec in sections:
        lo = sec["vaddr"]
        hi = lo + max(sec["vsize"], sec["rsize"])
        if lo <= rva < hi:
            hits.append(sec)
    if len(hits) != 1:
        raise ValueError(f"RVA {rva:#x} matches {len(hits)} sections")
    return hits[0]


def pe_disasm_lines():
    if "_lines" in _PE_CACHE and not _PE_CACHE.get("_need_reload"):
        return _PE_CACHE["_lines"]
    wanted = _PE_CACHE.get("_wanted")
    wanted = set(wanted) if wanted is not None else None
    text = Path(DISASM).read_text(errors="replace")
    by_va: dict[int, list[tuple[str, str]]] = {}
    for line in text.splitlines():
        tab = line.find("\t")
        if tab < 0:
            continue
        head = line[:tab].strip()
        if not head.endswith(":") or len(head) > 9:
            continue
        addr_part = head[:-1]
        if not addr_part:
            continue
        try:
            va = int(addr_part, 16)
        except ValueError:
            continue
        if wanted is not None and va not in wanted:
            continue
        rest = line[tab + 1:]
        tab2 = rest.find("\t")
        if tab2 < 0:
            continue
        bytes_col = rest[:tab2].strip().lower().replace(" ", "")
        instr_col = norm_ws(rest[tab2 + 1:])
        by_va.setdefault(va, []).append((bytes_col, instr_col))
    _PE_CACHE["_lines"] = by_va
    _PE_CACHE["_full_loaded"] = wanted is None
    _PE_CACHE["_need_reload"] = False
    return by_va


def prime_pe_wanted(rows: list[dict[str, str]]) -> None:
    if _PE_CACHE.get("_full_loaded"):
        return
    wanted = set()
    for row in rows:
        if row.get("kind") != "pe":
            continue
        m = re.match(
            r"^va 0x([0-9a-fA-F]{4,8}); len \d+(; disasm out/full_disasm\.txt)?$",
            row.get("locator", ""),
        )
        if m and m.group(2):
            wanted.add(int(m.group(1), 16))
    if not wanted:
        return
    prev = _PE_CACHE.get("_wanted")
    if prev is None:
        _PE_CACHE["_wanted"] = wanted
    elif not wanted <= prev:
        _PE_CACHE["_wanted"] = prev | wanted
        _PE_CACHE["_lines"] = {}
        _PE_CACHE["_need_reload"] = True


_STR_ESCAPES = {"\\": "\\", "n": "\n", "r": "\r", "t": "\t"}


def _unescape_expected(s: str) -> str:
    """Contract §4.2 single-pass unescape: \\\\, \\n, \\r, \\t left to right.

    A single regex pass avoids re-interpreting an escaped backslash followed by
    'n'/'r'/'t' as a control character.
    """
    return re.sub(r"\\([\\nrt])", lambda m: _STR_ESCAPES[m.group(1)], s)


def parse_pe_resource_dir(data: bytes):
    """Return {type_id: {name_id: {lcid: (rva, size)}}} for RT_STRING etc."""
    key = "resource_tree"
    if key in _PE_RES_CACHE:
        return _PE_RES_CACHE[key]
    pe, opt, magic, image_base, sections = pe_sections(data)
    if magic != 0x10B:
        raise ValueError("not PE32")
    res_rva, res_size = struct.unpack_from("<II", data, opt + 96 + 2 * 8)
    if res_rva == 0:
        raise ValueError("PE has no resource directory")
    rb = rva_to_off(sections, res_rva)

    def read_entries(dir_off: int, level: int):
        if dir_off + 16 > len(data):
            raise ValueError("resource directory truncated")
        nnamed, nid = struct.unpack_from("<HH", data, dir_off + 12)
        out = []
        for i in range(nnamed + nid):
            eo = dir_off + 16 + i * 8
            name_or_id, off_data = struct.unpack_from("<II", data, eo)
            is_named = bool(name_or_id & 0x80000000)
            is_dir = bool(off_data & 0x80000000)
            out.append((is_named, name_or_id & 0x7FFFFFFF, off_data & 0x7FFFFFFF, is_dir))
        return out

    def walk(dir_off: int, level: int, prefix):
        result = {}
        for is_named, ident, off, is_dir in read_entries(dir_off, level):
            if is_named:
                continue  # string-named resource; not used for RT_STRING ids
            if level < 2:
                if is_dir:
                    sub = rb + off
                    result[ident] = walk(sub, level + 1, prefix + (ident,))
            else:
                if is_dir:
                    continue
                de_off = rb + off
                if de_off + 16 > len(data):
                    continue
                data_rva, size = struct.unpack_from("<II", data, de_off)
                result[ident] = (data_rva, size)
        return result

    root = walk(rb, 0, ())
    _PE_RES_CACHE[key] = root
    return root


def rt_string_blocks(data: bytes):
    """Return {(block_id, lcid): [16 strings]}."""
    key = "rt_string_blocks"
    if key in _PE_RES_CACHE:
        return _PE_RES_CACHE[key]
    pe, opt, magic, image_base, sections = pe_sections(data)
    tree = parse_pe_resource_dir(data)
    type6 = tree.get(6)
    if type6 is None:
        _PE_RES_CACHE[key] = {}
        return {}
    blocks: dict[tuple[int, int], list[str]] = {}
    for block_id, langs in type6.items():
        for lcid, (rva, size) in langs.items():
            off = rva_to_off(sections, rva)
            blob = data[off:off + size]
            strings: list[str] = []
            pos = 0
            for _ in range(16):
                if pos + 2 > len(blob):
                    strings.append("")
                    continue
                ln = struct.unpack_from("<H", blob, pos)[0]
                pos += 2
                raw = blob[pos:pos + ln * 2]
                pos += ln * 2
                if len(raw) < ln * 2:
                    raise ValueError(f"RT_STRING block {block_id} lcid {lcid} truncated")
                strings.append(raw.decode("utf-16le"))
            blocks[(block_id, lcid)] = strings
    _PE_RES_CACHE[key] = blocks
    return blocks


def symbol_index():
    global _SYM_INDEX
    if _SYM_INDEX is not None:
        return _SYM_INDEX
    starts: dict[int, set[str]] = {}
    anns: dict[int, set[str]] = {}
    patterns = ["t5_out_*.txt", "t5_scan_fields.txt", "dcp_*.txt"]
    files: list[str] = []
    for pat in patterns:
        files.extend(sorted(glob.glob(str(REPO / pat))))
    hdr_re = re.compile(r"^=+ FUNCTION (\S+) @ ([0-9a-fA-F]{8})")
    ann_re = re.compile(r"\[([A-Za-z_][A-Za-z0-9_]*)@([0-9a-fA-F]{8})\]")
    for fn in files:
        try:
            lines = Path(fn).read_text(errors="replace").splitlines()
        except OSError:
            continue
        for line in lines:
            m = hdr_re.match(line)
            if m:
                addr = int(m.group(2), 16)
                starts.setdefault(addr, set()).add(m.group(1))
            for m in ann_re.finditer(line):
                addr = int(m.group(2), 16)
                anns.setdefault(addr, set()).add(m.group(1))
                starts.setdefault(addr, set()).add(m.group(1))
    _SYM_INDEX = (starts, anns, bool(files))
    return _SYM_INDEX


# ---------------------------------------------------------------------------
# Row derivation
# ---------------------------------------------------------------------------
def _ref_tokens(note: str) -> list[str]:
    pat = re.compile(
        r"\b([0-9a-fA-F]{8}):(UNCONDITIONAL_CALL|CONDITIONAL_JUMP|UNCONDITIONAL_JUMP|"
        r"COMPUTED_CALL|COMPUTED_JUMP|READ|WRITE|PARAM|DATA)\b",
        re.IGNORECASE,
    )
    return [f"{a.lower()}:{t.lower()}" for a, t in pat.findall(note)]


def _parse_locator_pairs(loc: str):
    kv = {}
    for chunk in loc.split(";"):
        chunk = chunk.strip()
        if not chunk:
            continue
        m = re.match(r"^(\w+)\s+(.*)$", chunk)
        if not m:
            raise ValueError(f"bad locator chunk {chunk!r}")
        kv[m.group(1)] = m.group(2).strip()
    return kv


def derive_pe(row: dict[str, str]) -> list[str]:
    cid = row["cite_id"]
    errs = []
    exp = row["expected"]
    loc = row["locator"]
    m = re.match(
        r"^va 0x([0-9a-fA-F]{4,8}); len (\d+)(; disasm out/full_disasm\.txt)?$",
        loc,
    )
    if not m:
        return [f"{cid}: unparsable pe locator {loc!r}"]
    va = int(m.group(1), 16)
    n = int(m.group(2))
    has_disasm = bool(m.group(3))
    data = pe_bytes()
    try:
        pe, opt, magic, image_base, sections = pe_sections(data)
        if magic != 0x10B or image_base != 0x400000:
            return [f"{cid}: PE header facts unexpected (magic={magic:#x}, image_base={image_base:#x})"]
        rva = va - image_base
        sec = section_for_rva(sections, rva)
        if rva - sec["vaddr"] >= sec["rsize"]:
            return [f"{cid}: VA {va:#x} outside raw data"]
        foff = sec["rptr"] + (rva - sec["vaddr"])
        if foff + n > len(data):
            return [f"{cid}: VA {va:#x} len {n} exceeds file"]
        got = data[foff:foff + n].hex()
    except ValueError as exc:
        return [f"{cid}: {exc}"]

    if has_disasm:
        if " :: " not in exp:
            return [f"{cid}: pe disasm expected must be '<hex> :: <instruction>'"]
        want_hex, want_instr = exp.split(" :: ", 1)
        want_hex = re.sub(r"\s+", "", want_hex).lower()
        want_instr = norm_ws(want_instr)
        if len(want_hex) != 2 * n:
            errs.append(f"{cid}: expected byte run length {len(want_hex)} != {2 * n}")
        if got != want_hex:
            errs.append(f"{cid}: bytes at VA {va:#x} = {got} != {want_hex}")
        try:
            lines = pe_disasm_lines().get(va, [])
        except OSError as exc:
            return [f"{cid}: cannot read disasm: {exc}"]
        if len(lines) != 1:
            errs.append(f"{cid}: disasm has {len(lines)} lines for VA {va:#x}, want 1")
        else:
            dbytes, dinstr = lines[0]
            if dbytes != got:
                errs.append(f"{cid}: disasm bytes {dbytes} != pe bytes {got}")
            if dinstr != want_instr:
                errs.append(f"{cid}: disasm instr {dinstr!r} != expected {want_instr!r}")
        if not (sec["chars"] & 0x20000000):
            errs.append(f"{cid}: code row VA {va:#x} not in executable section")
        enc = row["enclosing_function"]
        if not re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", enc):
            errs.append(f"{cid}: invalid enclosing_function {enc!r}")
            return errs
        starts, anns, any_files = symbol_index()
        if not any_files:
            errs.append(f"{cid}: no ghidra symbol extract files available")
            return errs
        le = [a for a in starts if a <= va]
        if not le:
            errs.append(f"{cid}: no parsed symbol start <= VA {va:#x}")
            return errs
        s = max(le)
        if enc not in starts[s]:
            errs.append(f"{cid}: enclosing {enc!r} not among symbols at {s:#08x}: {sorted(starts[s])}")
        between = [a for a in starts if s < a <= va]
        if between:
            errs.append(f"{cid}: other symbol start(s) between {s:#08x} and VA {va:#x}: {[hex(a) for a in between]}")
        if va in anns:
            if enc not in anns[va]:
                errs.append(f"{cid}: scan annotation at {va:#08x} is {sorted(anns[va])}, not {enc!r}")
    else:
        if " :: " in exp:
            return [f"{cid}: data pe row must not carry instruction text"]
        want_hex = re.sub(r"\s+", "", exp).lower()
        if len(want_hex) != 2 * n:
            errs.append(f"{cid}: expected byte run length {len(want_hex)} != {2 * n}")
        if got != want_hex:
            errs.append(f"{cid}: data bytes at VA {va:#x} = {got} != {want_hex}")
        if sec["chars"] & 0x20000000:
            errs.append(f"{cid}: data row VA {va:#x} lies in executable section")
        if row["enclosing_function"]:
            errs.append(f"{cid}: data pe row must have empty enclosing_function")
    return errs


def derive_str(row: dict[str, str]) -> list[str]:
    cid = row["cite_id"]
    loc = row["locator"]
    exp = row["expected"]
    data = pe_bytes()
    try:
        blocks = rt_string_blocks(data)
    except ValueError as exc:
        return [f"{cid}: resource parse failed: {exc}"]
    mres = re.match(
        r"^resid\s+(\S+);\s*encoding\s+utf-16le(?:\s*;\s*lang\s+(\d+))?$", loc
    )
    msearch = re.match(r"^search\s+(.+);\s*encoding\s+utf-16le$", loc)
    errs = []
    if row["enclosing_function"]:
        errs.append(f"{cid}: str row must have empty enclosing_function")
    if mres:
        raw_id = mres.group(1)
        try:
            sid = parse_int_any(raw_id)
        except ValueError:
            return [f"{cid}: bad resid {raw_id!r}"]
        lang = int(mres.group(2)) if mres.group(2) else None
        block_id = sid // 16 + 1
        index = sid % 16
        candidates = [(b, l) for (b, l) in blocks if b == block_id]
        if not candidates:
            return [f"{cid}: RT_STRING block {block_id} missing"]
        if lang is None:
            if len(candidates) != 1:
                return [f"{cid}: block {block_id} has multiple languages {[l for _, l in candidates]} and no lang specified"]
            chosen = candidates[0]
        else:
            matches = [c for c in candidates if c[1] == lang]
            if not matches:
                return [f"{cid}: block {block_id} has no language {lang} (have {[l for _, l in candidates]})"]
            chosen = matches[0]
        strings = blocks[chosen]
        if index >= len(strings) or not strings[index]:
            return [f"{cid}: empty/missing string index {index} in block {block_id}"]
        got = strings[index]
        want = _unescape_expected(exp)
        if got != want:
            errs.append(f"{cid}: resid {sid} text {got!r} != expected {want!r}")
    elif msearch:
        pattern = msearch.group(1)
        try:
            rx = re.compile(pattern)
        except re.error as exc:
            return [f"{cid}: bad search regex {pattern!r}: {exc}"]
        count = 0
        for key in sorted(blocks, key=lambda k: (k[0], k[1])):
            for s in blocks[key]:
                # Contract §4.2: count every decoded RT_STRING entry where
                # re.search matches, including empty entries.
                if rx.search(s):
                    count += 1
        try:
            want = int(exp.strip())
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if count != want:
            errs.append(f"{cid}: RT_STRING search {pattern!r} matched {count} entries, expected {want}")
    else:
        return [f"{cid}: unparsable str locator {loc!r}"]
    return errs


def derive_kind(row: dict[str, str]) -> list[str]:
    kind = row["kind"].strip()
    src = row["source"].strip()
    loc = row["locator"].strip()
    exp = row["expected"].strip()
    enc = row["enclosing_function"].strip()
    note = row["refs_or_note"]
    cid = row["cite_id"]
    errs: list[str] = []

    if kind == "pe":
        return derive_pe(row)
    if kind == "str":
        return derive_str(row)

    if kind == "sha":
        m = re.match(r"^sha256(;\s*lines)?$", loc)
        if not m:
            return [f"{cid}: unparsable sha locator {loc!r}"]
        if enc:
            errs.append(f"{cid}: sha row must have empty enclosing_function")
        with_lines = bool(m.group(1))
        if src.startswith("/"):
            if src not in PINNED_OUT_OF_REPO:
                return [f"{cid}: absolute sha source is not pinned: {src}"]
            pin = PINNED_OUT_OF_REPO[src]
            data = Path(src).read_bytes() if Path(src).exists() else None
            if data is None:
                return [f"{cid}: pinned source missing: {src}"]
            md = re.match(r"^([0-9a-f]{64})(?:\s+lines=(\d+))?$", exp)
            if not md:
                return [f"{cid}: bad sha expected {exp!r}"]
            want_hash, want_lines = md.group(1), md.group(2)
            if want_hash != pin["sha256"]:
                errs.append(f"{cid}: expected sha {want_hash} != pinned {pin['sha256']}")
            if with_lines:
                if want_lines is None:
                    return [f"{cid}: locator has '; lines' but expected lacks lines=N"]
                if data.count(b"\n") != int(want_lines):
                    errs.append(f"{cid}: line count {data.count(b'\n')} != {want_lines}")
            elif want_lines is not None:
                errs.append(f"{cid}: expected lines=N but locator lacks '; lines'")
        else:
            data, err = _read_bytes_for_source(src)
            if err:
                return [f"{cid}: {err}"]
            md = re.match(r"^([0-9a-f]{64})(?:\s+lines=(\d+))?$", exp)
            if not md:
                return [f"{cid}: bad sha expected {exp!r}"]
            want_hash, want_lines = md.group(1), md.group(2)
            actual = sha256_bytes(data)
            if actual != want_hash:
                errs.append(f"{cid}: sha256 {actual} != {want_hash}")
            if with_lines:
                if want_lines is None:
                    return [f"{cid}: locator has '; lines' but expected lacks lines=N"]
                if data.count(b"\n") != int(want_lines):
                    errs.append(f"{cid}: line count {data.count(b'\n')} != {want_lines}")
            elif want_lines is not None:
                errs.append(f"{cid}: expected lines=N but locator lacks '; lines'")
        return errs

    if kind == "instr":
        m = re.match(r"^line\s+(\d+);\s*addr\s+([0-9a-fA-F]{8})$", loc)
        if not m:
            return [f"{cid}: unparsable instr locator {loc!r}"]
        line_no, addr = int(m.group(1)), norm_addr(m.group(2))
        rows, by_addr = load_listing()
        rec = by_addr.get(addr)
        if rec is None:
            return [f"{cid}: listing has no address {addr}"]
        if rec["line"] != line_no:
            errs.append(f"{cid}: addr {addr} is on line {rec['line']}, not {line_no}")
        listing_fn = rec["fn"].strip().lower()
        want_fn = enc.lower()
        mcol = re.search(r"listing fn col=([0-9a-fA-F]{8}|\(blank\))", note)
        if mcol:
            expect_fn = "" if mcol.group(1) == "(blank)" else mcol.group(1).lower()
            if listing_fn != expect_fn:
                errs.append(f"{cid}: listing fn col is {listing_fn!r}, note says {expect_fn!r}")
        elif listing_fn != want_fn:
            errs.append(f"{cid}: addr {addr} listing fn is {listing_fn!r}, expected {want_fn!r}")
        if norm_ws(rec["instr"]) != norm_ws(exp):
            errs.append(f"{cid}: addr {addr} instr {rec['instr']!r} != {exp!r}")
        refs_cell = rec["refs"].lower()
        for tok in _ref_tokens(note):
            if tok not in refs_cell:
                errs.append(f"{cid}: refs token {tok} not in listing refs cell {rec['refs']!r}")
        return errs

    if kind == "lit":
        m = re.match(r"^offset\s+0x([0-9a-fA-F]+)(?:;\s*addr\s+0x([0-9a-fA-F]+))?$", loc)
        if not m:
            return [f"{cid}: unparsable lit locator {loc!r}"]
        off = int(m.group(1), 16)
        if m.group(2) and int(m.group(2), 16) != FLASH_BASE + off:
            errs.append(f"{cid}: addr 0x{m.group(2)} != base+offset {FLASH_BASE + off:#x}")
        fb = flash_bytes()
        if off + 4 > len(fb):
            return [f"{cid}: lit offset {off:#x} out of range"]
        got = int.from_bytes(fb[off:off + 4], "little")
        if not re.match(r"^0x[0-9a-fA-F]{8}$", exp):
            errs.append(f"{cid}: lit expected {exp!r} must be 0x<8hex>")
            return errs
        want = int(exp, 16)
        if got != want:
            errs.append(f"{cid}: u32 @ {FLASH_BASE + off:#x} = 0x{got:08X}, expected 0x{want:08X}")
        return errs

    if kind == "bytes":
        m = re.match(
            r"^offset\s+0x([0-9a-fA-F]+);\s*len\s+(\d+)(?:;\s*addr\s+0x([0-9a-fA-F]+))?$",
            loc,
        )
        if not m:
            return [f"{cid}: unparsable bytes locator {loc!r}"]
        off = int(m.group(1), 16)
        ln = int(m.group(2))
        if m.group(3):
            if int(m.group(3), 16) != FLASH_BASE + off:
                errs.append(f"{cid}: addr 0x{m.group(3)} != base+offset {FLASH_BASE + off:#x}")
        data, err = _read_bytes_for_source(src)
        if err:
            return [f"{cid}: {err}"]
        if off + ln > len(data):
            return [f"{cid}: bytes range 0x{off:x}+{ln} out of file size {len(data)}"]
        got = data[off:off + ln].hex()
        want = re.sub(r"\s+", "", exp).lower()
        if got != want:
            errs.append(f"{cid}: bytes @ 0x{off:x}+{ln} = {got} != {want}")
        return errs

    if kind == "decomp":
        m = re.match(r"^line\s+(\d+)$", loc)
        if not m:
            return [f"{cid}: unparsable decomp locator {loc!r}"]
        ln = int(m.group(1))
        data, err = _read_bytes_for_source(src)
        if err:
            return [f"{cid}: {err}"]
        try:
            lines = data.decode("utf-8", errors="replace").splitlines()
        except Exception as exc:
            return [f"{cid}: cannot decode {src}: {exc}"]
        if ln < 1 or ln > len(lines):
            return [f"{cid}: line {ln} out of range in {src} (has {len(lines)} lines)"]
        actual = norm_ws(lines[ln - 1])
        want = norm_ws(exp)
        if want not in actual:
            errs.append(f"{cid}: {src}:{ln} {actual!r} lacks {want!r}")
        return errs

    if kind == "xref":
        m = re.match(r"^(?:xref|contains)\s+([0-9a-fA-F]{1,8})$", loc)
        if not m:
            return [f"{cid}: unparsable xref locator {loc!r}"]
        sym = m.group(1).lower()
        rows, _ = load_listing()
        got = sorted(
            r["addr"] for r in rows if sym in r["refs"].lower()
        )
        want = sorted({norm_addr(t) for t in re.split(r"[,\s]+", exp.strip()) if t})
        if got != want:
            errs.append(f"{cid}: xref {sym} got {got} != expected {want}")
        return errs

    if kind == "absent_refs":
        m = re.match(r"^refs\s+regex\s+(.+)$", loc)
        if not m:
            return [f"{cid}: unparsable absent_refs locator {loc!r}"]
        try:
            rx = re.compile(m.group(1).strip(), re.IGNORECASE)
        except re.error as exc:
            return [f"{cid}: bad refs regex: {exc}"]
        rows, _ = load_listing()
        hits = sorted(r["addr"] for r in rows if rx.search(r["refs"]))
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if len(hits) != want:
            errs.append(
                f"{cid}: refs regex {rx.pattern!r} matched {len(hits)} rows (expected {want}): {hits[:10]}"
            )
        return errs

    if kind == "strings_absent":
        m = re.match(r"^bytes\s+regex\s+(.+)$", loc)
        if not m:
            return [f"{cid}: unparsable strings_absent locator {loc!r}"]
        blob = flash_bytes().lower()
        total = 0
        for alt in m.group(1).strip().split("|"):
            token = alt.strip().encode().lower()
            if token:
                total += blob.count(token)
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if total != want:
            errs.append(f"{cid}: flash byte search found {total} matches (expected {want})")
        return errs

    if kind == "ghidra":
        m = re.match(r"^entry\s+([0-9a-fA-F]{8});\s*field\s+(\w+)$", loc)
        if not m:
            return [f"{cid}: unparsable ghidra locator {loc!r}"]
        entry, field = norm_addr(m.group(1)), m.group(2)
        header, by_entry = load_ghidra()
        rec = by_entry.get(entry)
        if rec is None:
            return [f"{cid}: no ghidra row for {entry}"]
        if field not in header:
            return [f"{cid}: ghidra field {field} unknown"]
        actual = rec[header.index(field)].strip()
        want = "" if exp == "EMPTY" else exp
        # Contract §3: exact cell value (EMPTY means the empty cell).
        if actual != want:
            errs.append(f"{cid}: ghidra {entry}.{field} = {actual!r} != {want!r}")
        return errs

    if kind == "ghidra_absent":
        m = re.match(r"^entries\s+(.+)$", loc)
        if not m:
            return [f"{cid}: unparsable ghidra_absent locator {loc!r}"]
        _, by_entry = load_ghidra()
        entries = [norm_addr(t) for t in m.group(1).split()]
        present = [e for e in entries if e in by_entry]
        try:
            want = int(exp)
        except ValueError:
            return [f"{cid}: bad integer expected {exp!r}"]
        if len(present) != want:
            errs.append(f"{cid}: ghidra rows present for {present} (expected {want})")
        return errs

    return [f"{cid}: unknown kind {kind!r}"]


def derive_rows(rows: list[dict[str, str]]) -> list[str]:
    prime_pe_wanted(rows)
    errors: list[str] = []
    for row in rows:
        try:
            errors.extend(derive_kind(row))
        except Exception as exc:  # fail closed on malformed row content
            errors.append(f"{row.get('cite_id', '?')}: malformed row: {exc}")
    return errors


# ---------------------------------------------------------------------------
# Track / synthesis composition
# ---------------------------------------------------------------------------
def load_tracks() -> tuple[list[dict[str, str]] | None, list[dict[str, str]] | None, list[str]]:
    errors: list[str] = []
    a_rows, a_err = load_csv_rows(TRACK_A_CSV, FIELDS)
    errors.extend(a_err)
    b_rows, b_err = load_csv_rows(TRACK_B_CSV, FIELDS)
    errors.extend(b_err)
    if a_rows is not None:
        errors.extend(validate_track_rows(a_rows, "A", TRACK_A_CSV.name))
    if b_rows is not None:
        errors.extend(validate_track_rows(b_rows, "B", TRACK_B_CSV.name))
    return a_rows, b_rows, errors


def flatten_groups(a_rows: list[dict[str, str]], b_rows: list[dict[str, str]]):
    """Validate GROUPS and return composed synthesis rows (A then B)."""
    errors: list[str] = []
    by_track = {
        "A": {r["cite_id"]: r for r in a_rows},
        "B": {r["cite_id"]: r for r in b_rows},
    }
    seen: dict[tuple[str, str], bool] = {}
    flat: list[dict[str, str]] = []
    for _group, members in GROUPS:
        for track, cid in members:
            if track not in by_track:
                errors.append(f"GROUPS references unknown track {track!r}")
                continue
            src = by_track[track].get(cid)
            if src is None:
                errors.append(f"GROUPS references missing {track} cite id {cid!r}")
                continue
            if (track, cid) in seen:
                errors.append(f"GROUPS duplicate member {track}:{cid}")
                continue
            seen[(track, cid)] = True
            row = {f: src[f] for f in FIELDS}
            row["track"] = track
            flat.append(row)
    for track, rows in (("A", a_rows), ("B", b_rows)):
        covered = {cid for t, cid in ((m[0], m[1]) for _, ms in GROUPS for m in ms if m[0] == track)}
        missing = [r["cite_id"] for r in rows if r["cite_id"] not in covered]
        if missing:
            errors.append(f"GROUPS does not cover {track} rows: {missing[:10]}")
    # pinned merge order: A rows in file order, then B rows in file order
    expected_order = [("A", r["cite_id"]) for r in a_rows] + [("B", r["cite_id"]) for r in b_rows]
    got_order = [(row["track"], row["cite_id"]) for row in flat]
    if not errors and got_order != expected_order:
        errors.append("GROUPS flatten order differs from pinned merge order (A rows then B rows)")
    return flat, errors


def compose_synth_bytes(rows: list[dict[str, str]]) -> bytes:
    buf = io.StringIO()
    writer = csv.DictWriter(buf, fieldnames=SYNTH_FIELDS, lineterminator="\n")
    writer.writeheader()
    for row in rows:
        writer.writerow({f: row.get(f, "") for f in SYNTH_FIELDS})
    return buf.getvalue().encode("utf-8")


def load_synth() -> tuple[list[dict[str, str]] | None, list[str]]:
    return load_csv_rows(SYNTH_CSV, SYNTH_FIELDS)


def verify_synth() -> tuple[list[str], int]:
    """Shared row verification for default/--check and --check-doc."""
    errors: list[str] = []
    # preflight first (caller may have done it, harmless to be idempotent)
    errors.extend(preflight())
    if errors:
        return errors, 0
    a_rows, b_rows, load_errs = load_tracks()
    errors.extend(load_errs)
    if a_rows is None or b_rows is None:
        return errors, 0
    composed, gerrs = flatten_groups(a_rows, b_rows)
    errors.extend(gerrs)
    synth_rows, s_errs = load_synth()
    errors.extend(s_errs)
    if synth_rows is None:
        return errors, 0
    # validate synthesis rows: track column, prefixes, partitions
    for row in synth_rows:
        track = row["track"]
        if track not in ("A", "B", "C"):
            errors.append(f"{SYNTH_CSV.name}:{row['_line']}: invalid track {track!r}")
            continue
        errors.extend(validate_track_rows([row], track, SYNTH_CSV.name))
    # structure: first len(composed) rows must equal composed exactly; suffix C rows
    if len(synth_rows) < len(composed):
        errors.append(
            f"synthesis CSV has {len(synth_rows)} rows, fewer than composed A+B rows {len(composed)}"
        )
    else:
        for i, (want, got) in enumerate(zip(composed, synth_rows), start=2):
            for f in SYNTH_FIELDS:
                if want.get(f, "") != got.get(f, ""):
                    errors.append(
                        f"synthesis row {i} column {f} differs from per-track composition: {got.get(f)!r} != {want.get(f)!r}"
                    )
                    break
        for i, got in enumerate(synth_rows[len(composed):], start=len(composed) + 2):
            if got["track"] != "C":
                errors.append(
                    f"synthesis row {i}: trailing rows must have track=C, got {got['track']!r}"
                )
    errors.extend(derive_rows(synth_rows))
    return errors, len(synth_rows)


# ---------------------------------------------------------------------------
# --check-doc guards
# ---------------------------------------------------------------------------
FORBIDDEN_NAME_RE = re.compile(
    r"\b(bluetooth|rca|ats2825|esp32|esp8266|wifi|wi-fi|spdif)\b", re.I
)
NAME_QUALIFIERS = (
    "provisional", "unverified", "unknown", "pending", "hypothesis",
    "hypothetical", "do not assume", "not confirmed", "not statically",
    "name-guard",
)
NAME_ASSERT_RE = re.compile(
    r"\b(r31|r32|r33|r34|r35|bank\s*0?3|g0\[[^\]]*\]|field|source)\b"
    r"\s*(?:is|are|=|means|->|→)\s*"
    r"[^\n]{0,24}?\b(bluetooth|rca|ats2825|esp32|esp8266|wifi|wi-fi|spdif)\b",
    re.I,
)
BANK03_AFFIRM_RE = re.compile(
    r"\bbank\s*0?3\b[^\n]{0,80}?\b(?:is|are|=|equals?)\b[^\n]{0,40}?"
    r"\b(?:time[- ]alignment|ta)\b",
    re.I,
)
BANK03_QUALIFIERS = (
    "not", "never", "unknown", "unverified", "hypothesis", "pending",
    "do not assume", "cannot", "no evidence",
)
CONFIRMED_TA_RE = re.compile(r"\bconfirmed\s+(?:time[- ]alignment|ta)\b", re.I)
CONFIRMED_QUALIFIERS = ("not", "pending", "no runtime", "unverified")


def check_synthesis_doc(synth_rows: list[dict[str, str]]) -> list[str]:
    errors: list[str] = []
    if not ANALYSIS_DOC.exists():
        return [f"report missing: {ANALYSIS_DOC.name}"]
    text = ANALYSIS_DOC.read_text(encoding="utf-8")
    ids = {r["cite_id"] for r in synth_rows}
    for cid in sorted(ids):
        if f"[{cid}]" not in text:
            errors.append(f"report lacks citation [{cid}]")
    for token in sorted(set(re.findall(r"\[([ABC]-[A-Za-z0-9._-]+)\]", text))):
        if token not in ids:
            errors.append(f"report cites unknown id [{token}]")

    # ranked hypotheses
    headers = list(re.finditer(r"^### H(\d+)\b.*$", text, flags=re.M))
    if len(headers) < 3:
        errors.append("report must contain at least three '### H<n>' ranked-hypothesis sections")
    nums = [int(m.group(1)) for m in headers]
    if nums:
        expected = list(range(1, len(nums) + 1))
        if nums != expected:
            errors.append(f"ranked hypotheses numbering not contiguous from H1: {nums}")
    for idx, m in enumerate(headers):
        end = headers[idx + 1].start() if idx + 1 < len(headers) else len(text)
        body = text[m.end():end]
        hid = f"H{m.group(1)}"
        low = body.lower()
        for field in ("rank", "rationale", "falsifier", "confidence"):
            if field not in low:
                errors.append(f"{hid}: section lacks field {field.title()}")
        if not re.search(r"0x[0-9a-fA-F]{4,8}", body):
            errors.append(f"{hid}: section lacks a hex address")
        if not re.search(r"\[[ABC]-[A-Za-z0-9._-]+\]", body):
            errors.append(f"{hid}: section lacks a [cite_id]")
        conf_lines = [ln for ln in body.splitlines() if "confidence" in ln.lower()]
        if not conf_lines or not any(
            any(tok in ln for tok in ("VERIFIED_STATIC", "HYPOTHESIS", "UNKNOWN"))
            for ln in conf_lines
        ):
            errors.append(f"{hid}: Confidence line lacks a confidence token")

    for token in ("VERIFIED_STATIC", "HYPOTHESIS", "UNKNOWN", "PENDING ITEMS",
                  "PXE-DSP", "AV1.08", "PENDING/BLOCKED", "NOT EXECUTED"):
        if token not in text:
            errors.append(f"report lacks required token {token!r}")
    # Contract §6.2: the report must contain a PENDING ITEMS *section*, not
    # merely the words in prose, and the section must be non-empty.
    pending_headers = list(re.finditer(r"(?im)^(#{1,6})\s+PENDING ITEMS\b.*$", text))
    if not pending_headers:
        errors.append("report lacks a PENDING ITEMS section heading")
    else:
        nonempty = False
        for m in pending_headers:
            nxt = re.search(r"(?m)^#{1,6}\s+", text[m.end():])
            body = text[m.end(): m.end() + nxt.start()] if nxt else text[m.end():]
            if any(ln.strip() for ln in body.splitlines()):
                nonempty = True
                break
        if not nonempty:
            errors.append("report PENDING ITEMS section is empty")
    # Contract §6.2: an ERRATA *header* marked append-only (on the header line
    # or inside the ERRATA section itself), not a stray prose mention.
    errata_headers = list(re.finditer(r"(?im)^(#{1,6})\s*.*\bERRATA\b.*$", text))
    if not errata_headers:
        errors.append("report lacks an ERRATA header")
    else:
        append_marked = False
        for m in errata_headers:
            if "append-only" in m.group(0).lower():
                append_marked = True
                break
            level = len(m.group(1))
            section_end = len(text)
            for nxt in re.finditer(r"(?m)^(#{1,6})\s+", text[m.end():]):
                if len(nxt.group(1)) <= level:
                    section_end = m.end() + nxt.start()
                    break
            if "append-only" in text[m.end():section_end].lower():
                append_marked = True
                break
        if not append_marked:
            errors.append("report ERRATA section must be marked append-only")
    low_text = text.lower()
    static_statement = (
        "no hardware" in low_text
        or "strictly static" in low_text
        or "strict static" in low_text
        or "static-only" in low_text
        or "static only" in low_text
    )
    if not static_statement:
        errors.append("report lacks the static/no-hardware constraint statement")
    if "NOT EXECUTED" not in text:
        errors.append("report lacks NOT EXECUTED marker")

    # provisional/source-name guard
    for i, line in enumerate(text.splitlines(), 1):
        low = line.lower()
        if NAME_ASSERT_RE.search(line):
            errors.append(f"report line {i}: unverified source-name assertion: {line.strip()[:120]}")
        if FORBIDDEN_NAME_RE.search(line):
            if not any(q in low for q in NAME_QUALIFIERS):
                errors.append(f"report line {i}: source-name token outside a guarded context: {line.strip()[:120]}")
        if BANK03_AFFIRM_RE.search(line):
            if not any(q in low for q in BANK03_QUALIFIERS):
                errors.append(f"report line {i}: affirmative Bank 03 Time Alignment claim: {line.strip()[:120]}")
        if CONFIRMED_TA_RE.search(line):
            if not any(q in low for q in CONFIRMED_QUALIFIERS):
                errors.append(f"report line {i}: confirmed Time Alignment claim without qualifier: {line.strip()[:120]}")

    if not HARDWARE_PLAN.exists():
        errors.append(f"hardware plan missing: {HARDWARE_PLAN.name}")
    else:
        hw = HARDWARE_PLAN.read_text(encoding="utf-8")
        if "NOT EXECUTED" not in hw:
            errors.append("hardware plan lacks NOT EXECUTED")
        if "PENDING OPERATOR APPROVAL" not in hw:
            errors.append("hardware plan lacks PENDING OPERATOR APPROVAL")
    return errors


# ---------------------------------------------------------------------------
# --audit-tracks
# ---------------------------------------------------------------------------
def parse_audit_spec(spec: str):
    tokens = [t.strip().upper() for t in spec.split(",")]
    if not spec.strip() or any(not t for t in tokens):
        return None
    out: list[str] = []
    for t in tokens:
        if t == "ALL":
            for x in ("A", "B", "C"):
                if x not in out:
                    out.append(x)
        elif t in ("A", "B", "C"):
            if t not in out:
                out.append(t)
        else:
            return None
    return out


def audit_tracks(spec: str) -> int:
    selected = parse_audit_spec(spec)
    if selected is None:
        print(f"usage: --audit-tracks [A,B,C|all] (bad SPEC {spec!r})", file=sys.stderr)
        return 2
    errs = preflight()
    if errs:
        for e in errs:
            print(f"FAIL: {e}")
        return 1
    total = 0
    all_errors: list[str] = []
    synth_rows = None
    synth_errs: list[str] = []
    synth_present = SYNTH_CSV.exists()
    if synth_present or "C" in selected:
        synth_rows, synth_errs = load_synth()
        if synth_present:
            # Fail closed (contract §6.2 + §1.1): a malformed synthesis CSV
            # (bad header, missing column, duplicate cite_id, empty id) breaks
            # the synthesis cross-check for every selected partition, not just C.
            all_errors.extend(synth_errs)
    for track in selected:
        rows = None
        track_errs: list[str] = []
        if track == "A":
            rows, track_errs = load_csv_rows(TRACK_A_CSV, FIELDS)
            fname = TRACK_A_CSV.name
        elif track == "B":
            rows, track_errs = load_csv_rows(TRACK_B_CSV, FIELDS)
            fname = TRACK_B_CSV.name
        else:
            if synth_rows is None:
                if not synth_present:
                    # missing synthesis CSV already reported in synth_errs
                    all_errors.extend(synth_errs or [f"synthesis CSV missing: {SYNTH_CSV.name}"])
                print("TRACK C: FAIL: 0 rows")
                continue
            rows = [r for r in synth_rows if r["track"] == "C"]
            fname = SYNTH_CSV.name
        if rows is None:
            all_errors.extend(track_errs)
            print(f"TRACK {track}: FAIL: 0 rows")
            continue
        all_errors.extend(track_errs)
        all_errors.extend(validate_track_rows(rows, track, fname))
        # synthesis cross-check for A/B when synthesis exists
        if track in ("A", "B") and synth_rows is not None:
            expected_ids = [r["cite_id"] for r in rows]
            got_rows = [r for r in synth_rows if r["track"] == track]
            got_ids = [r["cite_id"] for r in got_rows]
            if got_ids != expected_ids:
                all_errors.append(
                    f"synthesis {track} rows do not match per-track CSV one-to-one/order: "
                    f"{got_ids[:6]} != {expected_ids[:6]}"
                )
            else:
                for g, s in zip(rows, got_rows):
                    for f in FIELDS:
                        if g[f] != s[f]:
                            all_errors.append(
                                f"synthesis {track}:{s['cite_id']} column {f} differs from per-track CSV"
                            )
                            break
        all_errors.extend(derive_rows(rows))
        total += len(rows)
    if all_errors:
        for e in all_errors:
            print(f"FAIL: {e}")
        return 1
    for track in selected:
        if track == "A":
            n = len(load_csv_rows(TRACK_A_CSV, FIELDS)[0] or [])
        elif track == "B":
            n = len(load_csv_rows(TRACK_B_CSV, FIELDS)[0] or [])
        else:
            n = len([r for r in (synth_rows or []) if r["track"] == "C"])
        print(f"TRACK {track}: OK: {n} citations verified")
    print(f"OK: {total} citations verified")
    return 0


# ---------------------------------------------------------------------------
# --emit
# ---------------------------------------------------------------------------
def do_emit() -> int:
    errs = preflight()
    if errs:
        for e in errs:
            print(f"FAIL: {e}")
        return 1
    a_rows, b_rows, load_errs = load_tracks()
    if load_errs:
        for e in load_errs:
            print(f"FAIL: {e}")
        return 1
    composed, gerrs = flatten_groups(a_rows, b_rows)
    if gerrs:
        for e in gerrs:
            print(f"FAIL: {e}")
        return 1
    blob = compose_synth_bytes(composed)
    rel = SYNTH_CSV.relative_to(REPO) if SYNTH_CSV.is_relative_to(REPO) else SYNTH_CSV
    if SYNTH_CSV.exists():
        existing = SYNTH_CSV.read_bytes()
        if existing != blob:
            print(f"FAIL: {rel} already exists with different bytes; not overwriting")
            return 1
    else:
        SYNTH_CSV.write_bytes(blob)
    print(f"wrote {rel} ({len(composed)} rows)")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------
def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="verify the synthesis citation CSV (default)")
    ap.add_argument("--check-doc", action="store_true", help="verify rows and synthesis report guards")
    ap.add_argument("--audit-tracks", nargs="?", const="A,B", default=None,
                    help="audit per-track partitions (SPEC default A,B; accepts A,B,C,all)")
    ap.add_argument("--emit", action="store_true", help="compose the synthesis CSV from per-track CSVs")
    args = ap.parse_args(argv)

    if args.emit:
        return do_emit()
    if args.audit_tracks is not None:
        return audit_tracks(args.audit_tracks)

    errors, n = verify_synth()
    if errors:
        for e in errors:
            print(f"FAIL: {e}")
        return 1
    if args.check_doc:
        doc_errs = check_synthesis_doc(load_synth()[0] or [])
        if doc_errs:
            for e in doc_errs:
                print(f"FAIL: {e}")
            return 1
        print("OK --check-doc")
    print(f"OK: {n} citations verified")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
