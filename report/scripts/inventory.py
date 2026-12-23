#!/usr/bin/env python3
"""Inventory the original ZIP without extracting or altering its members."""
import argparse, hashlib, json, re, struct, zipfile
from pathlib import Path

BASE = 0x08000000
NAMES = ('flash_64k.bin','flash_128k.bin','option_bytes.bin','flash_size.bin')
PATTERNS = {'CHS':'686868ee','PXE':'7c7c7cee','5A':'5a5a5aee','vid_pid':'83045057','Audio_Equipment_ASCII':b'Audio_Equipment'.hex(),'Audio_Equipment_UTF16': 'Audio_Equipment'.encode('utf-16le').hex()}

def inspect(archive):
    with zipfile.ZipFile(archive) as z:
        assert all(z.namelist().count(n)==1 for n in NAMES)
        files={n:z.read(n) for n in NAMES}
    a,b,opt,sz=(files[n] for n in NAMES)
    assert tuple(map(len,(a,b,opt,sz)))==(65536,131072,16,2)
    sp,reset=struct.unpack_from('<II',a)
    return {'archive_sha256': hashlib.file_digest(archive.open('rb'),'sha256').hexdigest(),
        'files':{n:{'bytes':len(d),'sha256':hashlib.sha256(d).hexdigest()} for n,d in files.items()},
        'difference_offsets':[i for i,(x,y) in enumerate(zip(a,b)) if x!=y],
        'upper_halves_equal':b[:len(a)]==b[len(a):],
        'last_non_ff':{n:max((i for i,x in enumerate(files[n]) if x!=255),default=None) for n in NAMES[:2]},
        'pages_1k':[{'address':BASE+i,'non_ff':1024-b[i:i+1024].count(255),'non_00':1024-b[i:i+1024].count(0)} for i in range(0,len(b),1024)],
        'vectors':[{'index':i,'word':w,'thumb':bool(w&1),'in_first_dump':BASE<=(w&~1)<BASE+len(a),'in_non_ff_bytes':BASE<=(w&~1)<BASE+len(a) and a[(w&~1)-BASE:(w&~1)-BASE+2]!=b'\xff\xff'} for i,(w,) in enumerate(struct.iter_unpack('<I',a[:59*4]))],
        'reset_sanity':{'sp_8_aligned':sp%8==0,'sp_in_20k_sram_or_top':0x20000000<sp<=0x20005000,'thumb':bool(reset&1),'in_nominal_flash':BASE<=(reset&~1)<BASE+len(a)},
        'option_bytes_hex':opt.hex(' '),'option_complements':[x^y==255 for x,y in zip(opt[::2],opt[1::2])],
        'flash_size_hex':sz.hex(' '),'flash_size_kib':int.from_bytes(sz,'little'),
        'patterns':{k:[BASE+m.start() for m in re.finditer(b'(?='+re.escape(bytes.fromhex(v))+b')',b)] for k,v in PATTERNS.items()},
        'strings':{'ascii':[(BASE+m.start(),m.group().decode('ascii')) for m in re.finditer(rb'[ -~]{5,}',b)],'utf16le_candidates':[(BASE+m.start(),m.group().decode('utf-16le')) for m in re.finditer(rb'(?:[ -~]\x00){5,}',b)]}}

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('archive',type=Path); p.add_argument('output',type=Path); args=p.parse_args()
    args.output.write_text(json.dumps(inspect(args.archive),indent=2)+'\n')
