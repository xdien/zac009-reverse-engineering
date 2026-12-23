#!/usr/bin/env python3
import struct
from pathlib import Path
ROOT = Path('/home/xdien/.hermes/cache/scratch/zac009')
fw = (ROOT/'input/flash_64k.bin').read_bytes()
for va in (0x0800ac34,0x0800ac38,0x0800ad28,0x0800ad2c,0x0800b184,0x0800b188,0x0800a5f4,0x080099fc,0x08009a6c):
    v = struct.unpack_from('<I', fw, va-0x08000000)[0]
    print(f'{va:#010x} -> {v:#010x}')
# check address arithmetic
B=0x20000DA6
for blk in (10,11,23):
    print('blk',blk,'base',hex(B+blk*0x128),'+fa',hex(B+blk*0x128+0xfa),'rec31 start',hex(B+blk*0x128+0x1f*8))
