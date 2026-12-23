#!/usr/bin/env python3
"""Decode ARM scatter-load initialized SRAM, without emulating the MCU."""
import argparse, hashlib, json, struct, zipfile
from pathlib import Path
BASE=0x08000000
SRAM=0x20000000
SPECS={'boot':(0x3dd8,0x0676,0x3318,0x20000078,0x2000005c),'app':(0xd360,0x56e0,0xb8e8,0x20000084,0x20000068)}
def decode(fw, i, size):
    out=bytearray()
    def byte():
        nonlocal i
        b=fw[i]; i+=1; return b
    while len(out)<size:
        tag=byte(); literals=(tag&7) or byte()
        # LDRB zero-extends r5 before ASRS r2,r5,#4.
        count=(tag>>4) or byte()
        assert literals>=1
        out.extend(byte() for _ in range(literals-1))
        if tag&8:
            back=byte(); assert 0<back<=len(out)
            for _ in range(max(0,count+2)):out.append(out[-back])
        else:
            out.extend(bytes(max(0,count)))
    assert len(out)==size
    return out,i

def inspect(fw):
    for name,(table,inflate,zero,table_out,table_in) in SPECS.items():
        ram=bytearray(0x5000); steps=[]
        for off in (table,table+16):
            src,dst,n,fn=struct.unpack_from('<4I',fw,off)
            assert SRAM<=dst<=dst+n<=SRAM+len(ram)
            if fn==BASE+inflate:
                data, end=decode(fw,src-BASE,n); assert end<=len(fw)
                ram[dst-SRAM:dst-SRAM+n]=data
            else: assert fn==BASE+zero
            steps.append(dict(table_entry=hex(BASE+off),source=hex(src),destination=hex(dst),size=n,handler=hex(fn)))
        callbacks={direction:{str(i+1):f'0x{w:08X}' for i,(w,) in enumerate(struct.iter_unpack('<I',ram[addr-SRAM:addr-SRAM+28]))} for direction,addr in [('in',table_in),('out',table_out)]}
        assert all(BASE<=int(x,16)<BASE+len(fw) and int(x,16)&1 for c in callbacks.values() for x in c.values())
        descriptors={'boot':[0x3d78,0x3d8a,0x3db3,0x3e11,0x3e39,0x3dd4], 'app':[0xc46c,0xc47e,0xc4a7,0xc4cc,0xc4f4,0xc4c8]}
        pointers={f'0x{BASE+i:08X}':[f'0x{SRAM+j:08X}' for j in range(0,len(ram)-3,4) if struct.unpack_from('<I',ram,j)[0]==BASE+i] for i in descriptors[name]}
        assert all(pointers.values())
        yield name,ram,{'scatter':steps,'ram_sha256':hashlib.sha256(ram).hexdigest(),'callbacks':callbacks,'descriptor_pointers':pointers,'app_address_initial':ram[0x227] if name=='app' else None}

if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('archive',type=Path);a.add_argument('output',type=Path);args=a.parse_args();args.output.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(args.archive) as z:fw=z.read('flash_64k.bin')
    evidence={}
    for name,ram,result in inspect(fw):
        (args.output/(name+'_init_ram.bin')).write_bytes(ram);evidence[name]=result
    (args.output/'scatter.json').write_text(json.dumps(evidence,indent=2)+'\n')
