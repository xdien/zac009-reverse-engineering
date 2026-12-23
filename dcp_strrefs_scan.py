#!/usr/bin/env python3
"""Find pointer references (absolute VAs) to interesting strings in DCP680.exe."""
import struct, sys
PATH = '/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d = open(PATH, 'rb').read()
SECS = [('.text',0x401000,0x3baf20,0x1000,0x3bb000),
        ('.rdata',0x7bc000,0x45102,0x3bc000,0x46000),
        ('.data',0x802000,0x2b0e8,0x402000,0x1b000),
        ('.idata',0x82e000,0x6d20,0x41d000,0x7000),
        ('.rsrc',0x835000,0x214ffb6,0x424000,0x2150000),
        ('.reloc',0x2985000,0x39aee,0x2574000,0x3a000)]
def off2va(fo):
    for nm,va,vs,rp,rs in SECS:
        if rp <= fo < rp+rs:
            return va + (fo-rp)
    return None
def va2off(va):
    for nm,sva,vsz,rp,rsz in SECS:
        if sva <= va < sva+max(vsz,rsz):
            return rp+(va-sva)
    return None

needles = [b'Level_Delay_Dlg.cpp', b'MuteStatic.cpp', b'ThresholdDlg', b'Adv_Seting.cpp',
           b'Filter.cpp', b'Effect_Data.cpp', b'DataDefine.cpp', b'ProgramDlg.cpp',
           b'OutputDlg.cpp', b'InputDlg.cpp', b'InPutDlg.cpp', b'DataViewDlg.cpp',
           b'InMode_Dlg.cpp', b'ReMap_Dlg.cpp']
for n in needles:
    i = d.find(n)
    if i < 0:
        print("NOT FOUND", n.decode()); continue
    va = off2va(i)
    print("STRING %r file=0x%x va=0x%x" % (n.decode(), i, va))
    if va is None: continue
    pat = struct.pack('<I', va)
    hits = []
    s = 0
    while True:
        j = d.find(pat, s)
        if j < 0: break
        hits.append(j)
        s = j + 1
    print("   ptr occurrences:", [hex(h) for h in hits[:10]], "total", len(hits))
    for h in hits[:5]:
        print("     at file=0x%x va=%s" % (h, hex(off2va(h)) if off2va(h) else None))
