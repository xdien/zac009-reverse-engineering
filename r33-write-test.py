#!/usr/bin/env python3
"""
r33-write-test.py — DRY-RUN ONLY proof-of-concept for ZAC-009 bank-04 record 33 (r33).

STATIC / OFFLINE ONLY. This script NEVER opens /dev/hidraw, never calls os.write on a
USB device and never sends any USB frame. All "write" functions build and validate
the frame that WOULD be sent, using a backup read from an offline export file.

Firmware evidence (VA = image VA in input/flash_64k.bin):
  - USB dispatch:        0x080097A4 (type 0xA1 -> 0x0800A1A0, 0xA2 -> 0x0800802C)
  - A1 handler:          0x0800A1A0; group 04 branch 0x0800A2D8 / 0x0800A368
  - live RAM bank 04:    0x20000DA6 (literal 0x08008450), block stride 0x128
  - record granularity:  record index = frame[9], offset = record*8, len = frame[12:14]
  - r33 = record 0x21 (33), block offset 0x108
  - slot 0, N<=8:        RAM write + immediate USART2 0x04/block/0x21 + dirty bit 0x20<<block
  - slot 0, N>=9:        firmware re-sends ALL 36 records -> do NOT use
  - slot 0, record 0x24: RAM only, no send, no dirty bit
  - slot 1..6:           writes 296-byte payload to EEPROM preset slot; no RAM/DSP
  - A1 write ACK:        type 0x51, length 0
  - EEPROM flush:        async (main loop 0x0800C1EC -> 0x080073F8(0)), ~21 main iterations
  - no r33 value validation/clamp in MCU; values observed only 0x00 and 0x64

Usage examples (all offline):
  python3 r33-write-test.py selftest
  python3 r33-write-test.py analyze --bank /tmp/preset-mode4/bank-04.bin
  python3 r33-write-test.py backup  --bank /tmp/preset-mode4/bank-04.bin --out r33-backup.json
  python3 r33-write-test.py plan-write --bank /tmp/preset-mode4/bank-04.bin \
          --block 0 --r33 "64 00 00 00 00 00 00 00"
  python3 r33-write-test.py plan-rollback --backup r33-backup.json --block 0
"""
import argparse
import hashlib
import json
import sys
import time
from dataclasses import dataclass, field
from functools import reduce
from operator import xor

SYNC = bytes.fromhex("77 77 77 ee")
REPORT_SIZE = 64
OVERHEAD = 16
ADDR = 0x01
SLOT_LIVE = 0x00
GROUP_04 = 0x04
R33_RECORD = 0x21          # 33 decimal
R33_OFFSET = R33_RECORD * 8  # 0x108
BLOCK_SIZE = 0x128         # 296
BANK04_BLOCKS = 10
BANK04_SIZE = BANK04_BLOCKS * BLOCK_SIZE  # 2960
ALLOWED_R33_DEFAULT = frozenset((0x00, 0x64))
APP_VERSION = b"MLPH-EV1.03"


class ProtocolError(ValueError):
    pass


def xor8(data: bytes) -> int:
    return reduce(xor, data, 0)


@dataclass(frozen=True)
class Frame:
    kind: int
    address: int
    slot: int
    group: int
    index: int
    selector: int
    echo: bytes = b"\x00\x00"
    payload: bytes = b""

    def __post_init__(self):
        fields = (self.kind, self.address, self.slot, self.group, self.index, self.selector)
        if any(type(x) is not int or not 0 <= x <= 255 for x in fields):
            raise ValueError("header fields must be unsigned bytes")
        if not isinstance(self.echo, bytes) or len(self.echo) != 2:
            raise ValueError("echo must be exactly 2 bytes")
        if not isinstance(self.payload, bytes) or len(self.payload) > 400:
            # 0x200003F2 buffer ends at 0x20000592: 416 bytes total -> N <= 400.
            raise ValueError("payload must be bytes, N <= 400 (firmware RX buffer)")

    @property
    def response_key(self) -> bytes:
        return bytes((self.address, self.slot, self.group, self.index, self.selector)) + self.echo


def encode_frame(frame: Frame) -> bytes:
    body = bytes((frame.kind,)) + frame.response_key + len(frame.payload).to_bytes(2, "little") + frame.payload
    return SYNC + body + bytes((xor8(body), 0xAA))


def encode_reports(frame: Frame):
    raw = encode_frame(frame)
    return tuple(raw[i:i + REPORT_SIZE].ljust(REPORT_SIZE, b"\0")
                 for i in range(0, len(raw), REPORT_SIZE))


def decode_frame(data: bytes) -> Frame:
    if len(data) < OVERHEAD or data[:4] != SYNC:
        raise ProtocolError("bad sync/truncated")
    n = int.from_bytes(data[12:14], "little")
    if len(data) != n + OVERHEAD:
        raise ProtocolError("length mismatch")
    if data[-1] != 0xAA:
        raise ProtocolError("bad terminator")
    if xor8(data[4:-2]) != data[-2]:
        raise ProtocolError("bad XOR")
    return Frame(*data[4:10], data[10:12], data[14:-2])


class OfflineBank:
    """Bank-04 data from a validated offline export file; never touches a device."""

    def __init__(self, path: str):
        with open(path, "rb") as fh:
            data = fh.read()
        if len(data) != BANK04_SIZE:
            raise ValueError(f"expected {BANK04_SIZE} bytes (10 blocks x 296), got {len(data)}")
        self.path = path
        self.data = data
        self.sha256 = hashlib.sha256(data).hexdigest()

    def block(self, output_index: int) -> bytes:
        if type(output_index) is not int or not 0 <= output_index < BANK04_BLOCKS:
            raise ValueError("output_index/block must be 0..9 (block 10 corrupts name table)")
        return self.data[output_index * BLOCK_SIZE:(output_index + 1) * BLOCK_SIZE]


@dataclass
class WritePlan:
    output_index: int
    old_r33: bytes
    new_r33: bytes
    record: int
    record_offset: int
    ram_address: int
    frame: bytes
    report: bytes
    expected_ack: bytes
    checks: list = field(default_factory=list)
    dry_run: bool = True

    def as_dict(self):
        return {
            "dry_run": True,
            "output_index": self.output_index,
            "record": self.record,
            "record_offset": hex(self.record_offset),
            "ram_address": hex(self.ram_address),
            "old_r33": self.old_r33.hex(" "),
            "new_r33": self.new_r33.hex(" "),
            "frame_hex": self.frame.hex(" "),
            "report_hex": self.report.hex(" "),
            "expected_ack_hex": self.expected_ack.hex(" "),
            "checks": self.checks,
            "note": "DRY RUN: frame built only; nothing was sent to USB/USART",
        }


def read_r33(output_index: int, bank: OfflineBank):
    """Return (r33_bytes, full_block) from offline data."""
    block = bank.block(output_index)
    return block[R33_OFFSET:R33_OFFSET + 8], block


def _validate_r33(r33_bytes, allowed):
    if not isinstance(r33_bytes, (bytes, bytearray)):
        raise ValueError("r33 must be bytes")
    r33_bytes = bytes(r33_bytes)
    if len(r33_bytes) != 8:
        raise ValueError("r33 must be exactly 8 bytes (N=8); N>=9 makes firmware resend all 36 records")
    bad = sorted(set(r33_bytes) - set(allowed))
    if bad:
        raise ValueError(f"r33 values {bad} outside allowed set {sorted(allowed)}")
    return r33_bytes


def build_r33_write_frame(output_index: int, r33_bytes: bytes, allowed=ALLOWED_R33_DEFAULT):
    """Build the A1 frame for r33 (record 0x21) of block `output_index`. No I/O."""
    r33_bytes = _validate_r33(r33_bytes, allowed)
    if type(output_index) is not int or not 0 <= output_index < BANK04_BLOCKS:
        raise ValueError("output_index/block must be 0..9 (block 10 corrupts name table)")
    frame = Frame(0xA1, ADDR, SLOT_LIVE, GROUP_04, output_index, R33_RECORD, b"\x00\x00", r33_bytes)
    return frame


def expected_ack_for(request: Frame) -> bytes:
    """ACK 0x51, len 0, echo 7-byte header of request + xor + AA."""
    ack = Frame(0x51, request.address, request.slot, request.group, request.index,
                request.selector, request.echo, b"")
    return encode_frame(ack)


def _apply_to_block(block: bytes, r33_bytes: bytes) -> bytes:
    out = bytearray(block)
    out[R33_OFFSET:R33_OFFSET + 8] = r33_bytes
    return bytes(out)


def write_r33(output_index: int, r33_bytes: bytes, bank: OfflineBank,
              allowed=ALLOWED_R33_DEFAULT) -> WritePlan:
    """
    DRY-RUN. Validate + build frame + verify hypothetical post-state. Does NOT send.
    (A real transport send is intentionally not implemented in this script.)
    """
    r33_ok = _validate_r33(r33_bytes, allowed)
    old_r33, block = read_r33(output_index, bank)
    req = build_r33_write_frame(output_index, r33_ok, allowed)
    frame_bytes = encode_frame(req)
    reports = encode_reports(req)
    if len(reports) != 1:
        raise AssertionError("r33 write must fit exactly one 64-byte report")

    # Hypothetical post-state verification: only 8 bytes at 0x108 change.
    new_block = _apply_to_block(block, r33_ok)
    diffs = [i for i, (a, b) in enumerate(zip(block, new_block)) if a != b]
    if any(not R33_OFFSET <= i < R33_OFFSET + 8 for i in diffs):
        raise AssertionError(f"unexpected diff outside r33: {diffs}")
    if new_block[R33_OFFSET:R33_OFFSET + 8] != r33_ok:
        raise AssertionError("hypothetical r33 mismatch")

    checks = [
        "block in 0..9",
        "record == 0x21 (33), offset 0x108",
        "payload length == 8",
        "r33 bytes in allowed set",
        "frame XOR valid (self-check via decode_frame)",
        "frame fits one 64-byte HID report",
        "hypothetical diff confined to 0x108..0x10f",
    ]
    # Self-validate built frame.
    rt = decode_frame(frame_bytes)
    if (rt.kind, rt.group, rt.index, rt.selector, rt.payload) != \
            (0xA1, GROUP_04, output_index, R33_RECORD, r33_ok):
        raise AssertionError("round-trip frame mismatch")

    return WritePlan(output_index=output_index, old_r33=old_r33, new_r33=r33_ok,
                     record=R33_RECORD, record_offset=R33_OFFSET,
                     ram_address=0x20000DA6 + output_index * BLOCK_SIZE + R33_OFFSET,
                     frame=frame_bytes, report=reports[0],
                     expected_ack=expected_ack_for(req), checks=checks)


def backup_r33(bank: OfflineBank, out_path: str):
    """Offline backup: extract every block + r33 from offline bank data."""
    blocks = []
    for i in range(BANK04_BLOCKS):
        blk = bank.block(i)
        r33, _ = read_r33(i, bank)
        blocks.append({
            "output_index": i,
            "block_hex": blk.hex(),
            "r33_hex": r33.hex(" "),
            "sha256": hashlib.sha256(blk).hexdigest(),
        })
    payload = {
        "schema": "zac009-r33-backup-v1",
        "created_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "source": bank.path,
        "source_sha256": bank.sha256,
        "block_size": BLOCK_SIZE,
        "r33_offset": hex(R33_OFFSET),
        "app_version_expected": APP_VERSION.decode(),
        "blocks": blocks,
        "note": "Offline backup derived from export file; no device access.",
    }
    with open(out_path, "w") as fh:
        json.dump(payload, fh, indent=2)
    return payload


def rollback_r33(backup: dict, bank: OfflineBank, outputs=None,
                 allowed=ALLOWED_R33_DEFAULT):
    """
    DRY-RUN rollback: build r33 write frames that restore the backup r33 values.
    Returns list of WritePlan (one per requested output).
    """
    if backup.get("schema") != "zac009-r33-backup-v1":
        raise ValueError("unsupported backup schema")
    if len(backup.get("blocks", [])) != BANK04_BLOCKS:
        raise ValueError("backup must contain 10 blocks")
    if outputs is None:
        outputs = range(BANK04_BLOCKS)
    plans = []
    for i in outputs:
        entry = backup["blocks"][i]
        if int(entry["output_index"]) != i:
            raise ValueError("backup block order mismatch")
        if hashlib.sha256(bytes.fromhex(entry["block_hex"])).hexdigest() != entry["sha256"]:
            raise ValueError(f"backup sha256 mismatch at block {i}")
        r33 = bytes.fromhex(entry["r33_hex"].replace(" ", ""))
        plans.append(write_r33(i, r33, bank, allowed))
    return plans


# ------------------------------- CLI -----------------------------------------

def _resolve_default_bank():
    for p in ("/tmp/preset-mode4/bank-04.bin", "preset-mode4/bank-04.bin",
              "python-zac009/export-01/bank-04.bin"):
        try:
            open(p, "rb").close()
            return p
        except OSError:
            continue
    raise SystemExit("no offline bank file found; pass --bank <file> (2960 bytes)")


def _parse_r33(text):
    parts = text.replace(",", " ").split()
    if len(parts) != 8:
        raise SystemExit("r33 needs exactly 8 bytes, e.g. '64 00 00 00 00 00 00 00'")
    try:
        return bytes(int(p, 16) for p in parts)
    except ValueError as e:
        raise SystemExit(f"bad r33 byte: {e}")


def _find_bank(path):
    candidates = ([path] if path else []) + [
        "/tmp/preset-mode4/bank-04.bin", "preset-mode4/bank-04.bin"]
    for p in candidates:
        try:
            open(p, "rb").close()
            return OfflineBank(p)
        except OSError:
            continue
    raise SystemExit("no offline mode-04 bank found; pass --bank <bank-04.bin> (2960 bytes)")


def cmd_selftest(args):
    mode04 = _find_bank(args.bank)
    mode02 = OfflineBank("python-zac009/export-01/bank-04.bin")
    print("offline banks:")
    print(f"  mode04 {mode04.sha256} ({mode04.path})")
    print(f"  mode02 {mode02.sha256} ({mode02.path})")
    assert mode04.sha256 == "7f615bd046db2df4b8924eb261c8304f2520ea84a137afb828f38d9df1571a0e"
    assert mode02.sha256 == "f11f8713d85faef971c1391476781f3b3a81c2d93cea28926f92a12c0b61ad72"

    # extract r33 for all outputs
    for name, bank in (("mode04", mode04), ("mode02", mode02)):
        vals = set()
        for i in range(BANK04_BLOCKS):
            r, _ = read_r33(i, bank)
            vals |= set(r)
        print(f"  {name} distinct r33 bytes = {sorted(vals)}")
        assert vals <= set(ALLOWED_R33_DEFAULT)

    # plan a flip of H1 r33: lane0 0x64 -> 0x00, lane1 0x00 -> 0x64 (mode 04)
    new = bytes.fromhex("00 64 00 00 00 00 00 00")
    plan = write_r33(0, new, mode04)
    print("example write plan (H1, block 0):")
    print("  frame:", plan.frame.hex(" "))
    print("  ack  :", plan.expected_ack.hex(" "))
    print("  ram  :", hex(plan.ram_address))
    assert plan.frame.hex(" ") == ("77 77 77 ee a1 01 00 04 00 21 00 00 08 00 "
                                   + "00 64 00 00 00 00 00 00 " + f"{xor8(plan.frame[4:-2]):02x} aa")
    assert len(plan.report) == 64
    assert abs(sum(1 for a, b in zip(plan.old_r33, plan.new_r33) if a != b)) == 2

    # guards
    for bad in (b"\x00" * 7, b"\x00" * 9, b"\x32" * 8, b"\x01" * 8):
        try:
            write_r33(0, bad, mode04)
        except ValueError:
            pass
        else:
            raise AssertionError(f"guard failed for {bad.hex()}")
    for bad_block in (-1, 10, 999):
        try:
            write_r33(bad_block, b"\x00" * 8, mode04)
        except ValueError:
            pass
        else:
            raise AssertionError("block guard failed")

    # backup + rollback round-trip
    tmp = "/tmp/r33-selftest-backup.json"
    backup_r33(mode04, tmp)
    with open(tmp) as fh:
        bk = json.load(fh)
    plans = rollback_r33(bk, mode04, outputs=[0], allowed=frozenset((0x00, 0x64)))
    assert plans[0].new_r33 == read_r33(0, mode04)[0]
    assert plans[0].frame == write_r33(0, read_r33(0, mode04)[0], mode04).frame
    print("selftest OK: no device was opened; all writes are dry-run plans")


def cmd_analyze(args):
    bank = OfflineBank(args.bank or _resolve_default_bank())
    print(f"bank {bank.path} sha256={bank.sha256}")
    for i in range(BANK04_BLOCKS):
        r33, blk = read_r33(i, bank)
        r34 = blk[0x110:0x118]
        print(f"  H{i + 1:<2} block={i} r33={r33.hex(' ')}  r34={r34.hex(' ')}")
    return 0


def cmd_backup(args):
    bank = OfflineBank(args.bank or _resolve_default_bank())
    out = args.out or f"r33-backup-{time.strftime('%Y%m%d-%H%M%S')}.json"
    payload = backup_r33(bank, out)
    print(f"wrote {out} ({len(payload['blocks'])} blocks, source sha256 {payload['source_sha256']})")
    return 0


def cmd_plan_write(args):
    bank = OfflineBank(args.bank or _resolve_default_bank())
    r33 = _parse_r33(args.r33)
    allowed = frozenset(range(256)) if args.allow_experimental else ALLOWED_R33_DEFAULT
    plan = write_r33(args.block, r33, bank, allowed)
    print(json.dumps(plan.as_dict(), indent=2))
    return 0


def cmd_plan_rollback(args):
    bank = OfflineBank(args.bank or _resolve_default_bank())
    with open(args.backup) as fh:
        bk = json.load(fh)
    outputs = [args.block] if args.block is not None else None
    plans = rollback_r33(bk, bank, outputs=outputs, allowed=frozenset(ALLOWED_R33_DEFAULT))
    print(json.dumps([p.as_dict() for p in plans], indent=2))
    return 0


def main(argv=None):
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--bank", help="offline bank-04.bin (2960 bytes)")

    p = argparse.ArgumentParser(description="DRY-RUN ONLY r33 write planner (offline)")
    sub = p.add_subparsers(dest="cmd", required=True)

    sp = sub.add_parser("selftest", parents=[common], help="run offline self-tests")
    sp.set_defaults(func=cmd_selftest)

    sp = sub.add_parser("analyze", parents=[common], help="show r33/r34 for all 10 blocks")
    sp.set_defaults(func=cmd_analyze)

    sp = sub.add_parser("backup", parents=[common], help="write offline JSON backup")
    sp.add_argument("--out", help="output JSON path")
    sp.set_defaults(func=cmd_backup)

    sp = sub.add_parser("plan-write", parents=[common], help="build/validate A1 frame (no send)")
    sp.add_argument("--block", type=int, required=True, help="output index 0..9 (H1..H10)")
    sp.add_argument("--r33", required=True, help="8 bytes hex, space separated")
    sp.add_argument("--allow-experimental", action="store_true",
                    help="allow values other than 0x00/0x64 (UNVERIFIED on DSP)")
    sp.set_defaults(func=cmd_plan_write)

    sp = sub.add_parser("plan-rollback", parents=[common], help="build frames to restore backup r33 (no send)")
    sp.add_argument("--backup", required=True)
    sp.add_argument("--block", type=int, default=None)
    sp.set_defaults(func=cmd_plan_rollback)

    args = p.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
