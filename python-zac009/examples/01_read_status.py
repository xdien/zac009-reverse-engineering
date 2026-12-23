#!/usr/bin/env python3
"""Read-only tour of the Core SDK v0.1 facade using the in-memory MockDsp.

Run from ``python-zac009/``:

    python3 examples/01_read_status.py

No hardware is opened. If the local (gitignored) mode-04 fixture
``preset-mode4/bank-04.bin`` exists it is used as the mock device state;
otherwise the mock starts from an all-zero Bank04 so the example still runs.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from zac009 import ZAC009  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / 'preset-mode4' / 'bank-04.bin'


def build_mock():
    bank = FIXTURE.read_bytes() if FIXTURE.is_file() else None
    return ZAC009.mock(bank04=bank)


def main():
    with build_mock() as dsp:
        print('== info ==')
        print(json.dumps(dsp.info(), indent=2))
        print('\n== status ==')
        print(json.dumps(dsp.status(), indent=2))

        print('\n== channel H8 (public 8 -> internal block 7) ==')
        ch = dsp.channel(8)
        snap = ch.read()
        print('channel:', snap['channel'], 'block:', snap['block'])
        print('enabled:', snap['enabled']['raw'], 'evidence:', snap['enabled']['evidence'])
        print('gain:', snap['gain']['raw'], 'raw ->', snap['gain']['gain_db'], 'dB',
              'in_window:', snap['gain']['in_verified_window'])
        print('crossover:', snap['crossover']['hpf_freq']['raw'], 'Hz HPF /',
              snap['crossover']['lpf_freq']['raw'], 'Hz LPF')
        print('routing lanes:', snap['routing']['lanes'])
        print('EQ band 19:', ch.get_eq(19))

        print('\n== read-only input source ==')
        src = dsp.source
        print('raw G0:', src.read_raw().hex())
        print('source label:', src.get_status()['source_byte']['label'],
              '(no switching API in Core SDK v0.1)')


if __name__ == '__main__':
    main()
