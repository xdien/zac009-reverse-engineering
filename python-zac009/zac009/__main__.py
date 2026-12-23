"""Run with python3 -m zac009 from the project directory."""
import argparse
import sys
from pathlib import Path

from .analysis import analyze_export
from .client import ReadOnlyClient
from .export import export_banks, json_text
from .hidraw import Hidraw
from .inspector import format_inspection, inspect_export


def _address(value):
    if len(value) not in (2, 4) or (len(value) == 4 and value[:2] != '0x'):
        raise argparse.ArgumentTypeError('use one hex byte, e.g. 01 or 0x01')
    digits = value[-2:]
    if any(d not in '0123456789abcdefABCDEF' for d in digits):
        raise argparse.ArgumentTypeError('use one hex byte, e.g. 01 or 0x01')
    return int(digits, 16)


def main(argv=None):
    parser = argparse.ArgumentParser(description='ZAC009 read-only HID and offline record analysis', allow_abbrev=False)
    sub = parser.add_subparsers(dest='command', required=True)
    for name, help_text in (('version', 'verify app version'), ('export', 'read the 15 proven slot-0 blocks')):
        p = sub.add_parser(name, help=help_text, allow_abbrev=False)
        p.add_argument('--serial', help='exact USB serial; required if more than one device matches')
        p.add_argument('--address', type=_address, default=1, help='one known logical address (hex; default 01); no probing')
        p.add_argument('--timeout', type=float, default=1.0, help='seconds per transaction (0.05–10)')
        if name == 'export':
            p.add_argument('directory', type=Path, help='new directory, with an existing parent')
    p = sub.add_parser('analyze', help='inspect a local export; no USB I/O', allow_abbrev=False)
    p.add_argument('directory', type=Path)
    p.add_argument('--firmware', type=Path, help='pinned original flash_64k.bin for static comparison')
    p.add_argument('--output', type=Path, help='write JSON to a new file instead of stdout')
    p = sub.add_parser('inspect', help='offline DSP view of a validated local export; no device I/O', allow_abbrev=False)
    p.add_argument('directory', type=Path)
    p.add_argument('--firmware', type=Path, help='pinned original flash_64k.bin for fallback comparison')
    p.add_argument('--format', choices=('text', 'json'), default='text')
    p.add_argument('--output', type=Path, help='write to a new file outside the export instead of stdout')
    args = parser.parse_args(argv)
    try:
        if args.command in ('analyze', 'inspect'):
            if args.command == 'inspect':
                if args.output and args.output.resolve().is_relative_to(args.directory.resolve()):
                    raise ValueError('inspector output must be outside the export directory')
                result = inspect_export(args.directory, firmware=args.firmware)
                text = json_text(result) if args.format == 'json' else format_inspection(result)
            else:
                text = json_text(analyze_export(args.directory, firmware=args.firmware))
            if args.output:
                with args.output.open('x', encoding='utf-8') as stream:
                    stream.write(text)
            else:
                sys.stdout.write(text)
            return 0
        with Hidraw(serial=args.serial) as transport:
            client = ReadOnlyClient(transport, address=args.address, timeout=args.timeout)
            if args.command == 'version':
                print(client.read_version().decode('ascii'))
                return 0
            manifest = export_banks(client, args.directory, source='Linux hidraw live read',
                                    device=transport.device.provenance())
        print(args.directory / 'manifest.json')
        if not manifest['complete']:
            print('Incomplete export; see failed/not_attempted entries in manifest.', file=sys.stderr)
            return 1
        return 0
    except (OSError, ValueError) as exc:
        print(f'zac009: {exc}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
