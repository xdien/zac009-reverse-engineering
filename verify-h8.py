#!/usr/bin/env python3
"""Read-only verification of current H8 block7/r33 state (no writes)."""
import hashlib
import json
import time
from zac009.frame import Frame, OVERHEAD, ProtocolError, REPORT_SIZE, Reassembler, SYNC, encode_reports
from zac009.hidraw import Hidraw

SERIAL = '497521743638'
TIMEOUT = 3.0


def read_req(dev, req, expected):
    assert req.kind == 0xA2 and not req.payload
    (report,) = encode_reports(req)
    deadline = time.monotonic() + TIMEOUT
    dev.write_report(report, deadline)
    rx = Reassembler(expected, expected_payload=expected)
    count = (expected + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
    for i in range(count):
        inc = dev.read_report(deadline)
        if i == 0 and isinstance(inc, bytes) and len(inc) == REPORT_SIZE and inc[:4] == SYNC:
            if inc[4] != 0x53 or inc[5:12] != req.response_key:
                raise ProtocolError('bad response header')
        if rx.feed(inc) is not None:
            break
    return rx.finish().payload


with Hidraw(serial=SERIAL) as dev:
    ver = read_req(dev, Frame(0xA2, 1, 0, 9, 4), 11)
    g = {}
    for idx in (0x02, 0x05, 0x06):
        g[f'{idx:02x}'] = read_req(dev, Frame(0xA2, 1, 0, 9, idx), 8).hex(' ').upper()
    blk = read_req(dev, Frame(0xA2, 1, 0, 4, 7, 0x77), 296)
    sha = hashlib.sha256(blk).hexdigest()
    print('VERSION', ver.decode())
    print('GLOBALS', json.dumps(g))
    print('BLOCK7_SHA256', sha)
    print('R31', blk[0xF8:0x100].hex(' ').upper())
    print('R32', blk[0x100:0x108].hex(' ').upper())
    print('R33', blk[0x108:0x110].hex(' ').upper())
    print('R34', blk[0x110:0x118].hex(' ').upper())
    print('R35', blk[0x118:0x120].hex(' ').upper())
    t2 = bytes.fromhex('64 00 64 00 00 00 00 00'.replace(' ', ''))
    print('IS_T2_R33', blk[0x108:0x110] == t2)
    print('MATCHES_T2_SHA', sha == 'ecc3a96081d2ba20ddffaa4e904a605bec7f75f2834b1c90cdd373c9854974f9')
