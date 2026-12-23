"""Print focused cross-references from existing listing and flash; no device or network I/O."""
from pathlib import Path
import argparse

ROOT = Path(__file__).resolve().parents[1]
FLASH = (ROOT / 'input/flash_64k.bin').read_bytes()
BASE = 0x08000000
LIST = (ROOT / 'verified-run/evidence/listing.tsv').read_text().splitlines()[1:]

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ranges', nargs='+', help='hex VA or inclusive start:end')
    parser.add_argument('--words', action='store_true', help='show raw flash words instead of listing')
    args = parser.parse_args()
    for spec in args.ranges:
        lo, _, hi = spec.partition(':')
        low, high = int(lo, 16), int(hi or lo, 16)
        assert BASE <= low <= high < BASE + len(FLASH)
        if args.words:
            for va in range(low, high + 1, 4):
                b = FLASH[va - BASE: va - BASE + 4]
                print(f'{va:08x} {b.hex()} {int.from_bytes(b, "little"):08x}')
        else:
            for row in LIST:
                if low <= int(row[:8], 16) <= high:
                    print(row)
