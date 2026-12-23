#!/usr/bin/env python3
"""Verify local ZAC-009 deliverable structure, links, and deterministic offline replay."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re


def need(flag, context):
    if not flag:
        raise ValueError(context)


def load(p):
    return json.loads(p.read_text())


def decode_named(data, header):
    need(len(data)==header['report_bytes'], 'report size')
    need(data[:4]==bytes.fromhex(header['sync_hex']), 'sync')
    size_at=header['length_offset']
    n=data[size_at]+256*data[size_at+1]
    end=header['payload_offset']+n
    need(end+2<=len(data), 'fixture bounds')
    need(data[end+1]==int(header['terminator_hex'],16) and all(x==0 for x in data[end+2:]), 'tail/padding')
    acc=0
    for b in data[header['xor_start']:end]:
        acc ^= b
    need(acc==data[end], 'XOR')
    return data[:end+2], data[header['payload_offset']:end]


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('deliverables',type=Path); p.add_argument('work_root',type=Path); p.add_argument('replay',type=Path)
    a=p.parse_args(); d=a.deliverables; evidence=d/'evidence'; previous=a.work_root/'verified-run'/'evidence'
    need(evidence.resolve()!=a.replay.resolve(),'independent output directory needed')
    for name in ('facts.json','fixtures.json','strings.tsv'):
        need((evidence/name).read_bytes()==(a.replay/name).read_bytes(), 'deterministic replay '+name)
    facts=load(evidence/'facts.json'); examples=load(evidence/'fixtures.json'); spec=load(d/'commands.json')
    listing=previous/'listing.tsv'
    need(hashlib.sha256(listing.read_bytes()).hexdigest()==facts['listing_sha256'], 'listing hash')
    with listing.open() as f:
        ins={r['address']:r for r in csv.DictReader(f,delimiter='\t')}
    with (previous/'ghidra_functions.csv').open() as f:
        functions={row['entry']:row for row in csv.DictReader(f)}
    with (d/'function_map.csv').open() as f:
        rows=list(csv.DictReader(f))
    seen=set(); linked=0
    for row in rows:
        need(None not in row and all(row.values()), f'CSV shape {row}')
        address=row['address'][2:].lower(); ent=row['ghidra_entry']
        need(address not in seen and address in ins, 'unknown or repeated mapped address '+address)
        need(ent in functions and ins[address]['function']==ent, 'Ghidra mapping '+address)
        if functions[ent]['decompile_ok']=='true':
            need((previous/'decompiled'/f'{ent}.c').is_file(), 'missing pseudocode '+ent)
            linked+=1
        seen.add(address)
    need(len(rows)>0 and spec['hardware_observed'] is False and spec['header']['report_id'] is None, 'metadata')
    ids=set()
    for c in spec['commands']:
        key=(c['type'],c['group'],c.get('opcode'))
        need(key not in ids and c['xref'], 'command shape '+str(key)); ids.add(key)
        for val in c['xref']:
            need(val[2:].lower() in ins or val=='0x08008000','missing command xref '+val)
    for ep in ('boot','app'):
        usb=facts['images'][ep]['usb']
        need({(e['address'],e['direction'],e['max_packet']) for e in usb['endpoints']}=={('0x01','OUT',64),('0x82','IN',64)}, 'endpoint '+ep)
    expected={'app_cc_request_example':(0xa2,0xcc,b'\0'*8), 'app_cc_response_if_enabled':(0x53,0xcc,b'\0'),
              'app_version_request_example':(0xa2,4,b''), 'app_version_response':(0x53,4,b'MLPH-EV1.03'),
              'boot_cc_response_if_enabled':(0x53,0xcc,b'')}
    need(set(examples)==set(expected),'fixture inventory')
    for name,row in examples.items():
        data=bytes.fromhex(row['report_64_bytes']); f,payload=decode_named(data,spec['header'])
        need(f==bytes.fromhex(row['frame']) and len(f)==row['length'] and f[-2]==int(row['checksum'],16), 'fixture serialization '+name)
        need((f[4],f[8],payload)==expected[name] and f[5]==facts['app_default_address'] and f[7]==9,'fixture semantics '+name)
    report=(d/'firmware_report.md').read_text()
    need(facts['archive_sha256'] in report and all(v['sha256'] in report for v in facts['members'].values()),'report hashes')
    for path in ('firmware_report.md','memory_map.md','protocol.md'):
        need(re.search(r'^# ZAC-009', (d/path).read_text()) is not None,'missing report '+path)
    print(f'PASS: 3 replay artifacts byte-identical; {len(rows)} mapped addresses ({linked} with linked Ghidra C); {len(ids)} documented command entries; {len(examples)} independently decoded static fixtures')


if __name__=='__main__':
    main()
