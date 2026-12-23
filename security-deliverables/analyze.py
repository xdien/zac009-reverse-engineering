#!/usr/bin/env python3
"""ZAC-009: read original ZIP + existing read-only Ghidra evidence; no hardware/network.
Usage: python3 analyze.py ORIGINAL.zip WORK_ROOT NEW_OUTPUT_DIRECTORY
"""
import argparse
import csv
import functools
import hashlib
import json
import operator
from pathlib import Path
import re
import struct
import zipfile

BASE = 0x08000000
RAM = 0x20000000
MEMBERS = {'flash_64k.bin':65536, 'flash_128k.bin':131072, 'flash_size.bin':2, 'option_bytes.bin':16}

def require(test, label):
    if not test:
        raise ValueError(label)

def fmt(value):
    return f'0x{value:08X}'

def sha(data):
    return hashlib.sha256(data).hexdigest()

def word(data, off):
    return struct.unpack_from('<I', data, off)[0]

def half(data, off):
    return struct.unpack_from('<H', data, off)[0]

def scatter(data, at, handlers):
    # Both Thumb routines use a 3-bit literal count and 4-bit run count;
    # zero nibble means read extended count; tag bit 3 chooses backref.
    mem = bytearray(0x5000)
    provenance = []
    for idx, at in enumerate((at, at+16)):
        src, dst, size, fn = struct.unpack_from('<4I', data, at)
        require(fn == BASE+handlers[idx] and 0 <= dst-RAM <= dst-RAM+size <= len(mem), 'scatter metadata')
        pos = src-BASE
        if idx == 0:
            out = bytearray()
            def get():
                nonlocal pos
                byte = data[pos]; pos += 1
                return byte
            while len(out) < size:
                tag = get()
                n = (tag & 7) or get()
                m = (tag >> 4) or get()
                require(n > 0, 'literal run')
                out.extend(get() for _ in range(n-1))
                if tag & 8:
                    dist = get()
                    require(0 < dist <= len(out), 'scatter distance')
                    for _ in range(m+2):
                        out.append(out[-dist])
                else:
                    out.extend(bytes(m))
            require(len(out)==size, 'scatter expanded length')
            mem[dst-RAM:dst-RAM+size] = out
        provenance.append({'table':fmt(BASE+at), 'source':fmt(src), 'destination':fmt(dst), 'size':size,
                           'handler':fmt(fn), 'source_end_exclusive':fmt(BASE+pos) if idx==0 else None})
    return mem, provenance

def hid_report(desc):
    reports=[]; globals_={}; usage=None
    i=0
    while i<len(desc):
        tag=desc[i]; i+=1
        n=(0,1,2,4)[tag&3]
        require(tag!=0xfe and i+n<=len(desc), 'HID item bounds')
        value=int.from_bytes(desc[i:i+n], 'little'); i+=n
        kind=tag&0xfc
        if kind in (0x04,0x74,0x84,0x94):
            globals_[kind]=value
        if kind==0x08:
            usage=value
        if kind in (0x80,0x90):
            reports.append({'direction':'IN' if kind==0x80 else 'OUT', 'usage':usage,
                            'bits':globals_[0x74]*globals_[0x94], 'report_id':globals_.get(0x84)})
    return globals_[4], reports

def usb(fw, mem, offsets):
    d,c,r,lang,m,p=offsets
    dev=fw[d:d+18]; size=half(fw,c+2)
    require(dev[:2]==b'\x12\x01' and fw[c:c+2]==b'\x09\x02', 'USB descriptor type')
    rows=[]; pos=c; report=None; hid=None; iface=None
    while pos < c+size:
        n,typ=fw[pos:pos+2]
        require(2<=n<=c+size-pos, 'descriptor bounds')
        if typ==4:
            iface=list(fw[pos+2:pos+n])
        if typ==0x21:
            hid=half(fw,pos+2)
            report=fw[r:r+half(fw,pos+7)]
        if typ==5:
            ep=fw[pos+2]
            rows.append({'descriptor':fmt(BASE+pos),'address':f'0x{ep:02X}', 'direction':'IN' if ep&128 else 'OUT',
                         'attributes':fw[pos+3], 'max_packet':half(fw,pos+4), 'interval':fw[pos+6]})
        pos+=n
    page,reports=hid_report(report)
    require(page==0x8c and [(x['direction'],x['bits'],x['report_id']) for x in reports]==[('IN',512,None),('OUT',512,None)],'report shape')
    require([(x['address'],x['attributes'],x['max_packet'],x['interval']) for x in rows]==[('0x82',3,64,1),('0x01',3,64,1)],'endpoints')
    pointers={fmt(BASE+j):[fmt(RAM+i) for i in range(0,len(mem),4) if word(mem,i)==BASE+j] for j in offsets}
    require(all(pointers.values()),'descriptor pointer witnesses')
    strings=[fw[x+2:x+fw[x]].decode('utf-16le').rstrip('\0') for x in (m,p)]
    return {'vid':f'0x{half(dev,8):04X}', 'pid':f'0x{half(dev,10):04X}', 'bcdUSB':f'0x{half(dev,2):04X}',
            'bcdDevice':f'0x{half(dev,12):04X}', 'serial_index':dev[16], 'ep0_packet':dev[7],
            'config_length':size, 'interface_fields_after_type':iface, 'hid_bcd':f'0x{hid:04X}',
            'strings':strings, 'language':f'0x{half(fw,lang+2):04X}', 'endpoints':rows,
            'report_hex':report.hex(' '), 'usage_page':page, 'reports':reports, 'ram_refs':pointers}

# Direct instruction anchors. Code, not unlinked byte-pattern hits, assigns directions.
IMM={0x0736:('lsls r2,r2,#0x10',0x0412),0x0756:('lsls r0,r0,#0x18',0x0600),
     0x59b6:('lsls r2,r2,#0x10',0x0412),0x59d4:('lsls r0,r0,#0x18',0x0600),
     0x619a:('movs r2,#0x40',0x2240),0x619c:('movs r1,#0x98',0x2198),
     0x61b2:('movs r1,#0x0',0x2100),0x0e8a:('movs r2,#0x40',0x2240),
     0x1c02:('cmp r2,#0xcc',0x2acc),0x1c62:('movs r0,#0x1',0x2001),
     0x1cf2:('cmp r0,#0x77',0x2877),0x1cf8:('cmp r0,#0xee',0x28ee),
     0x7dca:('cmp r0,#0x77',0x2877),0x7dd8:('cmp r0,#0xee',0x28ee),
     0x7dee:('cmp r1,#0x3',0x2903),0x8590:None,
     0x8536:('cmp r4,#0xcc',0x2ccc),0x85f6:('cmp r0,#0xb',0x280b),
     0x878c:('cmp r0,#0x1',0x2801),0x9802:('cmp r4,#0xa1',0x2ca1),
     0x9806:('cmp r4,#0xa2',0x2ca2),0x9830:('movs r0,#0x77',0x2077),
     0x9838:('movs r0,#0xee',0x20ee),0x990e:('movs r0,#0x5a',0x205a),
     0x8092:('cmp r3,#0x77',0x2b77),0x81fc:('cmp r3,#0x77',0x2b77)}
LITERALS={0x0840:0x20000078,0x0844:0x2000005c,0x5b20:0x20000084,0x5b24:0x20000068,
          0x87b0:0x08008000,0x9a6c:0x40004400,0xa160:0x40010c00}
BRANCHES={0x2e80:0x2dc4,0x7ffc:0x9f00,0x2e64:0x06ec,0x9fa0:0x5978,
          0x0ea6:0x1c7c,0x61a0:0x7ba0,0x61b6:0x7d78,0x97b4:0x5b2c,
          0x980e:0x802c,0x981c:0xa1a0,0x9910:0x9a4c,0x9a54:0x9e64,0xc21c:0x97a4}

def thumb_branch(fw, off):
    a,b=half(fw,off),half(fw,off+2)
    require(a&0xf800==0xf000 and b&0x9000==0x9000, 'expected BL/B.W at '+fmt(BASE+off))
    s=(a>>10)&1; j1=(b>>13)&1; j2=(b>>11)&1
    d=(s<<24)|((1^s^j1)<<23)|((1^s^j2)<<22)|((a&1023)<<12)|((b&2047)<<1)
    return off+4+d-(s<<25)

def fixtures(version, address):
    cases = {'app_cc_request_example':(0xa2,0xcc,bytes(8)), 'app_cc_response_if_enabled':(0x53,0xcc,b'\0'),
             'app_version_request_example':(0xa2,4,b''), 'app_version_response':(0x53,4,version),
             'boot_cc_response_if_enabled':(0x53,0xcc,b'')}
    answer={}
    for name,(typ,cmd,payload) in cases.items():
        body=bytes((typ,address,0,9,cmd,0,0,0))+struct.pack('<H',len(payload))+payload
        f=b'\x77\x77\x77\xee'+body+bytes((functools.reduce(operator.xor,body,0),0xaa))
        require(len(f)==16+half(f,12) and functools.reduce(operator.xor,f[4:-1],0)==0,'fixture checksum')
        answer[name]={'frame':f.hex(' ').upper(),'report_64_bytes':f.ljust(64,b'\0').hex(' ').upper(),'length':len(f),'checksum':f'0x{f[-2]:02X}'}
    return answer

def main():
    p=argparse.ArgumentParser(description=__doc__); p.add_argument('archive',type=Path);p.add_argument('work_root',type=Path);p.add_argument('out',type=Path); a=p.parse_args()
    prior=a.work_root/'verified-run'; evidence=prior/'evidence'; listing=evidence/'listing.tsv'
    with zipfile.ZipFile(a.archive) as z:
        require(sorted(z.namelist())==sorted(MEMBERS),'ZIP members'); bins={n:z.read(n) for n in MEMBERS}
    require(all(len(bins[n])==k for n,k in MEMBERS.items()),'member lengths')
    fw,large=bins['flash_64k.bin'],bins['flash_128k.bin']
    require(large[:len(fw)]==fw and large[len(fw):]==b'\xff'*len(fw),'dump overlap or erased tail differs')
    result={'archive_sha256':sha(a.archive.read_bytes()),'members':{n:{'size':len(b),'sha256':sha(b)} for n,b in bins.items()},
            'overlap_matches':len(fw),'upper_half_ff_count':large[len(fw):].count(255),
            'size_word_hex':bins['flash_size.bin'].hex(' '),'size_word_kib':half(bins['flash_size.bin'],0),
            'option_complement_pairs':sum((x^y)==255 for x,y in zip(bins['option_bytes.bin'][::2],bins['option_bytes.bin'][1::2])),
            'instruction_checks':{},'images':{}}
    previous=json.loads((prior/'inventory.json').read_text())
    require(result['archive_sha256']==previous['archive_sha256'] and all(result['members'][n]['sha256']==previous['files'][n]['sha256'] for n in bins),'previous hashes')
    with listing.open() as src:
        lines={int(r['address'],16)-BASE:r for r in csv.DictReader(src,delimiter='\t')}
    for off,value in IMM.items():
        if value is None: continue
        text,raw=value
        require(lines[off]['instruction']==text and half(fw,off)==raw, 'anchor '+fmt(BASE+off))
        result['instruction_checks'][fmt(BASE+off)]={'halfword':f'0x{raw:04X}','listing':text}
    for off,target in BRANCHES.items():
        require(thumb_branch(fw,off)==target and f'0x{BASE+target:08x}' in lines[off]['instruction'], 'branch '+fmt(BASE+off))
        result['instruction_checks'][fmt(BASE+off)]={'bytes':fw[off:off+4].hex(' '),'listing':lines[off]['instruction']}
    for off,target in LITERALS.items():
        require(word(fw,off)==target, 'literal '+fmt(BASE+off))
        result['instruction_checks'][fmt(BASE+off)]={'word':fmt(target)}
    # TBB at 0x08008068: entry 4 targets trampoline (version handler).
    target=0x806c+2*fw[0x806c+4]
    require(lines[target]['instruction']=='b 0x080085e8','version dispatch jump table')
    result['version_jump_table_target']=fmt(BASE+target)
    old_layout=json.loads((prior/'layout.json').read_text())
    old_scatter=json.loads((evidence/'scatter.json').read_text())
    specs=[('boot',0,0x4c00,0x3dd8,(0x0676,0x3318),(0x78,0x5c),(0x0e89,0x0eb9),0x2e81,(0x3d78,0x3d8a,0x3db3,0x3dd4,0x3e11,0x3e39)),
           ('app',0x5000,0x10000,0xd360,(0x56e0,0xb8e8),(0x84,0x68),(0x6199,0x61c9),0x7ffd,(0xc46c,0xc47e,0xc4a7,0xc4c8,0xc4cc,0xc4f4))]
    for name,start,end,table,handlers,arrays,expected,irq,descs in specs:
        ram,steps=scatter(fw,table,handlers)
        require(sha(ram)==old_scatter[name]['ram_sha256'] and bytes(ram)==(evidence/(name+'_init_ram.bin')).read_bytes(),'prior scatter '+name)
        vectors=[word(fw,start+4*i) for i in range(59)]
        require(vectors[36]==BASE+irq and [fmt(v) for v in vectors]==[v['raw'] for v in old_layout[name]['vectors']], 'vectors '+name)
        callbacks={}
        for direction,offset,first_ep,t in zip(('OUT','IN'),arrays,(1,2),expected):
            ep=offset+(first_ep-1)*4; ptr=word(ram,ep)
            require(ptr==BASE+t and fmt(ptr)==old_scatter[name]['callbacks'][direction.lower()][str(first_ep)], 'callback '+name+direction)
            callbacks[direction]={'array':fmt(RAM+offset),'slot':fmt(RAM+ep),'endpoint':first_ep,'pointer':fmt(ptr),'entry':fmt(ptr&~1)}
        last=max(i for i in range(start,end) if fw[i]!=255)
        parsed=usb(fw,ram,descs)
        require([parsed['vid'],parsed['pid'],parsed['report_hex']]==[old_layout[name]['usb'][k] for k in ('vid','pid','report_descriptor_hex')],'prior descriptors '+name)
        result['images'][name]={'start':fmt(BASE+start),'last_non_ff':fmt(BASE+last),'vectors':[fmt(x) for x in vectors],
                               'scatter':steps,'ram_sha256':sha(ram),'callbacks':callbacks,'usb':parsed}
    require(ram[0x227]==1 and fw[0x8000:0x800b]==b'MLPH-EV1.03','app defaults/version')
    result['app_default_address']=ram[0x227]
    result['interstitial_non_ff']=[fmt(BASE+x) for x in range(0x4c00,0x5000) if fw[x]!=255]
    result['peripheral_literal_candidates']={k:[fmt(BASE+i) for i in range(0,len(fw)-3,4) if word(fw,i)==v] for k,v in
        {'SPI1':0x40013000,'SPI2':0x40003800,'I2C1':0x40005400,'I2C2':0x40005800,'USART1':0x40013800,
         'USART2':0x40004400,'USART3':0x40004800,'GPIOB':0x40010c00}.items()}
    result['raw_prefix_hits']={s:[fmt(BASE+i) for i in range(len(fw)-3) if fw.startswith(bytes.fromhex(s),i)] for s in ('68 68 68 ee','7c 7c 7c ee','5a 5a 5a ee')}
    result['listing_sha256']=sha(listing.read_bytes())
    strings=[(fmt(BASE+m.start()),'ascii',m[0].decode('ascii')) for m in re.finditer(rb'[ -~]{5,}',fw)]
    strings.extend((fmt(BASE+m.start()),'utf16le_candidate',m[0].decode('utf-16le')) for m in re.finditer(rb'(?:[ -~]\0){5,}',fw))
    output=fixtures(fw[0x8000:0x800b],ram[0x227]); require(output==json.loads((evidence/'protocol_fixtures.json').read_text()),'prior fixtures')
    a.out.mkdir(parents=True,exist_ok=False)
    (a.out/'facts.json').write_text(json.dumps(result,indent=2)+'\n')
    (a.out/'fixtures.json').write_text(json.dumps(output,indent=2)+'\n')
    with (a.out/'strings.tsv').open('w',newline='') as f:
        w=csv.writer(f,delimiter='\t');w.writerow(('address','encoding','candidate'));w.writerows(sorted(strings))
    print(f'PASS: {len(bins)} ZIP members, {len(result["instruction_checks"])} raw Thumb/literal anchors, 2 vector/scatter/HID sets, {len(output)} static fixtures, {len(strings)} string candidates')

if __name__=='__main__':
    main()
