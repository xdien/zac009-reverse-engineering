#!/usr/bin/env python3
"""Citation verifier for the ZAC-009 input-source synthesis report.

Owner: task t_c9ea2422 (motion t_05b803df, action item 3/4).
Report:  python-zac009/docs/input-source-analysis.md
Index:   python-zac009/docs/input-source-analysis-citations.csv

The index transfers the load-bearing citations of the two track notes
(`input-source-track-a-citations.csv`, `input-source-track-b-citations.csv`)
into one synthesis namespace and adds the absence/closure rows the synthesis
relies on.  Every row is then re-derived from the raw static artefacts, NOT
from the track CSVs:

  * verified-run/evidence/listing.tsv        (instruction address/function/text/refs)
  * verified-run/input/flash_64k.bin         (literal pools, vectors, byte runs, strings)
  * verified-run/evidence/decompiled/*.c     (Ghidra pseudo-C lines)
  * verified-run/evidence/ghidra_functions.csv (function rows / callers / body size)
  * sha256 of the pinned artefacts           (provenance)

Modes
  --emit             rebuild the synthesis citation CSV from the shared schema
  --check            re-derive every row of the synthesis CSV from raw artefacts
  --check-doc        also check the report: every index id is cited, every
                     cited id exists, ranked hypotheses carry rank/rationale/
                     falsifier/confidence, verification procedure says
                     NOT EXECUTED, and the source-name guard passes
  --sync-register    rewrite Appendix A of the report from the CSV
  --show-map         print the new-id -> track-id map used to author the report
  --audit-tracks     re-run the same re-derivation over all rows of both track
                     CSVs (development check that the readers are honest)

No hardware, no USB/UART/HID traffic, no firmware/EEPROM write, no network.
Exit code 0 iff every assertion holds.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EVID = REPO / "verified-run" / "evidence"
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = EVID / "listing.tsv"
DECOMP = EVID / "decompiled"
GHIDRA = EVID / "ghidra_functions.csv"
DOCS = REPO / "python-zac009" / "docs"
CSV_OUT = DOCS / "input-source-analysis-citations.csv"
DOC = DOCS / "input-source-analysis.md"
TRACK_A = DOCS / "input-source-track-a-citations.csv"
TRACK_B = DOCS / "input-source-track-b-citations.csv"
FLASH_BASE = 0x08000000
REG_BEGIN = "<!-- BEGIN SYNTHESIS CITATION REGISTER -->"
REG_END = "<!-- END SYNTHESIS CITATION REGISTER -->"

COLUMNS = [
    "cite_id", "claim_id", "kind", "source", "locator",
    "enclosing_function", "expected", "refs_or_note", "label",
]

# --------------------------------------------------------------------------
# Synthesis register composition.
# Each entry: (report group -> cite-id prefix, [(track, track_cite_id), ...])
# Order inside a group defines the numeric suffix in the report namespace.
# --------------------------------------------------------------------------
GROUPS: list[tuple[str, list[tuple[str, str]]]] = [
    ("P", [("A", "P-01"), ("A", "P-02"), ("A", "P-03"), ("B", "P-04"), ("B", "P-05")]),

    # ---- G0/G1/G2 address map, factory/restore, USB read/write, persistence --
    ("GLOB", [
        ("A", "L-001"), ("A", "L-007"), ("A", "L-005"), ("A", "L-018"),
        ("A", "L-023"), ("A", "L-033"), ("A", "L-034"), ("A", "L-032"),
        ("A", "R-08"), ("A", "R-09"), ("A", "R-10"), ("A", "R-11"),
        ("A", "R-12"), ("A", "R-13"), ("A", "R-14"), ("A", "R-15"),
        ("A", "R-16"), ("A", "R-17"), ("A", "R-18"), ("A", "R-19"),
        ("A", "R-20"), ("A", "R-21"), ("A", "R-22"), ("A", "R-23"),
        ("A", "R-24"), ("A", "R-25"), ("A", "R-26"), ("A", "R-27"),
        ("A", "R-28"), ("A", "D-R01"), ("A", "R-42"), ("A", "R-43"),
        ("A", "R-44"), ("A", "R-45"), ("A", "D-R04"), ("A", "R-49"),
        ("A", "R-50"), ("A", "D-R05"), ("A", "R-51"), ("A", "D-R06"),
        ("A", "A1G0-05"), ("A", "A1G0-08"), ("A", "A1G0-09"), ("A", "A1G0-11"),
        ("A", "A1G1-01"), ("A", "A1G1-05"), ("A", "A1G1-06"), ("A", "A1G2-01"),
        ("A", "A1G2-06"), ("A", "A1G2-07"), ("A", "A2G0-02"), ("A", "A2G0-03"),
        ("A", "A2G0-04"), ("A", "A2G1-03"), ("A", "A2G2-03"), ("A", "A2G3-01"),
        ("A", "A1G1-07"), ("A", "A1G1-08"),
    ]),

    # ---- 50-byte blob at 0x200019A6 / EEPROM 0x355 --------------------------
    ("BLOB", [
        ("A", "R-37"), ("A", "R-38"), ("A", "R-39"), ("A", "R-40"),
        ("A", "R-41"), ("A", "D-R03"), ("A", "R-29"), ("A", "R-30"),
        ("A", "R-31"), ("A", "R-32"), ("A", "D-R02"), ("A", "M-01"),
        ("A", "L-003"), ("A", "L-012"), ("A", "L-019"), ("A", "L-057"),
        ("A", "A1-13"), ("A", "A1-14"), ("A", "A1-15"), ("A", "D-A1-04"),
        ("A", "B1-01"), ("A", "B1-03"), ("A", "B1-04"), ("A", "B1-05"),
        ("A", "B1-06"), ("A", "B1-14"), ("A", "SG-11"), ("A", "SG-12"),
        ("A", "B1-20"), ("A", "B1-17"), ("A", "B1-18"), ("A", "B1-19"),
        ("A", "B1-21"), ("A", "B1-22"), ("A", "B1-23"), ("A", "B1-24"),
        ("A", "D-A1-05"), ("A", "A2-10"), ("A", "A2-11"), ("A", "A2-12"),
        ("A", "D-A2-02"), ("A", "B2-01"), ("A", "B2-02"), ("A", "B2-03"),
        ("A", "B2-04"), ("A", "B2-05"), ("A", "B2-06"), ("A", "B2-07"),
        ("A", "A1-16"), ("A", "A1-17"), ("A", "A1-18"), ("A", "A1-19"),
        ("A", "A1-20"),
    ]),

    # ---- USB HID A1/A2 dispatch --------------------------------------------
    ("DISP", [
        ("A", "C-004"), ("A", "U-01"), ("A", "U-02"), ("A", "U-03"),
        ("A", "U-04"), ("A", "U-06"), ("A", "U-05"), ("A", "A1-01"),
        ("A", "A1-02"), ("A", "A1-03"), ("A", "A1-04"), ("A", "A1-05"),
        ("A", "A1-06"), ("A", "A1-07"), ("A", "A1-08"), ("A", "A1-09"),
        ("A", "A1-10"), ("A", "A1-11"), ("A", "A1-12"), ("A", "D-A1-01"),
        ("A", "D-A1-02"), ("A", "D-A1-03"), ("A", "A2-01"), ("A", "A2-02"),
        ("A", "D-A2-01"), ("A", "A2-03"), ("A", "A2-04"), ("A", "A2-05"),
        ("A", "A2-06"), ("A", "A2-07"), ("A", "A2-08"), ("A", "A2-09"),
        ("A", "A2-13"), ("A", "A2-14"),
    ]),

    # ---- USART2 outgoing group-9 serializer + USART2 IRQ -------------------
    ("SER", [
        ("A", "S-01"), ("A", "S-02"), ("A", "S-03"), ("A", "L-021"),
        ("A", "S-04"), ("A", "S-05"), ("A", "S-06"), ("A", "S-07"),
        ("A", "S-08"), ("A", "S-09"), ("A", "S-10"), ("A", "S-11"),
        ("A", "S-12"), ("A", "S-13"), ("A", "S-14"), ("A", "S-15"),
        ("A", "D-S-01"), ("A", "D-S-02"), ("A", "D-S-03"), ("A", "D-S-04"),
        ("A", "D-S-05"), ("A", "SG-01"), ("A", "SG-02"), ("A", "SG-03"),
        ("A", "A1G0-17"), ("A", "SG-04"), ("A", "SG-05"), ("A", "SG-06"),
        ("A", "A1G1-03"), ("A", "SG-07"), ("A", "SG-08"), ("A", "SG-09"),
        ("A", "A1G2-03"), ("A", "L-025"), ("A", "U2-01"), ("A", "U2-02"),
        ("A", "U2-03"), ("A", "L-028"), ("A", "U2-04"), ("A", "U2-05"),
        ("A", "U2-06"), ("A", "U2-07"), ("A", "U2-08"), ("A", "U2-09"),
        ("A", "U2-10"), ("A", "U2-11"), ("A", "U2-12"), ("A", "U2-13"),
        ("A", "U2-14"), ("A", "U2-15"), ("A", "D-U2-01"), ("A", "D-U2-02"),
        ("A", "D-U2-03"),
    ]),

    # ---- USART1 IRQ handler, frame collector, panel parser -----------------
    ("U1", [
        ("A", "V-01"), ("A", "V-02"), ("A", "V-03"), ("A", "V-04"),
        ("A", "V-05"), ("A", "L-027"), ("A", "I-01"), ("A", "D-I-05"),
        ("A", "I-02"), ("A", "I-03"), ("A", "D-I-01"), ("A", "D-I-04"),
        ("A", "I-04"), ("A", "I-05"), ("A", "I-06"), ("A", "D-I-03"),
        ("A", "I-07"), ("A", "I-08"), ("A", "I-09"), ("A", "D-I-02"),
        ("A", "K-01"), ("A", "K-02"), ("A", "K-03"), ("A", "K-04"),
        ("A", "K-05"), ("A", "K-06"), ("A", "K-07"), ("A", "K-08"),
        ("A", "K-09"), ("A", "K-10"), ("A", "K-11"), ("A", "K-12"),
        ("A", "K-13"), ("A", "K-14"), ("A", "D-K-01"), ("A", "D-K-02"),
        ("A", "D-K-03"), ("A", "L-056"), ("A", "L-055"), ("A", "L-047"),
        ("A", "C-005"), ("A", "PP-01"), ("A", "PP-02"), ("A", "PP-03"),
        ("A", "PP-04"), ("A", "PP-05"), ("A", "PP-06"), ("A", "PP-07"),
        ("A", "PP-08"), ("A", "PP-09"), ("A", "PP-10"), ("A", "PP-11"),
        ("A", "PP-12"), ("A", "PP-13"), ("A", "PM2-01"), ("A", "PM2-02"),
        ("A", "PM2-03"), ("A", "PM2-04"), ("A", "PM9-01"), ("A", "PM9-02"),
        ("A", "PM9-03"), ("A", "PM9-04"), ("A", "PM9-05"), ("A", "PM9-06"),
        ("A", "PMA-01"), ("A", "PMA-02"), ("A", "PMA-03"), ("A", "PMA-04"),
        ("A", "PMA-05"), ("A", "PMA-06"), ("A", "PM23-01"), ("A", "PM23R-01"),
        ("A", "PM3-01"), ("A", "PM3-04"), ("A", "PM7-01"), ("A", "PM7-04"),
        ("A", "PM7-07"), ("A", "PM8-02"), ("A", "PM8-03"), ("A", "PM8-04"),
    ]),

    # ---- USART3 slice (init / RX / TX / corrected callers / dispatch) -------
    ("U3", [
        ("B", "I-01"), ("B", "I-02"), ("B", "L-02"), ("B", "L-03"),
        ("B", "L-04"), ("B", "L-05"), ("B", "L-06"), ("B", "I-15"),
        ("B", "I-16"), ("B", "I-17"), ("B", "I-18"), ("B", "I-19"),
        ("B", "I-20"), ("B", "I-13"), ("B", "D-07"), ("B", "D-08"),
        ("B", "D-09"), ("B", "D-10"), ("B", "D-06"), ("B", "L-08"),
        ("B", "I-95"), ("B", "I-96"), ("B", "I-21"), ("B", "I-22"),
        ("B", "I-23"), ("B", "I-24"), ("B", "I-25"), ("B", "I-26"),
        ("B", "I-27"), ("B", "I-28"), ("B", "I-29"), ("B", "I-30"),
        ("B", "I-31"), ("B", "I-32"), ("B", "I-33"), ("B", "V-03"),
        ("B", "I-40"), ("B", "I-41"), ("B", "L-07"), ("B", "I-42"),
        ("B", "I-43"), ("B", "I-44"), ("B", "I-45"), ("B", "I-46"),
        ("B", "I-47"), ("B", "I-48"), ("B", "D-17"), ("B", "D-18"),
        ("B", "D-19"), ("B", "I-56"), ("B", "I-57"), ("B", "L-01"),
        ("B", "D-11"), ("B", "I-58"), ("B", "I-59"), ("B", "D-12"),
        ("B", "I-65"), ("B", "I-66"), ("B", "D-15"), ("B", "I-60"),
        ("B", "I-61"), ("B", "I-62"), ("B", "D-13"), ("B", "I-68"),
        ("B", "I-69"), ("B", "D-16"), ("B", "I-63"), ("B", "D-14"),
        ("B", "I-64"), ("B", "I-70"), ("B", "I-71"), ("B", "I-72"),
        ("B", "I-73"), ("B", "I-74"), ("B", "I-75"), ("B", "I-76"),
        ("B", "I-77"), ("B", "I-78"), ("B", "I-79"), ("B", "I-80"),
        ("B", "D-33"), ("B", "D-34"), ("B", "D-30"), ("B", "D-31"),
        ("B", "D-32"), ("B", "I-210"), ("B", "I-212"), ("B", "I-213"),
        ("B", "I-81"), ("B", "I-88B"), ("B", "I-88C"), ("B", "I-88D"),
        ("B", "I-88E"), ("B", "I-88F"), ("B", "I-85"), ("B", "I-87"),
        ("B", "I-82"), ("B", "I-83"), ("B", "I-86"), ("B", "I-88"),
        ("B", "I-89"), ("B", "I-90"), ("B", "I-91"), ("B", "I-92"),
        ("B", "I-93"), ("B", "I-94"), ("B", "L-09"), ("B", "L-11"),
        ("B", "L-12"), ("B", "D-35"), ("B", "D-36"), ("B", "D-37"),
        ("B", "D-38"), ("B", "L-18"), ("B", "L-19"),
    ]),

    # ---- collector channel map, lock, reachability ------------------------
    ("COL", [
        ("B", "I-50"), ("B", "I-51"), ("B", "I-52"), ("B", "I-54"),
        ("B", "I-53"), ("B", "I-55"), ("B", "D-21"), ("B", "D-22"),
        ("B", "D-29"), ("B", "D-28"), ("B", "D-27"), ("B", "D-20"),
        ("B", "L-13"), ("B", "L-14"), ("B", "L-15"), ("B", "L-17"),
        ("B", "X-01"), ("B", "I-200"), ("B", "I-201"), ("B", "I-202"),
        ("B", "I-203"), ("B", "D-52"), ("B", "D-53"),
    ]),

    # ---- mode apply / PB9 / PB8 override / local key -----------------------
    ("MODE", [
        ("A", "MA-01"), ("A", "MA-02"), ("A", "MA-03"), ("A", "SG-16"),
        ("A", "SG-17"), ("A", "SG-18"), ("A", "MA-04"), ("A", "MA-05"),
        ("B", "I-181"), ("B", "I-180"), ("A", "MA-06"), ("A", "MA-07"),
        ("A", "MA-08"), ("B", "I-186"), ("B", "I-187"), ("A", "D-MA-01"),
        ("A", "D-MA-02"), ("A", "D-MA-03"), ("A", "MA-09"), ("A", "SG-19"),
        ("A", "SG-20"), ("A", "SG-21"), ("A", "MA-10"), ("A", "MA-11"),
        ("A", "SG-22"), ("A", "SG-23"), ("A", "SG-24"), ("A", "MA-12"),
        ("A", "MA-13"), ("A", "MA-14"), ("A", "L-008"), ("A", "L-009"),
        ("A", "L-010"), ("A", "L-011"), ("A", "L-034"), ("A", "A1G0-12"),
        ("A", "A1G0-13"), ("A", "A1G0-14"), ("A", "A1G0-15"), ("A", "A1G0-16"),
        ("A", "A1G0-01"), ("A", "A1G0-02"), ("A", "A1G0-03"), ("A", "A1G0-04"),
        ("A", "A1G0-18"), ("A", "PB8-01"), ("A", "PB8-02"), ("A", "PB8-03"),
        ("A", "PB8-04"), ("A", "PB8-05"), ("A", "PB8-06"), ("A", "PB8-07"),
        ("A", "PB8-08"), ("A", "PB8-09"), ("A", "PB8-10"), ("A", "L-050"),
        ("A", "C-006"), ("B", "I-135"), ("B", "I-136"), ("B", "L-21"),
        ("B", "I-137"), ("B", "I-139"), ("A", "LK-00"), ("A", "LK-01"),
        ("A", "LK-02"), ("A", "LK-03"), ("A", "LK-04"), ("A", "LK-05"),
        ("A", "LK-06"), ("A", "LK-07"), ("B", "D-55"), ("B", "D-56"),
        ("A", "L-054"), ("B", "I-144"),
    ]),

    # ---- GPIO / EXTI / PC13 / I2C bit-bang / local key scan / preset path --
    ("GPIO", [
        ("B", "I-130"), ("B", "I-131"), ("B", "I-132"), ("B", "I-133"),
        ("B", "I-134"), ("B", "D-54"), ("B", "L-22"), ("B", "I-148"),
        ("B", "L-23"), ("B", "I-149"), ("B", "D-59"), ("B", "I-150"),
        ("B", "I-151"), ("B", "I-152"), ("B", "I-153"), ("B", "I-155"),
        ("B", "I-156"), ("B", "I-171"), ("B", "V-08"), ("B", "I-174"),
        ("B", "I-175"), ("B", "I-176"), ("B", "I-177"), ("B", "I-178"),
        ("B", "I-179"), ("B", "D-61"), ("B", "D-62"), ("B", "I-160"),
        ("B", "I-161"), ("B", "I-162"), ("B", "I-163"), ("B", "I-164"),
        ("B", "I-165"), ("B", "I-166"), ("B", "I-167"), ("B", "I-169"),
        ("B", "I-170"), ("B", "I-172"), ("B", "I-173"), ("B", "I-190"),
        ("B", "I-191"), ("B", "I-192"), ("B", "I-193"), ("B", "D-63"),
        ("B", "D-64"), ("B", "I-195"), ("B", "I-196"), ("B", "I-194"),
        ("B", "L-25"), ("B", "D-65"), ("B", "I-145"), ("B", "L-28"),
        ("B", "I-147"), ("B", "D-60"), ("B", "I-158"), ("B", "V-04"),
        ("B", "V-05"), ("B", "V-06"), ("B", "V-07"), ("B", "V-10"),
    ]),

    # ---- AT-command helper on USART1 (statically dead handshake) -----------
    ("AT", [
        ("B", "I-110"), ("B", "I-111"), ("B", "L-26"), ("B", "S-13"),
        ("B", "I-112"), ("B", "I-113"), ("B", "I-114"), ("B", "I-120"),
        ("B", "I-121"), ("B", "D-44"), ("B", "D-45"), ("B", "D-46"),
        ("B", "D-47"), ("B", "D-48"), ("B", "D-49"), ("B", "D-50"),
        ("B", "D-51"), ("B", "S-01"), ("B", "S-03"), ("B", "S-04"),
        ("B", "S-05"), ("B", "S-06"), ("B", "S-07"), ("B", "S-08"),
        ("B", "S-11"), ("B", "S-12"), ("B", "I-115"), ("B", "I-119"),
        ("B", "L-10"), ("B", "D-40"), ("B", "I-116"), ("B", "D-39"),
        ("B", "I-117"), ("B", "D-43"), ("B", "L-16"), ("B", "I-118"),
        ("B", "D-41"), ("B", "D-42"), ("B", "I-122"), ("B", "I-123"),
    ]),

    # ---- closures and absence proofs ---------------------------------------
    ("CLOSE", [
        ("A", "X-01"), ("A", "X-02"), ("A", "X-03"), ("A", "X-04"),
        ("A", "X-05"), ("A", "X-06"), ("B", "X-01"), ("B", "X-02"),
        ("B", "X-03"), ("B", "X-04"), ("B", "X-05"), ("B", "X-06"),
        ("B", "X-07"), ("B", "X-08"),
    ]),
]

# Extra rows authored for the synthesis (absence / boundary proofs that the
# track notes only stated in prose).
EXTRA_ROWS: list[dict[str, str]] = [
    {
        "claim_id": "CLOSE", "kind": "absent_refs",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "refs regex 400054|400058",
        "enclosing_function": "", "expected": "0",
        "refs_or_note": "no listing row references an I2C controller base (I2C1 0x40005400 / I2C2 0x40005800); the only bus code is the PB6/PB7 GPIO bit-bang",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "strings_absent",
        "source": "verified-run/input/flash_64k.bin",
        "locator": "bytes regex bluetooth|rca|ats2825|esp|aux|spdif|usb|bt",
        "enclosing_function": "", "expected": "0",
        "refs_or_note": "case-insensitive raw byte search of the whole 64 KiB image: no source-name string exists in the firmware, so no name table can be cited",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "ghidra_absent",
        "source": "verified-run/evidence/ghidra_functions.csv",
        "locator": "entries 08005750 080057f0 08006168",
        "enclosing_function": "", "expected": "0",
        "refs_or_note": "the three entries used by the USART3 TX chain / delay tail have no row in ghidra_functions.csv",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "ghidra",
        "source": "verified-run/evidence/ghidra_functions.csv",
        "locator": "entry 0800569c; field body_bytes",
        "enclosing_function": "", "expected": "152",
        "refs_or_note": "Ghidra boundary table gives 0800569c a 152-byte body and calls interior 080056e0; that is why decompiled/0800569c.c merges 08005750/080057f0",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "ghidra",
        "source": "verified-run/evidence/ghidra_functions.csv",
        "locator": "entry 080058c4; field callers",
        "enclosing_function": "", "expected": "08005836 08005892",
        "refs_or_note": "080058c4 callers are the bl sites inside the unlisted 080057f0 block",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "ghidra",
        "source": "verified-run/evidence/ghidra_functions.csv",
        "locator": "entry 08006198; field callers",
        "enclosing_function": "", "expected": "EMPTY",
        "refs_or_note": "tag-0 USB feeder 08006198 has no caller row in ghidra_functions.csv (statically unreachable)",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "absent_refs",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "refs regex 08006198",
        "enclosing_function": "", "expected": "0",
        "refs_or_note": "no listing row has 08006198 in its references cell: no bl/b/b.w target and no flash pointer into the tag-0 USB feeder",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "xref",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "xref 08005750",
        "enclosing_function": "", "expected": "080098cc",
        "refs_or_note": "the tag-6 USART3 chunk sender 08005750 is referenced from exactly one listing row: the tag-6 tail branch",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "xref",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "xref 080057f0",
        "enclosing_function": "", "expected": "080098bc",
        "refs_or_note": "the 080057f0 block is referenced from exactly one listing row: the unreachable tag-3/4/5 tail branch",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "xref",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "xref 08006168",
        "enclosing_function": "", "expected": "08009a42,08009aae",
        "refs_or_note": "the delay tail 08006168 (no decompiled file) is referenced only from two delay call sites (one of them the USART3 TX primitive)",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "xref",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "xref 08007d78",
        "enclosing_function": "", "expected": "080061b6,08009c24,08009cf8",
        "refs_or_note": "the shared frame collector FUN_08007d78 has exactly three call sites in the listing: tag 0 (USB feeder), tag 2 (USART1), tag 6 (USART3)",
        "label": "VERIFIED_STATIC",
    },
    {
        "claim_id": "CLOSE", "kind": "xref",
        "source": "verified-run/evidence/listing.tsv",
        "locator": "xref 0800a0c0",
        "enclosing_function": "",
        "expected": "080071c0,08008f2c,0800a616,0800b260,0800b652,0800b6c6,0800c35c,0800c376",
        "refs_or_note": "all 8 call sites of the mode-apply FUN_0800a0c0: startup 08008f2c, A1/09/02 0800a616, panel sub 02/09/0A 0800b260/0800b652/0800b6c6, local key 080071c0, PB8 override 0800c35c/0800c376",
        "label": "VERIFIED_STATIC",
    },
]

# --------------------------------------------------------------------------
# Raw artefact readers
# --------------------------------------------------------------------------


def _load_listing() -> tuple[list[str], dict[str, tuple[int, list[str]]]]:
    lines = LISTING.read_text(errors="replace").splitlines()
    by_addr: dict[str, tuple[int, list[str]]] = {}
    for idx, raw in enumerate(lines[1:], start=2):
        parts = raw.split("\t")
        if len(parts) < 4:
            parts = parts + [""] * (4 - len(parts))
        by_addr[parts[0].strip().lower()] = (idx, parts)
    return lines, by_addr


LISTING_LINES, LISTING_BY_ADDR = _load_listing()
FLASH_BYTES = FLASH.read_bytes()
GHIDRA_LINES = GHIDRA.read_text(errors="replace").splitlines()
GHIDRA_BY_ENTRY: dict[str, list[str]] = {}
for _l in GHIDRA_LINES[1:]:
    _p = _l.split(",")
    if _p:
        GHIDRA_BY_ENTRY[_p[0].strip().lower()] = _p
_GH_HEADER = [h.strip() for h in GHIDRA_LINES[0].split(",")]
_DECOMP_CACHE: dict[str, list[str]] = {}


def decomp_lines(rel: str) -> list[str]:
    if rel not in _DECOMP_CACHE:
        p = REPO / rel
        _DECOMP_CACHE[rel] = p.read_text(errors="replace").splitlines()
    return _DECOMP_CACHE[rel]


def _hexint(s: str) -> int:
    return int(s.strip().lower().replace("0x", ""), 16)


def _norm_ws(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def _norm_addr(s: str) -> str:
    s = s.strip().lower().replace("0x", "")
    return s.lstrip("0").zfill(8) if s else s


def _parse_offset(locator: str) -> int | None:
    m = re.search(r"offset\s+0x([0-9a-fA-F]+)", locator)
    return int(m.group(1), 16) if m else None


def _parse_len(locator: str) -> int | None:
    m = re.search(r"len\s+(\d+)", locator)
    return int(m.group(1)) if m else None


def _ref_tokens(note: str) -> list[str]:
    pat = re.compile(
        r"\b([0-9a-fA-F]{8}):(UNCONDITIONAL_CALL|CONDITIONAL_JUMP|UNCONDITIONAL_JUMP|"
        r"COMPUTED_CALL|COMPUTED_JUMP|READ|WRITE|PARAM|DATA)\b"
    )
    return [f"{a.lower()}:{t.lower()}" for a, t in pat.findall(note)]


# --------------------------------------------------------------------------
# Re-derivation: one function per row kind. Returns list of problem strings.
# --------------------------------------------------------------------------


def derive_row(row: dict[str, str]) -> list[str]:
    kind = row["kind"].strip()
    errs: list[str] = []
    loc = row["locator"]
    exp = row["expected"]

    if kind == "sha":
        p = REPO / row["source"].strip()
        if not p.exists():
            return [f"{row['cite_id']}: missing artefact {p}"]
        h = hashlib.sha256(p.read_bytes()).hexdigest()
        if h != exp.strip().lower():
            errs.append(f"{row['cite_id']}: sha256 {h} != {exp.strip()}")

    elif kind == "instr":
        m = re.search(r"line\s+(\d+);\s*addr\s+([0-9a-fA-F]+)", loc)
        if not m:
            return [f"{row['cite_id']}: unparsable instr locator {loc!r}"]
        line_no, addr = int(m.group(1)), _norm_addr(m.group(2))
        rec = LISTING_BY_ADDR.get(addr)
        if rec is None:
            return [f"{row['cite_id']}: listing has no address {addr}"]
        real_line, parts = rec
        if real_line != line_no:
            errs.append(f"{row['cite_id']}: addr {addr} is on line {real_line}, not {line_no}")
        listing_fn = parts[1].strip().lower()
        want_fn = row["enclosing_function"].strip().lower()
        note = row["refs_or_note"]
        mcol = re.search(r"listing fn col=([0-9a-fA-F]{8}|\(blank\))", note)
        if mcol:
            expect_listing_fn = "" if mcol.group(1) == "(blank)" else mcol.group(1).lower()
            if listing_fn != expect_listing_fn:
                errs.append(
                    f"{row['cite_id']}: listing fn col is {listing_fn!r}, note says {expect_listing_fn!r}"
                )
        elif listing_fn != want_fn:
            errs.append(
                f"{row['cite_id']}: addr {addr} listing fn is {listing_fn!r}, expected {want_fn!r}"
            )
        if _norm_ws(parts[2]) != _norm_ws(exp):
            errs.append(
                f"{row['cite_id']}: addr {addr} instr {parts[2]!r} != {exp!r}"
            )
        refs_cell = parts[3].lower()
        for tok in _ref_tokens(note):
            if tok not in refs_cell:
                errs.append(f"{row['cite_id']}: refs token {tok} not in listing refs cell {parts[3]!r}")

    elif kind == "lit":
        off = _parse_offset(loc)
        if off is None or off + 4 > len(FLASH_BYTES):
            return [f"{row['cite_id']}: unparsable lit offset {loc!r}"]
        maddr = re.search(r"addr\s+0x?([0-9a-fA-F]+)", loc)
        if maddr and _hexint(maddr.group(1)) != FLASH_BASE + off:
            errs.append(f"{row['cite_id']}: addr {maddr.group(1)} != base+offset {FLASH_BASE + off:#x}")
        val = int.from_bytes(FLASH_BYTES[off:off + 4], "little")
        mhex = re.findall(r"0x[0-9a-fA-F]+", exp)
        if not mhex:
            return [f"{row['cite_id']}: lit expected has no hex value {exp!r}"]
        want = int(mhex[-1], 16)
        if val != want:
            errs.append(f"{row['cite_id']}: u32@0x{off:x} = {val:#x} != {want:#x}")

    elif kind == "bytes":
        off, ln = _parse_offset(loc), _parse_len(loc)
        if off is None or ln is None:
            return [f"{row['cite_id']}: unparsable bytes locator {loc!r}"]
        got = FLASH_BYTES[off:off + ln].hex()
        if exp.strip().lower() != got:
            errs.append(f"{row['cite_id']}: bytes@0x{off:x}+{ln} = {got} != {exp.strip().lower()}")

    elif kind == "decomp":
        m = re.search(r"line\s+(\d+)", loc)
        if not m:
            return [f"{row['cite_id']}: unparsable decomp locator {loc!r}"]
        ln = int(m.group(1))
        try:
            lines = decomp_lines(row["source"].strip())
        except OSError as exc:
            return [f"{row['cite_id']}: cannot read {row['source']}: {exc}"]
        if ln < 1 or ln > len(lines):
            return [f"{row['cite_id']}: line {ln} out of range in {row['source']}"]
        actual = _norm_ws(lines[ln - 1])
        want = _norm_ws(exp)
        if want not in actual:
            errs.append(f"{row['cite_id']}: {row['source']}:{ln} {actual!r} lacks {want!r}")

    elif kind == "xref":
        msym = re.search(r"(?:xref|contains)\s+([0-9a-fA-F]{6,8})", loc)
        if not msym:
            return [f"{row['cite_id']}: unparsable xref locator {loc!r}"]
        sym = msym.group(1).lower()
        got = sorted(
            parts[0].lower()
            for _, parts in LISTING_BY_ADDR.values()
            if sym in parts[3].lower()
        )
        want = sorted({_norm_addr(t) for t in re.split(r"[,\s]+", exp.strip()) if t})
        if got != want:
            errs.append(f"{row['cite_id']}: xref {sym} got {got} != expected {want}")

    elif kind == "absent_refs":
        mrx = re.search(r"refs regex\s+(.+)$", loc)
        if not mrx:
            return [f"{row['cite_id']}: unparsable absent_refs locator {loc!r}"]
        rx = re.compile(mrx.group(1).strip(), re.IGNORECASE)
        hits = sorted(parts[0].lower() for _, parts in LISTING_BY_ADDR.values() if rx.search(parts[3]))
        if len(hits) != int(exp):
            errs.append(f"{row['cite_id']}: refs regex {rx.pattern!r} matched {len(hits)} rows {hits[:8]}")

    elif kind == "strings_absent":
        mrx = re.search(r"bytes regex\s+(.+)$", loc)
        if not mrx:
            return [f"{row['cite_id']}: unparsable strings_absent locator {loc!r}"]
        blob = FLASH_BYTES.lower()
        total = 0
        for alt in mrx.group(1).strip().split("|"):
            token = alt.strip().encode().lower()
            if token:
                total += blob.count(token)
        if total != int(exp):
            errs.append(f"{row['cite_id']}: flash byte search found {total} matches (expected {exp})")

    elif kind == "ghidra_absent":
        m = re.search(r"entries\s+(.+)$", loc)
        if not m:
            return [f"{row['cite_id']}: unparsable ghidra_absent locator {loc!r}"]
        entries = [_norm_addr(t) for t in m.group(1).split()]
        present = [e for e in entries if e in GHIDRA_BY_ENTRY]
        if len(present) != int(exp):
            errs.append(f"{row['cite_id']}: ghidra rows present for {present}")

    elif kind == "ghidra":
        m = re.search(r"entry\s+([0-9a-fA-F]{8});\s*field\s+(\w+)", loc)
        if not m:
            return [f"{row['cite_id']}: unparsable ghidra locator {loc!r}"]
        entry, field = _norm_addr(m.group(1)), m.group(2)
        rec_parts = GHIDRA_BY_ENTRY.get(entry)
        if rec_parts is None:
            return [f"{row['cite_id']}: no ghidra row for {entry}"]
        if field not in _GH_HEADER:
            return [f"{row['cite_id']}: ghidra field {field} unknown"]
        actual = rec_parts[_GH_HEADER.index(field)].strip()
        want = "" if exp.strip() == "EMPTY" else exp.strip()
        if actual.lower() != want.lower():
            errs.append(f"{row['cite_id']}: ghidra {entry}.{field} = {actual!r} != {want!r}")

    else:
        errs.append(f"{row['cite_id']}: unknown kind {kind!r}")
    return errs


# --------------------------------------------------------------------------
# Register construction / loading
# --------------------------------------------------------------------------


def load_track(path: Path) -> dict[str, dict[str, str]]:
    out: dict[str, dict[str, str]] = {}
    with path.open(newline="") as fh:
        for r in csv.DictReader(fh):
            out[r["cite_id"].strip()] = {k: (v or "").strip() for k, v in r.items()}
    return out


def build_register() -> list[dict[str, str]]:
    ta, tb = load_track(TRACK_A), load_track(TRACK_B)
    rows: list[dict[str, str]] = []
    for group, members in GROUPS:
        for i, (track, src_id) in enumerate(members, start=1):
            src = ta if track == "A" else tb
            if src_id not in src:
                raise KeyError(f"track {track} has no cite id {src_id}")
            row = dict(src[src_id])
            row["cite_id"] = f"{group}-{i:02d}"
            row["claim_id"] = group
            row["label"] = "VERIFIED_STATIC"
            rows.append(row)
    close_count = sum(1 for r in rows if r["claim_id"] == "CLOSE")
    for j, extra in enumerate(EXTRA_ROWS, start=close_count + 1):
        row = {c: extra.get(c, "") for c in COLUMNS}
        row["cite_id"] = f"CLOSE-{j:02d}"
        rows.append(row)
    return rows


def write_csv(rows: list[dict[str, str]]) -> None:
    with CSV_OUT.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=COLUMNS, lineterminator="\n")
        w.writeheader()
        for r in rows:
            w.writerow({c: r.get(c, "") for c in COLUMNS})


def read_csv(path: Path) -> list[dict[str, str]]:
    with path.open(newline="") as fh:
        return [{k: (v or "").strip() for k, v in r.items()} for r in csv.DictReader(fh)]


# --------------------------------------------------------------------------
# Report checks
# --------------------------------------------------------------------------

CITE_RE = re.compile(
    r"\[(P-\d{2}|GLOB-\d{2,3}|BLOB-\d{2,3}|DISP-\d{2,3}|SER-\d{2,3}|U1-\d{2,3}|U3-\d{2,3}|"
    r"COL-\d{2,3}|MODE-\d{2,3}|GPIO-\d{2,3}|AT-\d{2,3}|CLOSE-\d{2,3})\]"
)
FORBIDDEN_NAME_RE = re.compile(r"\b(bluetooth|rca|ats2825|esp32|esp8266|spdif|wi-fi|wifi)\b", re.I)
NAME_GUARD_OK = ("bench", "unknown-name", "forbidden", "name-guard", "not statically", "correlation")
NAME_ASSERT_RE = re.compile(
    r"(0x02|0x04|mode\s*2|mode\s*4|G0\[0\]\s*=\s*0x0[24])\s*(?:=|is|means|->|→)\s*(bluetooth|rca)",
    re.I,
)


def check_doc(rows: list[dict[str, str]]) -> list[str]:
    if not DOC.exists():
        return [f"report missing: {DOC}"]
    text = DOC.read_text()
    errs: list[str] = []
    ids = {r["cite_id"] for r in rows}
    cited = {m.group(1) for m in CITE_RE.finditer(text)}
    missing_in_doc = sorted(ids - cited)
    unknown_in_doc = sorted(cited - ids)
    if missing_in_doc:
        errs.append(f"{len(missing_in_doc)} index ids never cited in the report: {missing_in_doc[:12]}")
    if unknown_in_doc:
        errs.append(f"{len(unknown_in_doc)} cited ids absent from the index: {unknown_in_doc[:12]}")

    lines = text.splitlines()
    in_register = False
    for i, line in enumerate(lines, start=1):
        if REG_BEGIN in line:
            in_register = True
            continue
        if REG_END in line:
            in_register = False
            continue
        if in_register:
            continue
        if NAME_ASSERT_RE.search(line):
            errs.append(f"report line {i}: unverified source-name assertion: {line.strip()[:120]}")
        if FORBIDDEN_NAME_RE.search(line):
            low = line.lower()
            if not any(tok in low for tok in NAME_GUARD_OK):
                errs.append(
                    f"report line {i}: source-name token outside a guarded context: {line.strip()[:120]}"
                )

    # ranked hypothesis structure
    hyp_sections = re.split(r"^### H(?P<n>\d)\b.*$", text, flags=re.M)
    found: dict[str, str] = {}
    for k in range(1, len(hyp_sections), 2):
        found["H" + hyp_sections[k]] = hyp_sections[k + 1]
    for h in ("H1", "H2", "H3", "H4", "H5"):
        if h not in found:
            errs.append(f"report lacks a '### {h}' ranked-hypothesis section")
            continue
        body = found[h]
        for field in ("Rank", "Rationale", "Falsifier", "Confidence"):
            if field.lower() not in body.lower():
                errs.append(f"{h}: section lacks the '{field}' field")
        if not CITE_RE.search(body):
            errs.append(f"{h}: section cites no synthesis citation id")

    if "NOT EXECUTED" not in text:
        errs.append("report must state that the hardware verification procedure was NOT EXECUTED")
    if REG_BEGIN not in text or REG_END not in text:
        errs.append("report lacks the citation-register appendix markers")
    return errs


def render_register(rows: list[dict[str, str]]) -> str:
    out = [
        REG_BEGIN,
        "| cite | claim | kind | source | locator | enclosing | expected | refs/note | label |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for r in rows:
        cells = [
            f"[{r['cite_id']}]", r["claim_id"], r["kind"], r["source"], r["locator"],
            r["enclosing_function"], r["expected"], r["refs_or_note"], r["label"],
        ]
        cells = [c.replace("|", "\\|").replace("\n", " ") for c in cells]
        out.append("| " + " | ".join(cells) + " |")
    out.append(REG_END)
    return "\n".join(out)


def sync_register(rows: list[dict[str, str]]) -> None:
    text = DOC.read_text()
    if REG_BEGIN not in text or REG_END not in text:
        raise SystemExit("report lacks register markers")
    head, rest = text.split(REG_BEGIN, 1)
    _, tail = rest.split(REG_END, 1)
    DOC.write_text(head + render_register(rows) + tail)


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--emit", action="store_true", help="rebuild synthesis CSV from the schema")
    ap.add_argument("--check", action="store_true", help="re-derive every CSV row from raw artefacts")
    ap.add_argument("--check-doc", action="store_true", help="also validate the report")
    ap.add_argument("--sync-register", action="store_true", help="rewrite Appendix A from the CSV")
    ap.add_argument("--show-map", action="store_true", help="print new-id -> track-id map")
    ap.add_argument("--audit-tracks", action="store_true", help="re-derive all rows of both track CSVs")
    args = ap.parse_args()
    if not any(vars(args).values()):
        args.check = True

    if args.emit:
        rows = build_register()
        write_csv(rows)
        print(f"wrote {CSV_OUT.relative_to(REPO)} ({len(rows)} rows)")

    if args.show_map:
        ta, tb = load_track(TRACK_A), load_track(TRACK_B)
        for group, members in GROUPS:
            for i, (track, src_id) in enumerate(members, start=1):
                src = ta if track == "A" else tb
                r = src.get(src_id, {})
                print(
                    f"{group}-{i:02d}\t{track}:{src_id}\t{r.get('kind','')}\t"
                    f"{r.get('locator','')}\t{r.get('enclosing_function','')}\t{r.get('expected','')[:70]}"
                )
        base = sum(len(m) for g, m in GROUPS if g != "CLOSE")
        close_count = sum(len(m) for g, m in GROUPS if g == "CLOSE")
        for j, extra in enumerate(EXTRA_ROWS, start=close_count + 1):
            print(f"CLOSE-{j:02d}\tEXTRA\t{extra['kind']}\t{extra['locator']}\t-\t{extra['expected']}")
        print(f"# total = {base + close_count + len(EXTRA_ROWS)} rows", file=sys.stderr)

    if args.audit_tracks:
        bad = 0
        for path in (TRACK_A, TRACK_B):
            rows = read_csv(path)
            for r in rows:
                errs = derive_row(r)
                if errs:
                    bad += 1
                    print(f"AUDIT {path.name}: " + "; ".join(errs))
            print(f"audit {path.name}: {len(rows)} rows")
        print(f"audit done, {bad} row(s) with problems")

    if args.check or args.check_doc:
        if not CSV_OUT.exists():
            print(f"FAIL: missing {CSV_OUT}", file=sys.stderr)
            return 1
        rows = read_csv(CSV_OUT)
        errs: list[str] = []
        for r in rows:
            errs.extend(derive_row(r))
        if errs:
            for e in errs:
                print("FAIL:", e)
            print(f"FAIL: {len(errs)} problem(s) in {len(rows)} citation rows")
            return 1
        print(f"OK: {len(rows)} citations verified")
        if args.check_doc:
            doc_errs = check_doc(rows)
            if doc_errs:
                for e in doc_errs:
                    print("FAIL:", e)
                return 1
            print("OK --check-doc")
        if args.sync_register:
            sync_register(rows)
            print("OK --sync-register")
    elif args.sync_register:
        sync_register(read_csv(CSV_OUT))
        print("OK --sync-register")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
