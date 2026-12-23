#!/usr/bin/env python3
"""TEST-006 gain writer: write G0..G4 r31 payload, verify only 0xFA-0xFB gain field changes.
Usage: python3 test-006-gain-write.py G1
Single A1 write attempt, no retry, no other writes; stops for manual measurement.
"""
import argparse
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
GROUP, BLOCK, SLOT = 4, 7, 0
R31_RECORD = 0x1F
TIMEOUT = 3.0

BASELINE_BLOCK_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
BASELINE_BLOCK_FILE = Path('/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z/bank04_block7_before.bin')
BASELINE_R33 = bytes.fromhex('64 64 64 64 64 64 64 64'.replace(' ', ''))
LANE0_R33 = bytes.fromhex('64 00 00 00 00 00 00 00'.replace(' ', ''))
BASELINE_R31 = bytes.fromhex('01 00 58 02 00 00 00 06'.replace(' ', ''))
BASELINE_R32 = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
BASELINE_R34 = bytes.fromhex('04 00 38 00 f4 01 01 00'.replace(' ', ''))
BASELINE_R35 = bytes.fromhex('a4 01 38 00 f4 01 00 01'.replace(' ', ''))
GLOBALS = (0x02, 0x05, 0x06)

CONFIGS = {
    'G0': (600, '01 00 58 02 00 00 00 06', '0 dB'),
    'G1': (570, '01 00 3A 02 00 00 00 06', '-3 dB'),
    'G2': (540, '01 00 1C 02 00 00 00 06', '-6 dB'),
    'G3': (510, '01 00 FE 01 00 00 00 06', '-9 dB'),
    'G4': (480, '01 00 E0 01 00 00 00 06', '-12 dB'),
}
ALL_R31_PAYLOADS = {p: n for n, (_, p, _) in CONFIGS.items()}


def read_request(dev, request, expected, timeout=TIMEOUT):
    assert request.kind == 0xA2 and not request.payload
    (report,) = encode_reports(request)
    deadline = time.monotonic() + timeout
    dev.write_report(report, deadline)
    rx = Reassembler(expected, expected_payload=expected)
    reports = []
    count = (expected + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
    for i in range(count):
        inc = dev.read_report(deadline)
        reports.append(inc)
        if i == 0 and isinstance(inc, bytes) and len(inc) == REPORT_SIZE and inc[:4] == SYNC:
            if inc[4] != 0x53:
                raise ProtocolError(f'unexpected response type 0x{inc[4]:02x}')
            if inc[5:12] != request.response_key:
                raise ProtocolError('response header/echo mismatch')
        if rx.feed(inc) is not None:
            break
    return rx.finish(), reports


def read_globals(dev):
    out = {}
    for idx in GLOBALS:
        f, _ = read_request(dev, Frame(0xA2, 1, 0, 9, idx), 8)
        out[f'{idx:02x}'] = f.payload.hex(' ').upper()
    return out


def read_block(dev, block):
    f, reports = read_request(dev, Frame(0xA2, 1, 0, 4, block, 0x77), 296)
    return f.payload, reports


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('config', choices=sorted(CONFIGS))
    args = ap.parse_args()
    name = args.config
    raw, payload_hex, hypo_db = CONFIGS[name]
    target = bytes.fromhex(payload_hex.replace(' ', ''))
    if len(target) != 8:
        raise SystemExit('invalid payload length')
    if target[:2] != BASELINE_R31[:2] or target[4:] != BASELINE_R31[4:]:
        raise SystemExit('target must only change r31 gain field bytes 2..3')
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-006-{name}-{stamp}'
    out.mkdir(exist_ok=False)
    baseline_file = BASELINE_BLOCK_FILE.read_bytes()
    if len(baseline_file) != 296 or hashlib.sha256(baseline_file).hexdigest() != BASELINE_BLOCK_SHA:
        raise SystemExit('baseline block7 file missing/corrupt')

    with Hidraw(serial=SERIAL) as dev:
        ver, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        g_before = read_globals(dev)
        before, before_reports = read_block(dev, 7)
        before_sha = hashlib.sha256(before).hexdigest()
        current_r31 = before[0xF8:0x100]
        current_r33 = before[0x108:0x110]
        print('VERSION', ver.payload.decode())
        print('CONFIG', name, raw, hypo_db)
        print('GLOBALS_BEFORE', json.dumps(g_before))
        print('BEFORE_SHA256', before_sha)
        print('R31_BEFORE', current_r31.hex(' ').upper())
        print('R31_TARGET', target.hex(' ').upper())
        print('R33_BEFORE', current_r33.hex(' ').upper())

        if current_r31.hex(' ').upper() not in ALL_R31_PAYLOADS:
            raise SystemExit(f'current r31 not a known G0..G4 payload: {current_r31.hex(" ")}')
        if current_r31 == target:
            raise SystemExit(f'{name} already active; nothing written')
        if current_r33 != LANE0_R33:
            raise SystemExit(f'r33 is not lane-0-only: {current_r33.hex(" ")}; stopping')
        if before[0x100:0x108] != BASELINE_R32 or before[0x110:0x118] != BASELINE_R34 or before[0x118:0x120] != BASELINE_R35:
            raise SystemExit('r32/r34/r35 not baseline; stopping')
        outside_before = [i for i in range(296) if not (0xF8 <= i <= 0xFF) and not (0x108 <= i <= 0x10F) and before[i] != baseline_file[i]]
        if outside_before:
            raise SystemExit(f'unexpected bytes outside r31/r33 before write: {outside_before[:16]}')

        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        (out / 'globals_before.json').write_text(json.dumps(g_before, indent=2) + '\n')
        (out / 'bank04_block7_before.bin').write_bytes(before)
        (out / 'before_readback_reports.bin').write_bytes(b''.join(before_reports))

        req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R31_RECORD, b'\0\0', target)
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
        except Exception as exc:
            err = f'{type(exc).__name__}: {exc}'
        if ack_raw is not None:
            (out / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('RX_ACK_REPORT', ack_raw.hex(' ').upper())
        if err or ack_raw is None:
            (out / 'result.json').write_text(json.dumps({'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': err}, indent=2) + '\n')
            raise SystemExit(f'WRITE_EXCEPTION_NO_RETRY: {err}')
        if len(ack_raw) != REPORT_SIZE or ack_raw[:4] != SYNC or ack_raw[4] != 0x51:
            raise SystemExit('invalid ACK header/type')
        if ack_raw[5:12] != req.response_key:
            raise SystemExit('ACK echo mismatch')
        if int.from_bytes(ack_raw[12:14], 'little') != 0 or ack_raw[15] != 0xAA:
            raise SystemExit('ACK length/footer mismatch')
        if xor8(ack_raw[4:14]) != ack_raw[14]:
            raise SystemExit('ACK XOR mismatch')
        if any(ack_raw[16:]):
            raise SystemExit('ACK nonzero padding')
        ack_info = {
            'type': '0x51 ACK',
            'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
            'ack_xor': f'0x{ack_raw[14]:02x}',
            'ack_echo': ack_raw[5:12].hex(' ').upper(),
            'padding_zero': True,
        }
        print('ACK_OK', json.dumps(ack_info))

        after, after_reports = read_block(dev, 7)
        g_after = read_globals(dev)
        (out / 'bank04_block7_after.bin').write_bytes(after)
        (out / 'after_readback_reports.bin').write_bytes(b''.join(after_reports))
        (out / 'globals_after.json').write_text(json.dumps(g_after, indent=2) + '\n')
        after_sha = hashlib.sha256(after).hexdigest()
        diffs = [(i, before[i], after[i]) for i in range(296) if before[i] != after[i]]
        r31_after = after[0xF8:0x100]
        r33_after = after[0x108:0x110]
        only_gain_field = all(i in (0xFA, 0xFB) for i, _, _ in diffs)
        only_r31_r33_region = all((0xF8 <= i <= 0xFF) or (0x108 <= i <= 0x10F) for i, _, _ in diffs)
        outside_after = [i for i in range(296) if not (0xF8 <= i <= 0xFF) and not (0x108 <= i <= 0x10F) and after[i] != baseline_file[i]]
        r33_unchanged = r33_after == LANE0_R33
        other_records_ok = (after[0xF8:0x100] == target and after[0x100:0x108] == BASELINE_R32 and
                            after[0x110:0x118] == BASELINE_R34 and after[0x118:0x120] == BASELINE_R35)
        globals_ok = g_after == g_before
        eq_unchanged = after[:0xF8] == baseline_file[:0xF8]
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('R31_AFTER', r31_after.hex(' ').upper())
        print('R33_AFTER', r33_after.hex(' ').upper())
        print('ONLY_GAIN_FIELD_CHANGED', only_gain_field, 'ONLY_R31_R33_REGION', only_r31_r33_region, 'OUTSIDE_AFTER', outside_after[:16])
        print('R33_UNCHANGED', r33_unchanged, 'OTHER_RECORDS_OK', other_records_ok, 'EQ_UNCHANGED', eq_unchanged, 'GLOBALS_OK', globals_ok)
        print('GLOBALS_AFTER', json.dumps(g_after))
        print('R32_AFTER', after[0x100:0x108].hex(' ').upper())
        print('R34_AFTER', after[0x110:0x118].hex(' ').upper())
        print('R35_AFTER', after[0x118:0x120].hex(' ').upper())
        raw_after = int.from_bytes(r31_after[2:4], 'little')
        ok = (r31_after == target and raw_after == raw and only_gain_field and only_r31_r33_region and
              not outside_after and r33_unchanged and other_records_ok and eq_unchanged and globals_ok)
        rollback_r33 = Frame(0xA1, 1, SLOT, GROUP, BLOCK, 0x21, b'\0\0', BASELINE_R33)
        rollback_r31 = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R31_RECORD, b'\0\0', BASELINE_R31)
        rollback = {
            'status': 'NOT_EXECUTED_AWAITING_USER_CONFIRMATION',
            'r33_payload': BASELINE_R33.hex(' ').upper(),
            'r33_tx_frame': encode_frame(rollback_r33).hex(' ').upper(),
            'r31_payload': BASELINE_R31.hex(' ').upper(),
            'r31_tx_frame': encode_frame(rollback_r31).hex(' ').upper(),
            'expected_after_sha256': BASELINE_BLOCK_SHA,
        }
        result = {
            'status': f'READY_FOR_{name}_MEASUREMENT' if ok else f'{name}_VERIFY_FAILED',
            'test': f'TEST-006 {name} raw {raw} ({hypo_db} hypothesis)',
            'stamp_utc': stamp, 'device': str(dev.device), 'version': ver.payload.decode(),
            'g0_g1_g2_before': g_before, 'g0_g1_g2_after': g_after,
            'r31_before': current_r31.hex(' ').upper(), 'r31_after': r31_after.hex(' ').upper(),
            'raw_before': int.from_bytes(current_r31[2:4], 'little'), 'raw_after': raw_after,
            'r33_after': r33_after.hex(' ').upper(),
            'r32_after': after[0x100:0x108].hex(' ').upper(),
            'r34_after': after[0x110:0x118].hex(' ').upper(),
            'r35_after': after[0x118:0x120].hex(' ').upper(),
            'before_sha256': before_sha, 'after_sha256': after_sha,
            'tx_frame': tx_raw.hex(' ').upper(), 'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info, 'ack_report_64': ack_raw.hex(' ').upper(),
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'only_gain_field_changed': only_gain_field, 'only_r31_r33_region': only_r31_r33_region,
            'r33_unchanged': r33_unchanged, 'other_records_ok': other_records_ok,
            'eq_unchanged': eq_unchanged, 'globals_ok': globals_ok,
            'rollback_prepared_not_executed': rollback,
        }
        (out / 'rollback_plan.json').write_text(json.dumps(rollback, indent=2) + '\n')
        (out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print('ROLLBACK_PREPARED_NOT_EXECUTED', json.dumps(rollback))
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
