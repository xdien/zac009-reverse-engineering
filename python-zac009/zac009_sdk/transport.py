"""Transport abstractions independent of the GUI and protocol details.

The GUI/services talk to :class:`DspTransport`.  ``HidrawTransport`` wraps an
already-configured ``zac009`` client; constructing it never opens a device.
Tests and offline demos use ``MockTransport`` from ``mock_dsp.py``.
"""
from typing import Protocol

from .errors import SafetyViolation


class DspTransport(Protocol):
    """High-level transport consumed by the Safety Layer and services."""

    def read_version(self) -> bytes: ...
    def read_block(self, group: int, index: int) -> bytes: ...
    def write_record(self, group: int, index: int, record: int, payload: bytes) -> dict: ...
    def read_globals(self) -> dict: ...


class ReportTransport(Protocol):
    """Report-level transport compatible with ``zac009.client``."""

    def write_report(self, report: bytes, deadline: float) -> None: ...
    def read_report(self, deadline: float) -> bytes: ...


class HidrawTransport:
    """Wrap an existing ``zac009`` ReadOnlyClient/Client.

    This class performs no device discovery or opening.  The caller must
    supply an already constructed client (for example ``ReadOnlyClient`` over
    a ``zac009.hidraw.Hidraw`` opened by an operator).  Writes require the
    wrapped client to implement ``write_record`` and are only called after the
    SDK Safety Layer has enforced Experimental Mode.
    """

    def __init__(self, client):
        if client is None:
            raise ValueError('client is required; HidrawTransport never opens a device itself')
        self.client = client

    @property
    def address(self):
        return getattr(self.client, 'address', None)

    def read_version(self):
        return self.client.read_version()

    def read_block(self, group, index):
        if group not in (3, 4):
            raise SafetyViolation('only read groups 3 and 4 are exposed by HidrawTransport')
        return self.client.read_block(group, index)

    def read_globals(self):
        if not hasattr(self.client, 'read_global'):
            return {'status': 'unavailable', 'reason': 'wrapped client has no read_global'}
        g0 = self.client.read_global(2)
        g1 = self.client.read_global(5)
        g2 = self.client.read_global(6)
        return {'status': 'ok', 'G0': g0, 'G1': g1, 'G2': g2,
                'raw': g0 + g1 + g2}

    def write_record(self, group, index, record, payload):
        if group != 4:
            raise SafetyViolation('only group 4 single-record writes are allowed')
        if not hasattr(self.client, 'write_record'):
            raise SafetyViolation('wrapped client is read-only; a Client with write_record is required')
        return self.client.write_record(group, index, record, payload, experimental=True)


def __getattr__(name):
    # Lazy re-export of the Task 3 mock transport; avoids eager mock import.
    if name in ('MockDsp', 'MockTransport'):
        from . import mock_dsp
        return getattr(mock_dsp, name)
    raise AttributeError(f'module {__name__!r} has no attribute {name!r}')
