#!/usr/bin/env python3
"""TEST-003 rollback: restore r32 filter code 0x03 -> 0x01 while keeping HPF 1000 Hz.
Single A1 write + full 296-byte readback. No retry, no other writes.
"""
import hashlib
import json
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

from zac009.frame import Frame, OVERHEAD, ProtocolError, REPORT_SIZE, Reassembler, SYNC, encode_frame, encode_reports, xor8
from zac009.hidraw import Hidraw

SERIAL = '497521743638'
EXPECTED_VERSION = b'MLPH-EV1.03'
CURRENT_SHA = '7dc253b74b70a772c533f6bd6b0e36b93008d2a8f09db7bb9b57a296d70f033d'
TARGET_SHA = '84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb'
CURRENT_PAYLOAD = bytes.fromhex('e8 03 00 03 80 3e 00 01'.replace(' ', ''))
TARGET_PAYLOAD = bytes.fromhex('e8 03 00 01 80 3e 00 01'.replace(' ', ''))
GROUP, BLOCK, RECORD, SLOT = 4, 7, 0x20, 0
TIMEOUT = 3.0
TARGET_FILE = Path('/home/xdien/workspaces/dsp-zac009/test-003-backup-20261223T112240Z/bank04_block7_before.bin')


def read_request(dev, request, expected, timeout=TIMEOUT):
    assert request.kind == 0xA2 and not request.payload
    (report,) = encode_reports(request)
    deadline = time.monotonic() + timeout
    dev.write_report(report, deadline)
    rx = Reassembler(expected, expected_payload=expected)
    reports = []
    count = (expected + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
    for report_index in range(count):
        incoming = dev.read_report(deadline)
        reports.append(incoming)
        if report_index == 0 and isinstance(incoming, bytes) and len(incoming) == REPORT_SIZE and incoming[:4] == SYNC:
            if incoming[4] != 0x53:
                raise ProtocolError(f'unexpected response type 0x{incoming[4]:02x}')
            if incoming[5:12] != request.response_key:
                raise ProtocolError('response header/echo mismatch')
        res = rx.feed(incoming)
        if res is not None:
            break
    return rx.finish(), reports


def read_g0(dev):
    f, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 0x02), 8)
    return f.payload


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-003-rollback-{stamp}'
    out.mkdir(exist_ok=False)
    target = TARGET_FILE.read_bytes()
    if len(target) != 296 or hashlib.sha256(target).hexdigest() != TARGET_SHA:
        raise SystemExit('target backup mismatch')

    with Hidraw(serial=SERIAL) as dev:
        ver, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        g0_before = read_g0(dev)
        blk, _ = read_request(dev, Frame(0xA2, 1, 0, GROUP, BLOCK, 0x77), 296)
        before = blk.payload
        before_sha = hashlib.sha256(before).hexdigest()
        print('VERSION', ver.payload.decode())
        print('G0_BEFORE', g0_before.hex(' ').upper())
        print('BEFORE_SHA256', before_sha)
        print('R32_BEFORE', before[0x100:0x108].hex(' ').upper())
        if before_sha != CURRENT_SHA:
            raise SystemExit(f'current block SHA is not TEST-003 state: {before_sha}')
        if before[0x100:0x108] != CURRENT_PAYLOAD:
            raise SystemExit(f'current r32 mismatch: {before[0x100:0x108].hex(" ")}')

        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        (out / 'g0_before.bin').write_bytes(g0_before)
        (out / 'bank04_block7_before_rollback.bin').write_bytes(before)

        req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, RECORD, b'\0\0', TARGET_PAYLOAD)
        tx_raw = encode_frame(req)
        tx_report = encode_reports(req)[0]
        (out / 'tx_frame.bin').write_bytes(tx_raw)
        (out / 'tx_report.bin').write_bytes(tx_report)
        print('TX_FRAME', tx_raw.hex(' ').upper())
        print('TX_REPORT', tx_report.hex(' ').upper())

        ack_raw = None
        err = None
        deadline = time.monotonic() + TIMEOUT
        try:
            dev.write_report(tx_report, deadline)
            ack_raw = dev.read_report(deadline)
        except Exception as exc:  # no retry
            err = f'{type(exc).__name__}: {exc}'
        if ack_raw is not None:
            (out / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('RX_ACK_REPORT', ack_raw.hex(' ').upper())
        if err or ack_raw is None:
            (out / 'result.json').write_text(json.dumps({'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': err}, indent=2) + '\n')
            print('WRITE_EXCEPTION_NO_RETRY', err)
            return 2

        ack_error = None
        if len(ack_raw) != REPORT_SIZE:
            ack_error = f'ACK length {len(ack_raw)} != 64'
        elif ack_raw[:4] != SYNC:
            ack_error = 'ACK missing SYNC'
        elif ack_raw[4] != 0x51:
            ack_error = f'ACK type 0x{ack_raw[4]:02x}, expected 0x51'
        elif ack_raw[5:12] != req.response_key:
            ack_error = 'ACK echo mismatch'
        elif int.from_bytes(ack_raw[12:14], 'little') != 0:
            ack_error = 'ACK payload length is not 0'
        elif ack_raw[15] != 0xAA:
            ack_error = 'ACK missing AA'
        elif xor8(ack_raw[4:14]) != ack_raw[14]:
            ack_error = 'ACK XOR mismatch'
        elif any(ack_raw[16:]):
            ack_error = 'ACK nonzero padding'
        if ack_error:
            (out / 'result.json').write_text(json.dumps({'status': 'ACK_INVALID', 'error': ack_error}, indent=2) + '\n')
            print('ACK_INVALID', ack_error)
            return 3
        ack_info = {
            'type': '0x51 ACK',
            'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
            'ack_xor': f'0x{ack_raw[14]:02x}',
            'ack_echo': ack_raw[5:12].hex(' ').upper(),
            'ack_padding_zero': True,
        }
        print('ACK_OK', json.dumps(ack_info))

        after_frame, after_reports = read_request(dev, Frame(0xA2, 1, 0, GROUP, BLOCK, 0x77), 296)
        after = after_frame.payload
        g0_after = read_g0(dev)
        (out / 'bank04_block7_after_rollback.bin').write_bytes(after)
        (out / 'readback_reports.bin').write_bytes(b''.join(after_reports))
        (out / 'g0_after.bin').write_bytes(g0_after)
        after_sha = hashlib.sha256(after).hexdigest()
        diffs = [(i, before[i], after[i]) for i in range(296) if before[i] != after[i]]
        got = {(i, a, b) for i, a, b in diffs}
        expected = {(0x103, 0x03, 0x01)}
        matches_target = (after == target and after_sha == TARGET_SHA)
        ok = got == expected and matches_target
        print('G0_AFTER', g0_after.hex(' ').upper())
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('R32_AFTER', after[0x100:0x108].hex(' ').upper())
        print('MATCHES_TARGET_T002_STATE', matches_target)
        result = {
            'status': 'ROLLBACK_VERIFIED_OK' if ok else 'ROLLBACK_UNEXPECTED',
            'stamp_utc': stamp,
            'device': str(dev.device),
            'g0_before': g0_before.hex(' ').upper(),
            'g0_after': g0_after.hex(' ').upper(),
            'tx_frame': tx_raw.hex(' ').upper(),
            'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info,
            'ack_report_64': ack_raw.hex(' ').upper(),
            'before_sha256': before_sha,
            'after_sha256': after_sha,
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'expected_diff_only_0x103': got == expected,
            'matches_target_test002_state': matches_target,
            'target_sha256': TARGET_SHA,
            'r32_after': after[0x100:0x108].hex(' ').upper(),
            'g0_unchanged': g0_before == g0_after,
        }
        (out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print('RESULT_JSON', json.dumps(result, ensure_ascii=False))
        return 0 if ok else 4


if __name__ == '__main__':
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except Exception as exc:
        print('FATAL_NO_RETRY', type(exc).__name__, str(exc))
        sys.exit(10)
