#!/usr/bin/env python3
"""Offline-only validation for ZAC-009 H3 diagnosis. No device/network I/O."""
import csv
import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HERE = Path(__file__).resolve().parent
BASE = 0x08000000
FLASH_SHA = "97a5085c2266c5662e2079731440930fd150f8213fad218578b5ded06b4b2386"
LISTING_SHA = "1deaab52a0a4216a66aa8f60d0e21c4063084e680429b2758cc53d6fd53a6819"
SNAP_SHA = "edcd6aad63594e627ebc0361052af2309de7bc257020627d32b58f3fde9d66ca"

flash = (ROOT / "input/flash_64k.bin").read_bytes()
listing_bytes = (ROOT / "verified-run/evidence/listing.tsv").read_bytes()
rows = {int(r["address"], 16): r for r in csv.DictReader(listing_bytes.decode().splitlines(), delimiter="\t")}
ev = json.loads((HERE / "evidence.json").read_text())
snap = json.loads((HERE / "hardware-snapshot.json").read_text())


def need(test, label):
    if not test:
        raise ValueError(label)


def raw(va, count):
    need(BASE <= va and va + count <= BASE + len(flash), f"flash bounds {va:08X}")
    return flash[va - BASE:va - BASE + count]


def value(va, count=4):
    return int.from_bytes(raw(va, count), "little")


def ins(va, text):
    need(va in rows, f"missing listing address {va:08X}")
    got = rows[va]["instruction"]
    need(got == text, f"{va:08X}: {got!r} != {text!r}")


def tbb(va, reg, index):
    need(value(va, 2) == 0xE8DF and value(va + 2, 2) == (0xF000 | reg), f"TBB at {va:08X}")
    return va + 4 + 2 * value(va + 4 + index, 1)


def check_digests():
    need(len(flash) == 65536, "flash length")
    need(hashlib.sha256(flash).hexdigest() == FLASH_SHA, "firmware digest")
    need(hashlib.sha256(listing_bytes).hexdigest() == LISTING_SHA, "listing digest")
    need(hashlib.sha256((HERE / "hardware-snapshot.json").read_bytes()).hexdigest() == SNAP_SHA, "snapshot digest")
    need(ev["firmware"]["flash_sha256"] == FLASH_SHA and ev["firmware"]["listing_sha256"] == LISTING_SHA, "evidence digests")
    print("PASS digests: firmware, listing, hardware snapshot")


def check_snapshot():
    q = snap["queries"]
    def payload(name, length):
        item = q[name]
        need(item["length"] == length, f"{name} length")
        return bytes.fromhex(item["payload_bytes"].replace(" ", ""))

    need(payload("global_02", 8) == bytes.fromhex("0200030000000000"), "global_02")
    need(payload("global_05", 8) == bytes.fromhex("4200190000320100"), "global_05")
    need(payload("global_06", 8) == bytes.fromhex("060c0f1216170000"), "global_06")
    need(payload("logical_addr", 1) == b"\x01", "logical_addr")
    need(payload("preset_meta", 1) == b"\x01", "preset_meta")
    need(payload("resend_r31", 50) == b"\x00" * 50, "resend zeros")
    for k in ("global_02", "global_05", "global_06", "logical_addr", "preset_meta", "resend_r31"):
        fr = q[k]["frames"][0]
        need(fr["type"] == "53" and fr["checksum_ok"], f"{k} reply header/checksum")

    # Current backup_live bug: all 10 bank-04 replies echo index 4/selector 0x77 and are identical.
    blocks = []
    for i in range(10):
        item = q[f"bank_04_block_{i}"]
        fr = item["frames"][0]
        need((fr["group"], fr["opcode"], fr["selector"]) == (4, 4, 119), f"bank04 echo block {i}")
        need(fr["length"] == 296 and fr["checksum_ok"], f"bank04 length/checksum {i}")
        blocks.append(bytes.fromhex(item["payload_bytes"].replace(" ", "")))
    need(len({hashlib.sha256(b).digest() for b in blocks}) == 1, "bank04 unique payload")
    need(blocks[0][0xF8:0x100].hex() == "0100580200000006", "current block4 r31")
    for i in range(5):
        item = q[f"bank_03_block_{i}"]
        fr = item["frames"][0]
        need((fr["group"], fr["opcode"], fr["selector"]) == (3, 3, 119), f"bank03 echo block {i}")
        need(set(bytes.fromhex(item["payload_bytes"])) == {0}, f"bank03 zero block {i}")

    need(ev["hardware_snapshot"]["global_queries"]["A2_09_02_G0"]["payload_hex"] == "02 00 03 00 00 00 00 00", "evidence G0")
    need(ev["hardware_snapshot"]["global_queries"]["A2_09_05_G1"]["payload_hex"] == "42 00 19 00 00 32 01 00", "evidence G1")
    print("PASS current snapshot: globals, 50-byte table zero, backup-live repeats block 4 for group04 and block 3 for group03")


def check_old_export():
    export = ROOT / "python-zac009/export-01"
    m = json.loads((export / "manifest.json").read_text())
    agg = (export / "all-banks.bin").read_bytes()
    need(len(agg) == 4400 and hashlib.sha256(agg).hexdigest() == m["aggregate"]["sha256"], "export aggregate")
    blocks = []
    for i in range(10):
        off = m["banks"]["04"]["blocks"][i]["packed_aggregate_offset"]
        blocks.append(agg[off:off + 0x128])
    need(len({hashlib.sha256(b).digest() for b in blocks}) == 10, "old blocks unique")
    need([b[0xF8] for b in blocks] == [0, 0, 1, 0, 1, 0, 1, 1, 1, 0], "old r31+0")
    need([int.from_bytes(b[0xFA:0xFC], "little") for b in blocks] == [600] * 10, "old r31+2")
    need([b[0xFE] for b in blocks] == [1, 0, 0, 0, 0, 0, 0, 0, 0, 0], "old r31+6")
    need([b[0xFF] for b in blocks] == [6] * 10, "old r31+7")
    current_block4 = bytes.fromhex(snap["queries"]["bank_04_block_0"]["payload_bytes"].replace(" ", ""))
    need(current_block4 == blocks[4], "current repeated block equals old block 4")
    need(ev["old_export_reference"]["bank04_r31_plus0"] == [0, 0, 1, 0, 1, 0, 1, 1, 1, 0], "evidence old r31+0")
    print("PASS old export-01: 10 distinct blocks; current repeated payload == old block 4; r31 arrays match evidence")


def check_firmware():
    ins(0x08006BEE, "cmp r0,#0xba")
    ins(0x08006C00, "cmp r0,#0xbb")
    ins(0x08006C12, "cmp r0,#0xbc")
    ins(0x08006C3C, "movs r0,#0x4")
    ins(0x08006C3E, "strb r0,[r5,#0x0]")
    ins(0x08006C48, "movs r0,#0x3c")
    ins(0x08006C4A, "strh r0,[r5,#0x8]")
    ins(0x08006C5C, "strb r6,[r5,#0xe]")
    ins(0x08006C82, "movs r2,#0x18")
    ins(0x08006C86, "mov.w r0,#0x390")
    ins(0x08006C8A, "bl 0x08006b48")
    ins(0x08006E76, "movs r2,#0x18")
    ins(0x08006E7E, "bl 0x08006a10")
    ins(0x08006E82, "mov.w r1,#0x8000")
    ins(0x08006E90, "strb r6,[r5,#0x2]")
    ins(0x08006F5C, "strb r6,[r5,#0xe]")
    ins(0x08006F6C, "strb r6,[r5,#0x2]")
    ins(0x08008F2A, "ldrb r0,[r0,#0x0]")
    ins(0x08008F2C, "bl 0x0800a0c0")
    ins(0x080071A4, "ldrb r0,[r6,#0x0]")
    ins(0x080071BA, "bl 0x08006b48")
    ins(0x080071C0, "bl 0x0800a0c0")

    ins(0x0800A0C8, "ldrb r4,[r5,#0xe]")
    ins(0x0800A0D0, "strb r7,[r5,#0xe]")
    ins(0x0800A0D8, "bl 0x080098ec")
    ins(0x0800A0E4, "mov.w r1,#0x200")
    ins(0x0800A0E8, "cmp r6,#0x6")
    ins(0x0800A0EC, "tbb [pc,r6]")
    ins(0x0800A102, "bl 0x080066a8")
    ins(0x0800A134, "strb r4,[r5,#0xe]")
    ins(0x0800A13C, "bl 0x080098ec")
    ins(0x0800A154, "strb r0,[r1,#0x0]")
    ins(0x080066A4, "str r1,[r0,#0x14]")
    ins(0x080066A8, "str r1,[r0,#0x10]")
    need([tbb(0x0800A0EC, 6, i) for i in range(6)] ==
         [0x0800A0F6, 0x0800A0FC, 0x0800A102, 0x0800A108, 0x0800A10E, 0x0800A114], "PB9 TBB targets")
    for pc in (0x0800A0F6, 0x0800A0FC, 0x0800A108, 0x0800A10E, 0x0800A114, 0x0800A11A):
        ins(pc, "bl 0x080066a4")
    ins(0x0800A102, "bl 0x080066a8")

    ins(0x08008D0A, "movs r4,#0x2")
    ins(0x08008D10, "movs r5,#0x10")
    ins(0x08008D12, "strb.w r5,[sp,#0x3]")
    ins(0x08008DD8, "lsls r0,r4,#0x8")
    ins(0x08008DEA, "bl 0x0800658c")
    ins(0x08006592, "ldrb r4,[r1,#0x3]")
    ins(0x08006598, "lsls r4,r4,#0x1b")
    ins(0x0800659E, "orrs r3,r4")

    ins(0x0800A58E, "strb.w r1,[r11,r0,lsl #0x0]")
    ins(0x0800A5FE, "bl 0x08006b48")
    ins(0x0800A602, "ldrb.w r0,[r11,#0x0]")
    ins(0x0800A616, "bl 0x0800a0c0")
    ins(0x0800A620, "strb r0,[r1,#0x0]")
    ins(0x0800B24C, "strb r0,[r5,#0x0]")
    ins(0x0800B25A, "bl 0x08006b48")
    ins(0x0800B260, "bl 0x0800a0c0")
    ins(0x0800B63C, "strb r2,[r5,#0x0]")
    ins(0x0800B652, "bl 0x0800a0c0")
    ins(0x0800B6B0, "strb r2,[r5,#0x0]")
    ins(0x0800B6C6, "bl 0x0800a0c0")
    ins(0x0800C324, "mov.w r1,#0x100")
    ins(0x0800C32A, "bl 0x08006696")
    ins(0x0800C32E, "cmp r0,#0x1")
    ins(0x0800C358, "strb.w r0,[r9,#0x0]")
    ins(0x0800C35C, "bl 0x0800a0c0")
    ins(0x0800C362, "strb r0,[r6,#0x1]")
    ins(0x0800C372, "strb.w r0,[r9,#0x0]")
    ins(0x0800C376, "bl 0x0800a0c0")
    ins(0x08006406, "ldrb r0,[r0,#0x0]")
    ins(0x08006408, "cmp r0,#0x2")
    ins(0x08006410, "strb r0,[r1,#0x0]")

    ins(0x0800A636, "movs r0,#0x0")
    ins(0x0800A642, "strb r1,[r2,#0x8]")
    ins(0x0800A652, "bl 0x080098ec")
    ins(0x0800A658, "ldr r1,[0x0800aa1c]")
    ins(0x0800A65E, "bl 0x08006b48")
    ins(0x0800A66E, "strb.w r9,[r0,#0x0]")
    ins(0x0800999C, "add.w r0,r10,r6, lsl #0x3")
    ins(0x080099A0, "ldrb r7,[r0,r5]")
    ins(0x080099A2, "cmp r6,#0x1")
    ins(0x080099A6, "ldrb.w r0,[r10,#0xe]")
    ins(0x080099AA, "cbnz r0,0x080099b0")
    ins(0x080099AC, "cbnz r5,0x080099b0")
    ins(0x080099AE, "movs r7,#0x0")
    ins(0x080099BA, "eor.w r9,r9,r7")
    ins(0x080099C0, "bl 0x08009a4c")
    ins(0x0800B2B8, "strh r0,[r5,#0x8]")
    ins(0x0800B4E4, "cmp r1,#0x42")
    ins(0x0800B4E8, "adds r1,r1,#0x1")
    ins(0x0800B4EA, "strh r1,[r5,#0x8]")
    ins(0x0800B570, "cbz r1,0x0800b576")
    ins(0x0800B574, "strh r1,[r5,#0x8]")
    ins(0x0800AFC0, "ldrb r6,[r4,#0x8]")
    ins(0x0800AFCA, "ldrh r0,[r4,#0x8]")
    ins(0x0800AC74, "ldrb r0,[r4,#0x3]")
    ins(0x0800AC86, "strh.w r0,[r1,#0xfa]")
    ins(0x0800AC90, "bl 0x080098ec")
    ins(0x0800B342, "strh.w r0,[r1,#0x59a]")
    ins(0x0800B346, "strh.w r0,[r1,#0x6c2]")
    ins(0x0800AB7A, "ldrh.w r3,[r2,#0xfa]")
    ins(0x0800AB88, "strh.w r3,[r2,#0xfa]")
    ins(0x0800AC2E, "strh.w r3,[r2,#0xfa]")

    ins(0x080089F0, "ldrb r6,[r7,#0xe]")
    ins(0x080089F6, "strb.w r9,[r7,#0xe]")
    ins(0x08008A3E, "strb r6,[r7,#0xe]")
    ins(0x08008A00, "bl 0x080098ec")
    ins(0x08008A10, "bl 0x080098ec")
    ins(0x08008A24, "bl 0x080098ec")
    ins(0x08008A2A, "bl 0x0800614e")
    ins(0x08008A46, "bl 0x080098ec")
    ins(0x0800B7FE, "strb r0,[r5,#0x3]")
    ins(0x0800B804, "strb r6,[r5,#0xe]")
    ins(0x0800B890, "strb r0,[r5,#0xe]")
    ins(0x0800B89E, "b.w 0x080098ec")
    ins(0x0800614E, "movw r2,#0x2710")

    ins(0x08009986, "add.w r0,r8,r8, lsl #0x2")
    ins(0x08009998, "ldrb r7,[r0,r5]")
    ins(0x0800A412, "cmp r7,#0x24")
    ins(0x0800A414, "beq 0x0800a3a2")

    ins(0x08009C82, "tst r0,#0x30")
    ins(0x08009C8C, "orr r1,r1,#0x2")
    ins(0x08009C90, "strb r1,[r0,#0x2]")
    ins(0x08009C96, "bic r1,r1,#0x2")
    ins(0x08009C9A, "strb r1,[r0,#0x2]")
    ins(0x08009CA0, "cmp r3,#0x5a")
    ins(0x08009CA4, "strb r6,[r4,#0x3]")
    ins(0x08009CA6, "strb r6,[r4,#0x4]")
    ins(0x08009CAE, "cmp r2,#0x7f")
    ins(0x08009CB2, "strb r5,[r4,#0x1]")
    ins(0x08009CBA, "strb r6,[r4,#0x0]")
    ins(0x08008E92, "strb r5,[r6,#0x0]")
    ins(0x08008E94, "movs r2,#0x1f")
    ins(0x08008F0C, "ldrb r0,[r6,#0x0]")

    ins(0x08006E0E, "subs r1,#0x32")
    ins(0x08006E14, "bl 0x08006a10")
    ins(0x0800877A, "ldrb r2,[r1,r0]")
    ins(0x0800A962, "add.w r2,r8,r0")
    ins(0x0800A968, "strb r2,[r1,r0]")
    ins(0x0800A98A, "bl 0x080098ec")
    ins(0x0800A9AE, "ldr r1,[0x0800aa8c]")
    ins(0x0800A9B4, "bl 0x08006b48")
    ins(0x0800A9D4, "bl 0x080098ec")

    ins(0x080097E0, "ldrb r0,[r5,#0x6]")
    ins(0x080097E4, "ldrb r1,[r5,#0x7]")
    ins(0x080097E8, "ldrb r2,[r5,#0x8]")
    ins(0x080097EC, "ldrb r3,[r5,#0x9]")
    ins(0x0800980E, "bl 0x0800802c")
    ins(0x08008032, "mov r4,r2")
    ins(0x08008082, "add.w r0,r4,r4, lsl #0x3")
    ins(0x08008092, "cmp r3,#0x77")
    ins(0x08008094, "beq 0x080080c0")
    ins(0x080081E8, "add.w r0,r4,r4, lsl #0x2")
    ins(0x080081FC, "cmp r3,#0x77")
    ins(0x080081FE, "beq 0x0800822a")
    ins(0x0800822A, "cbnz r6,0x08008240")

    # Literals and data templates.
    for va, expected in (
        (0x0800A15C, 0x200019D8), (0x0800A160, 0x40010C00),
        (0x0800A164, 0x200001E4), (0x0800A168, 0x200001E5), (0x0800A16C, 0x200001E6),
    ):
        need(value(va) == expected, f"literal {va:08X}")
    need(value(0x0800C688, 2) == 600 and value(0x0800C7B0, 2) == 600, "template r31+2")
    need(raw(0x0800C58E + 0xF8, 8) == bytes.fromhex("0100580200000006"), "template block0 r31")
    need(raw(0x0800C6B6 + 0xF8, 8) == bytes.fromhex("0100580200000006"), "template block1 r31")

    # Only one PB9 mask literal and only mode 2 set target.
    pb9_uses = [pc for pc, r in rows.items() if r["instruction"].replace(" ", "") == "mov.wr1,#0x200"]
    need(pb9_uses == [0x0800A0E4], f"PB9 mask uses {pb9_uses}")
    print("PASS firmware instructions/TBB/literals: mode default, PB8/PB9, G1 clamp/consumers, gate, r31, peer, 09/40, bank-read dispatch")


def check_citations():
    allowed_data = {int(x, 16) for x in ev["cited_data_addresses_allowlist"]}
    texts = [(HERE / "report.md", (HERE / "report.md").read_text()),
             (HERE / "evidence.json", (HERE / "evidence.json").read_text()),
             (HERE / "diagnostic_protocol.md", (HERE / "diagnostic_protocol.md").read_text())]
    cited = set()
    for path, text in texts:
        for tok in re.findall(r"0800[0-9A-Fa-f]{4}", text):
            cited.add(int(tok, 16))
    unknown = sorted(va for va in cited if va not in rows and va not in allowed_data and va != BASE)
    need(not unknown, "uncited/unknown firmware addresses: " + ", ".join(f"{x:08X}" for x in unknown))
    print(f"PASS citations: {len(cited)} distinct 0800xxxx addresses in report/evidence/protocol all resolve to listing or allowed flash data")


if __name__ == "__main__":
    for path in ("report.md", "diagnostic_protocol.md", "evidence.json"):
        need((HERE / path).is_file(), f"missing {path}")
    check_digests()
    check_snapshot()
    check_old_export()
    check_firmware()
    check_citations()
    print("PASS all offline H3-diagnosis gates; 0 live commands, 0 device accesses")
