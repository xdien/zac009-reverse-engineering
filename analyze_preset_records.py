#!/usr/bin/env python3
"""Dump r00..r30 (31 x 8-byte records) per channel and pairwise diffs for mode04/mode02."""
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


print('### mode04 r00..r30 records per channel')
for i in range(10):
    b = blk(m4, i)
    print(f'-- H{i + 1} --')
    for r in range(31):
        v = rec(b, r)
        if any(v):
            print(f'   r{r:02d}: {v.hex(" ")}')

print('\n### pairwise diffs in r00..r30 for mode04 (count of records differing)')
for i in range(10):
    row = []
    for j in range(10):
        a, c = blk(m4, i), blk(m4, j)
        n = sum(1 for r in range(31) if rec(a, r) != rec(c, r))
        row.append(f'{n:2d}')
    print(f'  H{i + 1}: ' + ' '.join(row))

print('\n### H7 vs H8 (mode04) differing records')
a, c = blk(m4, 6), blk(m4, 7)
for r in range(37):
    if rec(a, r) != rec(c, r):
        print(f'  r{r:02d}: H7={rec(a, r).hex(" ")}  H8={rec(c, r).hex(" ")}')

print('\n### H7 vs H5 (mode04) differing records')
a, c = blk(m4, 6), blk(m4, 4)
for r in range(37):
    if rec(a, r) != rec(c, r):
        print(f'  r{r:02d}: H7={rec(a, r).hex(" ")}  H5={rec(c, r).hex(" ")}')

print('\n### mode02: H3 vs H1 r00..r30 differing records (for reference)')
a, c = blk(m2, 2), blk(m2, 0)
for r in range(37):
    if rec(a, r) != rec(c, r):
        print(f'  r{r:02d}: H3={rec(a, r).hex(" ")}  H1={rec(c, r).hex(" ")}')
