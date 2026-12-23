#!/usr/bin/env python3
"""Read literal-pool constants from flash_64k for Bank04/EQ paths."""
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FW = (ROOT / "input/flash_64k.bin").read_bytes()


def u32(va):
    return struct.unpack_from("<I", FW, va - 0x08000000)[0]


groups = {
    "template_ptr_table_08007998": [0x08007998 + 4 * i for i in range(12)],
    "template_ptrs_08008430": [0x08008430 + 4 * i for i in range(20)],
    "usb_a1_literals_0800a5b4": [0x0800a5b4 + 4 * i for i in range(18)],
    "preset_ctl_080077f8": [0x080077f8 + 4 * i for i in range(5)],
    "r31_tables_0800b590": [0x0800b590 + 4 * i for i in range(16)],
    "a2_literals_0800ad20": [0x0800ad20 + 4 * i for i in range(16)],
    "a2_literals_0800ac30": [0x0800ac30 + 4 * i for i in range(12)],
    "serializer_080099f0": [0x080099f0 + 4 * i for i in range(8)],
    "bulk_08008a58": [0x08008a58 + 4 * i for i in range(6)],
}
for name, addrs in groups.items():
    print("==", name)
    for a in addrs:
        try:
            v = u32(a)
        except Exception:
            continue
        print(f"  {a:08x}: {v:08x}")
