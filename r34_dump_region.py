#!/usr/bin/env python3
"""Dump flash data region 0x0800D11E..0x0800D480 and inspect structure."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

a = 0x0800D11E
b = 0x0800D480
print(f'Region {a:08x}..{b:08x} len={b-a}')
for off in range(a, b, 16):
    chunk = fw[off - BASE: off - BASE + 16]
    print(f'{off:08x}  {chunk.hex(" ")}')
