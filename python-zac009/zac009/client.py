"""Closed, version-gated application read API; no generic transaction method."""
import math
import threading
import time
from dataclasses import dataclass
from types import MappingProxyType
from typing import Protocol

from .frame import OVERHEAD, REPORT_SIZE, SYNC, Frame, ProtocolError, Reassembler, encode_reports

APP_VERSION = b'MLPH-EV1.03'


@dataclass(frozen=True)
class Bank:
    count: int
    size: int
    live_base: int
    default_ptrs: tuple
    evidence: str


BANKS = MappingProxyType({
    3: Bank(5, 0x120, 0x20000806, (0x843c,) + (0x8440,) * 4,
            '0x08008082–0x0800812C; literals 0x08008438/0x08008450'),
    4: Bank(10, 0x128, 0x20000da6, tuple(range(0x8454, 0x847c, 4)),
            '0x080081E8–0x08008244, 0x08008320–0x08008328; 0x08008A1A–0x08008A3C'),
})


class Transport(Protocol):
    """Absolute monotonic deadline; one whole report per operation."""

    def write_report(self, report: bytes, deadline: float) -> None: ...
    def read_report(self, deadline: float) -> bytes: ...


def _byte(value):
    return type(value) is int and 0 <= value <= 255


def _check_deadline(deadline):
    if time.monotonic() >= deadline:
        raise TimeoutError('transaction deadline expired')


class ReadOnlyClient:
    def __init__(self, transport: Transport, *, address=1, timeout=1.0):
        if not _byte(address):
            raise ValueError('logical address must be one exact byte')
        if type(timeout) not in (int, float) or not 0.05 <= timeout <= 10 or not math.isfinite(timeout):
            raise ValueError('timeout must be within 0.05–10 seconds')
        self._transport = transport
        self._address = address
        self._timeout = timeout
        self._verified = False
        self._faulted = False
        self._lock = threading.Lock()

    @property
    def address(self):
        return self._address

    def read_version(self) -> bytes:
        return self.__read(9, 4)

    def read_block(self, group: int, index: int, *, slot=0) -> bytes:
        """Read one proven current RAM block, after read_version on this session."""
        if type(slot) is not int or slot != 0:
            raise ValueError('only current slot 0 is allowed')
        if type(group) is not int or group not in BANKS:
            raise ValueError('only bank groups 0x03 and 0x04 are allowed')
        if type(index) is not int or not 0 <= index < BANKS[group].count:
            raise ValueError(f'block index outside group {group:02x} allowlist')
        return self.__read(group, index)

    def __read(self, group, index):
        if not self._lock.acquire(blocking=False):
            raise ProtocolError('another request is in progress')
        try:
            if self._faulted:
                raise ProtocolError('session faulted; close and reopen before further I/O')
            version = (group, index) == (9, 4)
            if not version and not self._verified:
                raise ProtocolError('verify the runtime app version before reading a bank')
            selector = 0 if version else 0x77
            expected = len(APP_VERSION) if version else BANKS[group].size
            request = Frame(0xa2, self._address, 0, group, index, selector)
            self._faulted = True  # Any failure after starting makes the stream unusable.
            deadline = time.monotonic() + self._timeout
            (report,) = encode_reports(request)
            _check_deadline(deadline)
            self._transport.write_report(report, deadline)
            assembler = Reassembler(expected, expected_payload=expected)
            count = (expected + OVERHEAD + REPORT_SIZE - 1) // REPORT_SIZE
            for report_index in range(count):
                _check_deadline(deadline)
                incoming = self._transport.read_report(deadline)
                _check_deadline(deadline)
                if (report_index == 0 and isinstance(incoming, bytes) and
                        len(incoming) == REPORT_SIZE and incoming[:4] == SYNC):
                    # Error 52 precedes firmware echo-copy; do not pair it by echo.
                    if incoming[4] != 0x53:
                        raise ProtocolError(f'unexpected response type 0x{incoming[4]:02x}')
                    if incoming[5:12] != request.response_key:
                        raise ProtocolError('response header/echo mismatch')
                if assembler.feed(incoming) is not None:
                    break
            result = assembler.finish().payload
            if version:
                if result != APP_VERSION:
                    raise ProtocolError(f'unsupported app version payload: {result.hex()}')
                self._verified = True
            self._faulted = False
            return result
        finally:
            self._lock.release()


class Client(ReadOnlyClient):
    """Extended client with write capability for testing.
    
    WARNING: Write operations modify device memory. Use with caution.
    Only record 0x21 (r33) write is implemented and tested.
    """
    
    # Allowed values for r33 payload bytes
    R33_ALLOWED_VALUES = {0x00, 0x64}
    R33_RECORD = 0x21
    R33_SIZE = 8
    
    def write_r33(self, group: int, index: int, r33_data: bytes, *, slot=0) -> dict:
        """Write r33 (routing matrix) to a specific block.
        
        Args:
            group: Bank group (only 4 supported)
            index: Block index (0-9)
            r33_data: 8 bytes of r33 data (only 0x00 or 0x64 values allowed)
            slot: Must be 0 (live preset)
            
        Returns:
            dict with response info: type, address, group, opcode, selector
            
        Raises:
            ValueError: If parameters are invalid
            ProtocolError: If device communication fails
        """
        # Validate parameters
        if type(slot) is not int or slot != 0:
            raise ValueError('only slot 0 (live preset) is supported')
        if type(group) is not int or group != 4:
            raise ValueError('only bank group 4 is supported for r33 write')
        if type(index) is not int or not 0 <= index < BANKS[4].count:
            raise ValueError(f'block index must be 0-9, got {index}')
        if type(r33_data) is not bytes or len(r33_data) != self.R33_SIZE:
            raise ValueError(f'r33_data must be exactly {self.R33_SIZE} bytes')
        
        # Validate r33 values
        for i, byte in enumerate(r33_data):
            if byte not in self.R33_ALLOWED_VALUES:
                raise ValueError(f'r33 byte {i} = 0x{byte:02X} not in allowed values {{0x00, 0x64}}')
        
        if not self._lock.acquire(blocking=False):
            raise ProtocolError('another request is in progress')
        try:
            if self._faulted:
                raise ProtocolError('session faulted; close and reopen before further I/O')
            if not self._verified:
                raise ProtocolError('verify the runtime app version before writing')
            
            # Build write frame: A1 04 <block> 0x21 with N=8
            request = Frame(0xa1, self._address, slot, group, index, self.R33_RECORD, r33_data)
            
            self._faulted = True
            deadline = time.monotonic() + self._timeout
            
            # Encode and send
            reports = encode_reports(request)
            if len(reports) != 1:
                raise ProtocolError(f'write frame should encode to 1 report, got {len(reports)}')
            
            _check_deadline(deadline)
            self._transport.write_report(reports[0], deadline)
            
            # Read ACK response (single report)
            _check_deadline(deadline)
            incoming = self._transport.read_report(deadline)
            _check_deadline(deadline)
            
            if not isinstance(incoming, bytes) or len(incoming) != REPORT_SIZE:
                raise ProtocolError(f'invalid response size: {len(incoming)}')
            
            if incoming[:4] != SYNC:
                raise ProtocolError('response missing SYNC header')
            
            resp_type = incoming[4]
            if resp_type == 0x52:
                raise ProtocolError('device returned error 0x52 (validation failed)')
            if resp_type != 0x51:
                raise ProtocolError(f'expected ACK 0x51, got 0x{resp_type:02x}')
            
            # Verify echo
            if incoming[5] != self._address:
                raise ProtocolError(f'echo address mismatch: expected 0x{self._address:02x}, got 0x{incoming[5]:02x}')
            if incoming[6] != slot:
                raise ProtocolError(f'echo slot mismatch: expected {slot}, got {incoming[6]}')
            if incoming[7] != group:
                raise ProtocolError(f'echo group mismatch: expected {group}, got {incoming[7]}')
            if incoming[8] != index:
                raise ProtocolError(f'echo block mismatch: expected {index}, got {incoming[8]}')
            if incoming[9] != self.R33_RECORD:
                raise ProtocolError(f'echo record mismatch: expected 0x{self.R33_RECORD:02x}, got 0x{incoming[9]:02x}')
            
            # Extract response info
            response = {
                'type': resp_type,
                'address': incoming[5],
                'slot': incoming[6],
                'group': incoming[7],
                'opcode': incoming[8],
                'selector': incoming[9]
            }
            
            self._faulted = False
            return response
            
        finally:
            self._lock.release()
