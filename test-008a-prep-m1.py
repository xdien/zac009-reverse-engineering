#!/usr/bin/env python3
"""TEST-008A preflight, complete TEST-007 rollback (restore r19 E0 baseline),
verify TEST-008A H8 baseline, then perform M1 (r31+0: 0x01 -> 0x00) and readback.
Single writes with strict ACK/checksum/echo; stops for user audio check of M1.
M2 rollback is prepared but NOT executed.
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
GROUP, BLOCK, SLOT = 4, 7, 0
R31_RECORD = 0x1F
R19_RECORD = 0x13
TIMEOUT = 3.0

BASELINE_BLOCK_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
BASELINE_BLOCK_FILE = Path('/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z/bank04_block7_before.bin')
LANE0_R33 = bytes.fromhex('64 00 00 00 00 00 00 00'.replace(' ', ''))
BASELINE_R31 = bytes.fromhex('01 00 58 02 00 00 00 06'.replace(' ', ''))
BASELINE_R32 = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
BASELINE_R34 = bytes.fromhex('04 00 38 00 f4 01 01 00'.replace(' ', ''))
BASELINE_R35 = bytes.fromhex('a4 01 38 00 f4 01 00 01'.replace(' ', ''))
BASELINE_R19 = bytes.fromhex('40 06 58 02 70 00 00 00'.replace(' ', ''))
M1_R31 = bytes.fromhex('00 00 58 02 00 00 00 06'.replace(' ', ''))
EXPECTED_AFTER_ROLLBACK_SHA = 'e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d'
GLOBALS = (0x02, 0x05, 0x06)
KNOWN_R19 = {
    '40 06 58 02 70 00 00 00',
    '40 06 FE 01 70 00 00 00',
    'C4 09 FE 01 70 00 00 00',
    'C4 09 FE 01 E0 00 00 00',
    'C4 09 FE 01 37 01 00 00',
}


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


def write_frame(dev, out, req, prefix):
    tx_raw = encode_frame(req)
    tx_report = encode_reports(req)[0]
    (out / f'{prefix}_tx_frame.bin').write_bytes(tx_raw)
    (out / f'{prefix}_tx_report.bin').write_bytes(tx_report)
    print(f'{prefix}_TX_FRAME', tx_raw.hex(' ').upper())
    ack_raw = None
    err = None
    deadline = time.monotonic() + TIMEOUT
    try:
        dev.write_report(tx_report, deadline)
        ack_raw = dev.read_report(deadline)
    except Exception as exc:
        err = f'{type(exc).__name__}: {exc}'
    if ack_raw is not None:
        (out / f'{prefix}_rx_ack_report.bin').write_bytes(ack_raw)
        print(f'{prefix}_RX_ACK_REPORT', ack_raw.hex(' ').upper())
    if err or ack_raw is None:
        (out / f'{prefix}_result.json').write_text(json.dumps({'status': 'WRITE_EXCEPTION_NO_RETRY', 'error': err}, indent=2) + '\n')
        raise SystemExit(f'{prefix}_WRITE_EXCEPTION_NO_RETRY: {err}')
    if len(ack_raw) != REPORT_SIZE or ack_raw[:4] != SYNC or ack_raw[4] != 0x51:
        raise SystemExit(f'{prefix}: invalid ACK header/type')
    if ack_raw[5:12] != req.response_key:
        raise SystemExit(f'{prefix}: ACK echo mismatch')
    if int.from_bytes(ack_raw[12:14], 'little') != 0 or ack_raw[15] != 0xAA:
        raise SystemExit(f'{prefix}: ACK length/footer mismatch')
    if xor8(ack_raw[4:14]) != ack_raw[14]:
        raise SystemExit(f'{prefix}: ACK XOR mismatch')
    if any(ack_raw[16:]):
        raise SystemExit(f'{prefix}: ACK nonzero padding')
    ack_info = {
        'type': '0x51 ACK',
        'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
        'ack_xor': f'0x{ack_raw[14]:02x}',
        'ack_echo': ack_raw[5:12].hex(' ').upper(),
        'padding_zero': True,
    }
    print(f'{prefix}_ACK_OK', json.dumps(ack_info))
    return tx_raw, ack_info, ack_raw


def main():
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-008a-prep-m1-{stamp}'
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
        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        (out / 'globals_before.json').write_text(json.dumps(g_before, indent=2) + '\n')
        (out / 'bank04_block7_before.bin').write_bytes(before)
        (out / 'before_readback_reports.bin').write_bytes(b''.join(before_reports))
        print('VERSION', ver.payload.decode())
        print('GLOBALS_BEFORE', json.dumps(g_before))
        print('BEFORE_SHA256', before_sha)
        print('R19_BEFORE', before[0x98:0xA0].hex(' ').upper())
        print('R31_BEFORE', before[0xF8:0x100].hex(' ').upper())
        print('R32_BEFORE', before[0x100:0x108].hex(' ').upper())
        print('R33_BEFORE', before[0x108:0x110].hex(' ').upper())
        print('R34_BEFORE', before[0x110:0x118].hex(' ').upper())
        print('R35_BEFORE', before[0x118:0x120].hex(' ').upper())

        cur_r19 = before[0x98:0xA0]
        if cur_r19.hex(' ').upper() not in KNOWN_R19:
            raise SystemExit(f'current r19 not a known TEST-007 stage payload: {cur_r19.hex(" ")}')
        if before[0xF8:0x100] != BASELINE_R31 or before[0x100:0x108] != BASELINE_R32 or before[0x108:0x110] != LANE0_R33:
            raise SystemExit('TEST-008A H8 base config mismatch before rollback (r31/r32/r33)')
        if before[0x110:0x118] != BASELINE_R34 or before[0x118:0x120] != BASELINE_R35:
            raise SystemExit('r34/r35 not baseline; stopping')
        outside_before = [i for i in range(296) if not (0x98 <= i <= 0x9F) and not (0x108 <= i <= 0x10F) and before[i] != baseline_file[i]]
        if outside_before:
            raise SystemExit(f'unexpected bytes outside r19/r33 before rollback: {outside_before[:16]}')
        if cur_r19 != BASELINE_R19:
            print('ROLLBACK_TEST007_NEEDED', cur_r19.hex(' ').upper(), '->', BASELINE_R19.hex(' ').upper())
            req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R19_RECORD, b'\0\0', BASELINE_R19)
            tx_raw, ack_info, ack_raw = write_frame(dev, out, req, 'rollback_r19')
            (out / 'rollback_r19_tx_frame.bin').write_bytes(tx_raw)
            (out / 'rollback_r19_rx_ack_report.bin').write_bytes(ack_raw)
        else:
            ack_info = None
            print('ROLLBACK_TEST007_ALREADY_BASELINE_NO_WRITE')

        after_rollback, after_rollback_reports = read_block(dev, 7)
        g_after_rollback = read_globals(dev)
        (out / 'bank04_block7_after_rollback.bin').write_bytes(after_rollback)
        (out / 'after_rollback_readback_reports.bin').write_bytes(b''.join(after_rollback_reports))
        rollback_sha = hashlib.sha256(after_rollback).hexdigest()
        rollback_diffs = [(i, before[i], after_rollback[i]) for i in range(296) if before[i] != after_rollback[i]]
        rollback_only_r19 = all(0x98 <= i <= 0x9F for i, _, _ in rollback_diffs)
        print('ROLLBACK_SHA256', rollback_sha)
        print('ROLLBACK_DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in rollback_diffs))
        print('ROLLBACK_ONLY_R19', rollback_only_r19)
        print('ROLLBACK_R19', after_rollback[0x98:0xA0].hex(' ').upper())
        print('ROLLBACK_R31', after_rollback[0xF8:0x100].hex(' ').upper())
        print('ROLLBACK_R32', after_rollback[0x100:0x108].hex(' ').upper())
        print('ROLLBACK_R33', after_rollback[0x108:0x110].hex(' ').upper())
        print('ROLLBACK_R34', after_rollback[0x110:0x118].hex(' ').upper())
        print('ROLLBACK_R35', after_rollback[0x118:0x120].hex(' ').upper())
        print('ROLLBACK_GLOBALS', json.dumps(g_after_rollback))
        rb_ok = (after_rollback[0x98:0xA0] == BASELINE_R19 and after_rollback[0xF8:0x100] == BASELINE_R31 and
                 after_rollback[0x100:0x108] == BASELINE_R32 and after_rollback[0x108:0x110] == LANE0_R33 and
                 after_rollback[0x110:0x118] == BASELINE_R34 and after_rollback[0x118:0x120] == BASELINE_R35 and
                 rollback_only_r19 and g_after_rollback == g_before and rollback_sha == EXPECTED_AFTER_ROLLBACK_SHA)
        if not rb_ok:
            (out / 'result.json').write_text(json.dumps({'status': 'ROLLBACK_TEST007_VERIFY_FAILED', 'rollback_sha': rollback_sha}, indent=2) + '\n')
            raise SystemExit('ROLLBACK_TEST007_VERIFY_FAILED; stopping before M1')

        # M1 write: only r31+0 from 0x01 to 0x00
        req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R31_RECORD, b'\0\0', M1_R31)
        tx_raw, m1_ack, ack_raw = write_frame(dev, out, req, 'm1')
        (out / 'm1_tx_frame.bin').write_bytes(tx_raw)
        (out / 'm1_rx_ack_report.bin').write_bytes(ack_raw)

        after, after_reports = read_block(dev, 7)
        g_after = read_globals(dev)
        (out / 'bank04_block7_after.bin').write_bytes(after)
        (out / 'after_readback_reports.bin').write_bytes(b''.join(after_reports))
        (out / 'globals_after.json').write_text(json.dumps(g_after, indent=2) + '\n')
        after_sha = hashlib.sha256(after).hexdigest()
        diffs = [(i, after_rollback[i], after[i]) for i in range(296) if after_rollback[i] != after[i]]
        r31_after = after[0xF8:0x100]
        only_0xf8 = all(i == 0xF8 for i, _, _ in diffs) and len(diffs) == 1
        outside_after = [i for i in range(296) if not (0x108 <= i <= 0x10F) and after[i] != baseline_file[i]]
        # allow only changed r31+0 and lane0 r33 relative to full baseline
        r31_other_ok = r31_after[1:] == BASELINE_R31[1:]
        r32_ok = after[0x100:0x108] == BASELINE_R32
        r33_ok = after[0x108:0x110] == LANE0_R33
        r34_ok = after[0x110:0x118] == BASELINE_R34
        r35_ok = after[0x118:0x120] == BASELINE_R35
        r19_ok = after[0x98:0xA0] == BASELINE_R19
        eq_other_ok = after[:0x98] == baseline_file[:0x98] and after[0xA0:0xF8] == baseline_file[0xA0:0xF8]
        globals_ok = g_after == g_before
        print('M1_AFTER_SHA256', after_sha)
        print('M1_DIFF_COUNT', len(diffs))
        print('M1_DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('M1_R31_AFTER', r31_after.hex(' ').upper())
        print('M1_ONLY_0XF8', only_0xf8, 'R31_OTHER_OK', r31_other_ok)
        print('M1_R19', after[0x98:0xA0].hex(' ').upper(), 'R19_OK', r19_ok)
        print('M1_R32', after[0x100:0x108].hex(' ').upper(), 'R32_OK', r32_ok)
        print('M1_R33', after[0x108:0x110].hex(' ').upper(), 'R33_OK', r33_ok)
        print('M1_R34', after[0x110:0x118].hex(' ').upper(), 'R34_OK', r34_ok)
        print('M1_R35', after[0x118:0x120].hex(' ').upper(), 'R35_OK', r35_ok)
        print('M1_EQ_OTHER_OK', eq_other_ok, 'GLOBALS_OK', globals_ok)
        print('M1_GLOBALS_AFTER', json.dumps(g_after))
        ok = (r31_after == M1_R31 and only_0xf8 and r31_other_ok and r19_ok and r32_ok and r33_ok and
              r34_ok and r35_ok and eq_other_ok and globals_ok and g_after == g_before)

        m2_rollback = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R31_RECORD, b'\0\0', BASELINE_R31)
        full_rollback_r33 = Frame(0xA1, 1, SLOT, GROUP, BLOCK, 0x21, b'\0\0', bytes.fromhex('64 64 64 64 64 64 64 64'.replace(' ', '')))
        rollback = {
            'status': 'NOT_EXECUTED_AWAITING_USER_CONFIRMATION',
            'm2_r31_payload': BASELINE_R31.hex(' ').upper(),
            'm2_tx_frame': encode_frame(m2_rollback).hex(' ').upper(),
            'full_r33_baseline_payload': '64 64 64 64 64 64 64 64',
            'full_r33_tx_frame': encode_frame(full_rollback_r33).hex(' ').upper(),
            'expected_after_m2_sha256': EXPECTED_AFTER_ROLLBACK_SHA,
            'expected_after_full_rollback_sha256': BASELINE_BLOCK_SHA,
        }
        result = {
            'status': 'READY_FOR_M1_AUDIO_CHECK' if ok else 'M1_VERIFY_FAILED',
            'test': 'TEST-008A preflight + TEST-007 rollback + M1 r31+0=0x00',
            'stamp_utc': stamp, 'device': str(dev.device), 'version': ver.payload.decode(),
            'g0_g1_g2_before': g_before, 'g0_g1_g2_after_rollback': g_after_rollback, 'g0_g1_g2_after': g_after,
            'before_sha256': before_sha,
            'r19_before': cur_r19.hex(' ').upper(), 'r19_after_rollback': after_rollback[0x98:0xA0].hex(' ').upper(),
            'r19_after': after[0x98:0xA0].hex(' ').upper(),
            'rollback_test007': {
                'write_sent': cur_r19 != BASELINE_R19,
                'ack': ack_info,
                'sha256_after': rollback_sha,
                'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in rollback_diffs],
                'only_r19_changed': rollback_only_r19,
                'expected_sha256': EXPECTED_AFTER_ROLLBACK_SHA,
            },
            'm1': {
                'tx_frame': tx_raw.hex(' ').upper(),
                'tx_report_64': encode_reports(req)[0].hex(' ').upper(),
                'ack': m1_ack,
                'ack_report_64': ack_raw.hex(' ').upper(),
                'r31_before': after_rollback[0xF8:0x100].hex(' ').upper(),
                'r31_after': r31_after.hex(' ').upper(),
                'sha256_before': rollback_sha,
                'sha256_after': after_sha,
                'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
                'only_0xf8_changed': only_0xf8,
                'r31_other_bytes_unchanged': r31_other_ok,
                'r19_unchanged': r19_ok, 'r32_unchanged': r32_ok, 'r33_unchanged': r33_ok,
                'r34_unchanged': r34_ok, 'r35_unchanged': r35_ok, 'eq_other_unchanged': eq_other_ok,
                'globals_unchanged': globals_ok,
            },
            'rollback_m2_prepared_not_executed': rollback,
        }
        (out / 'rollback_plan.json').write_text(json.dumps(rollback, indent=2) + '\n')
        (out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
        print('ROLLBACK_M2_PREPARED_NOT_EXECUTED', json.dumps(rollback))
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
