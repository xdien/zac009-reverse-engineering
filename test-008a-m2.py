#!/usr/bin/env python3
"""TEST-008A M2 re-enable: restore r31+0 from 0x00 to 0x01 after user confirms M1 silence.
Single A1 write; full readback; verifies only 0xF8 changes and block returns to e1480... state.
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
TIMEOUT = 3.0

BASELINE_BLOCK_SHA = 'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4'
BASELINE_BLOCK_FILE = Path('/home/xdien/workspaces/dsp-zac009/test-001-backup-20261223T103127Z/bank04_block7_before.bin')
LANE0_R33 = bytes.fromhex('64 00 00 00 00 00 00 00'.replace(' ', ''))
BASELINE_R31 = bytes.fromhex('01 00 58 02 00 00 00 06'.replace(' ', ''))
M1_R31 = bytes.fromhex('00 00 58 02 00 00 00 06'.replace(' ', ''))
BASELINE_R32 = bytes.fromhex('3c 00 00 01 80 3e 00 01'.replace(' ', ''))
BASELINE_R34 = bytes.fromhex('04 00 38 00 f4 01 01 00'.replace(' ', ''))
BASELINE_R35 = bytes.fromhex('a4 01 38 00 f4 01 00 01'.replace(' ', ''))
BASELINE_R19 = bytes.fromhex('40 06 58 02 70 00 00 00'.replace(' ', ''))
EXPECTED_BEFORE_SHA = '1d45050cc03f40ee82fd45303cd0ffd711ed83f10a45c8d29f755e02c2e5a391'
EXPECTED_AFTER_SHA = 'e1480ffdcfbb36437da3632538aabf7eb95feeb94927190c46f00bd03eb9cc6d'
GLOBALS = (0x02, 0x05, 0x06)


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
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-008a-m2-{stamp}'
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
        print('R31_BEFORE', before[0xF8:0x100].hex(' ').upper())
        print('R32_BEFORE', before[0x100:0x108].hex(' ').upper())
        print('R33_BEFORE', before[0x108:0x110].hex(' ').upper())
        print('R19_BEFORE', before[0x98:0xA0].hex(' ').upper())

        if before[0xF8:0x100] != M1_R31:
            raise SystemExit(f'r31 is not M1 payload 00 00 58 ...: {before[0xF8:0x100].hex(" ")}; stopping')
        if before_sha != EXPECTED_BEFORE_SHA:
            raise SystemExit(f'block7 SHA is not M1 state {EXPECTED_BEFORE_SHA}: {before_sha}; stopping')
        if before[0x98:0xA0] != BASELINE_R19 or before[0x100:0x108] != BASELINE_R32 or before[0x108:0x110] != LANE0_R33 or before[0x110:0x118] != BASELINE_R34 or before[0x118:0x120] != BASELINE_R35:
            raise SystemExit('r19/r32/r33/r34/r35 not TEST-008A baseline; stopping')

        req = Frame(0xA1, 1, SLOT, GROUP, BLOCK, R31_RECORD, b'\0\0', BASELINE_R31)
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
        only_0xf8 = len(diffs) == 1 and diffs[0][0] == 0xF8 and diffs[0][1] == 0x00 and diffs[0][2] == 0x01
        r31_other_ok = r31_after[1:] == BASELINE_R31[1:]
        r19_ok = after[0x98:0xA0] == BASELINE_R19
        r32_ok = after[0x100:0x108] == BASELINE_R32
        r33_ok = after[0x108:0x110] == LANE0_R33
        r34_ok = after[0x110:0x118] == BASELINE_R34
        r35_ok = after[0x118:0x120] == BASELINE_R35
        eq_other_ok = after[:0x98] == baseline_file[:0x98] and after[0xA0:0xF8] == baseline_file[0xA0:0xF8]
        globals_ok = g_after == g_before
        print('AFTER_SHA256', after_sha)
        print('DIFF_COUNT', len(diffs))
        print('DIFFS', ' '.join(f'{i:#05x}:{a:02X}->{b:02X}' for i, a, b in diffs))
        print('R31_AFTER', r31_after.hex(' ').upper())
        print('ONLY_0XF8_RESTORED', only_0xf8, 'R31_OTHER_OK', r31_other_ok)
        print('R19_OK', r19_ok, 'R32_OK', r32_ok, 'R33_OK', r33_ok, 'R34_OK', r34_ok, 'R35_OK', r35_ok)
        print('EQ_OTHER_OK', eq_other_ok, 'GLOBALS_OK', globals_ok)
        print('GLOBALS_AFTER', json.dumps(g_after))
        ok = (r31_after == BASELINE_R31 and only_0xf8 and r31_other_ok and r19_ok and r32_ok and r33_ok and
              r34_ok and r35_ok and eq_other_ok and globals_ok and after_sha == EXPECTED_AFTER_SHA)
        result = {
            'status': 'READY_FOR_M2_AUDIO_CHECK' if ok else 'M2_VERIFY_FAILED',
            'test': 'TEST-008A M2 re-enable r31+0: 0x00 -> 0x01',
            'm1_audio_result_reported_by_user': 'H8 lost sound completely (M1 0x00 = output disabled/muted candidate)',
            'stamp_utc': stamp, 'device': str(dev.device), 'version': ver.payload.decode(),
            'g0_g1_g2_before': g_before, 'g0_g1_g2_after': g_after,
            'before_sha256': before_sha, 'after_sha256': after_sha,
            'r31_before': before[0xF8:0x100].hex(' ').upper(), 'r31_after': r31_after.hex(' ').upper(),
            'r19_after': after[0x98:0xA0].hex(' ').upper(),
            'r32_after': after[0x100:0x108].hex(' ').upper(),
            'r33_after': after[0x108:0x110].hex(' ').upper(),
            'r34_after': after[0x110:0x118].hex(' ').upper(),
            'r35_after': after[0x118:0x120].hex(' ').upper(),
            'tx_frame': tx_raw.hex(' ').upper(), 'tx_report_64': tx_report.hex(' ').upper(),
            'ack': ack_info, 'ack_report_64': ack_raw.hex(' ').upper(),
            'diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in diffs],
            'only_0xf8_restored': only_0xf8, 'r31_other_bytes_unchanged': r31_other_ok,
            'r19_unchanged': r19_ok, 'r32_unchanged': r32_ok, 'r33_unchanged': r33_ok,
            'r34_unchanged': r34_ok, 'r35_unchanged': r35_ok, 'eq_other_unchanged': eq_other_ok,
            'globals_unchanged': globals_ok,
            'full_range_baseline_not_restored': {
                'note': 'r33 remains lane0 for TEST-008A; full-range baseline additionally needs r33 64 64 64 64 64 64 64 64',
                'expected_full_baseline_sha256': BASELINE_BLOCK_SHA,
                'r33_full_baseline_tx_frame': encode_frame(Frame(0xA1, 1, SLOT, GROUP, BLOCK, 0x21, b'\0\0', bytes.fromhex('64 64 64 64 64 64 64 64'.replace(' ', '')))).hex(' ').upper(),
            },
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
