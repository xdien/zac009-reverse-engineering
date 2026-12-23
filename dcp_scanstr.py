#!/usr/bin/env python3
"""Raw ASCII/UTF-16 string scan of DCP680.exe with VA, filter by keywords."""
import re
PATH='/home/xdien/zac-chs-re-ghidra/DCP680.exe'
d=open(PATH,'rb').read()
SECS=[('.text',0x401000,0x3baf20,0x1000,0x3bb000),
      ('.rdata',0x7bc000,0x45102,0x3bc000,0x46000),
      ('.data',0x802000,0x2b0e8,0x402000,0x1b000),
      ('.idata',0x82e000,0x6d20,0x41d000,0x7000),
      ('.rsrc',0x835000,0x214ffb6,0x424000,0x2150000),
      ('.reloc',0x2985000,0x39aee,0x2574000,0x3a000)]
def off2va(fo):
    for nm,va,vs,rp,rs in SECS:
        if rp <= fo < rp+rs: return va+(fo-rp)
    return None
keys=['delay','polar','pol','mute','gain','threshold','attach','attack','release','hpf','lpf','oct','freq','slope','limit','compress','filter','phase','q=','q ','level','decay','ratio','mix','bypass','enable','speaker','channel','eq']
for enc in ('ascii','utf16'):
    if enc=='ascii':
        for m in re.finditer(rb'[\x20-\x7e]{4,}', d):
            s=m.group().decode('latin1')
            low=s.lower()
            if any(k in low for k in ['delay','polar','mute','gain','threshold','attach','release','hpf','lpf','oct','freq','slope','limit','compress','filter','phase','decay','ratio','bypass','enable']):
                va=off2va(m.start())
                if va and len(s)<160:
                    print(f"ASCII 0x{va:08x} off=0x{m.start():x} {s!r}")
    else:
        for m in re.finditer(rb'(?:[\x20-\x7e]\x00){4,}', d):
            s=m.group().decode('utf-16le','ignore')
            low=s.lower()
            if any(k in low for k in ['delay','polar','mute','gain','threshold','attach','release','hpf','lpf','oct','freq','slope','limit','compress','filter','phase','decay','ratio','bypass','enable']):
                va=off2va(m.start())
                if va and len(s)<160:
                    print(f"UTF16 0x{va:08x} off=0x{m.start():x} {s!r}")
