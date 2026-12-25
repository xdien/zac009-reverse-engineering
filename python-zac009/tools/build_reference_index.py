#!/usr/bin/env python3
"""Shared machine-generated reference index for the ZAC-009 static analysis.

Reads the pinned static evidence under `verified-run/` and emits the shared
baseline used by both evidence catalogues (`Catalogue A` and `Catalogue B`):

  * address -> function -> peripheral base -> callers
  * peripheral access map (register offsets, access kinds, functions)
  * boot vector table @ 0x08000000 vs live app VTOR table @ 0x08005000
  * complete channel-ID / caller map of FUN_08007d78 (channels 0, 2, 6)
  * explicit settlement of the USART3 RX contradiction
  * corrections to the discussion brief's vector/handler labels

Inputs (read-only):
  verified-run/evidence/listing.tsv
  verified-run/evidence/ghidra_functions.csv
  verified-run/evidence/decompiled/*.c
  verified-run/input/flash_64k.bin

Outputs (under python-zac009/docs/):
  reference-index.md
  reference-index-manifest.json
  reference-index-functions.csv
  reference-index-call-edges.csv
  reference-index-peripherals.csv
  reference-index-vectors.csv
  reference-index-fun-08007d78-channels.csv

Usage (from anywhere):
  python3 python-zac009/tools/build_reference_index.py          # verify only
  python3 python-zac009/tools/build_reference_index.py --emit   # write outputs
  python3 python-zac009/tools/build_reference_index.py --check  # verify on-disk outputs

Every assertion in this file is checked on every invocation; a failure exits
non-zero so the two catalogues cannot drift from the pinned artefacts.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EVID = REPO / "verified-run" / "evidence"
FLASH = REPO / "verified-run" / "input" / "flash_64k.bin"
LISTING = EVID / "listing.tsv"
GHIDRA = EVID / "ghidra_functions.csv"
DECOMP = EVID / "decompiled"
OUTDIR = REPO / "python-zac009" / "docs"

FLASH_BASE = 0x08000000
FLASH_SIZE = 0x10000
LISTING_HEADER = ["address", "function", "instruction", "references"]

# --- vector tables -------------------------------------------------------
# Both tables have 59 entries (indices 0..58): 16 core exceptions + 43 IRQs.
# Code starts right after each table: boot at 0x080000EC, app at 0x080050EC.
VECTOR_ENTRIES = 59
BOOT_TABLE_VA = 0x08000000
APP_TABLE_VA = 0x08005000
SYS_VECTOR_LABELS = [
    "MSP (initial stack pointer)",
    "Reset",
    "NMI",
    "HardFault",
    "MemManage",
    "BusFault",
    "UsageFault",
    "Reserved (vector 7)",
    "Reserved (vector 8)",
    "Reserved (vector 9)",
    "Reserved (vector 10)",
    "SVCall",
    "DebugMon",
    "Reserved (vector 13)",
    "PendSV",
    "SysTick",
]
# STM32F10x (medium/high density) IRQ numbering used by this image; confirmed
# by the app handlers (USART1=IRQ37 -> vector 53, USART2=38 -> 54, USART3=39 -> 55).
IRQ_NAMES = [
    "WWDG", "PVD", "TAMPER", "RTC", "FLASH", "RCC",
    "EXTI0", "EXTI1", "EXTI2", "EXTI3", "EXTI4",
    "DMA1_Channel1", "DMA1_Channel2", "DMA1_Channel3", "DMA1_Channel4",
    "DMA1_Channel5", "DMA1_Channel6", "DMA1_Channel7", "ADC1_2",
    "USB_HP_CAN1_TX", "USB_LP_CAN1_RX0", "CAN1_RX1", "CAN1_SCE",
    "EXTI9_5", "TIM1_BRK", "TIM1_UP", "TIM1_TRG_COM", "TIM1_CC",
    "TIM2", "TIM3", "TIM4", "I2C1_EV", "I2C1_ER", "I2C2_EV", "I2C2_ER",
    "SPI1", "SPI2", "USART1", "USART2", "USART3", "EXTI15_10",
    "RTC_Alarm", "USBWakeUp",
]

# --- peripherals (STM32F10x memory map ranges touched by this image) ------
PERIPHERALS = [
    ("TIM2", 0x40000000, 0x400003FF),
    ("USART2", 0x40004400, 0x400047FF),
    ("USART3", 0x40004800, 0x40004BFF),
    ("USB_FS_BASE_LITERAL", 0x40005000, 0x400050FF),
    ("USB_FS", 0x40005C00, 0x40005FFF),
    ("USB_PMA", 0x40006000, 0x400063FF),
    ("AFIO", 0x40010000, 0x400103FF),
    ("EXTI", 0x40010400, 0x400107FF),
    ("GPIOA", 0x40010800, 0x40010BFF),
    ("GPIOB", 0x40010C00, 0x40010FFF),
    ("GPIOC", 0x40011000, 0x400113FF),
    ("GPIOD", 0x40011400, 0x400117FF),
    ("USART1", 0x40013800, 0x40013BFF),
    ("DMA1", 0x40020000, 0x400203FF),
    ("DMA2", 0x40020400, 0x400207FF),
    ("RCC", 0x40021000, 0x400213FF),
    ("FLASH", 0x40022000, 0x400223FF),
    ("SCS", 0xE000E000, 0xE000E00F),
    ("SysTick", 0xE000E010, 0xE000E01F),
    ("NVIC", 0xE000E100, 0xE000E4EF),
    ("SCB", 0xE000ED00, 0xE000ED8F),
]

SPECIAL_RANGES = [
    ("SYSTEM_UID", 0x1FFFF7E8, 0x1FFFF7F3, "system-memory",
     "STM32F1 96-bit unique device ID (words 0x1FFFF7E8/EC/F0)"),
]

REF_PERIPH = re.compile(r"^([0-9a-fA-F]{8}):([A-Z_]+)$")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


class IndexError_(Exception):
    pass


class ReferenceIndex:
    def __init__(self) -> None:
        self.flash = FLASH.read_bytes()
        if len(self.flash) != FLASH_SIZE:
            raise IndexError_(f"flash_64k.bin length {len(self.flash)} != {FLASH_SIZE}")
        self.rows = self._load_listing()
        self.ghidra = self._load_ghidra()
        self.ghidra_by_entry = {r["entry"]: r for r in self.ghidra}
        self.rows_by_addr = {r["address"]: r for r in self.rows}
        self.rows_by_func = defaultdict(list)
        for r in self.rows:
            self.rows_by_func[r["function"]].append(r)
        self._build_function_ranges()
        self.assertions = []
        self._self_check()

    # ------------------------------------------------------------------ load
    def _load_listing(self):
        rows = []
        with LISTING.open(newline="", encoding="utf-8") as fh:
            rd = csv.DictReader(fh, delimiter="\t")
            if rd.fieldnames != LISTING_HEADER:
                raise IndexError_(f"unexpected listing.tsv columns: {rd.fieldnames}")
            for lineno, rec in enumerate(rd, start=2):
                rows.append({
                    "line": lineno,
                    "address": rec["address"].strip(),
                    "function": rec["function"].strip(),
                    "instruction": rec["instruction"].strip(),
                    "references": rec["references"].strip(),
                })
        return rows

    def _load_ghidra(self):
        out = []
        with GHIDRA.open(newline="", encoding="utf-8") as fh:
            for rec in csv.DictReader(fh):
                out.append({
                    "entry": rec["entry"].strip(),
                    "name": rec["name"].strip(),
                    "body_bytes": int(rec["body_bytes"]),
                    "callers": rec["callers"].split(),
                    "called": rec["called_functions"].split(),
                    "decompile_ok": rec["decompile_ok"].strip(),
                })
        return out

    def _build_function_ranges(self):
        # used to attribute the handful of listing rows whose `function` cell is
        # empty (e.g. 0x080013d4..0x08001408) to their enclosing Ghidra function.
        ranges = []
        for g in self.ghidra:
            e = int(g["entry"], 16)
            ranges.append((e, e + max(g["body_bytes"], 2), g["entry"]))
        ranges.sort()
        self._ranges = ranges

    def enclosing_entry(self, addr_hex: str) -> str:
        a = int(addr_hex, 16)
        best = ""
        for e, end, entry in self._ranges:
            if e <= a < end:
                if not best or e > int(best, 16):
                    best = entry
        return best

    def row_func(self, row) -> str:
        return row["function"] or self.enclosing_entry(row["address"])

    def func_name(self, entry: str) -> str:
        g = self.ghidra_by_entry.get(entry)
        return g["name"] if g else f"sub_{entry}"

    # ---------------------------------------------------------------- checks
    def check_row(self, addr: str, func=None, instr=None, refs_contains=None,
                  refs_exact=None, note=""):
        r = self.rows_by_addr.get(addr)
        if r is None:
            raise IndexError_(f"listing row {addr} missing ({note})")
        if func is not None and r["function"] != func:
            raise IndexError_(f"{addr} function {r['function']!r} != {func!r} ({note})")
        if instr is not None and r["instruction"] != instr:
            raise IndexError_(f"{addr} instruction {r['instruction']!r} != {instr!r} ({note})")
        if refs_contains is not None and refs_contains not in r["references"]:
            raise IndexError_(f"{addr} refs {r['references']!r} lacks {refs_contains!r} ({note})")
        if refs_exact is not None and r["references"] != refs_exact:
            raise IndexError_(f"{addr} refs {r['references']!r} != {refs_exact!r} ({note})")
        return r

    def u32(self, va: int) -> int:
        if not (FLASH_BASE <= va <= FLASH_BASE + len(self.flash) - 4):
            raise IndexError_(f"u32 address {va:#x} outside flash image")
        return struct.unpack_from("<I", self.flash, va - FLASH_BASE)[0]

    def check_literal(self, va: int, expected: int, note=""):
        got = self.u32(va)
        if got != expected:
            raise IndexError_(f"literal @{va:#010x} = {got:#010x} != {expected:#010x} ({note})")
        return got

    def check_decomp(self, func_entry: str, line_contains: str):
        path = DECOMP / f"{func_entry}.c"
        if not path.exists():
            raise IndexError_(f"missing decompiled file {path.name}")
        text = path.read_text(encoding="utf-8", errors="replace")
        if line_contains not in text:
            raise IndexError_(f"{path.name} lacks {line_contains!r}")
        for i, line in enumerate(text.splitlines(), start=1):
            if line_contains in line:
                return i, line.strip()
        raise AssertionError("unreachable")

    # --------------------------------------------------------------- vectors
    def vector_tables(self):
        out = []
        for idx in range(VECTOR_ENTRIES):
            bi = struct.unpack_from("<I", self.flash, BOOT_TABLE_VA - FLASH_BASE + idx * 4)[0]
            ai = struct.unpack_from("<I", self.flash, APP_TABLE_VA - FLASH_BASE + idx * 4)[0]

            def resolve(raw: int, idx: int):
                if idx == 0:
                    return raw, "(initial MSP)", False
                entry = raw & ~1
                if 0 <= entry - FLASH_BASE <= len(self.flash):
                    in_image = True
                else:
                    in_image = False
                if entry == 0x0800013a:
                    # Ghidra named the shared default handler after its first
                    # vector slot (boot_vector_16); it is the `b .` self-loop.
                    return entry, "default_handler", in_image
                name = self.ghidra_by_entry.get(f"{entry:08x}", {}).get("name")
                if name is None:
                    if in_image:
                        name = f"no_function_{entry:08x}"
                    else:
                        name = f"out_of_image_{raw:08x}"
                return entry, name, in_image

            b_entry, b_name, _ = resolve(bi, idx)
            a_entry, a_name, _ = resolve(ai, idx)
            if idx < 16:
                kind, irq, label = "system", "", SYS_VECTOR_LABELS[idx]
            else:
                irq = idx - 16
                kind = "irq"
                label = IRQ_NAMES[irq] if irq < len(IRQ_NAMES) else f"IRQ{irq}"
            out.append({
                "ref_id": f"V-{idx:02d}",
                "vector_index": idx,
                "kind": kind,
                "irq": "" if kind == "system" else irq,
                "label": label,
                "boot_raw": f"0x{bi:08x}",
                "boot_entry": f"0x{b_entry:08x}" if idx else f"0x{bi:08x}",
                "boot_function": b_name,
                "app_raw": f"0x{ai:08x}",
                "app_entry": f"0x{a_entry:08x}" if idx else f"0x{ai:08x}",
                "app_function": a_name,
                "same_target": (b_entry == a_entry) if idx else (bi == ai),
            })
        return out

    # ------------------------------------------------------------ functions
    def call_edges(self):
        edges = []
        for r in self.rows:
            caller = self.row_func(r)
            for tok in r["references"].split():
                m = REF_PERIPH.match(tok)
                if not m:
                    continue
                target, kind = m.group(1), m.group(2)
                if target not in self.ghidra_by_entry:
                    continue  # not a function entry
                if target == caller:
                    continue  # loop to own entry
                if kind not in ("UNCONDITIONAL_CALL", "COMPUTED_CALL",
                                "COMPUTED_JUMP", "UNCONDITIONAL_JUMP",
                                "PARAM", "DATA", "READ"):
                    continue
                edges.append({
                    "kind": kind,
                    "callsite": r["address"],
                    "caller_entry": caller,
                    "caller_name": self.func_name(caller),
                    "target_entry": target,
                    "target_name": self.func_name(target),
                    "instruction": r["instruction"],
                    "references": r["references"],
                })
        edges.sort(key=lambda e: (e["callsite"], e["target_entry"], e["kind"]))
        for i, e in enumerate(edges, start=1):
            e["ref_id"] = f"E-{i:04d}"
        return edges

    def functions_table(self, edges, vectors):
        app_vec_by_entry = defaultdict(list)
        boot_vec_by_entry = defaultdict(list)
        for v in vectors:
            if v["kind"] in ("system", "irq"):
                app_vec_by_entry[v["app_entry"]].append(v)
                boot_vec_by_entry[v["boot_entry"]].append(v)

        by_target = defaultdict(list)
        for e in edges:
            by_target[e["target_entry"]].append(e)

        rows = []
        for entry in sorted(self.ghidra_by_entry):
            g = self.ghidra_by_entry[entry]
            listing_rows = len(self.rows_by_func.get(entry, []))
            es = by_target.get(entry, [])
            direct = [e for e in es if e["kind"] == "UNCONDITIONAL_CALL"]
            indirect = [e for e in es if e["kind"] in ("COMPUTED_CALL", "COMPUTED_JUMP")]
            tail = [e for e in es if e["kind"] == "UNCONDITIONAL_JUMP"]
            pointer = [e for e in es if e["kind"] in ("PARAM", "DATA", "READ")]
            periph = set()
            for r in self.rows_by_func.get(entry, []):
                for tok in r["references"].split():
                    m = REF_PERIPH.match(tok)
                    if not m:
                        continue
                    p = self.peripheral_of(int(m.group(1), 16))
                    if p:
                        periph.add(f"{p[0]}@{p[1]:08x}")
            app_vecs = sorted({v["vector_index"] for v in app_vec_by_entry.get(entry, [])})
            boot_vecs = sorted({v["vector_index"] for v in boot_vec_by_entry.get(entry, [])})
            decomp_ok = (DECOMP / f"{entry}.c").exists()
            rows.append({
                "ref_id": f"F-{entry}",
                "entry": entry,
                "name": g["name"],
                "body_bytes": g["body_bytes"],
                "listing_rows": listing_rows,
                "decompile_file": f"decompiled/{entry}.c" if decomp_ok else "",
                "callers_direct": ";".join(
                    f"{e['callsite']}:{e['caller_entry']}" for e in direct),
                "caller_function_entries": ";".join(sorted({e["caller_entry"] for e in direct})),
                "caller_function_names": ";".join(
                    sorted({e["caller_name"] for e in direct})),
                "callers_indirect": ";".join(
                    f"{e['kind']}:{e['callsite']}:{e['caller_entry']}"
                    for e in indirect + tail),
                "pointer_ref_sites": ";".join(sorted({e["callsite"] for e in pointer})),
                "ghidra_callers": ";".join(sorted(g["callers"])),
                "callees_direct": ";".join(sorted({
                    e["target_entry"] for e in edges if e["caller_entry"] == entry
                    and e["kind"] == "UNCONDITIONAL_CALL"})),
                "peripheral_bases": ";".join(sorted(periph)),
                "app_vector_indices": ";".join(str(i) for i in app_vecs),
                "boot_vector_indices": ";".join(str(i) for i in boot_vecs),
            })
        return rows

    # ----------------------------------------------------------- peripherals
    def peripheral_of(self, addr: int):
        for name, base, end in PERIPHERALS:
            if base <= addr <= end:
                return name, base, end
        for name, base, end, _cat, _desc in SPECIAL_RANGES:
            if base <= addr <= end:
                return name, base, end
        if 0x42000000 <= addr <= 0x43FFFFFF:
            # STM32F1 peripheral bit-band alias
            d = addr - 0x42000000
            byte_off = d // 32
            bit = (d % 32) // 4
            target_byte = 0x40000000 + byte_off
            word = target_byte & ~3
            word_bit = (target_byte - word) * 8 + bit
            return "RCC_BITBAND_ALIAS" if word == 0x40021000 or 0x40021000 <= word < 0x40021400 else "PERIPHERAL_BITBAND_ALIAS", \
                0x42000000, 0x43FFFFFF
        return None

    def bitband_detail(self, addr: int) -> str:
        d = addr - 0x42000000
        target_byte = 0x40000000 + d // 32
        bit_in_byte = (d % 32) // 4
        word = target_byte & ~3
        word_bit = (target_byte - word) * 8 + bit_in_byte
        regs = {0x40021000: ("RCC_CR", {0: "HSION", 16: "HSEON", 17: "HSERDY", 24: "PLLON", 25: "PLLRDY"}),
                0x40021004: ("RCC_CFGR", {22: "USBPRE"})}
        reg, bits = regs.get(word, (f"0x{word:08x}", {}))
        nm = bits.get(word_bit, "")
        return (f"bit-band alias -> 0x{word:08x} ({reg}) bit {word_bit}"
                + (f" = {nm}" if nm else ""))

    def peripherals_table(self):
        acc = {}
        for r in self.rows:
            f = self.row_func(r)
            for tok in r["references"].split():
                m = REF_PERIPH.match(tok)
                if not m:
                    continue
                addr = int(m.group(1), 16)
                kind = m.group(2)
                p = self.peripheral_of(addr)
                if not p:
                    continue
                name, base, end = p
                d = acc.setdefault(addr, {
                    "peripheral": name, "base": base, "end": end,
                    "kinds": set(), "sites": set(), "functions": set(), "function_names": set(),
                })
                d["kinds"].add(kind)
                d["sites"].add(r["address"])
                if f:
                    d["functions"].add(f)
                    d["function_names"].add(self.func_name(f))
                else:
                    d["functions"].add("UNASSIGNED")
                    d["function_names"].add("UNASSIGNED (row outside function table)")
        out = []
        for addr in sorted(acc):
            d = acc[addr]
            cat = "peripheral"
            note = ""
            for name, base, end, c, desc in SPECIAL_RANGES:
                if d["peripheral"] == name:
                    cat, note = c, desc
            if d["peripheral"].endswith("BITBAND_ALIAS"):
                cat = "bitband-alias"
                note = self.bitband_detail(addr)
            if d["peripheral"] == "USB_FS_BASE_LITERAL":
                note = ("base literal used with +0xC00 -> USB_FS register block 0x40005C00 "
                        "(sites 08009322 / 0800933c)")
            out.append({
                "ref_id": f"PA-{addr:08x}",
                "peripheral_ref": f"P-{d['base']:08x}",
                "category": cat,
                "peripheral": d["peripheral"],
                "base": f"0x{d['base']:08x}",
                "end": f"0x{d['end']:08x}",
                "address": f"0x{addr:08x}",
                "offset": f"0x{addr - d['base']:x}",
                "access_kinds": ",".join(sorted(d["kinds"])),
                "access_count": len(d["sites"]),
                "function_entries": ";".join(sorted(d["functions"])),
                "function_names": ";".join(sorted(d["function_names"])),
                "sites": ";".join(sorted(d["sites"])),
                "note": note,
            })
        return out

    def unmapped_peripheral_refs(self):
        bad = []
        for r in self.rows:
            for tok in r["references"].split():
                m = REF_PERIPH.match(tok)
                if not m:
                    continue
                addr = int(m.group(1), 16)
                in_range = (0x40000000 <= addr < 0x40040000) or (0xE000E000 <= addr < 0xE0010000)
                if in_range and not self.peripheral_of(addr):
                    bad.append((r["address"], addr))
        return bad

    # ------------------------------------------------------- FUN_08007d78 map
    def channel_map(self, vectors):
        callee = "08007d78"
        call_rows = []
        for r in self.rows:
            if r["function"] == callee:
                continue
            for tok in r["references"].split():
                if tok == f"{callee}:UNCONDITIONAL_CALL":
                    call_rows.append(r)
        call_rows.sort(key=lambda r: r["address"])
        app_vecd = {v["app_entry"].replace("0x", ""): v for v in vectors
                    if v["kind"] in ("system", "irq")}

        out = []
        for r in call_rows:
            caller = r["function"]
            fr = self.rows_by_func[caller]
            idx = next(i for i, x in enumerate(fr) if x["address"] == r["address"])
            chan = None
            chan_row = None
            for prev in reversed(fr[max(0, idx - 8):idx]):
                ins = prev["instruction"]
                m = re.match(r"^(?:movs|mov\.w|movw|mov) r1,#(0x[0-9a-fA-F]+|\d+)$", ins)
                if m:
                    chan = int(m.group(1), 0)
                    chan_row = prev
                    break
                if re.match(r"^(bl|blx|bx|b|b\.w|bne|beq|bcc|bcs|bhi|bls|bge|blt|bgt|ble|pop|push)\b", ins):
                    break
                if re.search(r"\br1\b", ins) and re.match(
                        r"^(ldr|ldrb|ldrh|adds?|subs?|ands?|orrs?|eors?|lsls?|lsrs?|asrs?|mov)\b", ins):
                    break
            if chan is None:
                raise IndexError_(f"cannot derive r1 channel at callsite {r['address']}")
            dpath = DECOMP / f"{caller}.c"
            dtext = dpath.read_text(encoding="utf-8", errors="replace")
            found = []
            for lineno, line in enumerate(dtext.splitlines(), start=1):
                if "FUN_08007d78(" in line:
                    m = re.search(r"FUN_08007d78\(.*,\s*(0x[0-9a-fA-F]+|\d+)\s*\)\s*;", line)
                    if m:
                        found.append((int(m.group(1), 0), lineno, line.strip()))
            if len(found) != 1 or found[0][0] != chan:
                raise IndexError_(
                    f"decompiled {caller}.c call args {found} disagree with listing channel {chan}")
            decomp_chan, dline, dtextline = found[0]

            trigger = ""
            evidence = ""
            if caller in app_vecd:
                v = app_vecd[caller]
                raw = v["app_raw"]
                word_va = APP_TABLE_VA + v["vector_index"] * 4
                if f"0x{self.u32(word_va):08x}" != raw:
                    raise IndexError_(f"vector cache mismatch at {word_va:#x}")
                trigger = f"app vector[{v['vector_index']}] {v['label']} (IRQ {v['irq']})"
                boot_raw = v["boot_raw"]
                evidence = (
                    f"app table 0x{word_va:08x} = {raw} (entry 0x{int(raw,16) & ~1:08x}); "
                    f"boot table 0x{BOOT_TABLE_VA + v['vector_index'] * 4:08x} = {boot_raw} "
                    f"({v['boot_function']})")
            else:
                # STATIC absence checks for this caller address
                refs = [x for x in self.rows if f"{caller}:" in x["references"]]
                pat_hits = []
                for val in (int(caller, 16), int(caller, 16) | 1):
                    pat = struct.pack("<I", val)
                    p = 0
                    while True:
                        p = self.flash.find(pat, p)
                        if p < 0:
                            break
                        pat_hits.append(FLASH_BASE + p)
                        p += 1
                if refs or pat_hits:
                    raise IndexError_(
                        f"{caller} unexpectedly has static xrefs: rows={refs}, flash={pat_hits}")
                trigger = "indirect (no static caller edge; presumed USB HID OUT callback)"
                evidence = (
                    f"listing xrefs to {caller}: 0 rows; literal pointers to {caller} "
                    f"(thumb/non-thumb) in flash_64k.bin: 0 hits; buffer for the call is "
                    f"DAT_080061c4=0x200002f9")
            out.append({
                "ref_id": f"CH-{chan}",
                "channel": chan,
                "callsite": r["address"],
                "callsite_instruction": r["instruction"],
                "caller_entry": caller,
                "caller_name": self.func_name(caller),
                "param_r1_set_at": chan_row["address"],
                "param_r1_instruction": chan_row["instruction"],
                "decompiled_call": f"decompiled/{caller}.c:{dline}",
                "decompiled_call_text": dtextline,
                "caller_trigger": trigger,
                "caller_trigger_evidence": evidence,
                "completion_flags": (
                    "param_2 == 2 branch -> 0x20000167 (+0x9)=1, 0x20000180 (+0x22)=0 "
                    "(0x08007e62-0x08007e64)" if chan == 2 else
                    "param_2 != 2 branch -> 0x20000166 (+0x8)=1, 0x2000017e (+0x20)=0 "
                    "(0x08007e5c-0x08007e60)"),
            })
        out.sort(key=lambda c: c["channel"])
        return out

    def fun_08007d78_state(self):
        base = self.u32(0x08007E68)
        if base != 0x2000015E:
            raise IndexError_(f"FUN_08007d78 state base literal = {base:#x}")
        bufs = {
            "DAT_08007e68": self.u32(0x08007E68),
            "DAT_08007e6c": self.u32(0x08007E6C),
            "DAT_08007e70": self.u32(0x08007E70),
            "DAT_08007e74": self.u32(0x08007E74),
        }
        if bufs != {
            "DAT_08007e68": 0x2000015E, "DAT_08007e6c": 0x200007D2,
            "DAT_08007e70": 0x200003F2, "DAT_08007e74": 0x20000227,
        }:
            raise IndexError_(f"FUN_08007d78 literal pool changed: {bufs}")
        fields = {}
        for r in self.rows_by_func["08007d78"]:
            for tok in r["references"].split():
                m = REF_PERIPH.match(tok)
                if not m:
                    continue
                a, kind = int(m.group(1), 16), m.group(2)
                if base <= a < base + 0x30:
                    d = fields.setdefault(a, {"kinds": set(), "sites": [], "instrs": set()})
                    d["kinds"].add(kind)
                    d["sites"].append(r["address"])
                    d["instrs"].add(r["instruction"])
        frows = []
        for a in sorted(fields):
            d = fields[a]
            frows.append({
                "offset": f"+0x{a - base:x}",
                "address": f"0x{a:08x}",
                "kinds": ",".join(sorted(d["kinds"])),
                "sites": ";".join(sorted(set(d["sites"]))),
                "example": sorted(d["instrs"])[0],
            })
        return base, bufs, frows

    # ----------------------------------------------------------- self checks
    def _self_check(self):
        # structure invariants
        listing_funcs = {r["function"] for r in self.rows if r["function"]}
        ghidra_entries = set(self.ghidra_by_entry)
        if listing_funcs != ghidra_entries:
            raise IndexError_(
                f"listing/ghidra function sets differ: "
                f"listing-only={sorted(listing_funcs - ghidra_entries)[:5]} "
                f"ghidra-only={sorted(ghidra_entries - listing_funcs)[:5]}")
        bad = self.unmapped_peripheral_refs()
        if bad:
            raise IndexError_(f"unmapped peripheral refs in 0x400xxxxx/0xE000Exxx: {bad[:10]}")
        self.unassigned_rows = [r for r in self.rows if not r["function"]]

        def add(ref_id, kind, source, locator, observed, note):
            self.assertions.append({
                "ref_id": ref_id, "kind": kind, "source": source,
                "locator": locator, "observed": observed, "note": note,
            })

        # provenance
        self.listing_sha = sha256_file(LISTING)
        self.flash_sha = sha256_file(FLASH)
        self.ghidra_sha = sha256_file(GHIDRA)
        decomp_files = sorted(p.name for p in DECOMP.glob("*.c"))
        dir_pin = sha256_bytes("".join(
            f"{n}:{sha256_file(DECOMP / n)}\n" for n in decomp_files).encode())
        self.decomp_pin = dir_pin
        self.decomp_count = len(decomp_files)
        add("P-01", "sha256", "verified-run/evidence/listing.tsv", "sha256",
            self.listing_sha, f"{len(self.rows)} data rows")
        add("P-02", "sha256", "verified-run/input/flash_64k.bin", "sha256",
            self.flash_sha, f"{len(self.flash)} bytes")
        add("P-03", "sha256", "verified-run/evidence/ghidra_functions.csv", "sha256",
            self.ghidra_sha, f"{len(self.ghidra)} functions")
        add("P-04", "sha256-dir", "verified-run/evidence/decompiled/*.c", "sorted name:sha256 list",
            dir_pin, f"{len(decomp_files)} decompiled C files")

        # --- vectors: USART1/2/3 + EXTI + TIM2 + SysTick -----------------
        vectors = self.vector_tables()
        vmap = {v["vector_index"]: v for v in vectors}
        expect_app = {
            15: "0x08007ff1", 22: "0x080061e1", 23: "0x0800628d", 24: "0x08006321",
            26: "0x0800638d", 39: "0x080063f9", 44: "0x08009559", 53: "0x08009c05",
            54: "0x08009c31", 55: "0x08009cd9", 56: "0x0800624d",
        }
        for idx, raw in expect_app.items():
            if vmap[idx]["app_raw"] != raw:
                raise IndexError_(f"app vector[{idx}] = {vmap[idx]['app_raw']} != {raw}")
        expect_boot = {
            53: "0x08002b2d", 54: "0x08002b59", 55: "0x0800013b",
        }
        for idx, raw in expect_boot.items():
            if vmap[idx]["boot_raw"] != raw:
                raise IndexError_(f"boot vector[{idx}] = {vmap[idx]['boot_raw']} != {raw}")
        if vmap[0]["app_raw"] != "0x20001e10" or vmap[1]["app_raw"] != "0x08005101":
            raise IndexError_("app vector table SP/reset mismatch")
        if vmap[0]["boot_raw"] != "0x20001088" or vmap[1]["boot_raw"] != "0x08000121":
            raise IndexError_("boot vector table SP/reset mismatch")
        add("V-53", "vector", "verified-run/input/flash_64k.bin",
            "offset 0x50d4 (app table +53*4)", "0x08009c05 -> entry 0x08009c04 app_vector_53 (IRQ37 USART1)",
            f"boot table offset 0xd4 = {vmap[53]['boot_raw']} ({vmap[53]['boot_function']})")
        add("V-54", "vector", "verified-run/input/flash_64k.bin",
            "offset 0x50d8 (app table +54*4)", "0x08009c31 -> entry 0x08009c30 app_vector_54 (IRQ38 USART2)",
            f"boot table offset 0xd8 = {vmap[54]['boot_raw']} ({vmap[54]['boot_function']})")
        add("V-55", "vector", "verified-run/input/flash_64k.bin",
            "offset 0x50dc (app table +55*4)", "0x08009cd9 -> entry 0x08009cd8 app_vector_55 (IRQ39 USART3)",
            f"boot table offset 0xdc = {vmap[55]['boot_raw']} ({vmap[55]['boot_function']})")
        add("V-44", "vector", "verified-run/input/flash_64k.bin",
            "offset 0x50b0 (app table +44*4)", "0x08009559 -> entry 0x08009558 app_vector_44 (IRQ28 TIM2)",
            f"boot table = {vmap[44]['boot_raw']} ({vmap[44]['boot_function']})")
        add("V-15", "vector", "verified-run/input/flash_64k.bin",
            "offset 0x503c (app table +15*4)", "0x08007ff1 -> entry 0x08007ff0 app_vector_15 (SysTick)",
            f"boot table = {vmap[15]['boot_raw']} ({vmap[15]['boot_function']})")

        # --- VTOR activation path -----------------------------------------
        self.check_row("08007a44", "08007a44", "ldr r2,[0x08007a50]", "08007a50:READ")
        self.check_row("08007a4a", "08007a44", "ldr r0,[0x08007a54]", "e000ed08:DATA")
        self.check_row("08007a4c", "08007a44", "str r1,[r0,#0x0]", "e000ed08:WRITE")
        self.check_literal(0x08007A50, 0x1FFFFF80, "VTOR mask")
        self.check_literal(0x08007A54, 0xE000ED08, "SCB->VTOR register")
        self.check_row("0800c1ec", "0800c1ec", "mov.w r1,#0x5000", None)
        self.check_row("0800c1f0", "0800c1ec", "mov.w r0,#0x8000000", "08000000:PARAM")
        self.check_row("0800c1f4", "0800c1ec", "bl 0x08007a44", "08007a44:UNCONDITIONAL_CALL")
        self.check_row("08002614", "080025dc", "mov.w r0,#0x8000000", "08000000:DATA")
        self.check_row("08002618", "080025dc", "str r0,[r1,#0x0]", "e000ed08:WRITE")
        self.check_row("08009544", "08009508", "str r0,[r1,#0x0]", "e000ed08:WRITE")
        self.check_row("08001444", "08001410", "ldr r1,[r0,#0x0]", "08005000:READ")
        self.check_row("08001450", "08001410", "ldr r1,[r0,#0x4]", "08005004:READ")
        self.check_row("08001458", "08001410", "ldr r0,[r0,#0x0]", "08005000:READ")
        self.check_row("08001464", "08001410", "bx r0", "08005100:COMPUTED_JUMP")
        if ((0x5000 & 0x1FFFFF80) | 0x08000000) != 0x08005000:
            raise IndexError_("VTOR computation mismatch")
        add("V-VTOR-1", "vtor", "verified-run/evidence/listing.tsv",
            "0800c1ec-0800c1f4 + 08007a44-08007a4c",
            "app_main writes ((0x5000 & 0x1FFFFF80) | 0x08000000) = 0x08005000 to 0xE000ED08",
            "boot SystemInit 080025dc writes 0x08000000 at 08002618; app SystemInit 08009508 writes 0x08000000 at 08009544")
        add("V-VTOR-2", "handoff", "verified-run/evidence/listing.tsv",
            "08001444-08001464", "boot reads app SP @0x08005000, reset @0x08005004 (0x08005101), jumps 0x08005100",
            "boot table @0x08000000 is active until app_main's VTOR write at 0800c1f4")

        # --- FUN_08007d78 channel map ------------------------------------
        chans = self.channel_map(vectors)
        if [c["channel"] for c in chans] != [0, 2, 6]:
            raise IndexError_(f"FUN_08007d78 channels = {[c['channel'] for c in chans]}")
        expect_sites = {0: ("080061b6", "08006198"), 2: ("08009c24", "08009c04"),
                        6: ("08009cf8", "08009cd8")}
        for c in chans:
            site, caller = expect_sites[c["channel"]]
            if c["callsite"] != site or c["caller_entry"] != caller:
                raise IndexError_(f"channel {c['channel']} caller mismatch: {c}")
        # complete-xref assertion: exactly 3 listing rows reference 08007d78 at all
        refs_rows = [r for r in self.rows
                     if r["function"] != "08007d78" and "08007d78:" in r["references"]]
        if len(refs_rows) != 3:
            raise IndexError_(f"unexpected refs to 08007d78: {[r['address'] for r in refs_rows]}")
        # channel gate evidence
        self.check_row("08007d7e", "08007d78", "cmp r5,#0x1", "")
        self.check_row("08007d82", "08007d78", "ldrb r3,[r2,#0x12]", "20000170:READ")
        self.check_row("08007d84", "08007d78", "cmp r3,r1", "")
        self.check_row("08007d86", "08007d78", "bne 0x08007dc6", "08007dc6:CONDITIONAL_JUMP")
        self.check_row("08007d88", "08007d78", "strb r1,[r2,#0x12]", "20000170:WRITE")
        self.check_row("08007e58", "08007d78", "cmp r1,#0x2", "")
        self.check_row("08007e5a", "08007d78", "beq 0x08007e62", "08007e62:CONDITIONAL_JUMP")
        self.check_row("08007e5c", "08007d78", "strb r6,[r2,#0x8]", "20000166:WRITE")
        self.check_row("08007e62", "08007d78", "strb r6,[r2,#0x9]", "20000167:WRITE")
        self.check_row("08009c22", "08009c04", "movs r1,#0x2", "")
        self.check_row("08009c24", "08009c04", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL")
        self.check_row("08009cf6", "08009cd8", "movs r1,#0x6", "")
        self.check_row("08009cf8", "08009cd8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL")
        self.check_row("080061b2", "08006198", "movs r1,#0x0", "")
        self.check_row("080061b6", "08006198", "bl 0x08007d78", "08007d78:UNCONDITIONAL_CALL")
        self.check_literal(0x080061C4, 0x200002F9, "USB OUT 64-byte buffer")
        self.check_decomp("08007d78", "void FUN_08007d78(int param_1,uint param_2)")
        self.check_decomp("08009c04", "FUN_08007d78(uVar2,2);")
        self.check_decomp("08009cd8", "FUN_08007d78(uVar2,6);")
        self.check_decomp("08006198", "FUN_08007d78(*(undefined *)(iVar1 + uVar2),0);")
        for c in chans:
            add(c["ref_id"], "channel", "verified-run/evidence/listing.tsv + decompiled",
                f"callsite {c['callsite']} in {c['caller_entry']} ({c['caller_name']})",
                f"channel {c['channel']}; {c['decompiled_call']} -> {c['decompiled_call_text']}",
                c["caller_trigger"])
        add("CH-USART2", "negative", "verified-run/evidence/listing.tsv",
            "app_vector_54 08009c30 body", "no UNCONDITIONAL_CALL ref to 08007d78 in 08009c30",
            "USART2 has its own frame parser (0x7F sync -> 17-byte payload) at 08009c50-08009ca6; it never enters FUN_08007d78")
        self.check_row("08009c56", "08009c30", "strb r5,[r4,#0x1]", "200001bd:WRITE")
        self.check_row("08009cae", "08009c30", "cmp r2,#0x7f", "")
        self.check_row("08009c8c", "08009c30", "orr r1,r1,#0x2", "")
        # FUN_08007d78 state fields
        self.fun_state_base, self.fun_bufs, self.fun_state_fields = self.fun_08007d78_state()

        # --- USART3 RX evidence chain ------------------------------------
        self.check_row("08009cd8", "08009cd8", "push {r4,lr}", "")
        self.check_row("08009cda", "08009cd8", "ldr r4,[0x08009d00]", "08009d00:READ")
        self.check_literal(0x08009D00, 0x40004800, "USART3 base literal in app_vector_55")
        self.check_row("08009ce0", "08009cd8", "mov r0,r4", "40004800:PARAM")
        self.check_row("08009ce2", "08009cd8", "bl 0x08009d2a", "08009d2a:UNCONDITIONAL_CALL")
        self.check_row("08009cea", "08009cd8", "mov r0,r4", "40004800:PARAM")
        self.check_row("08009cec", "08009cd8", "bl 0x08009e5c", "08009e5c:UNCONDITIONAL_CALL")
        self.check_row("08009cf0", "08009cd8", "uxtb r0,r0", "")
        self.check_row("08009cf6", "08009cd8", "movs r1,#0x6", "")
        self.check_row("08009cf8", "08009cd8", "b.w 0x08007d78", "08007d78:UNCONDITIONAL_CALL")
        # USART3 init
        self.check_row("08009b5e", "08009ab8", "ldr r5,[0x08009c00]", "08009c00:READ")
        self.check_literal(0x08009C00, 0x40004800, "USART3 base literal in FUN_08009ab8")
        self.check_row("08009b62", "08009ab8", "mov r0,r5", "40004800:PARAM")
        self.check_row("08009b64", "08009ab8", "bl 0x08009da0", "08009da0:UNCONDITIONAL_CALL")
        self.check_row("08009b84", "08009ab8", "mov r0,r5", "40004800:PARAM")
        self.check_row("08009b86", "08009ab8", "bl 0x08009d6a", "08009d6a:UNCONDITIONAL_CALL")
        self.check_row("08009b9c", "08009ab8", "mov r0,r5", "40004800:PARAM")
        self.check_row("08009b9e", "08009ab8", "bl 0x08009d04", "08009d04:UNCONDITIONAL_CALL")
        # NVIC IRQ39
        self.check_row("08009bd2", "08009ab8", "movs r0,#0x27", "")
        self.check_row("08009bd4", "08009ab8", "strb.w r0,[sp,#0x0]", "Stack[-0x30]:WRITE")
        self.check_row("08009be6", "08009ab8", "bl 0x080079cc", "080079cc:UNCONDITIONAL_CALL")
        self.check_row("08007a12", "080079cc", "str.w r6,[r0,#0x100]", "e000e100:DATA")
        # USART3 clock enable (RCC_APB1ENR bit18)
        self.check_row("08008cec", "08008cc4", "movs r1,#0x1", "")
        self.check_row("08008cee", "08008cc4", "lsls r0,r1,#0x12", "")
        self.check_row("08008cf0", "08008cc4", "bl 0x08007c88", "08007c88:UNCONDITIONAL_CALL")
        self.check_row("08007c92", "08007c88", "str r1,[r2,#0x1c]", "4002101c:WRITE")
        # GPIO PB11 pull-up config
        self.check_row("08009ac6", "08009ab8", "movs r0,#0x48", "")
        self.check_row("08009ac8", "08009ab8", "strb.w r0,[sp,#0x17]", "Stack[-0x19]:WRITE")
        self.check_row("08009ae4", "08009ab8", "lsls r0,r5,#0x1", "")
        self.check_literal(0x08009BF4, 0x40010C00, "GPIOB base literal")
        self.check_row("08009af0", "08009ab8", "bl 0x0800658c", "0800658c:UNCONDITIONAL_CALL")
        # USART3 helper 08009d2a reads SR & mask, 08009e5c reads DR
        self.check_decomp("08009cd8", "void app_vector_55(void)")
        add("U3-01", "vector", "verified-run/input/flash_64k.bin",
            "app table 0x080050dc (index 55)", "0x08009cd9 -> entry 0x08009cd8 app_vector_55 (USART3 IRQ39)",
            f"boot table 0x080000dc = {vmap[55]['boot_raw']} (default_handler; Ghidra name boot_vector_16); "
            "reading the boot table is the source of the 'no USART3 RX' contradiction")
        add("U3-02", "decompiled", "verified-run/evidence/decompiled/08009cd8.c",
            "lines 2 and 13", "void app_vector_55(void); FUN_08007d78(uVar2,6);",
            "ghidra_functions.csv: 08009cd8 app_vector_55, body 38 bytes")
        add("U3-03", "listing", "verified-run/evidence/listing.tsv",
            "08009cd8-08009cfc", "base literal 0x08009d00=0x40004800; 08009ce2 bl 0x08009d2a(SR,0x525); "
            "08009cec bl 0x08009e5c(DR); 08009cf6 movs r1,#0x6; 08009cf8 b.w 0x08007d78",
            "full RX ISR body, tail-call forwards received byte to channel 6")
        add("U3-04", "listing", "verified-run/evidence/listing.tsv",
            "08009b5e-08009b9e", "USART3 base 0x40004800 configured (08009da0), RXNEIE set (08009d6a,0x525,1), UE set (08009d04,1)",
            "same init sequence as USART1 (0x40013800) and USART2 (0x40004400)")
        add("U3-05", "listing", "verified-run/evidence/listing.tsv",
            "08009bd2-08009be6 + 08007a12", "r0=0x27 (IRQ39) struct {0x27,1,1,1}; bl 080079cc -> str.w r6,[r0,#0x100] @0xE000E100 (NVIC ISER)",
            "NVIC IRQ39 is enabled alongside RXNEIE; a TX-only path would need neither")
        add("U3-06", "listing", "verified-run/evidence/listing.tsv",
            "08008ce4-08008cf0 + 08007c92", "RCC_APB1ENR (0x4002101C) bit18 USART3EN set via 08007c88",
            "USART2EN is the preceding 1<<17 enable at 08008ce6/08008ce8")
        add("U3-07", "listing", "verified-run/evidence/listing.tsv",
            "08009ac6-08009af0", "GPIOB (0x40010C00) pin mask 0x800 (PB11) configured with 0x48 pull-up selector",
            "PB11 = USART3_RX per startup-clock-dsp.md; PB10=USART3_TX configured with AF mode at 08009b1c-08009b24")
        add("U3-08", "verdict", "derived from U3-01..U3-07",
            "USART3 RX contradiction", "USART3 DOES have a static RX path: app_vector_55 -> FUN_08007d78(byte, 6); the 'no RX' claim is false",
            "the contradiction came from reading boot vector table 0x08000000 index 55 (0x0800013b default handler) instead of live VTOR table 0x08005000 index 55 (0x08009cd9)")
        add("U3-09", "unknown", "static analysis boundary",
            "PB11 board net / ATS2825 TX", "external wiring of PB11 and whether ATS2825 drives it is UNKNOWN (no schematic/capture in repo)",
            "static firmware evidence proves the MCU-side RX channel exists; hardware capture required to prove the peer source")
        # EXTI1 handler does not use FUN_08006434; assert the decompiled body
        p628c = (DECOMP / "0800628c.c").read_text(encoding="utf-8", errors="replace")
        if "FUN_08006434" in p628c or "FUN_08006696" not in p628c:
            raise IndexError_("0800628c EXTI1 handler shape changed")

        # --- brief corrections -------------------------------------------
        if vmap[26]["app_raw"] != "0x0800638d" or vmap[39]["app_raw"] != "0x080063f9":
            raise IndexError_("EXTI vector correction basis changed")
        self.check_decomp("0800638c", "FUN_08006434(0x10);")
        self.check_decomp("080063f8", "FUN_08006434(0x20);")
        self.check_decomp("080061e0", "FUN_08006434(1);")
        self.check_decomp("08006320", "FUN_08006434(4);")
        self.check_decomp("0800624c", "FUN_08006434(0x2000);")
        add("C-01", "correction", "verified-run/input/flash_64k.bin + decompiled",
            "app vectors 26 and 39", "vector[26]=0x0800638d -> app_vector_26 = EXTI4 (IRQ10), mask 0x10; "
            "vector[39]=0x080063f9 -> app_vector_39 = EXTI9_5 (IRQ23), mask 0x20 (line 5 only)",
            "brief listed 0x0800638d as EXTI9_5; the EXTI9_5 handler is 0x080063f8")
        add("C-02", "correction", "verified-run/input/flash_64k.bin",
            "app vector[56]", "0x0800624d -> app_vector_56 = EXTI15_10 (IRQ40), masks 0x2000/0x4000/0x8000 (lines 13/14/15)",
            "not to be confused with EXTI9_5")
        add("C-03", "correction", "verified-run/input/flash_64k.bin",
            "boot table 0x08000000 vs app table 0x08005000",
            "USART slots: boot 53/54/55 = 0x08002b2d/0x08002b59/0x0800013b; app 53/54/55 = 0x08009c05/0x08009c31/0x08009cd9",
            "never infer USART handlers from the boot table at 0x0")
        # EXTI register write closure
        exti_writes = []
        exti_refs = defaultdict(set)
        for r in self.rows:
            for tok in r["references"].split():
                m = REF_PERIPH.match(tok)
                if not m:
                    continue
                a = int(m.group(1), 16)
                if 0x40010400 <= a <= 0x400107FF:
                    exti_refs[a].add(m.group(2))
                    if m.group(2) in ("WRITE", "DATA") and "WRITE" in tok:
                        exti_writes.append((r["address"], a, tok))
        writes_only = sorted({a for a, ks in exti_refs.items() if "WRITE" in ks})
        if writes_only != [0x40010414]:
            raise IndexError_(f"EXTI write set changed: {writes_only}")
        add("C-04", "closure", "verified-run/evidence/listing.tsv",
            "all refs in 0x40010400-0x400107FF",
            f"only EXTI_PR 0x40010414 is written; 0x40010400 (IMR) read-only; no writes to IMR/RTSR/FTSR/SWIER",
            "consequence is UNKNOWN: with reset-default IMR=0 these IRQ handlers cannot fire "
            "without a writer outside the flash image; do not assume EXTI events drive auto-switch")
        add("C-05", "negative", "verified-run/evidence/listing.tsv",
            "FUN_08007d78 call sites", "exactly 3 call sites: 080061b6 (ch 0), 08009c24 (ch 2), 08009cf8 (ch 6)",
            "USART2 app_vector_54 is NOT a FUN_08007d78 caller")
        self.vectors = vectors

    # ------------------------------------------------------------- markdown
    def markdown(self, tables):
        fns = tables["functions"]
        pers = tables["peripherals"]
        vecs = tables["vectors"]
        chans = tables["channels"]
        edges = tables["edges"]
        L = []
        A = L.append
        A("# ZAC-009 (MLPH-EV1.03) — Shared static reference index")
        A("")
        A("**Status:** machine-generated, shared baseline for Catalogue A and Catalogue B.")
        A("Do not edit by hand; regenerate with:")
        A("")
        A("```")
        A("python3 python-zac009/tools/build_reference_index.py --emit")
        A("python3 python-zac009/tools/build_reference_index.py --check   # drift check")
        A("```")
        A("")
        A("Static analysis only: no hardware was connected, no USB/UART/HID command")
        A("was sent, no EEPROM/flash was written. Every table below is derived from")
        A("the pinned artefacts in the next section. A failed assertion makes the")
        A("generator exit non-zero, so both catalogues share exactly this baseline.")
        A("")
        A("**Citation IDs:** `P-01..P-04` (provenance), `F-<entry>` (function),")
        A("`PA-<addr>` / `P-<base>` (peripheral access / base), `V-<index>` (vector),")
        A("`CH-<n>` (FUN_08007d78 channel), `U3-01..U3-09` (USART3 RX chain),")
        A("`C-01..C-05` (brief corrections / closures), `E-<nnnn>` (call edge).")
        A("")
        A("## 0. Pinned inputs and generator outputs")
        A("")
        A(md_table(
            ["ref", "input", "sha256", "size"],
            [["P-01", "verified-run/evidence/listing.tsv", self.listing_sha, f"{len(self.rows)} rows"],
             ["P-02", "verified-run/input/flash_64k.bin", self.flash_sha, f"{len(self.flash)} bytes"],
             ["P-03", "verified-run/evidence/ghidra_functions.csv", self.ghidra_sha, f"{len(self.ghidra)} functions"],
             ["P-04", "verified-run/evidence/decompiled/*.c", self.decomp_pin, f"{self.decomp_count} files"]]))
        A("")
        A("Generated outputs (all in `python-zac009/docs/`):")
        A("")
        A(md_table(
            ["file", "rows", "content"],
            [["reference-index.md", "-", "this document"],
             ["reference-index-functions.csv", str(len(fns)), "address -> function -> callers -> callees -> peripheral bases"],
             ["reference-index-call-edges.csv", str(len(edges)), "call-site level edges and pointer/callback references"],
             ["reference-index-peripherals.csv", str(len(pers)), "peripheral base -> addressed access -> functions"],
             ["reference-index-vectors.csv", str(len(vecs)), "boot table @0x08000000 vs live app VTOR table @0x08005000"],
             ["reference-index-fun-08007d78-channels.csv", str(len(chans)), "channel-ID / caller map of FUN_08007d78"],
             ["reference-index-manifest.json", "-", "machine-readable pins, counts and assertion list"]]))
        A("")
        A("Addresses are VAs (Thumb bit stripped for function entries; raw vector words")
        A("are shown as stored in flash). `function` = entry address from")
        A("`ghidra_functions.csv` / the listing. `direct caller` = a `bl` or tail `b.w`")
        A("whose `references` cell points at the callee entry with `UNCONDITIONAL_CALL`.")
        A("`%d` listing rows have an empty `function` cell and fall outside every Ghidra" % len(self.unassigned_rows))
        A("function range (addresses %s-%s); they are labelled `UNASSIGNED` where they" % (
            self.unassigned_rows[0]["address"] if self.unassigned_rows else "-",
            self.unassigned_rows[-1]["address"] if self.unassigned_rows else "-"))
        A("appear in peripheral/edge tables and are not part of the 341-function index.")
        A("")
        A("## 1. Peripheral bases")
        A("")
        A("Peripheral blocks used by the image, with access counts derived from the")
        A("listing `references` column. Full per-address detail is in")
        A("`reference-index-peripherals.csv` (`PA-*` rows).")
        A("")
        per_by_base = {}
        for p in pers:
            key = (p["peripheral"], p["base"], p["end"], p["category"])
            d = per_by_base.setdefault(key, {"addresses": set(), "kinds": set(),
                                             "funcs": set(), "count": 0})
            d["addresses"].add(p["address"])
            d["kinds"].update(p["access_kinds"].split(","))
            d["funcs"].update(x for x in p["function_entries"].split(";") if x)
            d["count"] += p["access_count"]
        prow = []
        for (name, base, end, cat), d in sorted(per_by_base.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            note = next((p["note"] for p in pers if p["peripheral"] == name and p["note"]), "")
            prow.append([f"P-{int(base,16):08x}", cat, name, base, end,
                         len(d["addresses"]), ",".join(sorted(d["kinds"])),
                         len(d["funcs"]), str(d["count"]),
                         note if note else ""])
        A(md_table(["P-id", "category", "peripheral", "base", "end", "accessed addrs",
                    "kinds", "functions", "refs", "note"], prow))
        A("")
        A("Key base facts (VERIFIED_STATIC):")
        A("")
        A("- USART1 `0x40013800`, USART2 `0x40004400`, USART3 `0x40004800`.")
        A("- TIM2 `0x40000000`; SysTick `0xE000E010` (CTRL/LOAD/VAL), NVIC `0xE000E100`")
        A("  (ISER) and `0xE000E400` (IP), SCB `0xE000ED00` (VTOR at `0xE000ED08`).")
        A("- EXTI `0x40010400`: only `0x40010400` (IMR) is read and only `0x40010414`")
        A("  (PR) is read/written; no write touches IMR/RTSR/FTSR/SWIER (see C-04).")
        A("- `0x40005000` is a base literal used with `+0xC00` -> USB_FS register")
        A("  block `0x40005C00` (sites `08009322`/`0800933c`); USB PMA is `0x40006000`.")
        A("- `0x424200D8` is an STM32F1 peripheral bit-band alias of `RCC_CFGR`")
        A("  (`0x40021004`) bit 22 (USBPRE): reached directly from literal")
        A("  `0x08007d74`, and as base literal `0x42420000` + `0xD8` from `0x08001ba0`")
        A("  (effective address in both boot and app is `0x424200D8`).")
        A("")
        A("### 1.1 Peripheral access detail (key blocks)")
        A("")
        key_periphs = {"USART1", "USART2", "USART3", "EXTI", "AFIO", "TIM2", "SysTick",
                       "NVIC", "SCB", "GPIOA", "GPIOB", "GPIOC", "RCC", "DMA1", "DMA2",
                       "USB_FS", "USB_FS_BASE_LITERAL", "USB_PMA"}
        kp = [p for p in pers if p["peripheral"] in key_periphs]
        A(md_table(
            ["PA-id", "peripheral", "address", "offset", "kinds", "functions (entry)"],
            [[p["ref_id"], p["peripheral"], p["address"], p["offset"], p["access_kinds"],
              p["function_entries"].replace(";", ", ")] for p in kp]))
        A("")
        A("## 2. Function index (address -> function -> peripheral base -> callers)")
        A("")
        A("Complete generated table (all %d functions). `direct callers` are caller" % len(fns))
        A("entries (`F-*`); `vec` lists app/boot vector indices whose slot targets the")
        A("function. Full call-site detail, indirect/pointer refs and Ghidra's own")
        A("`callers` column are in `reference-index-functions.csv`.")
        A("")
        frows = []
        for f in fns:
            frows.append([
                f["ref_id"], f["name"], f["listing_rows"],
                f["caller_function_entries"].replace(";", ", ") or "-",
                f["peripheral_bases"].replace(";", ", ") or "-",
                ("," .join(f"app:{x}" for x in f["app_vector_indices"].split(";") if x)
                 + ("," if f["app_vector_indices"] and f["boot_vector_indices"] else "")
                 + ",".join(f"boot:{x}" for x in f["boot_vector_indices"].split(";") if x))
                or "-",
            ])
        A(md_table(["F-id", "function", "rows", "direct callers (entry)", "peripheral bases", "vec"], frows))
        A("")
        A("### 2.1 Targeted anchor index (peripheral -> functions -> callers)")
        A("")
        A("Machine-selected anchors relevant to the BT auto-switch investigation")
        A("(all rows also exist in the full table/CSV):")
        A("")
        anchors = []
        for p in pers:
            if p["peripheral"] not in {"USART1", "USART2", "USART3", "EXTI", "TIM2", "SysTick"}:
                continue
            for e in p["function_entries"].split(";"):
                if not e:
                    continue
                f = next((x for x in fns if x["entry"] == e), None)
                if not f:
                    continue
                anchors.append([
                    p["ref_id"], p["peripheral"], p["address"], p["access_kinds"],
                    f["ref_id"], f["name"],
                    f["caller_function_entries"].replace(";", ", ") or "-",
                    (",".join(f["app_vector_indices"].split(";")) or "-"),
                ])
        # dedupe by (PA-id, F-id)
        seen = set()
        uniq = []
        for a in anchors:
            k = (a[0], a[4])
            if k in seen:
                continue
            seen.add(k)
            uniq.append(a)
        A(md_table(["PA-id", "peripheral", "address", "kinds", "F-id", "function",
                    "direct callers (entry)", "app vec"], uniq))
        A("")
        A("## 3. Vector tables: boot copy at 0x0 (0x08000000) vs live VTOR app table at 0x5000 (0x08005000)")
        A("")
        A("Both tables hold **59 entries** (indices 0..58 = 16 core exceptions + 43")
        A("IRQs); code begins at `0x080000EC` (boot) and `0x080050EC` (app).")
        A("File offsets equal `0x0000 + 4*index` (boot, the copy at the flash base")
        A("`0x08000000`) and `0x5000 + 4*index` (app table at `0x08005000`).")
        A("")
        A("### 3.1 Which table is live, and when (VTOR path)")
        A("")
        A("| step | site | instruction / effect | evidence |")
        A("|---|---|---|---|")
        A("| reset | `0x08000000` | boot table active (initial SP `0x20001088`, reset `0x08000121`) | flash offset 0x0; P-02 |")
        A("| boot SystemInit | `0x08002618` in `FUN_080025dc` | `str r0,[r1]` -> `0xE000ED08` = `0x08000000` | V-VTOR-1 |")
        A("| boot -> app handoff | `0x08001410` | reads app SP `*(0x08005000)=0x20001E10`, reset `*(0x08005004)=0x08005101`; `bx r0` at `0x08001464` -> `0x08005100` | V-VTOR-2 (`08001444`, `08001450`, `08001458`, `08001464`) |")
        A("| app SystemInit | `0x08009508` | writes `0x08000000` to VTOR at `0x08009544` | listing 08009544 |")
        A("| app_main | `0x0800c1ec` | `r1=0x5000` (`0800c1ec`), `r0=0x08000000` (`0800c1f0`), `bl 0x08007a44` (`0800c1f4`); `0x08007a44` computes `(0x5000 & 0x1FFFFF80) | 0x08000000 = 0x08005000` and stores to `0xE000ED08` at `0x08007a4c` | V-VTOR-1, literals `08007a50=0x1FFFFF80`, `08007a54=0xE000ED08` |")
        A("")
        A("**Consequence:** before `0x0800c1f4` the CPU uses the boot copy at")
        A("`0x08000000`; from `0x0800c1f4` onward interrupts use the app table at")
        A("`0x08005000`. In particular vector 55 is `0x0800013b` (default_handler) in")
        A("the boot copy but `0x08009cd9` (`app_vector_55`, USART3) in the live table.")
        A("")
        A("### 3.2 Full vector table (boot vs app)")
        A("")
        vrows = []
        for v in vecs:
            vrows.append([
                v["ref_id"], v["vector_index"],
                v["label"] if v["kind"] == "system" else f"IRQ{v['irq']} {v['label']}",
                v["boot_raw"], v["boot_function"],
                v["app_raw"], v["app_function"],
                "same" if v["same_target"] else "DIFF",
            ])
        A(md_table(["V-id", "idx", "exception / IRQ", "boot raw @0x0", "boot entry name",
                    "app raw @0x5000", "app entry name", "cmp"], vrows))
        A("")
        A("Notes on the vector table:")
        A("")
        A("- `0x0800013a` is `b 0x0800013a` (infinite loop) — the default handler.")
        A("  Ghidra calls it `boot_vector_16` because vector 16 was the first slot")
        A("  referencing it; every boot slot with raw `0x0800013b` points there.")
        A("- Boot slot 29 raw `0x080c013b` has no function entry in this 64 KB image")
        A("  (`out_of_image_080c013b`); classify it as an INVALID/reserved slot and do")
        A("  not treat it as a handler.")
        A("- SysTick handler is app vector 15 `0x08007ff1` (`app_vector_15`), boot")
        A("  vector 15 `0x080025d1`.")
        A("")
        A("## 4. FUN_08007d78 — complete channel-ID / caller map")
        A("")
        A("Signature from `decompiled/08007d78.c`: `void FUN_08007d78(int param_1, uint param_2)`")
        A("where `param_1` is the received byte and `param_2` is the channel ID. Entry")
        A("`F-08007d78` (`0x08007d78`, %d listing rows, body %d bytes)." % (
            next(f["listing_rows"] for f in fns if f["entry"] == "08007d78"),
            next(f["body_bytes"] for f in fns if f["entry"] == "08007d78")))
        A("")
        A("### 4.1 Channel ownership gate (VERIFIED_STATIC)")
        A("")
        A("| listing | instruction | effect |")
        A("|---|---|---|")
        A("| `08007d7e` | `cmp r5,#0x1` | r5 = state `+0x8` (`0x20000166`) |")
        A("| `08007d80` | `bne 0x08007d88` | if `+0x8 != 1` proceed and (re)bind channel |")
        A("| `08007d82` | `ldrb r3,[r2,#0x12]` | read current owner channel `0x20000170` |")
        A("| `08007d84` | `cmp r3,r1` | compare owner vs incoming channel |")
        A("| `08007d86` | `bne 0x08007dc6` | different channel returns immediately (no state change) |")
        A("| `08007d88` | `strb r1,[r2,#0x12]` | store incoming channel as owner |")
        A("")
        A("State object: `DAT_08007e68 = 0x2000015e` (literal `@0x08007e68`);")
        A("buffer literals: `08007e6c=0x%08x`, `08007e70=0x%08x`, `08007e74=0x%08x`." % (
            self.fun_bufs["DAT_08007e6c"], self.fun_bufs["DAT_08007e70"], self.fun_bufs["DAT_08007e74"]))
        A("")
        A("| field | address | access | sites | example |")
        A("|---|---|---|---|---|")
        for fr in self.fun_state_fields:
            A("| `%s` | `%s` | %s | %s | `%s` |" % (
                fr["offset"], fr["address"], fr["kinds"], fr["sites"].replace(";", ", "), fr["example"]))
        A("")
        A("Completion branch (frame accepted, channel compare at `08007e58`):")
        A("")
        A("| channel | branch | state writes |")
        A("|---|---|---|")
        A("| `param_2 == 2` (USART1) | `08007e5a beq 0x08007e62` | `08007e62 strb r6,[r2,#0x9]` -> `0x20000167=1`; `08007e64 strh r3,[r2,#0x22]` -> `0x20000180=0` |")
        A("| `param_2 != 2` (channels 0 and 6) | fallthrough `08007e5c`/`08007e5e` | `0x20000166 (+0x8)=1`; `0x2000017e (+0x20)=0` |")
        A("")
        A("### 4.2 Complete caller / channel map (all 3 call sites in the image)")
        A("")
        A("| ref | channel | callsite | caller | param source | decompiled call | trigger |")
        A("|---|---|---|---|---|---|---|")
        for c in chans:
            A("| `%s` | **%d** | `%s` `%s` | `%s` `%s` | `%s` `%s` | `%s` `%s` | %s |" % (
                c["ref_id"], c["channel"], c["callsite"], c["callsite_instruction"],
                c["caller_entry"], c["caller_name"], c["param_r1_set_at"],
                c["param_r1_instruction"], c["decompiled_call"], c["decompiled_call_text"],
                c["caller_trigger"]))
        A("")
        for c in chans:
            A("- **%s (channel %d)** — caller `%s` `%s`: %s. Evidence: %s. Completion: %s." % (
                c["ref_id"], c["channel"], c["caller_entry"], c["caller_name"],
                c["caller_trigger"], c["caller_trigger_evidence"], c["completion_flags"]))
        A("- **USART2 is NOT a caller** (CH-USART2): `app_vector_54` (`0x08009c30`) has")
        A("  no reference to `08007d78`. It owns a separate DSP-frame parser:")
        A("  `08009cae cmp r2,#0x7f` (3x7F sync at `08009c50-08009cbe`), 17-byte")
        A("  payload at `0x200007ea`, then G0[2] bit1 update at `08009c8c`/`08009c96`.")
        A("  Therefore the complete channel set is `{0, 2, 6}` — there is no channel 4")
        A("  (or any other) caller in this image.")
        A("")
        A("**Closure:** the listing has exactly 3 rows, outside `FUN_08007d78`'s own")
        A("body, whose `references` cell contains `08007d78:` (at `080061b6`,")
        A("`08009c24`, `08009cf8`); none is a computed call, pointer table or PARAM")
        A("reference. Every other row in the image with text `08007d78` is a body row")
        A("of the function itself.")
        A("")
        A("## 5. USART3 RX contradiction — settled")
        A("")
        A("**Verdict (VERIFIED_STATIC): USART3 has a complete firmware RX path.**")
        A("The received byte is read through `app_vector_55` (`0x08009cd8`) and")
        A("forwarded to `FUN_08007d78(byte, 6)` (channel 6). The earlier 'USART3 has")
        A("no RX path / TX-only' baseline error is explained by reading the **boot**")
        A("vector table copy at `0x08000000`, whose slot 55 is `0x0800013b` (the")
        A("`default_handler` self-loop). The **live** table after `app_main` sets VTOR")
        A("is at `0x08005000`, whose slot 55 is `0x08009cd9` -> `app_vector_55`.")
        A("")
        A(md_table(["ref", "kind", "source", "locator", "observed", "note"],
                   [[a["ref_id"], a["kind"], a["source"], a["locator"], a["observed"], a["note"]]
                    for a in self.assertions if a["ref_id"].startswith("U3-")]))
        A("")
        A("**What is settled:** the MCU-side USART3 RX ISR, USART3 pin config,")
        A("USART3 peripheral config + RXNEIE + UE, NVIC IRQ39 enable, and the")
        A("`app_vector_55 -> FUN_08007d78(byte, 6)` forwarding path all exist and")
        A("are mutually consistent. The earlier 'USART3 RX' caveat must be treated as")
        A("resolved; both catalogues cite channel 6 / `0x08009cd8` as a live peer")
        A("input path.")
        A("")
        A("**What remains UNKNOWN (hardware-pending, not a static claim):** whether")
        A("PB11 is actually wired to an ATS2825 TX line, and what byte values the")
        A("peer sends. Static evidence proves the MCU path exists, not that the")
        A("source is connected.")
        A("")
        A("## 6. Baseline corrections and closures")
        A("")
        A("| ref | kind | subject | finding | note |")
        A("|---|---|---|---|---|")
        for a in self.assertions:
            if a["ref_id"].startswith("C-"):
                A("| `%s` | %s | %s | %s | %s |" % (
                    a["ref_id"], a["kind"], a["source"], a["observed"], a["note"]))
        A("")
        A("- Vector table reading rule: always state which table (boot @0x0 or app")
        A("  @0x5000) a handler address came from. The live table changes at")
        A("  `0800c1f4` (VTOR write).")
        A("- EXTI9_5 is vector 39 / `0x080063f8`, not `0x0800638c` (`0x0800638c` is")
        A("  vector 26 / EXTI4). EXTI15_10 is vector 56 / `0x0800624c`.")
        A("- EXTI handlers exist at vectors 22/23/24/26/39/56, but the listing has no")
        A("  write to EXTI IMR/RTSR/FTSR/SWIER (C-04). Under reset defaults (IMR=0)")
        A("  they cannot fire unless something outside this flash image configures")
        A("  EXTI. Treat EXTI-driven auto-switch as UNKNOWN, not established.")
        A("- `0x0800628c` (vector 23 / EXTI1, `app_vector_23`) does not call")
        A("  `FUN_08006434`; its decompiled body polls `FUN_08006696(..., 2)` (GPIO IDR")
        A("  bit test) in a loop and calls `FUN_08007c58` — see `decompiled/0800628c.c`.")
        A("")
        A("## 7. Call-edge summary")
        A("")
        A("Call-site index: `reference-index-call-edges.csv` (%d edges). Edge kinds:" % len(edges))
        A("`UNCONDITIONAL_CALL` (direct `bl`/tail `b.w`), `COMPUTED_CALL`/`COMPUTED_JUMP`")
        A("(`blx rN`/`bx rN` with a resolved target in `references`), `UNCONDITIONAL_JUMP`")
        A("(branch to another function entry), `PARAM`/`DATA`/`READ` (function pointer")
        A("passed or read from data). `READ` pointer refs are not call edges; they are")
        A("how Ghidra's `callers` column sometimes records pointer tables (scatter")
        A("handlers, callbacks).")
        A("")
        A("Edge kind counts: " + ", ".join(
            f"`{k}`={v}" for k, v in sorted(_count_by(edges, "kind").items()))
          + ".")
        A("")
        A("## 8. Verification")
        A("")
        A("Every invocation re-derives all sections and checks %d assertions (pins," % len(self.assertions))
        A("vector words, listing instructions/references, resolved literals and")
        A("decompiled lines). Re-run:")
        A("")
        A("```")
        A("python3 python-zac009/tools/build_reference_index.py --check")
        A("python3 -m unittest discover -s python-zac009/tests -p 'test_reference_index.py'")
        A("```")
        A("")
        return "\n".join(L)


def md_table(headers, rows):
    def cell(x):
        return str(x).replace("|", "\\|").replace("\n", " ")
    out = ["| " + " | ".join(cell(h) for h in headers) + " |",
           "|" + "|".join("---" for _ in headers) + "|"]
    for r in rows:
        out.append("| " + " | ".join(cell(c) for c in r) + " |")
    return "\n".join(out)


def _count_by(rows, key):
    d = defaultdict(int)
    for r in rows:
        d[r[key]] += 1
    return d


def rows_to_csv(fieldnames, rows):
    import io
    buf = io.StringIO()
    w = csv.DictWriter(buf, fieldnames=fieldnames, lineterminator="\n",
                       extrasaction="raise")
    w.writeheader()
    for r in rows:
        w.writerow(r)
    return buf.getvalue()


FUNCTION_FIELDS = [
    "ref_id", "entry", "name", "body_bytes", "listing_rows", "decompile_file",
    "callers_direct", "caller_function_entries", "caller_function_names",
    "callers_indirect", "pointer_ref_sites", "ghidra_callers", "callees_direct",
    "peripheral_bases", "app_vector_indices", "boot_vector_indices",
]
EDGE_FIELDS = ["ref_id", "kind", "callsite", "caller_entry", "caller_name",
               "target_entry", "target_name", "instruction", "references"]
PERIPH_FIELDS = ["ref_id", "peripheral_ref", "category", "peripheral", "base",
                 "end", "address", "offset", "access_kinds", "access_count",
                 "function_entries", "function_names", "sites", "note"]
VECTOR_FIELDS = ["ref_id", "vector_index", "kind", "irq", "label",
                 "boot_raw", "boot_entry", "boot_function",
                 "app_raw", "app_entry", "app_function", "same_target"]
CHANNEL_FIELDS = ["ref_id", "channel", "callsite", "callsite_instruction",
                  "caller_entry", "caller_name", "param_r1_set_at",
                  "param_r1_instruction", "decompiled_call", "decompiled_call_text",
                  "caller_trigger", "caller_trigger_evidence", "completion_flags"]


def build_all():
    idx = ReferenceIndex()
    vectors = idx.vectors
    edges = idx.call_edges()
    functions = idx.functions_table(edges, vectors)
    peripherals = idx.peripherals_table()
    channels = idx.channel_map(vectors)
    tables = {"functions": functions, "edges": edges, "peripherals": peripherals,
              "vectors": vectors, "channels": channels}
    outputs = {}
    outputs["reference-index-functions.csv"] = rows_to_csv(FUNCTION_FIELDS, functions)
    outputs["reference-index-call-edges.csv"] = rows_to_csv(EDGE_FIELDS, edges)
    outputs["reference-index-peripherals.csv"] = rows_to_csv(PERIPH_FIELDS, peripherals)
    outputs["reference-index-vectors.csv"] = rows_to_csv(VECTOR_FIELDS, vectors)
    outputs["reference-index-fun-08007d78-channels.csv"] = rows_to_csv(CHANNEL_FIELDS, channels)
    md = idx.markdown(tables)
    outputs["reference-index.md"] = md
    manifest = {
        "schema": "zac009-shared-reference-index/v1",
        "generator": "python-zac009/tools/build_reference_index.py",
        "inputs": {
            "verified-run/evidence/listing.tsv": {"sha256": idx.listing_sha, "rows": len(idx.rows)},
            "verified-run/input/flash_64k.bin": {"sha256": idx.flash_sha, "bytes": len(idx.flash)},
            "verified-run/evidence/ghidra_functions.csv": {"sha256": idx.ghidra_sha,
                                                           "functions": len(idx.ghidra)},
            "verified-run/evidence/decompiled": {"sha256_of_sorted_name:sha256_list": idx.decomp_pin,
                                                 "files": idx.decomp_count},
        },
        "counts": {
            "functions": len(functions), "call_edges": len(edges),
            "peripheral_access_rows": len(peripherals), "vector_entries": len(vectors),
            "channels": len(channels), "assertions": len(idx.assertions),
        },
        "outputs": {
            name: {"sha256": sha256_bytes(text.encode("utf-8")),
                   "lines": text.count("\n") + (0 if text.endswith("\n") else 1)}
            for name, text in sorted(outputs.items())
        },
        "assertions": idx.assertions,
    }
    outputs["reference-index-manifest.json"] = json.dumps(
        manifest, indent=2, sort_keys=True) + "\n"
    return outputs, idx, tables, manifest


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--emit", action="store_true", help="write outputs to python-zac009/docs/")
    ap.add_argument("--check", action="store_true", help="compare generated content with on-disk outputs")
    args = ap.parse_args(argv)
    outputs, idx, tables, manifest = build_all()
    print(f"OK: reference index built: {manifest['counts']}")
    print(f"  listing.tsv    {idx.listing_sha}")
    print(f"  flash_64k.bin  {idx.flash_sha}")
    print(f"  ghidra.csv     {idx.ghidra_sha}")
    print(f"  decompiled/*.c {idx.decomp_pin} ({idx.decomp_count} files)")
    rc = 0
    if args.emit:
        OUTDIR.mkdir(parents=True, exist_ok=True)
        for name, text in sorted(outputs.items()):
            (OUTDIR / name).write_text(text, encoding="utf-8")
            print(f"wrote python-zac009/docs/{name} ({len(text)} bytes)")
    if args.check:
        diffs = []
        for name, text in sorted(outputs.items()):
            path = OUTDIR / name
            if not path.exists():
                diffs.append(f"missing: python-zac009/docs/{name}")
            elif path.read_text(encoding="utf-8") != text:
                diffs.append(f"stale: python-zac009/docs/{name}")
        if diffs:
            print("FAIL --check:")
            for d in diffs:
                print("  -", d)
            return 1
        print(f"OK --check: {len(outputs)} generated outputs match on-disk bytes")
    return rc


if __name__ == "__main__":
    sys.exit(main())
