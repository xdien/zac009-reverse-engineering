"""ZAC009 application HID protocol (Python 3 stdlib).

Includes read-only client and write-capable client for testing.
WARNING: Write operations modify device memory. Use with caution.

The spec-facing high-level facade (``ZAC009``) lives in ``zac009.core`` and is
exposed lazily through PEP 562 ``__getattr__``.  A plain ``import zac009``
therefore never imports ``zac009_sdk``; the dependency stays one-way
(``zac009_sdk`` -> ``zac009``) and ``zac009/client.py`` never imports the
facade.
"""
from .client import APP_VERSION, BANKS, ReadOnlyClient, Client, Transport
from .frame import Frame, ProtocolError, Reassembler, decode_frame, encode_frame, encode_reports, xor8

__all__ = ['APP_VERSION', 'BANKS', 'ReadOnlyClient', 'Client', 'Transport', 'Frame', 'ProtocolError',
           'Reassembler', 'decode_frame', 'encode_frame', 'encode_reports', 'xor8', 'ZAC009']

# APP_VERSION (and the rest of .client/.frame) is bound above before any lazy
# attribute access: zac009_sdk.safety does `from zac009 import APP_VERSION`,
# so the name must already exist in this module namespace when ZAC009 is first
# resolved (e.g. a fresh `from zac009 import ZAC009`).


def __getattr__(name):
    if name == 'ZAC009':
        from .core import ZAC009
        return ZAC009
    raise AttributeError(f'module {__name__!r} has no attribute {name!r}')


def __dir__():
    return sorted(set(globals()) | {'ZAC009'})
