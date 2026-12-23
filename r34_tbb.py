#!/usr/bin/env python3
"""Decode UART1 panel A1/A2 TBB tables + subcommand map."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
fw = (ROOT / 'input/flash_64k.bin').read_bytes()

def tbb(addr, n, label):
    pc = addr + 4
    off = pc - 0x08000000
    tbl = fw[off:off + n]
    print(f'{label}: TBB at 0x{addr:08x}, pc=0x{pc:08x}, entries={n}')
    out = {}
    for i, x in enumerate(tbl):
        tgt = pc + 2 * x
        out[i] = tgt
        print(f'  sub 0x{i:02x} -> 0x{tgt:08x}')
    return out

a1 = tbb(0x0800B1CC, 36, 'A1(panel write)')
print()
a2 = tbb(0x0800AE0A, 8, 'A2(panel read)')
