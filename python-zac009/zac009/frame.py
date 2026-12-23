"""Pure long-frame codec. This module never opens a device."""
from dataclasses import dataclass
from functools import reduce
from operator import xor

SYNC = bytes.fromhex('77 77 77 ee')
REPORT_SIZE = 64
OVERHEAD = 16


class ProtocolError(ValueError):
    """An invalid or unexpected wire frame."""


def xor8(data: bytes) -> int:
    return reduce(xor, data, 0)


@dataclass(frozen=True)
class Frame:
    kind: int
    address: int
    slot: int
    group: int
    index: int
    selector: int = 0
    echo: bytes = b'\0\0'
    payload: bytes = b''

    def __post_init__(self):
        fields = (self.kind, self.address, self.slot, self.group, self.index, self.selector)
        if any(type(x) is not int or not 0 <= x <= 255 for x in fields):
            raise ValueError('header fields must be unsigned bytes')
        if not isinstance(self.echo, bytes) or len(self.echo) != 2:
            raise ValueError('echo must be exactly two bytes')
        if not isinstance(self.payload, bytes) or len(self.payload) > 65535:
            raise ValueError('payload must be bytes within uint16 length')

    @property
    def response_key(self) -> bytes:
        return bytes((self.address, self.slot, self.group, self.index, self.selector)) + self.echo


def encode_frame(frame: Frame) -> bytes:
    body = bytes((frame.kind,)) + frame.response_key + len(frame.payload).to_bytes(2, 'little') + frame.payload
    return SYNC + body + bytes((xor8(body), 0xaa))


def _payload_size(data: bytes) -> int:
    if len(data) < 14 or data[:4] != SYNC:
        raise ProtocolError('bad sync or truncated header')
    return int.from_bytes(data[12:14], 'little')


def decode_frame(data: bytes) -> Frame:
    n = _payload_size(data)
    if len(data) != n + OVERHEAD:
        raise ProtocolError('frame length mismatch')
    if data[-1] != 0xaa:
        raise ProtocolError('bad frame terminator')
    if xor8(data[4:-2]) != data[-2]:
        raise ProtocolError('invalid frame XOR')
    return Frame(*data[4:10], data[10:12], data[14:-2])


def encode_reports(frame: Frame) -> tuple:
    raw = encode_frame(frame)
    # 08009FEC / 0800A04E..54: no extra report for exact multiples.
    return tuple(raw[i:i+REPORT_SIZE].ljust(REPORT_SIZE, b'\0')
                 for i in range(0, len(raw), REPORT_SIZE))


class Reassembler:
    """One frame, from report boundary to report boundary; no scanning/resync."""

    def __init__(self, max_payload=296, *, expected_payload=None):
        if type(max_payload) is not int or not 0 <= max_payload <= 65535:
            raise ValueError('invalid payload bound')
        if expected_payload is not None and (type(expected_payload) is not int or
                                              not 0 <= expected_payload <= max_payload):
            raise ValueError('invalid expected payload size')
        self._max = max_payload
        self._expected = expected_payload
        self._data = bytearray()
        self._size = None
        self._result = None
        self._closed = False

    def feed(self, report: bytes):
        if self._closed:
            raise ProtocolError('unexpected report after completion or failure')
        try:
            if not isinstance(report, bytes) or len(report) != REPORT_SIZE:
                raise ProtocolError('expected one 64-byte report without report ID')
            if self._size is None:
                n = _payload_size(report)
                if self._expected is not None and n != self._expected:
                    raise ProtocolError(f'response payload length mismatch: {n} != {self._expected}')
                if n > self._max:
                    raise ProtocolError('payload exceeds reassembly bound')
                self._size = n + OVERHEAD
            remaining = self._size - len(self._data)
            if remaining > REPORT_SIZE:
                self._data.extend(report)
                return None
            if any(report[remaining:]):
                raise ProtocolError('nonzero final-report padding')
            self._data.extend(report[:remaining])
            self._result = decode_frame(bytes(self._data))
        except ProtocolError:
            self._closed = True
            raise
        self._closed = True
        return self._result

    def finish(self) -> Frame:
        self._closed = True
        if self._result is None:
            raise ProtocolError('incomplete response reports')
        return self._result
