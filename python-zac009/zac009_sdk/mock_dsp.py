"""In-memory ZAC-009 Mock DSP (protocol/state simulator only).

This module never opens USB HID, serial ports or any other device.  It models
the *protocol* and *state machine* observed in static analysis; it is NOT
evidence about real DSP audio processing or about the physical device.

Supported:
  * A2/09/04 version (MLPH-EV1.03), A2/09/02,05,06 G0/G1/G2 reads
  * A2/04 block read (selector 0x77), A2/03 diagnostic block read
  * A1/04 single 8-byte record write (block 0..9, record 0..36)
  * A1/09/02,05,06 G0/G1/G2 writes
  * simulated asynchronous EEPROM flush (dirty mask / pending commit)
  * fault injection (NACK 0x52, timeout, malformed frame, bad checksum/echo,
    disconnect, corrupt read payload, dropped report)
  * protocol log list + JSONL dump

Invalid targets (group 3 writes, block >= 10, record >= 37, N != 8) are
rejected with 0x52; firmware bugs are NOT reproduced or exposed.
"""
import json
import sys
import time
from collections import deque
from dataclasses import dataclass, replace
from pathlib import Path

from zac009 import APP_VERSION, Frame, ProtocolError, decode_frame, encode_frame, encode_reports
from zac009.client import Client
from zac009.frame import REPORT_SIZE, SYNC

BANK04_BLOCKS = 10
BANK04_BLOCK_SIZE = 296
BANK04_SIZE = BANK04_BLOCKS * BANK04_BLOCK_SIZE
BANK03_BLOCKS = 5
BANK03_BLOCK_SIZE = 288
BANK03_SIZE = BANK03_BLOCKS * BANK03_BLOCK_SIZE
RECORD_SIZE = 8
RECORDS_PER_BLOCK = 37  # 0..0x24

DEFAULT_GLOBALS = (bytes.fromhex('04 00 01 00 00 00 00 00') +
                   bytes.fromhex('3c 00 19 00 00 32 01 00') +
                   bytes.fromhex('06 0c 0f 12 16 17 00 00'))

GLOBAL_INDEX_TO_SLOT = {2: 0, 5: 1, 6: 2}
GLOBAL_NAMES = {2: 'G0', 5: 'G1', 6: 'G2'}


@dataclass
class Fault:
    kind: str
    params: dict


class MockDsp:
    """Pure in-memory device state and frame dispatcher."""

    def __init__(self, bank04=None, bank03=None, globals_raw=None, version=APP_VERSION):
        if bank04 is None:
            bank04 = bytes(BANK04_SIZE)
        if bank03 is None:
            bank03 = bytes(BANK03_SIZE)
        if globals_raw is None:
            globals_raw = DEFAULT_GLOBALS
        if len(bank04) != BANK04_SIZE:
            raise ValueError(f'bank04 must be {BANK04_SIZE} bytes')
        if len(bank03) != BANK03_SIZE:
            raise ValueError(f'bank03 must be {BANK03_SIZE} bytes')
        if len(globals_raw) != 24:
            raise ValueError('globals_raw must be 24 bytes')
        if version != APP_VERSION:
            raise ValueError('mock only implements MLPH-EV1.03')
        self.version = version
        self.bank04 = bytearray(bank04)          # live RAM
        self.eeprom_bank04 = bytearray(bank04)   # committed EEPROM
        self.bank03 = bytearray(bank03)          # diagnostic only
        self.globals_ram = bytearray(globals_raw)
        self.globals_eeprom = bytearray(globals_raw)
        self.dirty_mask = 0
        self.globals_dirty = False
        self.faults = deque()
        self.log = []
        self._seq = 0

    # ---- state helpers -------------------------------------------------
    @property
    def pending_flush(self):
        return bool(self.dirty_mask) or self.globals_dirty

    def read_bank4_block(self, index):
        if type(index) is not int or not 0 <= index < BANK04_BLOCKS:
            raise ValueError('block index must be 0..9')
        return bytes(self.bank04[index * BANK04_BLOCK_SIZE:(index + 1) * BANK04_BLOCK_SIZE])

    def read_bank4(self):
        return bytes(self.bank04)

    def read_bank3_block(self, index):
        if type(index) is not int or not 0 <= index < BANK03_BLOCKS:
            raise ValueError('block index must be 0..4')
        return bytes(self.bank03[index * BANK03_BLOCK_SIZE:(index + 1) * BANK03_BLOCK_SIZE])

    def read_globals_raw(self):
        return bytes(self.globals_ram)

    def flush_eeprom(self):
        """Commit pending RAM changes to simulated EEPROM."""
        blocks = []
        for block in range(BANK04_BLOCKS):
            if self.dirty_mask & (1 << block):
                start = block * BANK04_BLOCK_SIZE
                self.eeprom_bank04[start:start + BANK04_BLOCK_SIZE] = \
                    self.bank04[start:start + BANK04_BLOCK_SIZE]
                blocks.append(block)
        globals_committed = False
        if self.globals_dirty:
            self.globals_eeprom[:] = self.globals_ram
            globals_committed = True
        self.dirty_mask = 0
        self.globals_dirty = False
        return {'blocks': blocks, 'globals': globals_committed}

    def reload_from_eeprom(self):
        """Simulate a power cycle reloading RAM from committed EEPROM."""
        self.bank04[:] = self.eeprom_bank04
        self.globals_ram[:] = self.globals_eeprom
        self.dirty_mask = 0
        self.globals_dirty = False

    def inject_fault(self, kind, count=1, **params):
        allowed = {'nack', 'timeout', 'disconnect', 'bad_checksum', 'bad_echo',
                   'malformed_length', 'corrupt_read', 'drop_report'}
        if kind not in allowed:
            raise ValueError(f'unknown fault kind: {kind}')
        for _ in range(count):
            self.faults.append(Fault(kind, dict(params)))

    def _pop_fault(self):
        """Pop the next fault (kept here for diagnostics/tests)."""
        if not self.faults:
            return None
        fault = self.faults[0]
        skip = fault.params.get('skip', 0)
        if skip:
            fault.params['skip'] = skip - 1
            return None
        return self.faults.popleft()

    # ---- log -----------------------------------------------------------
    def _log(self, direction, frame_bytes, note='', **extra):
        self._seq += 1
        entry = {'seq': self._seq, 'ts': round(time.time(), 6),
                 'direction': direction, 'note': note,
                 'hex': frame_bytes.hex(), 'length': len(frame_bytes)}
        entry.update(extra)
        self.log.append(entry)
        return entry

    def log_jsonl(self, path):
        target = Path(path)
        with target.open('w', encoding='utf-8') as stream:
            for entry in self.log:
                stream.write(json.dumps(entry, sort_keys=True) + '\n')
        return target

    # ---- frame dispatch ------------------------------------------------
    def _frame_info(self, frame):
        return {'kind': f'0x{frame.kind:02x}', 'address': frame.address,
                'slot': frame.slot, 'group': frame.group, 'index': frame.index,
                'selector': frame.selector, 'echo': frame.echo.hex(),
                'payload_len': len(frame.payload)}

    def handle_frame(self, frame):
        """Return a list of reply Frame objects (may be empty)."""
        self._log('request', encode_frame(frame), **self._frame_info(frame))
        try:
            replies = self._dispatch(frame)
        except ProtocolError as exc:
            self._log('error', b'', note=str(exc))
            replies = [self._error_frame(frame)]
        for reply in replies:
            self._log('reply', encode_frame(reply), **self._frame_info(reply))
        return replies

    def _error_frame(self, request):
        return Frame(0x52, request.address, request.slot, request.group,
                     request.index, request.selector, b'\0\0', b'')

    def _ack(self, request):
        return Frame(0x51, request.address, request.slot, request.group,
                     request.index, request.selector, request.echo, b'')

    def _dispatch(self, frame):
        if frame.kind == 0xa2:
            return self._dispatch_read(frame)
        if frame.kind == 0xa1:
            return self._dispatch_write(frame)
        return [self._error_frame(frame)]

    def _dispatch_read(self, frame):
        if frame.slot != 0:
            return [self._error_frame(frame)]
        if frame.group == 9 and frame.selector == 0:
            if frame.index == 4:
                return [Frame(0x53, frame.address, 0, 9, 4, 0, frame.echo, self.version)]
            if frame.index in GLOBAL_INDEX_TO_SLOT:
                slot = GLOBAL_INDEX_TO_SLOT[frame.index]
                payload = bytes(self.globals_ram[slot * 8:(slot + 1) * 8])
                return [Frame(0x53, frame.address, 0, 9, frame.index, 0, frame.echo, payload)]
            return [self._error_frame(frame)]
        if frame.selector != 0x77:
            return [self._error_frame(frame)]
        if frame.group == 4 and 0 <= frame.index < BANK04_BLOCKS:
            payload = bytes(self.bank04[frame.index * BANK04_BLOCK_SIZE:
                                        (frame.index + 1) * BANK04_BLOCK_SIZE])
            return [Frame(0x53, frame.address, 0, 4, frame.index, 0x77, frame.echo, payload)]
        if frame.group == 3 and 0 <= frame.index < BANK03_BLOCKS:
            payload = bytes(self.bank03[frame.index * BANK03_BLOCK_SIZE:
                                        (frame.index + 1) * BANK03_BLOCK_SIZE])
            return [Frame(0x53, frame.address, 0, 3, frame.index, 0x77, frame.echo, payload)]
        return [self._error_frame(frame)]

    def _dispatch_write(self, frame):
        if frame.slot != 0:
            return [self._error_frame(frame)]
        if frame.group == 4:
            if not (0 <= frame.index < BANK04_BLOCKS):
                return [self._error_frame(frame)]
            record = frame.selector
            if not (0 <= record < RECORDS_PER_BLOCK):
                return [self._error_frame(frame)]
            if len(frame.payload) != RECORD_SIZE:
                return [self._error_frame(frame)]
            start = frame.index * BANK04_BLOCK_SIZE + record * RECORD_SIZE
            self.bank04[start:start + RECORD_SIZE] = frame.payload
            self.dirty_mask |= 1 << frame.index
            return [self._ack(frame)]
        if frame.group == 9 and frame.index in GLOBAL_INDEX_TO_SLOT and frame.selector == 0:
            if len(frame.payload) != 8:
                return [self._error_frame(frame)]
            slot = GLOBAL_INDEX_TO_SLOT[frame.index]
            # Gate byte behaviour from static analysis: if writing G1 and gate==0,
            # serializer forces byte0 to 0.  This models the observed serialization,
            # not a DSP behaviour proof.
            payload = bytearray(frame.payload)
            if frame.index == 5 and payload[6] == 0:
                payload[0] = 0
            self.globals_ram[slot * 8:(slot + 1) * 8] = payload
            self.globals_dirty = True
            return [self._ack(frame)]
        return [self._error_frame(frame)]


class MockTransport:
    """Report-level transport + SDK DspTransport facade.

    Can be passed to ``zac009.ReadOnlyClient`` / ``zac009.Client`` directly
    (report-level methods) or to ``SafetyLayer`` (high-level methods).
    """

    def __init__(self, device=None, *, address=1, timeout=1.0):
        self.device = device or MockDsp()
        self._address = address
        self._timeout = timeout
        self._client = Client(self, address=address, timeout=timeout)
        self._replies = deque()
        self.sent_reports = []
        self.pending_fault = None
        self._writes_seen = 0

    def _pop_fault_for(self, frame):
        """Consume a fault only if it applies to this request frame."""
        while self.device.faults:
            fault = self.device.faults[0]
            target = fault.params.get('target')
            if target == 'write' and frame.kind != 0xa1:
                return None
            if target == 'read' and frame.kind != 0xa2:
                return None
            if fault.params.get('after_write') and self._writes_seen == 0:
                return None
            if fault.kind == 'corrupt_read' and frame.kind != 0xa2:
                return None
            skip = fault.params.get('skip', 0)
            if skip:
                fault.params['skip'] = skip - 1
                return None
            return self.device.faults.popleft()
        return None

    def reset_session(self):
        self._client = Client(self, address=self._address, timeout=self._timeout)
        self._replies.clear()
        self.pending_fault = None

    # ---- report-level interface ---------------------------------------
    def write_report(self, report, deadline):
        if not isinstance(report, bytes) or len(report) != REPORT_SIZE:
            raise ProtocolError('mock transport expects exactly one 64-byte report')
        self.sent_reports.append(report)
        self.device._log('wire_tx', report)
        try:
            length = int.from_bytes(report[12:14], 'little')
            frame = decode_frame(report[:16 + length])
        except (ProtocolError, IndexError) as exc:
            self.device._log('error', report, note=f'decode failed: {exc}')
            return
        fault = self._pop_fault_for(frame)
        self.pending_fault = fault
        if fault is not None and fault.kind == 'disconnect':
            self.device._log('fault', report, note='disconnect')
            raise OSError('mock USB disconnected')
        self.device._log('request', encode_frame(frame), **self.device._frame_info(frame))
        if fault is not None and fault.kind == 'timeout':
            self.device._log('fault', report, note='timeout (no reply)')
            if frame.kind == 0xa1:
                self._writes_seen += 1
            return
        if fault is not None and fault.kind == 'nack':
            self.device._log('fault', report, note='nack')
            replies = [self.device._error_frame(frame)]
        else:
            replies = self.device._dispatch(frame)
            for reply in replies:
                self.device._log('reply', encode_frame(reply), **self.device._frame_info(reply))
        if frame.kind == 0xa1:
            self._writes_seen += 1
        self._queue_replies(replies, fault)

    def _queue_replies(self, replies, fault):
        reports = []
        for reply in replies:
            if fault is not None and fault.kind == 'corrupt_read' and reply.kind == 0x53:
                payload = bytearray(reply.payload)
                offset = fault.params.get('offset', 0)
                mask = fault.params.get('xor', 0xff)
                if 0 <= offset < len(payload):
                    payload[offset] ^= mask
                reply = replace(reply, payload=bytes(payload))
            reports.extend(encode_reports(reply))
        if fault is not None:
            if fault.kind == 'bad_checksum' and reports:
                reports[0] = self._flip_xor(reports[0])
            elif fault.kind == 'bad_echo' and reports:
                reports[0] = self._flip_echo(reports[0])
            elif fault.kind == 'malformed_length' and reports:
                reports[0] = self._break_length(reports[0])
            elif fault.kind == 'drop_report' and reports:
                reports = reports[:-1]
        for report in reports:
            self._replies.append(report)
            self.device._log('wire_rx', report)

    @staticmethod
    def _frame_total(report):
        payload_len = int.from_bytes(report[12:14], 'little')
        return min(len(report), 16 + payload_len)

    @classmethod
    def _flip_xor(cls, report):
        data = bytearray(report)
        total = cls._frame_total(data)
        if total >= 16:
            data[total - 2] ^= 0x01
        return bytes(data)

    @staticmethod
    def _flip_echo(report):
        data = bytearray(report)
        data[8] ^= 0x01
        return bytes(data)

    @staticmethod
    def _break_length(report):
        data = bytearray(report)
        data[12] = 0xFF
        data[13] = 0x00
        return bytes(data)

    def read_report(self, deadline):
        if not self._replies:
            raise TimeoutError('mock device produced no reply')
        return self._replies.popleft()

    # ---- SDK high-level DspTransport interface ------------------------
    def read_version(self):
        return self._client.read_version()

    def read_block(self, group, index):
        return self._client.read_block(group, index)

    def read_global(self, index):
        return self._client.read_global(index)

    def read_globals(self):
        payloads = [self._client.read_global(i) for i in (2, 5, 6)]
        return {'status': 'ok', 'G0': payloads[0], 'G1': payloads[1], 'G2': payloads[2],
                'raw': b''.join(payloads)}

    def write_record(self, group, index, record, payload):
        return self._client.write_record(group, index, record, payload, experimental=True)


def demo(argv=None):
    """Offline CLI: deterministic mock scenario, never opens a device."""
    import argparse
    parser = argparse.ArgumentParser(description='ZAC-009 in-memory Mock DSP (no hardware access)')
    parser.add_argument('--preset', type=Path, help='optional 2960-byte bank-04.bin baseline')
    parser.add_argument('--json', action='store_true', help='emit one JSON result object')
    parser.add_argument('--log-jsonl', type=Path, help='write protocol log as JSONL')
    args = parser.parse_args(argv)

    baseline = bytes(BANK04_SIZE)
    source = 'zero mock state'
    if args.preset:
        baseline = args.preset.read_bytes()
        if len(baseline) != BANK04_SIZE:
            raise SystemExit(f'preset must be {BANK04_SIZE} bytes')
        source = str(args.preset)
    device = MockDsp(bank04=baseline)
    transport = MockTransport(device)
    version = transport.read_version().decode('ascii')
    block7 = transport.read_block(4, 7)
    import hashlib
    result = {
        'mock': True,
        'warning': 'In-memory protocol/state simulation only; NOT evidence of DSP audio behavior.',
        'source': source,
        'version': version,
        'block7_sha256': hashlib.sha256(block7).hexdigest(),
        'demo': 'no write was sent to real hardware',
    }
    transport.write_record(4, 7, 33, block7[264:272])
    readback = transport.read_block(4, 7)[264:272]
    result['r33_readback_hex'] = readback.hex()
    device.flush_eeprom()
    result['eeprom_pending_after_flush'] = device.pending_flush
    if args.log_jsonl:
        device.log_jsonl(args.log_jsonl)
        result['log_jsonl'] = str(args.log_jsonl)
    if args.json:
        print(json.dumps(result, indent=2, sort_keys=True))
    else:
        print('MOCK DSP — protocol/state simulation only (not real hardware, not DSP proof)')
        for key, value in result.items():
            print(f'{key}: {value}')
    return 0


if __name__ == '__main__':
    sys.exit(demo())
