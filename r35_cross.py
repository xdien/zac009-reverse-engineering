#!/usr/bin/env python3
"""Cross-checks: H7 vs H8 (mode04), H9/H10 exceptions, r34 id vs r32/r33/r31 flags."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
b4_m2 = (ROOT / 'python-zac009/export-01/bank-04.bin').read_bytes()
b4_m4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()

def blk(b, i):
    return b[i * 296:(i + 1) * 296]

print('mode04 H7 vs H8: differing byte offsets:',
      [hex(k) for k in range(296) if blk(b4_m4, 6)[k] != blk(b4_m4, 7)[k]])
print('mode04 H5..H10 r34/r35:')
for i in range(4, 10):
    b = blk(b4_m4, i)
    print(f'  H{i+1}: r34={b[0x110:0x118].hex(" ")} r35={b[0x118:0x120].hex(" ")} '
          f'r33={b[0x108:0x110].hex(" ")} r31[0]={b[0xF8]} r32={b[0x100:0x108].hex(" ")}')

print('\nmode02 H1..H10 summary (r34 id, r35, r33 nonzero lanes, r31[0], r32 hp/lp):')
for i in range(10):
    b = blk(b4_m2, i)
    lanes = [k for k in range(8) if b[0x108 + k] != 0]
    hp = int.from_bytes(b[0x100:0x102], 'little')
    lp = int.from_bytes(b[0x104:0x106], 'little')
    print(f'  H{i+1}: id={int.from_bytes(b[0x110:0x112],"little")} r35={b[0x118:0x120].hex(" ")} '
          f'lanes={lanes} r31[0]={b[0xF8]} hp={hp} lp={lp}')

print('\nmode04 summary:')
for i in range(10):
    b = blk(b4_m4, i)
    lanes = [k for k in range(8) if b[0x108 + k] != 0]
    hp = int.from_bytes(b[0x100:0x102], 'little')
    lp = int.from_bytes(b[0x104:0x106], 'little')
    print(f'  H{i+1}: id={int.from_bytes(b[0x110:0x112],"little")} r35={b[0x118:0x120].hex(" ")} '
          f'lanes={lanes} r31[0]={b[0xF8]} hp={hp} lp={lp}')
