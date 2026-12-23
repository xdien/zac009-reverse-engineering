#!/usr/bin/env python3
"""TEST-001: H8 LPF validation. One read-only baseline/backup, one A1 record write, readback.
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
EXPECTED_G0 = bytes.fromhex('04 00 03 00 00 00 00 00')
EXPECTED_BASELINE_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
OLD_PAYLOAD = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
NEW_PAYLOAD = bytes.fromhex('3c 00 00 01 64 00 00 01'.replace(' ', ''))
GROUP = 4
BLOCK = 7
RECORD = 0x20
SLOT = 0
TIMEOUT = 3.0


def read_request(dev, request, expected, timeout=TIMEOUT):
    """Send one read request and reassemble one exact response frame; no retry."""
    assert request.kind == 0xA2
    assert not request.payload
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
    frame = rx.finish()
    return frame, reports


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    backup_dir = Path.cwd() / f'test-001-backup-{stamp}'
    backup_dir.mkdir(exist_ok=False)
    result = {'stamp_utc': stamp, 'status': 'STARTED'}

    with Hidraw(serial=SERIAL) as dev:
        result['device'] = str(dev.device)

        # 1. Verify firmware version, G0 mode, and block 7 baseline before any write.
        ver, ver_reports = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        g0, g0_reports = read_request(dev, Frame(0xA2, 1, 0, 9, 0x02), len(EXPECTED_G0))
        if g0.payload != EXPECTED_G0:
            raise SystemExit(f'G0 mismatch: {g0.payload.hex(" ")}')
        block_before, block_reports_before = read_request(dev, Frame(0xA2, 1, 0, GROUP, BLOCK, 0x77), 296)
        before = block_before.payload
        before_sha = hashlib.sha256(before).hexdigest()
        if before_sha != EXPECTED_BASELINE_SHA:
            raise SystemExit(f'baseline SHA mismatch: {before_sha}')
        if before[0x100:0x108] != OLD_PAYLOAD:
            raise SystemExit(f'r32 payload mismatch: {before[0x100:0x108].hex(" ")}')

        # 2. Backup block 7 and metadata before write.
        (backup_dir / 'version.txt').write_bytes(ver.payload + b'\n')
        (backup_dir / 'g0.bin').write_bytes(g0.payload)
        (backup_dir / 'bank04_block7_before.bin').write_bytes(before)
        manifest = {
            'stamp_utc': stamp,
            'serial': SERIAL,
            'version': ver.payload.decode('ascii'),
            'g0_hex': g0.payload.hex(' ').upper(),
            'block': 'bank04 block 7',
            'length': len(before),
            'sha256': before_sha,
            'r32_offset': '0x100',
            'r32_before_hex': OLD_PAYLOAD.hex(' ').upper(),
            'r32_after_hex': NEW_PAYLOAD.hex(' ').upper(),
        }
        (backup_dir / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')

        # 3. Build and send exactly one A1 write frame. No retry on timeout/error.
        write_request = Frame(0xA1, 1, SLOT, GROUP, BLOCK, RECORD, b'\0\0', NEW_PAYLOAD)
        tx_raw = encode_frame(write_request)
        tx_reports = encode_reports(write_request)
        if len(tx_reports) != 1:
            raise SystemExit(f'write frame is not one report: {len(tx_reports)}')
        tx_report = tx_reports[0]
        (backup_dir / 'tx_frame.bin').write_bytes(tx_raw)
        (backup_dir / 'tx_report.bin').write_bytes(tx_report)
        print('TX_FRAME', tx_raw.hex(' ').upper())
        print('TX_REPORT', tx_report.hex(' ').upper())

        ack_raw = None
        ack_error = None
        deadline = time.monotonic() + TIMEOUT
        try:
            dev.write_report(tx_report, deadline)
            ack_raw = dev.read_report(deadline)
        except Exception as exc:  # deliberately no retry
            ack_error = f'{type(exc).__name__}: {exc}'
        if ack_raw is not None:
            (backup_dir / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('RX_ACK_REPORT', ack_raw.hex(' ').upper())

        if ack_error is not None or ack_raw is None:
            (backup_dir / 'write_result.json').write_text(json.dumps({
                'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': ack_error,
                'tx_frame': tx_raw.hex(' ').upper(),
            }, indent=2) + '\n')
            print('WRITE_EXCEPTION_NO_RETRY', ack_error)
            return 2

        # 4. Validate ACK exactly (type 0x51, echo, length 0, terminator, XOR, zero padding).
        if len(ack_raw) != REPORT_SIZE:
            ack_error = f'ACK report length {len(ack_raw)} != 64'
        elif ack_raw[:4] != SYNC:
            ack_error = 'ACK missing SYNC'
        elif ack_raw[4] != 0x51:
            ack_error = f'ACK type 0x{ack_raw[4]:02x}, expected 0x51'
        elif ack_raw[5:12] != write_request.response_key:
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
            (backup_dir / 'write_result.json').write_text(json.dumps({
                'status': 'ACK_INVALID', 'error': ack_error,
                'tx_frame': tx_raw.hex(' ').upper(),
                'rx_ack_report': ack_raw.hex(' ').upper(),
            }, indent=2) + '\n')
            print('ACK_INVALID', ack_error)
            return 3

        # 5. Read back all 296 bytes immediately (single read; no other writes).
        ack_info = {
            'type': '0x51 ACK',
            'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
            'ack_xor': f'0x{ack_raw[14]:02x}',
            'ack_echo': ack_raw[5:12].hex(' ').upper(),
            'ack_padding_zero': True,
        }
        print('ACK_OK', json.dumps(ack_info))
        block_after_frame, block_reports_after = read_request(dev, Frame(0xA2, 1, 0, GROUP, BLOCK, 0x77), 296)
        after = block_after_frame.payload
        (backup_dir / 'bank04_block7_after.bin').write_bytes(after)
        (backup_dir / 'readback_reports.bin').write_bytes(b''.join(block_reports_after))
        diffs = [(i, before[i], after[i]) for i in range(len(before)) if before[i] != after[i]]
        expected = {(0x104, 0x80, 0x64), (0x105, 0x3E, 0x00)}
        got = {(i, a, b) for i, a, b in diffs}
        after_sha = hashlib.sha256(after).hexdigest()
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('READBACK_RX_FIRST_16', block_reports_after[0][:16].hex(' ').upper())
        ok = got == expected
        result.update({
            'status': 'VERIFIED_OK' if ok else 'UNEXPECTED_DIFF',
            'backup_dir': str(backup_dir),
            'tx_frame': tx_raw.hex(' ').upper(),
            'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info,
            'ack_report_64': ack_raw.hex(' ').upper(),
            'before_sha256': before_sha,
            'after_sha256': after_sha,
            'r32_after_hex': after[0x100:0x108].hex(' ').upper(),
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'expected_diffs_only_0x104_0x105': ok,
        })
        (backup_dir / 'write_result.json').write_text(json.dumps(result, indent=2) + '\n')

        # 6. Prepare rollback plan only; do not execute it.
        rollback_req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, RECORD, b'\0\0', OLD_PAYLOAD)
        rollback_raw = encode_frame(rollback_req)
        rollback_report = encode_reports(rollback_req)[0]
        rollback_plan = {
            'status': 'NOT_EXECUTED_AWAITING_EXPLICIT_CONFIRMATION',
            'original_payload_hex': OLD_PAYLOAD.hex(' ').upper(),
            'rollback_tx_frame': rollback_raw.hex(' ').upper(),
            'rollback_tx_report_64': rollback_report.hex(' ').upper(),
            'rollback_after_click': 'A2/04/07 readback and require exactly 0x104:64->80, 0x105:00->3E',
        }
        (backup_dir / 'rollback_plan.json').write_text(json.dumps(rollback_plan, indent=2) + '\n')
        print('ROLLBACK_PREPARED_NOT_EXECUTED', rollback_raw.hex(' ').upper())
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
