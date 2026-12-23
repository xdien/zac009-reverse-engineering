#!/usr/bin/env python3
"""Dry-run examples: plan a byte diff without ever sending a write frame.

Run from ``python-zac009/``:

    python3 examples/02_dry_run_changes.py

Every mutating facade method is dry-run by default (``dry_run=True``). The
in-memory mock device is left byte-identical; the script asserts that.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from zac009 import ZAC009  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / 'preset-mode4' / 'bank-04.bin'


def main():
    bank = FIXTURE.read_bytes() if FIXTURE.is_file() else bytes(2960)
    dsp = ZAC009.mock(bank04=bank)
    before = bytes(bank)
    ch = dsp.channel(8)

    plans = {
        'mute': ch.set_enabled(False),
        'gain -6 dB': ch.set_gain(-6.0),
        'crossover HPF 1000 Hz': ch.set_crossover(hpf_hz=1000),
        'routing lanes 0,2': ch.set_routing([0, 2]),
        'eq band 19 gain -3 dB': ch.set_eq(19, gain_db=-3.0),
        'eq band 19 freq 2500 Hz': ch.set_eq(19, freq_hz=2500),
        'eq band 19 bandwidth 1.12 oct': ch.set_eq(19, bandwidth_oct=1.12),
    }
    for name, plan in plans.items():
        assert plan['dry_run'] is True
        assert plan['written'] is False
        assert plan['changed_bytes'] == len(plan['diff'])
        print(f'== {name} ==')
        print('record:', plan['record'], 'changed bytes:', plan['changed_bytes'])
        print('old:', plan['old_record_hex'], '-> new:', plan['new_record_hex'])
        print('evidence:', plan['evidence'])
        print('basis (first 100 chars):', plan['basis'][:100])
        print()

    assert bytes(dsp.mock_device.bank04) == before, 'dry run must not mutate the mock'
    print('OK: no write frame was sent; mock bank unchanged.')


if __name__ == '__main__':
    main()
