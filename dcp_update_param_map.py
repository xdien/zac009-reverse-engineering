#!/usr/bin/env python3
"""Update parameter-map.json with DCP680 audit evidence + canonical confidence labels."""
import json, datetime
P='/home/xdien/.hermes/cache/scratch/zac009/parameter-map.json'
m=json.load(open(P))

def canon(c):
    if not isinstance(c,str): return c
    c=c.replace('verified (storage); unverified-data (semantics)','verified-static (storage); unverified-data (semantics)')
    c=c.replace('verified (storage)/unverified-peer (unit)','verified-static (storage); unverified-peer (unit)')
    c=c.replace('verified (template)','verified-static (template)')
    c=c.replace('verified (layout); unverified-peer (unit)','verified-static (layout); unverified-peer (unit)')
    c=c.replace('verified (layout); unverified-peer (semantics)','verified-static (layout); unverified-peer (semantics)')
    c=c.replace('unverified-data/peer','unverified-data')
    if c=='verified': c='verified-static'
    return c

def walk(o):
    if isinstance(o,dict):
        for k,v in list(o.items()):
            if k=='confidence': o[k]=canon(v)
            else: walk(v)
    elif isinstance(o,list):
        for x in o: walk(x)
walk(m)

meta=m['meta']
meta['confidence_levels']=['verified-static','verified-dynamic-offline','unverified-data','unverified-peer']
meta['last_update']='2026-12-23'
meta['audit_sources']={
  'baud_usart2':'baud-usart2-audit.md (verified-static; USART2 uses PCLK1=36MHz, BRR=0x0271, 57600)',
  'dcp680_banks':'dcp680-296-buffer-map.md',
  'dcp680_handlers':'dcp680-gui-handlers.md',
  'dcp680_compare':'dcp680-zac-r31-r35-compare.md',
  'preset_diff':'dcp680-preset-differential.md (no preset sample; dynamic NOT performed)',
  'i2c_audit':'i2c-audit-report.md (15 vs 24 bytes = capture/1MHz artifact; firmware requests 24)',
  'mock':'dcp680-mock/README.md'
}
meta['confidence_mapping']={'verified':'verified-static','verified-static':'verified-static',
  'unverified-data':'unverified-data','unverified-peer':'unverified-peer',
  'verified-dynamic-offline':'verified-dynamic-offline (no dynamic offline run performed)'}

# add dcp evidence to bank04 records
b4=m['bank04']['records']
ev4={
 'r00..r30': ['DCP680 296B r00-r08 (9 bands) has the same 8B layout [u16 freq][u16 gain (0.1dB,-60 display)][u16 Q][u8 pad][u8 pad]; r09-r30 unused in DCP680.','source: dcp680-296-buffer-map.md §2'],
 'r31': ['DCP680 296B r31 at same offset 0xF8: layout [u8][u8][u16 gain][u16 time][u8][u8]; defaults 01 00 58 02 00 00 01 00; bytes 0..5 match ZAC template 01 00 58 02 00 00 (schema similarity, not semantic proof).','DCP gain field display proven raw*0.1-60 dB (FUN_004b4510); ZAC level unit remains unverified-peer.','source: dcp680-296-buffer-map.md §3, dcp680-zac-r31-r35-compare.md'],
 'r32': ['DCP680 296B r32 at offset 0x100 uses [u16 freq][u8 type enum 0..2 Linkwitz-Riley/Bessel/Butterworth][u8 slope enum 0..6 = 6..48dB/Oct], twice (HPF/LPF); clamp HPF>=1000, LPF=20000 if <=HPF, slope 7->6.','This proves the 2-byte annotation for DCP; ZAC hpf_oct/hpf_type labels remain unverified-peer and may actually be type/slope.','source: dcp680-296-buffer-map.md §4'],
 'r33': ['DCP680 296B r33 at 0x108 has NO writer (always zero; verified by absence in save funcs); ZAC writes 0x64.. at same offset.'],
 'r34': ['DCP680 296B r34 at 0x110 = u16 x4 [300,56,100,1] from obj+0x1e76/78/7a/7c; ZAC template [id,56,500,1] shares positions +2=56 and +6=1 only. Schema match, semantics unverified.'],
 'r35': ['DCP680 296B r35 at 0x118 = u16 x3 [420,56,100]+2 zero bytes from obj+0x1e6e/70/72; ZAC template [420,56,500,0,0] shares +0=420 and +2=56. Schema match, semantics unverified.'],
 'r36': ['DCP680 296B r36 at 0x120 is an 8-byte name text (FUN_0043e090/GetWindowText); same schema as ZAC template 7 spaces+NUL. Semantic match (name string) verified-static.']
}
for r in b4:
    e=ev4.get(r['id'])
    if e:
        r['evidence']=e
        if r['id'] in ('r34','r35'):
            r['confidence']='unverified-data'
            r['semantic_confidence']='unverified-data'
        if r['id']=='r32':
            r['confidence']='verified-static (layout)'
            r['semantic_confidence']='verified-static on DCP680; unverified-peer on ZAC labels'
        if r['id']=='r36':
            r['confidence']='verified-static (DCP680 name string); unverified-data (ZAC semantics)'
    r['evidence_level']='verified-static (layout)' if r['id'] not in ('r33','r34','r35') else r.get('confidence')

# bank03
b3=m['bank03']['records']
ev3={
 'r31':['Different field layout from DCP680 288B r31 writer FUN_004d5740; only size 8B matches. DCP680 288B r31 uses obj+0x1e64/+0x1e6c/+0x1e60/+0x1e74/+0x1e68.'],
 'r32':['DCP680 288B r32 writer not isolated in this pass; no new evidence.'],
 'r33':['DCP680 288B r33 byte0 = obj+0x1e7c (default 1); differs from ZAC 00x8.'],
 'r34':['DCP680 288B r34 = u16 from obj+0x1e84 (default 80) + bytes 1e88/1e8c (=1); layout differs from ZAC three u16 [800,56,500].'],
 'r35':['DCP680 288B r35 is 8-char name text (FUN_004d5250 copies text, 8 bytes at 0x81D440) — same schema+semantics as ZAC Bank03 r35 name string.']
}
for r in b3:
    e=ev3.get(r['id'])
    if e: r['evidence']=e; r['evidence_level']='verified-static/analysis'

m['dcp680_audit']={
 'app':'DCP680.exe PE32 i386 MFC static ANSI debug build (F:/M680_3/Audio/Debug/DCP680.pdb)',
 'banks':{'DCP296B':'0x81D9E8 stride 0x128 8 blocks','DCP288B':'0x81D328 stride 0x120 8 blocks'},
 'transport':'COM serial (CreateFileA/SetCommState) and USB HID (SetupDi/HidD); dialog 144 ids 1798 USB/1799 WIFI/1888 COM',
 'gui_message_map_108':'0x7BE970, 127 entries match dialog 108 CH1..CH8 Limiter && Compression',
 'preset_files':{'names':['DCP6800_ALLFile_2.0','DCP6800_File_2.0','DCP6800_Map','DCP68AC','DCP68C','DCP68MAP'],'sample_available':False,'dynamic_differential_performed':False},
 'i2c_390_read':{'firmware_requested_bytes':24,'capture_observed_bytes':15,'conclusion':'capture 1MHz undersampled; not parser-dropped bytes; recapture needed'}
}
json.dump(m, open(P,'w'), indent=2, ensure_ascii=False)
# validate
json.load(open(P))
print("updated", P, "ok; records bank04", len(b4), "bank03", len(b3))
