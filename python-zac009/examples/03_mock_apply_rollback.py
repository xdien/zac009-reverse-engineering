#!/usr/bin/env python3
"""Offline write + readback + rollback round-trip against the in-memory mock.

Run from ``python-zac009/``:

    python3 examples/03_mock_apply_rollback.py

This is the only example that performs a real write, and only to the in-memory
``MockDsp`` (no USB/HID/serial device). A real write requires the explicit
``experimental=True`` + ``risk_acknowledged=True`` instance gates, the
``dry_run=False`` and ``confirm=True`` method arguments, and goes through
``SafetyLayer`` (backup, baseline assert, ACK, readback, byte diff).
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from zac009 import ZAC009  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / 'preset-mode4' / 'bank-04.bin'


def main():
    bank = FIXTURE.read_bytes() if FIXTURE.is_file() else bytes(2960)
    device_bank = bank
    # Experimental gates are explicit and required for any non-dry-run write.
    dsp = ZAC009.mock(bank04=device_bank, experimental=True, risk_acknowledged=True)
    ch = dsp.channel(8)

    # Start from a known in-window gain value so the demo is readable even on
    # the all-zero fallback bank (raw 0 is outside the verified 480..600 window).
    baseline = dsp.backup(label='example-baseline')
    raw = ch.get_gain()['raw']
    if not 480 <= raw <= 600:
        setup = ch.set_gain(0.0, dry_run=False, confirm=True)
        print('setup gain -> raw', setup['gain_raw'], 'status:', setup['status'])
        baseline = dsp.backup(label='example-baseline')

    print('baseline block 7 SHA:', baseline.block_sha256[7])
    print('before gain:', ch.get_gain()['gain_db'], 'dB (raw', ch.get_gain()['raw'], ')')

    # 1) Real write (mock only): -6 dB -> raw 540.
    result = ch.set_gain(-6.0, dry_run=False, confirm=True)
    print('write status:', result['status'])
    print('readback record:', result['readback_record_hex'])
    print('diff:', result['diff'])
    print('persisted_verified:', result['persisted_verified'])
    print('persistence_note:', result['persistence_note'])
    print('after gain:', ch.get_gain()['gain_db'], 'dB (raw', ch.get_gain()['raw'], ')')

    # 2) Rollback to the pre-write snapshot; SafetyLayer verifies diff zero.
    dsp.transport.reset_session()
    rolled = dsp.safety.rollback(baseline)
    print('rollback status:', rolled['status'])
    print('writes:', rolled['writes'])
    print('diff_zero:', rolled['diff_zero'])
    print('after rollback gain:', ch.get_gain()['gain_db'], 'dB (raw',
          ch.get_gain()['raw'], ')')
    assert rolled['diff_zero'] is True
    print('OK: mock write, readback and rollback verified; no hardware touched.')


if __name__ == '__main__':
    main()
