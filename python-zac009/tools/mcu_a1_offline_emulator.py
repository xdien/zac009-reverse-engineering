#!/usr/bin/env python3
"""
Track D - isolated Unicorn harness for ZAC-009 (MLPH-EV1.03) USB A1 group 04.

What it does (OFFLINE_EMULATED, no hardware):
  1. Loads verified-run/input/flash_64k.bin at 0x08000000 and the provided
     verified-run/evidence/app_init_ram.bin snapshot at 0x20000000.
  2. Feeds a complete 64-byte USB HID report containing one A1 long frame
     (77 77 77 EE A1 ... XOR AA) through the real byte parser 0x08007D78
     (source=0) one byte at a time, exactly like the EP1 OUT callback does.
  3. Runs the real foreground dispatcher 0x080097A4, which validates XOR/AA,
     copies the frame into TX staging, and calls the real A1 write handler
     0x0800A1A0 with the parsed (slot, group, block, record, len, flag).
  4. Lets the real handler copy the 8 payload bytes into Bank04 RAM and call
     the real 5A serializer 0x080098EC -> 0x08009A4C -> 0x08009E64.
  5. Captures the bytes written to USART2 DR (0x40004404).

Stubbed (see STUBS / report):
  - 0x0800982C USB HID response builder: skipped (USB PMA hardware not modelled).
  - 0x08006B48 EEPROM page write: skipped.
  - 0x08007C34 preset-slot probe: returns 1 (avoids EEPROM/I2C path).
  - 0x40004400 USART2 SR: preloaded 0x40 (TC set) so the real polling loop
    in 0x08009D1C succeeds immediately.
  - Stack: SP = 0x20005000 (zeroed region just above the 0x5000 RAM snapshot).
"""
import argparse
import hashlib
import json
import os
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

from unicorn import (
    Uc,
    UC_ARCH_ARM,
    UC_MODE_THUMB,
    UC_HOOK_BLOCK,
    UC_HOOK_CODE,
    UC_HOOK_MEM_READ,
    UC_HOOK_MEM_WRITE,
    UcError,
)
from unicorn.arm_const import (
    UC_ARM_REG_LR,
    UC_ARM_REG_PC,
    UC_ARM_REG_SP,
    UC_ARM_REG_R0,
    UC_ARM_REG_R1,
    UC_ARM_REG_R2,
    UC_ARM_REG_R3,
)

_SCRIPT_PATH = Path(__file__).resolve()
_CANDIDATE_REPO = _SCRIPT_PATH.parents[2] if len(_SCRIPT_PATH.parents) > 2 else Path.cwd()
_REPO_ENV = os.environ.get("ZAC_REPO")
REPO = Path(_REPO_ENV) if _REPO_ENV else _CANDIDATE_REPO
if not (REPO / "verified-run/input/flash_64k.bin").is_file():
    REPO = Path("/home/xdien/workspaces/zac009-core-sdk")
FLASH_PATH = str(REPO / "verified-run/input/flash_64k.bin")
RAM_SNAPSHOT_PATH = str(REPO / "verified-run/evidence/app_init_ram.bin")
OUT_DIR = str(_SCRIPT_PATH.parent)

FLASH_BASE = 0x08000000
FLASH_SIZE = 0x10000
RAM_BASE = 0x20000000
RAM_SIZE = 0x6000
STACK_TOP = 0x20005000
SENTINEL = 0x0800FFF0  # emu_start 'until' address; LR points here
SENTINEL_LR = SENTINEL | 1

USART2_BASE = 0x40004400
USART2_SR = USART2_BASE + 0x00
USART2_DR = USART2_BASE + 0x04

BANK04_BASE = 0x20000DA6
BANK04_BLOCK_STRIDE = 0x128

SUPPORTED_REGS = None

STUBS = {
    0x0800982C: "usb_hid_response_builder",
    0x08006B48: "eeprom_page_write",
    0x08007C34: "preset_slot_probe",
}

TRACE_FUNCS = {
    0x08005B2C: "frame_xor_check",
    0x08007D78: "hid_ingress_parser",
    0x080097A4: "usb_a1_dispatcher",
    0x0800982C: "usb_hid_response_builder",
    0x080098EC: "usart2_5a_serializer",
    0x08009A4C: "usart2_byte_tx",
    0x08009D1C: "usart2_poll_tc",
    0x08009E64: "usart2_write_dr",
    0x0800A1A0: "a1_write_handler",
    0x0800A1E0: "a1_handler_group9_entry",
    0x0800A368: "a1_handler_group4_entry",
    0x0800618A: "delay_6000_after_tx_byte",
    0x0800614E: "delay_n_loops",
    0x08006B48: "eeprom_page_write",
    0x08007C34: "preset_slot_probe",
}


@dataclass
class RunResult:
    name: str
    record: int
    block: int
    payload_hex: str
    frame_hex: str
    usart2_bytes_hex: str = ""
    usart2_len: int = 0
    call_counts: dict = field(default_factory=dict)
    call_sequence: list = field(default_factory=list)
    block_path: list = field(default_factory=list)
    gate_reads: list = field(default_factory=list)
    gate_writes: list = field(default_factory=list)
    flag_writes: list = field(default_factory=list)
    bank04_writes: list = field(default_factory=list)
    bank04_record_after_hex: str = ""
    frame_ready_before: int = 0
    frame_ready_after_ingress: int = 0
    inputs_sha256: dict = field(default_factory=dict)
    tx_staging_hex: str = ""
    errors: list = field(default_factory=list)
    instructions_est: int = 0
    stub_hits: dict = field(default_factory=dict)


def build_a1_frame(record, payload, *, addr=1, slot=0, group=4, block=0,
                   byte10=0, byte11=0):
    n = len(payload)
    f = bytearray(16 + n)
    f[0:4] = bytes([0x77, 0x77, 0x77, 0xEE])
    f[4] = 0xA1
    f[5] = addr
    f[6] = slot
    f[7] = group
    f[8] = block
    f[9] = record
    f[10] = byte10
    f[11] = byte11
    f[12:14] = struct.pack("<H", n)
    f[14:14 + n] = payload
    x = 0
    for b in f[4:14 + n]:
        x ^= b
    f[14 + n] = x
    f[15 + n] = 0xAA
    return bytes(f)


class Harness:
    def __init__(self, flash, ram_snapshot, init_gate=0, init_slot=1,
                 init_flags=None, stub_usb=True, stub_eeprom=True,
                 stub_preset_probe=True):
        self.flash = flash
        self.ram_snapshot = ram_snapshot
        self.init_gate = init_gate
        self.init_slot = init_slot
        self.init_flags = init_flags or {}
        self.stub_usb = stub_usb
        self.stub_eeprom = stub_eeprom
        self.stub_preset_probe = stub_preset_probe
        self.reset()

    def reset(self):
        mu = Uc(UC_ARCH_ARM, UC_MODE_THUMB)
        mu.mem_map(FLASH_BASE, FLASH_SIZE)
        mu.mem_write(FLASH_BASE, self.flash)
        # Patch stub entry points IN EMULATED MEMORY ONLY (source flash untouched).
        # 0x0800982C usb_hid_response_builder : bx lr
        # 0x08006B48 eeprom_page_write       : bx lr
        # 0x08007C34 preset_slot_probe       : movs r0,#1 ; bx lr  (slot occupied)
        mu.mem_write(0x0800982C, bytes.fromhex("7047"))
        mu.mem_write(0x08006B48, bytes.fromhex("7047"))
        mu.mem_write(0x08007C34, bytes.fromhex("01207047"))
        mu.mem_map(RAM_BASE, RAM_SIZE)
        mu.mem_write(RAM_BASE, self.ram_snapshot)
        # peripheral page holding USART2
        mu.mem_map(0x40004000, 0x1000)
        # SR: TC (bit 0x40) already set -> 0x08009D1C polling returns 1
        mu.mem_write(USART2_SR, struct.pack("<H", 0x40))
        # Make the current preset slot zero (skip EEPROM restore when the probe returns 1).
        mu.mem_write(0x2000022F, bytes([self.init_slot & 0xFF]))
        mu.mem_write(0x200001C1, bytes([self.init_gate & 0xFF]))
        for a, v in self.init_flags.items():
            mu.mem_write(a, bytes([v & 0xFF]))
        mu.reg_write(UC_ARM_REG_SP, STACK_TOP)
        self.mu = mu

    def install(self, res: RunResult):
        mu = self.mu

        def on_entry(uc, address, size, user):
            name = TRACE_FUNCS[address]
            if address in STUBS:
                # stub entry was patched to `bx lr` (or movs r0,#1; bx lr)
                res.call_sequence.append(name)
                res.call_counts[name] = res.call_counts.get(name, 0) + 1
                res.stub_hits[name] = res.stub_hits.get(name, 0) + 1
                return
            res.call_sequence.append(name)
            res.call_counts[name] = res.call_counts.get(name, 0) + 1

        for addr in TRACE_FUNCS:
            mu.hook_add(UC_HOOK_CODE, on_entry, begin=addr, end=addr)

        # basic-block coverage in the handler + serializer + tx region
        def on_block(uc, address, size, user):
            res.block_path.append(address)

        mu.hook_add(UC_HOOK_BLOCK, on_block, begin=0x08009000, end=0x0800B200)

        # USART2 DR writes
        def on_dr_write(uc, access, address, size, value, user):
            res.usart2_bytes.append(value & 0xFF)

        res.usart2_bytes = []
        mu.hook_add(UC_HOOK_MEM_WRITE, on_dr_write,
                    begin=USART2_DR, end=USART2_DR + 1)

        # gate reads/writes
        def on_gate_read(uc, access, address, size, value, user):
            res.gate_reads.append({"pc": hex(uc.reg_read(UC_ARM_REG_PC))})

        def on_gate_write(uc, access, address, size, value, user):
            res.gate_writes.append({"pc": hex(uc.reg_read(UC_ARM_REG_PC)),
                                    "value": value & 0xFF})

        mu.hook_add(UC_HOOK_MEM_READ, on_gate_read,
                    begin=0x200001C1, end=0x200001C1)
        mu.hook_add(UC_HOOK_MEM_WRITE, on_gate_write,
                    begin=0x200001C1, end=0x200001C1)

        # flag area writes
        def on_flag_write(uc, access, address, size, value, user):
            res.flag_writes.append({
                "pc": hex(uc.reg_read(UC_ARM_REG_PC)),
                "addr": hex(address), "size": size,
                "value": value & ((1 << (size * 8)) - 1),
            })

        mu.hook_add(UC_HOOK_MEM_WRITE, on_flag_write,
                    begin=0x200001D0, end=0x20000250)

        # Bank04 block0 writes (handler payload copy)
        def on_bank_write(uc, access, address, size, value, user):
            res.bank04_writes.append({
                "pc": hex(uc.reg_read(UC_ARM_REG_PC)),
                "addr": hex(address), "size": size,
                "value": value & ((1 << (size * 8)) - 1),
            })

        mu.hook_add(UC_HOOK_MEM_WRITE, on_bank_write,
                    begin=BANK04_BASE,
                    end=BANK04_BASE + 10 * BANK04_BLOCK_STRIDE - 1)

    def feed_report(self, report64: bytes):
        """Call the real HID ingress parser 0x08007D78 for each report byte."""
        assert len(report64) == 64
        mu = self.mu
        # run parser 64 times: func(byte, source=0)
        for b in report64:
            # clear any stale LR; provide sentinel
            mu.reg_write(UC_ARM_REG_LR, SENTINEL_LR)
            # call 0x08007d78(byte, 0) via emu_start at function entry
            mu.reg_write(UC_ARM_REG_SP, STACK_TOP)
            # set argument registers using ctypes-free helper
            from unicorn.arm_const import UC_ARM_REG_R0, UC_ARM_REG_R1
            mu.reg_write(UC_ARM_REG_R0, b)
            mu.reg_write(UC_ARM_REG_R1, 0)
            mu.emu_start(0x08007D79, SENTINEL)

    def run_dispatcher(self, res: RunResult):
        from unicorn.arm_const import UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3
        mu = self.mu
        mu.reg_write(UC_ARM_REG_LR, SENTINEL_LR)
        mu.reg_write(UC_ARM_REG_SP, STACK_TOP)
        mu.reg_write(UC_ARM_REG_R0, 0)
        mu.reg_write(UC_ARM_REG_R1, 0)
        mu.reg_write(UC_ARM_REG_R2, 0)
        mu.reg_write(UC_ARM_REG_R3, 0)
        # 0x080097A4 is Thumb; pass odd address to set T state
        mu.emu_start(0x080097A5, SENTINEL)


def load_inputs():
    with open(FLASH_PATH, "rb") as fh:
        flash = fh.read()
    with open(RAM_SNAPSHOT_PATH, "rb") as fh:
        ram = fh.read()
    assert len(flash) == FLASH_SIZE, len(flash)
    assert len(ram) == 0x5000, len(ram)
    return flash, ram


def run_case(flash, ram, name, record, payload, *, init_gate=0,
             init_flags=None, byte10=0, slot=0, block=0, group=4):
    frame = build_a1_frame(record, payload, slot=slot, block=block,
                           group=group, byte10=byte10)
    report = frame + b"\x00" * (64 - len(frame))
    res = RunResult(name=name, record=record, block=block,
                    payload_hex=payload.hex(), frame_hex=frame.hex())
    res.inputs_sha256 = {
        "flash_64k.bin": hashlib.sha256(flash).hexdigest(),
        "app_init_ram.bin": hashlib.sha256(ram).hexdigest(),
    }
    h = Harness(flash, ram, init_gate=init_gate, init_slot=0,
                init_flags=init_flags)
    h.install(res)
    # inspect frame-ready flag before/after ingress
    res.frame_ready_before = h.mu.mem_read(0x20000162, 1)[0]
    try:
        h.feed_report(report)
        res.frame_ready_after_ingress = h.mu.mem_read(0x20000162, 1)[0]
        h.run_dispatcher(res)
    except UcError as exc:
        res.errors.append(f"UcError: {exc} pc={hex(h.mu.reg_read(UC_ARM_REG_PC))}")
    # post-run inspection
    res.usart2_bytes_hex = bytes(res.usart2_bytes).hex(" ")
    res.usart2_len = len(res.usart2_bytes)
    off = record * 8
    rec_bytes = h.mu.mem_read(BANK04_BASE + block * BANK04_BLOCK_STRIDE + off, 8)
    res.bank04_record_after_hex = bytes(rec_bytes).hex(" ")
    tx = h.mu.mem_read(0x20000592, 0x1A0)
    res.tx_staging_hex = bytes(tx[:0x30]).hex(" ")
    res.block_path = sorted(set(res.block_path))
    return res


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", help="optional path to write JSON results")
    args = ap.parse_args()
    flash, ram = load_inputs()
    cases = [
        # payloads are synthetic 8-byte representatives (all 8 bytes distinct)
        ("r17", 0x11, bytes.fromhex("1122334455667788"), 0, 0),
        ("r31", 0x1F, bytes.fromhex("a1b2c3d4e5f60718"), 0, 0),
        ("r35", 0x23, bytes.fromhex("0f1e2d3c4b5a6978"), 0, 0),
        # byte10 (handler param_6) == 1: handler pulses gate 0x200001C1
        ("r17_flag1", 0x11, bytes.fromhex("1122334455667788"), 1, 0),
        ("r31_flag1", 0x1F, bytes.fromhex("a1b2c3d4e5f60718"), 1, 0),
        ("r35_flag1", 0x23, bytes.fromhex("0f1e2d3c4b5a6978"), 1, 0),
        # Exact TEST-014/TEST-015 bank-2 r35 payloads (block 2, record 0x23)
        ("r35_block2_c8", 0x23, bytes.fromhex("c8003800f4010001"), 0, 2),
        ("r35_block2_a4", 0x23, bytes.fromhex("a4013800f4010001"), 0, 2),
        ("r35_block2_64", 0x23, bytes.fromhex("64003800f4010001"), 0, 2),
    ]
    results = []
    for name, rec, payload, b10, blk in cases:
        results.append(run_case(flash, ram, name, rec, payload,
                                byte10=b10, block=blk))
    # secondary: F gate pre-set to 1, same r35 frame
    results.append(run_case(flash, ram, "r35_gate1", 0x23,
                            bytes.fromhex("0f1e2d3c4b5a6978"), init_gate=1))
    # secondary: len=16 (>=9) triggers the bulk 36-record resend path
    results.append(run_case(flash, ram, "r00_len16_bulk", 0x00,
                            bytes.fromhex("00112233445566778899aabbccddeeff")))

    out = []
    for r in results:
        d = r.__dict__.copy()
        d["usart2_bytes"] = list(r.usart2_bytes)
        out.append(d)

    if args.out:
        with open(args.out, "w") as fh:
            json.dump(out, fh, indent=2)

    print("=== SUMMARY ===")
    for r in results:
        print(f"{r.name}: frame={r.frame_hex}")
        bh = r.usart2_bytes_hex
        if len(bh) > 200:
            bh = bh[:120] + " ... " + bh[-80:]
        print(f"  usart2[{r.usart2_len}] = {bh}")
        print(f"  bank04 = {r.bank04_record_after_hex}")
        print(f"  calls = {r.call_counts}")
        print(f"  gate_reads={len(r.gate_reads)} gate_writes={r.gate_writes}")
        print(f"  stub_hits = {r.stub_hits}")
        print(f"  blocks = {len(r.block_path)}")
        if r.errors:
            print(f"  ERRORS = {r.errors}")

    # Path comparison (block coverage) for base runs and flag1 runs
    base = {r.name: set(r.block_path) for r in results
            if r.name in ("r17", "r31", "r35", "r17_flag1", "r31_flag1", "r35_flag1")}
    print("\n=== PATH DIFF (block-coverage set) ===")
    names = list(base)
    for i in range(len(names)):
        for j in range(i + 1, len(names)):
            a, b = names[i], names[j]
            print(f"{a} vs {b}: only_{a}={sorted(hex(x) for x in base[a]-base[b])} "
                  f"only_{b}={sorted(hex(x) for x in base[b]-base[a])}")


if __name__ == "__main__":
    main()
