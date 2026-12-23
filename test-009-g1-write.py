#!/usr/bin/env python3
"""TEST-009 — G1 / Master Volume USB write, readback, range and dB mapping.

Usage:
  python3 test-009-g1-write.py G0       # baseline raw 66, read-only
  python3 test-009-g1-write.py G1       # write raw 60
  ...
  python3 test-009-g1-write.py G11      # write raw 0
  python3 test-009-g1-write.py RESTORE  # restore raw 66

Each stage performs one A1/09/05 write (except G0 baseline/RESTORE no-op),
captures TX/ACK, full G0/G1/G2 readback and Bank04 block7 readback, verifies
only G1 word0 changed, and stops for user measurement. No USB/UART retry.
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
GROUP_G1 = 9
G1_INDEX = 5
SLOT = 0
TIMEOUT = 3.0
G1_TAIL = bytes.fromhex('19 00 00 32 01 00')
BASELINE_RAW = 66
GLOBALS = (0x02, 0x05, 0x06)
STAGE_ORDER = [
    ('G0', 66, None),
    ('G1', 60, 66),
    ('G2', 54, 60),
    ('G3', 48, 54),
    ('G4', 42, 48),
    ('G5', 36, 42),
    ('G6', 30, 36),
    ('G7', 24, 30),
    ('G8', 18, 24),
    ('G9', 12, 18),
    ('G10', 6, 12),
    ('G11', 0, 6),
]
STAGES = {name: (raw, prev) for name, raw, prev in STAGE_ORDER}
RAW_BY_STAGE = {name: raw for name, raw, _ in STAGE_ORDER}
RAW_ALLOWED = {raw for _, raw, _ in STAGE_ORDER}


def g1_payload(raw):
    if not 0 <= raw <= 66:
        raise ValueError('raw out of tested range 0..66')
    return raw.to_bytes(2, 'little') + G1_TAIL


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


def read_g1(dev):
    f, _ = read_request(dev, Frame(0xA2, 1, 0, GROUP_G1, G1_INDEX), 8)
    return f.payload


def read_block(dev, block):
    f, reports = read_request(dev, Frame(0xA2, 1, 0, 4, block, 0x77), 296)
    return f.payload, reports


def read_g1_reports(dev):
    f, reports = read_request(dev, Frame(0xA2, 1, 0, GROUP_G1, G1_INDEX), 8)
    return f.payload, reports


def write_g1(dev, payload):
    req = Frame(0xA1, 1, SLOT, GROUP_G1, G1_INDEX, 0, b'\0\0', payload)
    tx_raw = encode_frame(req)
    tx_report = encode_reports(req)[0]
    deadline = time.monotonic() + TIMEOUT
    dev.write_report(tx_report, deadline)
    ack_raw = dev.read_report(deadline)
    if len(ack_raw) != REPORT_SIZE or ack_raw[:4] != SYNC or ack_raw[4] != 0x51:
        raise ProtocolError('invalid ACK header/type')
    if ack_raw[5:12] != req.response_key:
        raise ProtocolError('ACK echo mismatch')
    if int.from_bytes(ack_raw[12:14], 'little') != 0 or ack_raw[15] != 0xAA:
        raise ProtocolError('ACK length/footer mismatch')
    if xor8(ack_raw[4:14]) != ack_raw[14]:
        raise ProtocolError('ACK XOR mismatch')
    if any(ack_raw[16:]):
        raise ProtocolError('ACK nonzero padding')
    ack_info = {
        'type': '0x51 ACK',
        'ack_frame_16b': ack_raw[:16].hex(' ').upper(),
        'ack_xor': f'0x{ack_raw[14]:02x}',
        'ack_echo': ack_raw[5:12].hex(' ').upper(),
        'padding_zero': True,
    }
    return req, tx_raw, tx_report, ack_raw, ack_info


def make_result(status, stage, stamp, out, version, g_before, g_after,
                block_before, block_after, extra):
    result = {
        'status': status,
        'test': f'TEST-009 G1 stage {stage}',
        'stage': stage,
        'stamp_utc': stamp,
        'version': version,
        'raw_target': RAW_BY_STAGE.get(stage),
        'g0_g1_g2_before': g_before,
        'g0_g1_g2_after': g_after,
        'bank04_block7_sha256_before': hashlib.sha256(block_before).hexdigest() if block_before is not None else None,
        'bank04_block7_sha256_after': hashlib.sha256(block_after).hexdigest() if block_after is not None else None,
        'bank04_block7_unchanged': (block_before == block_after) if block_before is not None and block_after is not None else None,
    }
    result.update(extra)
    (out / 'result.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    return result


def main():
    if len(sys.argv) != 2 or (sys.argv[1] not in STAGES and sys.argv[1] != 'RESTORE'):
        print('usage: python3 test-009-g1-write.py G0|G1|...|G11|RESTORE')
        return 2
    stage = sys.argv[1]
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    out = Path.cwd() / f'test-009-{stage}-{stamp}'
    out.mkdir(exist_ok=False)

    with Hidraw(serial=SERIAL) as dev:
        ver, _ = read_request(dev, Frame(0xA2, 1, 0, 9, 4), len(EXPECTED_VERSION))
        if ver.payload != EXPECTED_VERSION:
            raise SystemExit(f'version mismatch: {ver.payload!r}')
        (out / 'version.txt').write_bytes(ver.payload + b'\n')
        print('VERSION', ver.payload.decode())
        print('STAGE', stage, 'TARGET_RAW', RAW_BY_STAGE.get(stage))

        g_before = read_globals(dev)
        g1_before = bytes.fromhex(g_before['05'].replace(' ', ''))
        block_before, before_reports = read_block(dev, 7)
        before_sha = hashlib.sha256(block_before).hexdigest()
        (out / 'globals_before.json').write_text(json.dumps(g_before, indent=2) + '\n')
        (out / 'g1_before.bin').write_bytes(g1_before)
        (out / 'bank04_block7_before.bin').write_bytes(block_before)
        (out / 'before_readback_reports.bin').write_bytes(b''.join(before_reports))
        print('GLOBALS_BEFORE', json.dumps(g_before))
        print('G1_BEFORE', g1_before.hex(' ').upper())
        print('BLOCK7_SHA_BEFORE', before_sha)
        print('BLOCK7_R19_BEFORE', block_before[0x98:0xA0].hex(' ').upper())
        print('BLOCK7_R31_BEFORE', block_before[0xF8:0x100].hex(' ').upper())
        print('BLOCK7_R32_BEFORE', block_before[0x100:0x108].hex(' ').upper())
        print('BLOCK7_R33_BEFORE', block_before[0x108:0x110].hex(' ').upper())

        if g1_before[2:] != G1_TAIL:
            raise SystemExit(f'G1 tail not default 19 00 00 32 01 00: {g1_before.hex(" ")}; stopping')

        extra = {}
        wrote = False
        if stage == 'G0':
            if g1_before != g1_payload(66):
                raise SystemExit(f'G0 baseline requires G1 42 00 19 00 00 32 01 00, got {g1_before.hex(" ")}; stopping')
            status = 'READY_FOR_G0_BASELINE_MEASUREMENT'
            g_after = g_before
            block_after = block_before
            extra['baseline_no_write'] = True
        elif stage == 'RESTORE':
            raw_before = int.from_bytes(g1_before[:2], 'little')
            if raw_before not in RAW_ALLOWED:
                raise SystemExit(f'RESTORE refuses unknown G1 raw {raw_before}; stopping')
            if raw_before == BASELINE_RAW:
                status = 'ALREADY_AT_G1_RAW_66'
                g_after = g_before
                block_after = block_before
                extra['restore_no_write'] = True
                extra['raw_before'] = raw_before
            else:
                payload = g1_payload(BASELINE_RAW)
                req, tx_raw, tx_report, ack_raw, ack_info = write_g1(dev, payload)
                wrote = True
                (out / 'tx_frame.bin').write_bytes(tx_raw)
                (out / 'tx_report.bin').write_bytes(tx_report)
                (out / 'rx_ack_report.bin').write_bytes(ack_raw)
                print('TX_FRAME', tx_raw.hex(' ').upper())
                print('ACK_OK', json.dumps(ack_info))
                g_after = read_globals(dev)
                g1_after, g1_reports = read_g1_reports(dev)
                block_after, after_reports = read_block(dev, 7)
                (out / 'globals_after.json').write_text(json.dumps(g_after, indent=2) + '\n')
                (out / 'g1_after.bin').write_bytes(g1_after)
                (out / 'g1_after_reports.bin').write_bytes(b''.join(g1_reports))
                (out / 'bank04_block7_after.bin').write_bytes(block_after)
                (out / 'after_readback_reports.bin').write_bytes(b''.join(after_reports))
                extra.update({
                    'raw_before': raw_before,
                    'g1_before': g1_before.hex(' ').upper(),
                    'g1_after': g1_after.hex(' ').upper(),
                    'g1_expected': payload.hex(' ').upper(),
                    'g1_exact': g1_after == payload,
                    'g1_word0_changed': g1_after[:2] != g1_before[:2],
                    'g1_other_bytes_unchanged': g1_after[2:] == g1_before[2:],
                    'g0_unchanged': g_after.get('02') == g_before.get('02'),
                    'g2_unchanged': g_after.get('06') == g_before.get('06'),
                    'block7_unchanged': block_before == block_after,
                    'tx_frame': tx_raw.hex(' ').upper(),
                    'tx_report_64': tx_report.hex(' ').upper(),
                    'ack': ack_info,
                    'ack_report_64': ack_raw.hex(' ').upper(),
                })
                ok = (g1_after == payload and g1_after[2:] == G1_TAIL and g_after.get('02') == g_before.get('02') and g_after.get('06') == g_before.get('06') and block_before == block_after)
                status = 'RESTORED_G1_RAW_66' if ok else 'RESTORE_VERIFY_FAILED'
                result = make_result(status, stage, stamp, out, ver.payload.decode(), g_before, g_after, block_before, block_after, extra)
                print('G1_AFTER', g_after.get('05'))
                print('G0_AFTER', g_after.get('02'))
                print('G2_AFTER', g_after.get('06'))
                print('BLOCK7_SHA_AFTER', hashlib.sha256(block_after).hexdigest())
                print('RESULT_JSON', json.dumps(result, ensure_ascii=False))
                return 0 if ok else 4
        else:
            raw, prev_raw = STAGES[stage]
            expected_before = g1_payload(prev_raw)
            if g1_before != expected_before:
                raise SystemExit(f'{stage} requires previous G1 {expected_before.hex(" ").upper()}, got {g1_before.hex(" ").upper()}; stopping')
            payload = g1_payload(raw)
            req, tx_raw, tx_report, ack_raw, ack_info = write_g1(dev, payload)
            wrote = True
            (out / 'tx_frame.bin').write_bytes(tx_raw)
            (out / 'tx_report.bin').write_bytes(tx_report)
            (out / 'rx_ack_report.bin').write_bytes(ack_raw)
            print('TX_FRAME', tx_raw.hex(' ').upper())
            print('TX_REPORT', tx_report.hex(' ').upper())
            print('ACK_OK', json.dumps(ack_info))
            g_after = read_globals(dev)
            g1_after, g1_reports = read_g1_reports(dev)
            block_after, after_reports = read_block(dev, 7)
            (out / 'globals_after.json').write_text(json.dumps(g_after, indent=2) + '\n')
            (out / 'g1_after.bin').write_bytes(g1_after)
            (out / 'g1_after_reports.bin').write_bytes(b''.join(g1_reports))
            (out / 'bank04_block7_after.bin').write_bytes(block_after)
            (out / 'after_readback_reports.bin').write_bytes(b''.join(after_reports))
            misses = []
            for i in range(8):
                if g1_before[i] != g1_after[i]:
                    misses.append((i, g1_before[i], g1_after[i]))
            expected_diff_offsets = {i for i in range(2) if g1_before[i] != payload[i]}
            ok = (g1_after == payload and g1_after[2:] == G1_TAIL and
                  g_after.get('02') == g_before.get('02') and
                  g_after.get('06') == g_before.get('06') and
                  block_before == block_after and
                  {i for i, _, _ in misses} == expected_diff_offsets)
            print('G1_AFTER', g1_after.hex(' ').upper())
            print('G1_EXPECTED', payload.hex(' ').upper())
            print('G1_DIFFS', ' '.join(f'{i}:{a:02X}->{b:02X}' for i, a, b in misses))
            print('G0_AFTER', g_after.get('02'))
            print('G2_AFTER', g_after.get('06'))
            print('BLOCK7_SHA_AFTER', hashlib.sha256(block_after).hexdigest())
            print('BLOCK7_UNCHANGED', block_before == block_after)
            print('G1_EXACT', g1_after == payload, 'G1_OTHER_BYTES_UNCHANGED', g1_after[2:] == G1_TAIL)
            print('G0_UNCHANGED', g_after.get('02') == g_before.get('02'), 'G2_UNCHANGED', g_after.get('06') == g_before.get('06'))
            status = f'READY_FOR_{stage}_MEASUREMENT' if ok else f'{stage}_VERIFY_FAILED'
            extra.update({
                'raw_before': prev_raw,
                'raw_after': raw,
                'g1_before': g1_before.hex(' ').upper(),
                'g1_after': g1_after.hex(' ').upper(),
                'g1_expected': payload.hex(' ').upper(),
                'g1_exact': g1_after == payload,
                'g1_diffs': [{'offset': i, 'before': f'0x{a:02X}', 'after': f'0x{b:02X}'} for i, a, b in misses],
                'g1_other_bytes_unchanged': g1_after[2:] == G1_TAIL,
                'g0_unchanged': g_after.get('02') == g_before.get('02'),
                'g2_unchanged': g_after.get('06') == g_before.get('06'),
                'block7_unchanged': block_before == block_after,
                'tx_frame': tx_raw.hex(' ').upper(),
                'tx_report_64': tx_report.hex(' ').upper(),
                'ack': ack_info,
                'ack_report_64': ack_raw.hex(' ').upper(),
            })

        result = make_result(status, stage, stamp, out, ver.payload.decode(), g_before, g_after, block_before, block_after, extra)
        print('RESULT_JSON', json.dumps(result, ensure_ascii=False))
        return 0 if status.startswith('READY_') or status.startswith('RESTORED_') or status == 'ALREADY_AT_G1_RAW_66' else 4


if __name__ == '__main__':
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except Exception as exc:
        print('FATAL_NO_RETRY', type(exc).__name__, str(exc))
        sys.exit(10)
