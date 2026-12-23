#!/usr/bin/env python3
"""ZAC-009 preset analysis: corrected offsets, flash template comparison, pattern table."""
import hashlib
import json
import os

BL = 296
ROOT = '/home/xdien/.hermes/cache/scratch/zac009'
MODE4 = '/tmp/preset-mode4/bank-04.bin'
MODE2 = f'{ROOT}/python-zac009/export-01/bank-04.bin'
FLASH = f'{ROOT}/input/flash_64k.bin'

REGIONS = [('r31', 0xF8), ('r32', 0x100), ('r33', 0x108), ('r34', 0x110), ('r35', 0x118), ('r36', 0x120)]


def sha(p):
    return hashlib.sha256(open(p, 'rb').read()).hexdigest()


def load(p):
    return open(p, 'rb').read()


def blocks(data):
    return [data[i * BL:(i + 1) * BL] for i in range(10)]


def lanes(b):
    """r33 8 lanes rendered as source indices with nonzero value."""
    r = b[0x108:0x110]
    return [i for i, v in enumerate(r) if v] or ['-']


def fmt_lanes(b):
    r = b[0x108:0x110]
    s = ''.join('#' if v else '.' for v in r)
    vals = sorted(set(v for v in r if v))
    return f'{s}' + (f' (val={"/".join("%02X" % v for v in vals)})' if vals else '')


def main():
    m2 = load(MODE2)
    m4 = load(MODE4)
    b2, b4 = blocks(m2), blocks(m4)

    print('### HASHES')
    for name, p in (('mode02 export-01', MODE2), ('mode04 /tmp/preset-mode4', MODE4), ('flash_64k', FLASH)):
        print(f'  {name}: {sha(p)}')

    print('\n### SIDE-BY-SIDE per channel (H1..H10)')
    hdr = ('ch', 'r33 mode02', 'r33 mode04', 'r31+0 02/04', 'r31+6 02/04', 'r35+7 02/04',
           'r35[0:6] 02', 'r35[0:6] 04')
    print('  ' + ' | '.join(hdr))
    for i in range(10):
        a, b = b2[i], b4[i]
        print('  ' + ' | '.join([
            f'H{i + 1}',
            f'{a[0x108:0x110].hex(" ")}',
            f'{b[0x108:0x110].hex(" ")}',
            f'{a[0xF8]}/{b[0xF8]}',
            f'{a[0xFE]}/{b[0xFE]}',
            f'{a[0x11F]}/{b[0x11F]}',
            a[0x118:0x11E].hex(' '),
            b[0x118:0x11E].hex(' '),
        ]))

    print('\n### r31 / r32 / r34 / r35 / r36 full dumps both modes')
    for name, bs in (('mode02', b2), ('mode04', b4)):
        print(f'-- {name} --')
        for i, b in enumerate(bs):
            print(f'  H{i + 1}: r31={b[0xF8:0x100].hex(" ")} r32={b[0x100:0x108].hex(" ")} '
                  f'r33={b[0x108:0x110].hex(" ")} r34={b[0x110:0x118].hex(" ")} '
                  f'r35={b[0x118:0x120].hex(" ")} r36={b[0x120:0x128].hex(" ")}')

    print('\n### DIFF SUMMARY (per channel, non-r33 regions only)')
    for i in range(10):
        a, b = b2[i], b4[i]
        diffs = [j for j in range(BL) if a[j] != b[j]]
        reg = {}
        for rn, s in REGIONS:
            reg[rn] = sum(1 for j in diffs if s <= j < s + 8)
        reg['r00-r30'] = sum(1 for j in diffs if j < 0xF8)
        print(f'  H{i + 1}: total={len(diffs)} ' + ' '.join(f'{k}={v}' for k, v in reg.items()))

    print('\n### MODE04 vs FLASH factory template search')
    fl = load(FLASH)
    # find occurrences of the mode04 r31 signature and r35 signature
    for pat_name, pat in (
        ('r31 mode04 01 00 58 02 00 00 00 06', bytes.fromhex('0100580200000006')),
        ('r35 mode04 a4 01 38 00 f4 01 00 01', bytes.fromhex('a4013800f4010001')),
        ('r33 mode04 blk4 all64', bytes.fromhex('6464646464646464')),
    ):
        idx = []
        start = 0
        while True:
            k = fl.find(pat, start)
            if k < 0:
                break
            idx.append(k)
            start = k + 1
        print(f'  {pat_name}: {len(idx)} hits, first={[hex(x) for x in idx[:12]]}')

    # factory template block ptrs from 0800799c literal table: read from flash directly around
    # verify if mode04 blocks match flash templates byte-for-byte
    # find a 296-byte window at hits of the mode04 block0 r33 pattern
    if os.path.exists(FLASH):
        b0 = b4[0]
        hits = []
        start = 0
        while True:
            k = fl.find(b0, start)
            if k < 0:
                break
            hits.append(k)
            start = k + 1
        print(f'  full mode04 block H1 (296B) matches in flash: {[hex(h) for h in hits]}')
        hits2 = []
        start = 0
        while True:
            k = fl.find(b2[0], start)
            if k < 0:
                break
            hits2.append(k)
            start = k + 1
        print(f'  full mode02 block H1 (296B) matches in flash: {[hex(h) for h in hits2]}')

    print('\n### MANIFEST compare')
    for tag, mp in (('mode02', f'{ROOT}/python-zac009/export-01/manifest.json'),
                    ('mode04', '/tmp/preset-mode4/manifest.json')):
        j = json.load(open(mp))
        print(f'  {tag}: utc={j.get("utc_started")} source={j.get("source")} '
              f'bank04_sha={j["banks"]["04"]["sha256"][:16]} complete={j.get("complete")}')


if __name__ == '__main__':
    main()
