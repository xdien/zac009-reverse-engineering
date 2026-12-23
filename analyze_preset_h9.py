#!/usr/bin/env python3
"""H9 special-case inspection + pairwise record diffs for both modes."""
BL = 296
ROOT = '/home/xdien/.hermes/cache/scratch/zac009'
M2 = f'{ROOT}/python-zac009/export-01/bank-04.bin'
M4 = '/tmp/preset-mode4/bank-04.bin'
m2 = open(M2, 'rb').read()
m4 = open(M4, 'rb').read()


def blk(d, i):
    return d[i * BL:(i + 1) * BL]


def rec(b, r):
    return b[r * 8:(r + 1) * 8]


for tag, d in (('mode02', m2), ('mode04', m4)):
    print('=' * 70)
    print(f'{tag}: H9 r00..r30')
    b = blk(d, 8)
    for r in range(31):
        print(f'  r{r:02d}: {rec(b, r).hex(" ")}')
    print(f'{tag}: pairwise diffs r00..r30')
    for i in range(10):
        row = []
        for j in range(10):
            a, c = blk(d, i), blk(d, j)
            row.append(f'{sum(1 for r in range(31) if rec(a, r) != rec(c, r)):2d}')
        print(f'  H{i + 1}: ' + ' '.join(row))

print('=' * 70)
print('r32 as four u16 LE, both modes:')
for tag, d in (('mode02', m2), ('mode04', m4)):
    for i in range(10):
        v = blk(d, i)[0x100:0x108]
        u = [int.from_bytes(v[k:k + 2], 'little') for k in range(0, 8, 2)]
        print(f'  {tag} H{i + 1}: {v.hex(" ")}  -> {u}')

print('=' * 70)
print('r34 first two bytes (as u16) both modes:')
for tag, d in (('mode02', m2), ('mode04', m4)):
    print('  ' + tag + ': ' + ', '.join(str(int.from_bytes(blk(d, i)[0x110:0x112], 'little')) for i in range(10)))

print('=' * 70)
print('r35 as [u16,u16,u16,u8,u8] both modes:')
for tag, d in (('mode02', m2), ('mode04', m4)):
    for i in range(10):
        v = blk(d, i)[0x118:0x120]
        print(f'  {tag} H{i + 1}: {v.hex(" ")}  -> '
              f'id=0x{int.from_bytes(v[0:2], "little"):04X} a=0x{int.from_bytes(v[2:4], "little"):04X} '
              f'b=0x{int.from_bytes(v[4:6], "little"):04X} c={v[6]} d={v[7]}')
