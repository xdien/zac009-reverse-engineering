#!/usr/bin/env python3
"""Offline binary differential helper for DCP680 preset / bank images.

Usage:
  python3 dcp_preset_diff.py baseline.bin candidate.bin [more.bin ...]
  python3 dcp_preset_diff.py --selftest

No sample preset file was available during the audit, so this script has NOT been
run on a real preset. --selftest only verifies the diff engine on synthetic bytes.
Optional: if files are exactly 296 bytes (one 296B bank block), offsets are annotated
with the layout proven in dcp680-296-buffer-map.md.
"""
import sys, json

LAYOUT296 = [
    (0x00, 0x48, 'r00-r08: 9x EQ band (freq u16, gain u16, Q u16, 2 pad)'),
    (0x48, 0xF8, 'r09-r30: no writer found in DCP680; reserved/zero'),
    (0xF8, 0xF9, 'r31+0: u8 from obj+0x1e61 (default 1)'),
    (0xF9, 0xFA, 'r31+1: u8 from obj+0x1e60 (default 0)'),
    (0xFA, 0xFC, 'r31+2: u16 gain raw (0.1dB, display raw*0.1-60), zero if FUN_004b16e0()!=0'),
    (0xFC, 0xFE, 'r31+4: u16 time (ms: <100 -> *0.1ms; >=100 -> raw-90 ms)'),
    (0xFE, 0xFF, 'r31+6: u8 obj+0x1e6a default 1'),
    (0xFF, 0x100, 'r31+7: u8 obj+0x1e6b default 0'),
    (0x100, 0x102, 'r32+0: u16 HPF freq'),
    (0x102, 0x103, 'r32+2: u8 HPF type enum 0 Linkwitz-Riley / 1 Bessel / 2 Butterworth'),
    (0x103, 0x104, 'r32+3: u8 HPF slope enum 0..6 = 6..48 dB/Oct (7 clamped to 6)'),
    (0x104, 0x106, 'r32+4: u16 LPF freq'),
    (0x106, 0x107, 'r32+6: u8 LPF type'),
    (0x107, 0x108, 'r32+7: u8 LPF slope'),
    (0x108, 0x110, 'r33: no writer in DCP680'),
    (0x110, 0x118, 'r34: u16 x4 from obj+0x1e76/78/7a/7c (default 300,56,100,1)'),
    (0x118, 0x120, 'r35: u16[0..2] from obj+0x1e6e/70/72 (default 420,56,100), +6/+7 zero'),
    (0x120, 0x128, 'r36: char[8] name from text control'),
]
# note: r35 starts at 0x118; fix ranges below in annotate()
FIX = True

def annotate(off):
    if 0x118 <= off < 0x120:
        return 'r35: u16[0] 0x118=420?, u16[1] 0x11A=56, u16[2] 0x11C=100, +6/+7 zero'
    if 0x120 <= off < 0x128:
        return 'r36: char[8] name from text control'
    if 0x100 <= off < 0x108:
        m = {0x100:'r32+0 HPF freq u16',0x102:'r32+2 HPF type u8',0x103:'r32+3 HPF slope u8',
             0x104:'r32+4 LPF freq u16',0x106:'r32+6 LPF type u8',0x107:'r32+7 LPF slope u8'}
        return m.get(off, 'r32')
    if 0x110 <= off < 0x118:
        return 'r34 offset +%d (see dcp680-296-buffer-map.md)' % (off-0x110)
    if 0x0F8 <= off < 0x100:
        return 'r31 offset +%d (gain/time/flags; see map)' % (off-0x0F8)
    if 0x00 <= off < 0x48:
        band = off // 8; sub = off % 8
        names = {0:'freq u16',2:'gain u16',4:'Q u16',6:'pad',7:'pad'}
        return 'EQ band %d +%d (%s)' % (band, sub, names.get(sub, '?'))
    return ''

def diff(a, b):
    n = max(len(a), len(b))
    out = []
    i = 0
    while i < n:
        x = a[i] if i < len(a) else None
        y = b[i] if i < len(b) else None
        if x != y:
            j = i
            while j < n and (a[j] if j < len(a) else None) != (b[j] if j < len(b) else None):
                j += 1
            out.append((i, j, a[i:j], b[i:j]))
            i = j
        else:
            i += 1
    return out

def selftest():
    base = bytearray(296); cand = bytearray(base)
    cand[0x10] = 0x2c; cand[0x11] = 0x01   # EQ band2 freq +300
    cand[0xFA] = 0x2c; cand[0xFB] = 0x05   # gain raw 1324
    ds = diff(base, cand)
    assert [(s,e,bytes(x),bytes(y)) for s,e,x,y in ds] == [(0x10,0x12,b'\x00\x00',b',\x01'),(0xFA,0xFC,b'\x00\x00',b',\x05')], ds
    assert 'EQ band 2' in annotate(0x10)
    print("selftest PASS (synthetic only; NOT a preset result)")
    return 0

def main():
    args = sys.argv[1:]
    if not args or args[0] in ('-h','--help'):
        print(__doc__); return 0
    if '--selftest' in args:
        return selftest()
    base_path = args[0]
    base = open(base_path,'rb').read()
    for cand_path in args[1:]:
        cand = open(cand_path,'rb').read()
        print("=== diff %s -> %s  (sizes %d vs %d) ===" % (base_path, cand_path, len(base), len(cand)))
        ds = diff(base, cand)
        print("changed ranges:", len(ds))
        for s,e,x,y in ds:
            ann = annotate(s) if len(base)==296 else ''
            print("  0x%04X..0x%04X old=%s new=%s %s" % (s, e, x.hex(' '), y.hex(' '), ('| '+ann) if ann else ''))
    return 0

if __name__ == '__main__':
    sys.exit(main())
