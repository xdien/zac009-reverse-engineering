#!/usr/bin/env python3
"""Compute static handshake/version fixtures and verify framing; no I/O to devices."""
import argparse, functools, json, operator, struct, zipfile
from pathlib import Path

SYNC=bytes.fromhex('77 77 77 ee')
def xor(data): return functools.reduce(operator.xor,data,0)

def frame(typ,addr,group,cmd,payload=b''):
    body=bytes((typ,addr,0,group,cmd,0,0,0))+struct.pack('<H',len(payload))+payload
    return SYNC+body+bytes((xor(body),0xaa))

def decode(data):
    assert data[:4]==SYNC and len(data)>=16
    n=struct.unpack_from('<H',data,12)[0]; end=14+n
    assert len(data)>=end+2 and data[end+1]==0xaa and data[end]==xor(data[4:end])
    return data[4],data[5],data[7],data[8],data[14:end]

def run(fw, evidence):
    addr=evidence['app']['app_address_initial']
    assert addr==1
    version=fw[0x8000:0x800b]; assert version==b'MLPH-EV1.03'
    cases={
      'app_cc_request_example':(0xa2,addr,9,0xcc,bytes(8)),
      'app_cc_response_if_enabled':(0x53,addr,9,0xcc,b'\x00'),
      'app_version_request_example':(0xa2,addr,9,4,b''),
      'app_version_response':(0x53,addr,9,4,version),
      'boot_cc_response_if_enabled':(0x53,addr,9,0xcc,b'')}
    result={}
    for name,t in cases.items():
        data=frame(*t); assert decode(data)==t
        padded=data.ljust(64,b'\0'); assert decode(padded)==t
        for wrong in (b'hhh\xee',b'|||\xee',b'ZZZ\xee'):
            try:decode(wrong+data[4:])
            except AssertionError:pass
            else:raise AssertionError('alternative sync accepted by model')
        result[name]={'frame':data.hex(' ').upper(),'report_64_bytes':padded.hex(' ').upper(),'length':len(data),'checksum':f'0x{data[-2]:02X}'}
    return result

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('scatter',type=Path);p.add_argument('output',type=Path);a=p.parse_args()
    with zipfile.ZipFile(a.archive) as z:fw=z.read('flash_64k.bin')
    a.output.write_text(json.dumps(run(fw,json.loads(a.scatter.read_text())),indent=2)+'\n')
