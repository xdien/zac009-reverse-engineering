#!/usr/bin/env python3
"""TEST-001 rollback: single A1 write of original r32 payload, then full 296-byte readback.
No automatic retry; no other writes. Executed after explicit user confirmation.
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
MODIFIED_SHA = '5d4ee4198ed3aabf44c7ac94830adfaefaca44a8d9df7d93aebb04c5dd6bf96d'
ORIGINAL_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
MODIFIED_PAYLOAD = bytes.fromhex('3c 00 00 01 64 00 00 01'.replace(' ', ''))
ORIGINAL_PAYLOAD = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
ORIGINAL_BACKUP = Path('/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z/bank04_block7_before.bin')
TIMEOUT = 3.0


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
        result = rx.feed(incoming)
        if result is not None:
            break
    return rx.finish(), reports


def read_g0(dev):
    frame, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 0x02), 8)
    return frame.payload


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out_dir = Path.cwd() / f'test-001-rollback-{stamp}'
    out_dir.mkdir(exist_ok=False)
    original_file = ORIGINAL_BACKUP.read_bytes()
    if len(original_file) != 296 or hashlib.sha256(original_file).hexdigest() != ORIGINAL_SHA:
        raise SystemExit('original backup file missing/corrupt')

    with Hidraw(serial=SERIAL) as dev:
        ver, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        g0 = read_g0(dev)
        block, _ = read_request(dev, Frame(0xA2, 1, 0, 4, 7, 0x77), 296)
        before = block.payload
        before_sha = hashlib.sha256(before).hexdigest()
        print('G0_BEFORE_ROLLBACK', g0.hex(' ').upper())
        print('BEFORE_SHA256', before_sha)
        if before_sha != MODIFIED_SHA:
            raise SystemExit(f'current block SHA is not the tested modified state: {before_sha}')
        if before[0x100:0x108] != MODIFIED_PAYLOAD:
            raise SystemExit(f'current r32 is not modified payload: {before[0x100:0x108].hex(" ")}')

        (out_dir / 'bank04_block7_before_rollback.bin').write_bytes(before)
        (out_dir / 'g0_before.bin').write_bytes(g0)
        (out_dir / 'version.txt').write_bytes(ver.payload + b'\n')

        req = Frame(0xA1, 1, 0, 4, 7, 0x20, b'\0\0', ORIGINAL_PAYLOAD)
        tx_raw = encode_frame(req)
        tx_report = encode_reports(req)[0]
        (out_dir / 'tx_frame.bin').write_bytes(tx_raw)
        (out_dir / 'tx_report.bin').write_bytes(tx_report)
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
            (out_dir / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('RX_ACK_REPORT', ack_raw.hex(' ').upper())
        if err is not None or ack_raw is None:
            (out_dir / 'result.json').write_text(json.dumps({'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': err}, indent=2) + '\n')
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
        if ack_error is not None:
            (out_dir / 'result.json').write_text(json.dumps({'status': 'ACK_INVALID', 'error': ack_error}, indent=2) + '\n')
            print('ACK_INVALID', ack_error)
            return 3
        print('ACK_OK')

        after_frame, after_reports = read_request(dev, Frame(0xA2, 1, 0, 4, 7, 0x77), 296)
        after = after_frame.payload
        (out_dir / 'bank04_block7_after_rollback.bin').write_bytes(after)
        (out_dir / 'readback_reports.bin').write_bytes(b''.join(after_reports))
        g0_after = read_g0(dev)
        (out_dir / 'g0_after.bin').write_bytes(g0_after)
        after_sha = hashlib.sha256(after).hexdigest()
        diffs = [(i, before[i], after[i]) for i in range(296) if before[i] != after[i]]
        got = {(i, a, b) for i, a, b in diffs}
        expected = {(0x104, 0x64, 0x80), (0x105, 0x00, 0x3E)}
        matches_original = (after == original_file and after_sha == ORIGINAL_SHA)
        print('G0_AFTER_ROLLBACK', g0_after.hex(' ').upper())
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('R32_AFTER', after[0x100:0x108].hex(' ').upper())
        print('MATCHES_ORIGINAL_BACKUP', matches_original)
        result = {
            'status': 'ROLLBACK_VERIFIED_OK' if (got == expected and matches_original) else 'ROLLBACK_UNEXPECTED',
            'g0_before': g0.hex(' ').upper(),
            'g0_after': g0_after.hex(' ').upper(),
            'tx_frame': tx_raw.hex(' ').upper(),
            'tx_report_64': tx_report.hex(' ').upper(),
            'ack_report_64': ack_raw.hex(' ').upper(),
            'before_sha256': before_sha,
            'after_sha256': after_sha,
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'expected_diffs_only_0x104_0x105': got == expected,
            'matches_original_backup': matches_original,
            'r32_after': after[0x100:0x108].hex(' ').upper(),
        }
        (out_dir / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print('RESULT', json.dumps(result))
        return 0 if result['status'] == 'ROLLBACK_VERIFIED_OK' else 4


if __name__ == '__main__':
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except Exception as exc:
        print('FATAL_NO_RETRY', type(exc).__name__, str(exc))
        sys.exit(10)
