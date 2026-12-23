#!/usr/bin/env python3
"""Parse sigrok I2C annotation CSV and reconstruct transactions.

FIXED 2026-12-23 (i2c-audit-report.md):
  * annotations carry the value on the SAME line ("i2c-1: Address write: 40");
    old code expected a separate line and never matched.
  * handle "Start repeat" as repeated_start (flush prior segment, keep flag).
  * reset bit accumulator correctly at ACK/NACK/address/data boundaries.
  * record whether the transaction is a read/write transfer with inline data.

WARNING: CSV produced by sigrok at 1 MHz for a ~350 kHz bit-bang bus can be
misdecoded upstream (false Stop/Start, wrong addresses). Prefer decoding the raw
logic-1-* files with ../i2caudit_decode.py (independent state machine).
"""
import sys, json, re

HEX = re.compile(r'^([0-9a-fA-F]{1,4})$')

def parse_val(s):
    s = s.strip()
    m = HEX.match(s)
    if not m:
        return None
    return int(s, 16)

def parse(path):
    txs = []
    cur = None
    bits = []
    def new_seg(kind='start'):
        return {'start': kind, 'addr_byte': None, 'addr_7bit': None, 'rw': None,
                'data': [], 'acks': [], 'stop': False, 'notes': []}
    def flush(reason):
        nonlocal cur
        if cur is not None:
            cur['stop'] = (reason == 'stop')
            cur['notes'].append(reason)
            txs.append(cur)
            cur = None
    for raw in open(path, encoding='utf-8', errors='replace'):
        line = raw.strip()
        if not line or not line.startswith('i2c-1:'):
            continue
        body = line[len('i2c-1:'):].strip()
        if body == 'Start' or body == 'Start repeat':
            flush('repeated_start' if cur is not None else 'leading_start')
            cur = new_seg('start_repeat' if 'repeat' in body else 'start')
            bits = []
            continue
        if body == 'Stop':
            flush('stop')
            bits = []
            continue
        if cur is None:
            continue
        if body in ('0', '1'):
            bits.append(1 if body == '1' else 0)
            continue
        key, _, val = body.partition(':')
        key = key.strip()
        val = val.strip()
        if key in ('Address write', 'Address read'):
            v = parse_val(val)
            if v is None and bits:
                # reconstruct from 7 bits + direction
                v = 0
                for b in bits[-7:]:
                    v = (v << 1) | b
                v = (v << 1) | (1 if key.endswith('read') else 0)
            if v is not None:
                cur['addr_byte'] = v
                cur['addr_7bit'] = v >> 1
                cur['rw'] = 'R' if (v & 1) else 'W'
            bits = []
            continue
        if key in ('Data write', 'Data read'):
            v = parse_val(val)
            if v is None and len(bits) >= 8:
                v = 0
                for b in bits[:8]:
                    v = (v << 1) | b
            if v is not None:
                cur['data'].append({'value': v, 'rw': 'R' if key.endswith('read') else 'W'})
            bits = []
            continue
        if key in ('ACK', 'NACK') or body in ('ACK', 'NACK'):
            cur['acks'].append('ACK' if (key == 'ACK' or body == 'ACK') else 'NACK')
            bits = []
            continue
        # ignore other annotation kinds (address/data bit labels etc.)
    flush('eof')
    return txs

def main():
    if len(sys.argv) < 2:
        print('usage: parse_i2c.py <csv> [out.json]'); return 1
    txs = parse(sys.argv[1])
    out = sys.argv[2] if len(sys.argv) > 2 else None
    if out:
        json.dump(txs, open(out, 'w'), indent=1)
    print("transactions:", len(txs))
    for i, t in enumerate(txs[:60]):
        print("[%3d] %s addr=%s rw=%s data=%s acks=%s stop=%s" % (
            i, t['start'], hex(t['addr_7bit']) if t['addr_7bit'] is not None else None,
            t['rw'], [hex(x['value']) for x in t['data'][:16]],
            ''.join('+' if a == 'ACK' else '-' for a in t['acks']), t['stop']))
    print("WARNING: if this CSV came from a 1 MHz capture of a fast bus, prefer raw decoder"
          " (../i2caudit_decode.py); see i2c-audit-report.md.")
    return 0

if __name__ == '__main__':
    sys.exit(main())
