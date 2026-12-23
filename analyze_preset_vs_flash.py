#!/usr/bin/env python3
"""Compare mode02/mode04 bank-04 blocks against the flash factory template blocks."""
import hashlib

BL = 296
ROOT = '/home/xdien/.hermes/cache/scratch/zac009'
M2 = f'{ROOT}/python-zac009/export-01/bank-04.bin'
M4 = '/tmp/preset-mode4/bank-04.bin'
FL = f'{ROOT}/input/flash_64k.bin'

m2 = open(M2, 'rb').read()
m4 = open(M4, 'rb').read()
fl = open(FL, 'rb').read()

# template block starts: r31 hits at 0xc686 + i*0x128, r31 at +0xF8
starts = [0xc686 - 0xF8 + i * 0x128 for i in range(10)]
print('flash template block starts:', [hex(s) for s in starts])
tmpl = [fl[s:s + BL] for s in starts]

for tag, data in (('mode02', m2), ('mode04', m4)):
    print('=' * 70)
    print(tag, 'vs flash template')
    for i in range(10):
        b = data[i * BL:(i + 1) * BL]
        t = tmpl[i]
        d = [j for j in range(BL) if b[j] != t[j]]
        print(f'  H{i + 1}: {len(d)} bytes differ' + (f' (first 0x{d[0]:02X}, last 0x{d[-1]:02X})' if d else ''))

print('=' * 70)
print('template r33 / r35 per block:')
for i, t in enumerate(tmpl):
    print(f'  H{i + 1}: r31={t[0xF8:0x100].hex(" ")} r33={t[0x108:0x110].hex(" ")} '
          f'r35={t[0x118:0x120].hex(" ")}')

print('=' * 70)
print('template r31 hits check; template-block sha vs mode04 sha per block')
for i in range(10):
    print(f'  H{i + 1}: tmpl={hashlib.sha256(tmpl[i]).hexdigest()[:12]} '
          f'm4={hashlib.sha256(m4[i * BL:(i + 1) * BL]).hexdigest()[:12]} '
          f'm2={hashlib.sha256(m2[i * BL:(i + 1) * BL]).hexdigest()[:12]}')
