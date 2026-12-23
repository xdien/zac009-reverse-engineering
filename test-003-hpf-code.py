#!/usr/bin/env python3
"""TEST-003: HPF filter-code validation. Read preconditions + backup, one A1 record write, readback.
No automatic retry, no rollback, no other writes.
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
EXPECTED_BASELINE_SHA = '84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb'
OLD_PAYLOAD = bytes.fromhex('e8 03 00 01 80 3e 00 01'.replace(' ', ''))
NEW_PAYLOAD = bytes.fromhex('e8 03 00 03 80 3e 00 01'.replace(' ', ''))
GROUP, BLOCK, RECORD, SLOT = 4, 7, 0x20, 0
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
        res = rx.feed(incoming)
        if res is not None:
            break
    return rx.finish(), reports


def read_g0(dev):
    f, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 0x02), 8)
    return f.payload


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-003-backup-{stamp}'
    out.mkdir(exist_ok=False)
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
        if before_sha != EXPECTED_BASELINE_SHA:
            raise SystemExit(f'current block SHA is not TEST-002 state: {before_sha}')
        if before[0x100:0x108] != OLD_PAYLOAD:
            raise SystemExit(f'r32 baseline payload mismatch: {before[0x100:0x108].hex(" ")}')

        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        (out / 'g0_before.bin').write_bytes(g0_before)
        (out / 'bank04_block7_before.bin').write_bytes(before)
        (out / 'manifest.json').write_text(json.dumps({
            'test': 'TEST-003 HPF filter-code',
            'stamp_utc': stamp,
            'serial': SERIAL,
            'version': ver.payload.decode(),
            'g0_before': g0_before.hex(' ').upper(),
            'baseline_sha256': before_sha,
            'r32_before': OLD_PAYLOAD.hex(' ').upper(),
            'r32_after': NEW_PAYLOAD.hex(' ').upper(),
        }, indent=2) + '\n')

        req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, RECORD, b'\0\0', NEW_PAYLOAD)
        tx_raw = encode_frame(req)
        tx_reports = encode_reports(req)
        if len(tx_reports) != 1:
            raise SystemExit('write frame must encode to one report')
        tx_report = tx_reports[0]
        (out / 'tx_frame.bin').write_bytes(tx_raw)
        (out / 'tx_report.bin').write_bytes(tx_report)
        print('TX_FRAME', tx_raw.hex(' ').upper())
        print('TX_REPORT', tx_report.hex(' ').upper())

        ack_raw = None
        ack_error = None
        deadline = time.monotonic() + TIMEOUT
        try:
            dev.write_report(tx_report, deadline)
            ack_raw = dev.read_report(deadline)
        except Exception as exc:  # single attempt only; no retry
            ack_error = f'{type(exc).__name__}: {exc}'
        if ack_raw is not None:
            (out / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('RX_ACK_REPORT', ack_raw.hex(' ').upper())
        if ack_error or ack_raw is None:
            (out / 'write_result.json').write_text(json.dumps({'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': ack_error, 'tx_frame': tx_raw.hex(' ').upper()}, indent=2) + '\n')
            print('WRITE_EXCEPTION_NO_RETRY', ack_error)
            return 2

        if len(ack_raw) != REPORT_SIZE:
            ack_error = f'ACK report length {len(ack_raw)} != 64'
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
            (out / 'write_result.json').write_text(json.dumps({'status': 'ACK_INVALID', 'error': ack_error, 'tx_frame': tx_raw.hex(' ').upper(), 'rx_ack_report': ack_raw.hex(' ').upper()}, indent=2) + '\n')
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
        (out / 'bank04_block7_after.bin').write_bytes(after)
        (out / 'readback_reports.bin').write_bytes(b''.join(after_reports))
        (out / 'g0_after.bin').write_bytes(g0_after)
        after_sha = hashlib.sha256(after).hexdigest()
        diffs = [(i, before[i], after[i]) for i in range(296) if before[i] != after[i]]
        got = {(i, a, b) for i, a, b in diffs}
        expected = {(0x103, 0x01, 0x03)}
        ok = got == expected
        print('G0_AFTER', g0_after.hex(' ').upper())
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('R32_AFTER', after[0x100:0x108].hex(' ').upper())
        print('READBACK_RX_FIRST_16', after_reports[0][:16].hex(' ').upper())
        result = {
            'status': 'VERIFIED_OK' if ok else 'UNEXPECTED_DIFF',
            'stamp_utc': stamp,
            'device': str(dev.device),
            'backup_dir': str(out),
            'g0_before': g0_before.hex(' ').upper(),
            'g0_after': g0_after.hex(' ').upper(),
            'tx_frame': tx_raw.hex(' ').upper(),
            'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info,
            'ack_report_64': ack_raw.hex(' ').upper(),
            'before_sha256': before_sha,
            'after_sha256': after_sha,
            'r32_after_hex': after[0x100:0x108].hex(' ').upper(),
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'expected_diffs_only_0x103': ok,
            'g0_unchanged': g0_before == g0_after,
        }
        (out / 'write_result.json').write_text(json.dumps(result, indent=2) + '\n')

        rollback_req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, RECORD, b'\0\0', OLD_PAYLOAD)
        rollback_plan = {
            'status': 'NOT_EXECUTED_AWAITING_EXPLICIT_CONFIRMATION',
            'original_payload_hex': OLD_PAYLOAD.hex(' ').upper(),
            'rollback_tx_frame': encode_frame(rollback_req).hex(' ').upper(),
            'rollback_tx_report_64': encode_reports(rollback_req)[0].hex(' ').upper(),
            'rollback_after': 'A2/04/07 readback; require 0x103:03->01; SHA 84d3aef25e8592de5574d7b5125c3f99d5d23538776e27916d197a1df4facebb',
        }
        (out / 'rollback_plan.json').write_text(json.dumps(rollback_plan, indent=2) + '\n')
        print('ROLLBACK_PREPARED_NOT_EXECUTED', rollback_plan['rollback_tx_frame'])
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
