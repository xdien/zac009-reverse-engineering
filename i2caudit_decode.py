#!/usr/bin/env python3
"""Independent I2C decoder from raw sigrok logic-1-* files (fixed state machine)."""
import json, os
BASE = '/home/xdien/.hermes/cache/scratch/zac009/i2c-sr-extract'
raw = b''.join(open(os.path.join(BASE, 'logic-1-%d' % i), 'rb').read() for i in range(1, 9))
n = len(raw)
sda = bytearray((b & 1) for b in raw)
scl = bytearray((b >> 1) & 1 for b in raw)

segments = []
cur = None
bitpos = 0
shifter = 0
cur_bytes = []
cur_acks = []
start_sample = None

def close(stop_type, end_sample):
    global cur
    if cur is not None:
        cur['stop_type'] = stop_type
        cur['end_sample'] = end_sample
        segments.append(cur)
        cur = None

prev_sda = sda[0]; prev_scl = scl[0]
for i in range(1, n):
    s = sda[i]; c = scl[i]
    # START/STOP: only consider when SCL is high now (and prev sample SCL high for stability)
    if c == 1 and prev_scl == 1:
        if prev_sda == 1 and s == 0:
            close('repeated_start', i)
            cur = {'start_sample': i, 'bytes': [], 'acks': [], 'addr7': None, 'rw': None,
                   'end_sample': None, 'stop_type': None, 'nbits': 0}
            bitpos = 0; shifter = 0; cur_bytes = []; cur_acks = []
            prev_sda = s; prev_scl = c
            continue
        if prev_sda == 0 and s == 1:
            close('stop', i)
            bitpos = 0; shifter = 0
            prev_sda = s; prev_scl = c
            continue
    # SCL rising edge -> sample data bit (only if a transaction is active)
    if prev_scl == 0 and c == 1 and cur is not None:
        if bitpos < 8:
            shifter = (shifter << 1) | s
            bitpos += 1
        else:
            # 9th clock = ACK bit (s==0 ACK, s==1 NACK)
            cur_bytes.append(shifter)
            cur_acks.append('ACK' if s == 0 else 'NACK')
            if len(cur_bytes) == 1:
                first = shifter
                cur['addr7'] = first >> 1
                cur['rw'] = 'R' if (first & 1) else 'W'
            shifter = 0
            bitpos = 0
            # store live lists into cur (JSON-safe)
            cur['bytes'] = list(cur_bytes)
            cur['acks'] = list(cur_acks)
            cur['nbits'] = len(cur_bytes) * 9
    prev_sda = s; prev_scl = c

close('eof_truncated', n)

txs = []
for s in segments:
    if not s['bytes']:
        continue
    addr = s['bytes'][0] >> 1
    rw = 'R' if (s['bytes'][0] & 1) else 'W'
    txs.append({'start': s['start_sample'], 'end': s['end_sample'], 'addr': addr, 'rw': rw,
                'bytes': s['bytes'], 'data': s['bytes'][1:], 'acks': s['acks'],
                'stop_type': s['stop_type'], 'n_bits': s['nbits']})
print("samples", n, "segments_with_bytes", len(txs), "empty_segments", len(segments)-len(txs))
from collections import Counter
print("addr/rw counts:", Counter((t['addr'], t['rw']) for t in txs).most_common(12))
json.dump(txs, open('/home/xdien/.hermes/cache/scratch/zac009/i2caudit_segments.json','w'), indent=1)

print("\n=== all segments addr 0x50 W with 2-byte pointer 0x0390 ===")
for idx,t in enumerate(txs):
    if t['addr']==0x50 and t['rw']=='W' and len(t['data'])>=2 and t['data'][0]==0x03 and t['data'][1]==0x90:
        print("idx",idx,t)
        for j in range(idx, min(idx+3,len(txs))):
            print("  ->",j,txs[j]['addr'],txs[j]['rw'],"ndata",len(txs[j]['data']),"stop",txs[j]['stop_type'],"data",[hex(x) for x in txs[j]['data'][:30]])

print("\n=== reads from 0x50 (all) ===")
for idx,t in enumerate(txs):
    if t['addr']==0x50 and t['rw']=='R':
        print("idx",idx,"start",t['start'],"n",len(t['data']),"acks",len(t['acks']),"stop",t['stop_type'],"data",[hex(x) for x in t['data'][:32]])

print("\n=== last writes to 0x50 near end (pointers) ===")
for idx,t in enumerate(txs):
    if t['addr']==0x50 and t['rw']=='W':
        print(idx,t['start'],"n",len(t['data']),"data",[hex(x) for x in t['data'][:16]])
