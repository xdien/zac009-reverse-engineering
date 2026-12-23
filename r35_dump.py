#!/usr/bin/env python3
"""Dump r34/r35 (Bank 04 offset 0x110/0x118) from all local sources and verify structure.

Sources: export-01 bank-04 (mode 02), preset-mode4 bank-04 (mode 04),
         flash_64k template (0x0800C58E + i*0x128, i=0..9),
         backup manifest (mode 02) cross-check,
         plus Bank 03 template blocks (0x0800D23E block0, 0x0800D11E others) for context.
Read-only, offline.
"""
import hashlib, json
from pathlib import Path

ROOT = Path(__file__).resolve().parent

def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

b4_m2 = (ROOT / 'python-zac009/export-01/bank-04.bin').read_bytes()
b4_m4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
fw = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000

print('sha256 export-01/bank-04 :', sha(ROOT / 'python-zac009/export-01/bank-04.bin'))
print('sha256 preset-mode4/bank-04:', sha(ROOT / 'preset-mode4/bank-04.bin'))
print('sha256 input/flash_64k.bin :', sha(ROOT / 'input/flash_64k.bin'))
print('sha256 listing.tsv        :', sha(ROOT / 'verified-run/evidence/listing.tsv'))

tpl = []
for i in range(10):
    off = 0x0800C58E - BASE + i * 0x128
    tpl.append(fw[off:off + 296])

# backup (mode 02) cross-check from manifest
man = json.loads((ROOT / 'backup-20261222-203654/manifest.json').read_text())
print('\nbackup manifest keys:', list(man.keys())[:10])

def blk(b, i):
    return b[i * 296:(i + 1) * 296]

def show(name, blocks):
    print(f'\n=== {name} ===')
    print('blk | r34 (hex)         | u16: id, a, b, c6, c7        | r35 (hex)         | u16: v, x, y, b6, b7')
    for i, b in enumerate(blocks):
        r34 = b[0x110:0x118]
        r35 = b[0x118:0x120]
        u34 = [int.from_bytes(r34[k:k+2], 'little') for k in (0, 2, 4)] + [r34[6], r34[7]]
        u35 = [int.from_bytes(r35[k:k+2], 'little') for k in (0, 2, 4)] + [r35[6], r35[7]]
        print(f'H{i+1:<2d} | {r34.hex(" ")} | {u34} | {r35.hex(" ")} | {u35}')

show('mode 02 (export-01)', [blk(b4_m2, i) for i in range(10)])
show('mode 04 (preset-mode4)', [blk(b4_m4, i) for i in range(10)])
show('template flash (0x0800C58E)', tpl)

# Bank03 template (288-byte blocks) — context only
print('\n=== Bank 03 template (context) ===')
for name, va in [('block0', 0x0800D23E), ('block1', 0x0800D11E)]:
    off = va - BASE
    seg = fw[off:off + 288]
    print(f'{name} @{va:08x}: r31={seg[0xF8:0x100].hex(" ")} r32={seg[0x100:0x108].hex(" ")} '
          f'r33={seg[0x108:0x110].hex(" ")} rec34={seg[0x110:0x118].hex(" ")} rec35={seg[0x118:0x120].hex(" ")} '
          f'last_ascii={seg[0x118:0x120]!r}')

# structural checks
print('\n=== Structural checks (30 Bank04 samples + 10 template) ===')
allb = [(f'm2-H{i+1}', blk(b4_m2, i)) for i in range(10)] + \
       [(f'm4-H{i+1}', blk(b4_m4, i)) for i in range(10)] + \
       [(f'tpl-H{i+1}', tpl[i]) for i in range(10)]
tail34 = {b[0x110 + k] for _, b in allb for k in range(2, 8)}
print('r34 bytes[2:8] distinct tuples:', sorted({b[0x112:0x118].hex() for _, b in allb}))
print('r35 bytes[1:7] distinct tuples:', sorted({b[0x119:0x11F].hex() for _, b in allb}))
print('r35[2:6] == r34[2:6] in all samples:', all(b[0x11A:0x11E] == b[0x112:0x116] for _, b in allb))
print('r34[6] values:', sorted({b[0x116] for _, b in allb}), ' r34[7]:', sorted({b[0x117] for _, b in allb}))
print('r35[6] values:', sorted({b[0x11E] for _, b in allb}))
print('r35[7] values by source:', sorted({(name.split("-")[0], b[0x11F]) for name, b in allb}))
print('mode02 r35[7] per block:', [blk(b4_m2, i)[0x11F] for i in range(10)])
print('mode04 r35[7] per block:', [blk(b4_m4, i)[0x11F] for i in range(10)])
print('template r35[7] per block:', [tpl[i][0x11F] for i in range(10)])
print('mode02 r34[0:2] u16:', [int.from_bytes(blk(b4_m2, i)[0x110:0x112], 'little') for i in range(10)])
print('mode04 r34[0:2] u16:', [int.from_bytes(blk(b4_m4, i)[0x110:0x112], 'little') for i in range(10)])
print('template r34[0:2] u16:', [int.from_bytes(tpl[i][0x110:0x112], 'little') for i in range(10)])
print('mode02 blocks with r35 form B:', [i + 1 for i in range(10) if blk(b4_m2, i)[0x118:0x120] == bytes.fromhex('0000010000000001')])
print('mode04 blocks with r35 form B:', [i + 1 for i in range(10) if blk(b4_m4, i)[0x118:0x120] == bytes.fromhex('0000010000000001')])
print('template blocks with r35 form B:', [i + 1 for i in range(10) if tpl[i][0x118:0x120] == bytes.fromhex('0000010000000001')])
print('mode02 vs mode04 r34 equal all blocks:', all(blk(b4_m2, i)[0x110:0x118] == blk(b4_m4, i)[0x110:0x118] for i in range(10)))
print('mode02 vs mode04 r35 equal blocks:', [i + 1 for i in range(10) if blk(b4_m2, i)[0x118:0x120] == blk(b4_m4, i)[0x118:0x120]])
print('template vs mode04 r34 equal blocks:', [i + 1 for i in range(10) if tpl[i][0x110:0x118] == blk(b4_m4, i)[0x110:0x118]])
