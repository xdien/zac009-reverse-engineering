"""Run with python3 -m zac009 from the project directory.

Core SDK v0.1 CLI (offline-first, mock-capable):

    python3 -m zac009 --mock info
    python3 -m zac009 --mock status
    python3 -m zac009 --mock backup ./backups
    python3 -m zac009 --mock source
    python3 -m zac009 --mock channel 8 show
    python3 -m zac009 --mock channel 8 gain --db -6             # dry-run (default)
    python3 -m zac009 --mock channel 8 mute --dry-run           # same, explicit
    python3 -m zac009 --mock channel 8 gain --db -6 --apply --confirm
    python3 -m zac009 --mock rollback ./backups/bank-04.bin     # dry-run (default)

Design rules enforced here:
  * All validation, range checks, strict 8-byte record payloads, RMW
    unknown-byte preservation, backup/readback/byte-diff and rollback come
    from the ``ZAC009`` facade (``zac009.core``) over ``zac009_sdk``
    (``validate_write_target`` / ``validate_payload_policy`` /
    ``SafetyLayer``) and ``zac009.client.ReadOnlyClient`` reads.  The CLI
    never builds a record payload or converts a channel index itself.
  * Connection options (``--mock``, ``--mock-bank``, ``--mock-log``,
    ``--serial``, ``--address``, ``--timeout``, ``--json``) are accepted
    before or after the subcommand.
  * Mutating commands are dry-run by default: they print the planned byte
    diff and send no write frame.  A real write needs ``--apply`` AND
    ``--confirm`` (or typing APPLY at an interactive TTY prompt).
  * No factory-reset, firmware-update, mode-switch, source-switch or global
    (G0/G1/G2) write command exists in Core SDK v0.1.
"""
import argparse
import json
import sys
from pathlib import Path

from .analysis import analyze_export
from .client import ReadOnlyClient
from .export import export_banks, json_text
from .hidraw import Hidraw
from .inspector import format_inspection, inspect_export

DEFAULT_ADDRESS = 1
DEFAULT_TIMEOUT = 1.0
APPLY_PHRASE = 'APPLY'
BLOCK_COUNT = 10
BLOCK_SIZE = 296
RECORD_SIZE = 8
RECORDS_PER_BLOCK = 37
BANK_SIZE = BLOCK_SIZE * BLOCK_COUNT  # 2960
PERSISTENCE_NOTE = (
    'slot=0 writes may be flushed to EEPROM asynchronously by the firmware; '
    'the write is NOT RAM-only, and a RAM readback does not prove persistence. '
    'Power loss before the EEPROM flush may lose the change.')


class _CliError(Exception):
    """CLI-level refusal (usage/confirmation/policy) with its own exit code."""

    def __init__(self, message, exit_code=2):
        super().__init__(message)
        self.exit_code = exit_code


def _address(value):
    if len(value) not in (2, 4) or (len(value) == 4 and value[:2] != '0x'):
        raise argparse.ArgumentTypeError('use one hex byte, e.g. 01 or 0x01')
    digits = value[-2:]
    if any(d not in '0123456789abcdefABCDEF' for d in digits):
        raise argparse.ArgumentTypeError('use one hex byte, e.g. 01 or 0x01')
    return int(digits, 16)


def _lanes(value):
    """Parse ``0,2`` into ``[0, 2]``; the facade's normalize_lanes does the range checks."""
    text = value.strip()
    if text == '':
        return []
    lanes = []
    for part in text.split(','):
        token = part.strip()
        digits = token[1:] if token[:1] in ('+', '-') else token
        if not token or not digits.isascii() or not digits.isdigit():
            raise argparse.ArgumentTypeError(
                'lanes must be comma-separated lane indices 0..7, e.g. 0,2')
        lanes.append(int(token))
    return lanes


def _connection_parent():
    """Options accepted before or after the subcommand (defaults via SUPPRESS)."""
    parent = argparse.ArgumentParser(add_help=False)
    group = parent.add_argument_group('connection')
    group.add_argument('--mock', action='store_true', default=argparse.SUPPRESS,
                       help='use the in-memory MockDsp (offline; never opens hardware)')
    group.add_argument('--mock-bank', type=Path, default=argparse.SUPPRESS, metavar='PATH',
                       help='with --mock: 2960-byte Bank04 file to seed the mock device')
    group.add_argument('--mock-log', type=Path, default=argparse.SUPPRESS, metavar='PATH',
                       help='with --mock: write the mock protocol log as JSONL')
    group.add_argument('--serial', default=argparse.SUPPRESS,
                       help='exact USB serial; required if more than one device matches')
    group.add_argument('--address', type=_address, default=argparse.SUPPRESS,
                       help='one known logical address (hex; default 01); no probing')
    group.add_argument('--timeout', type=float, default=argparse.SUPPRESS,
                       help='seconds per transaction (0.05-10; default 1.0)')
    group.add_argument('--json', action='store_true', default=argparse.SUPPRESS,
                       help='emit one JSON document on stdout instead of text')
    return parent


def _connection(args):
    return {
        'command': args.command,
        'mock': bool(getattr(args, 'mock', False)),
        'mock_bank': getattr(args, 'mock_bank', None),
        'mock_log': getattr(args, 'mock_log', None),
        'serial': getattr(args, 'serial', None),
        'address': getattr(args, 'address', DEFAULT_ADDRESS),
        'timeout': getattr(args, 'timeout', DEFAULT_TIMEOUT),
        'json': bool(getattr(args, 'json', False)),
    }


def _add_write_options(parser):
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--dry-run', dest='apply', action='store_false',
                       help='show the planned byte diff and send no write frame (default)')
    group.add_argument('--apply', dest='apply', action='store_true',
                       help='perform the real write; requires --confirm or a TTY APPLY prompt')
    parser.set_defaults(apply=False)
    parser.add_argument('--confirm', action='store_true',
                        help='explicit confirmation companion for --apply')


def build_parser():
    conn = _connection_parent()
    parser = argparse.ArgumentParser(
        prog='zac009',
        description='ZAC-009 Core SDK v0.1 CLI: device info/status/backup, channel '
                    'read and dry-run/apply writes, rollback, plus offline export analysis',
        epilog='Not available in Core SDK v0.1: factory reset, firmware update, mode switch, '
               'source switching, global (G0/G1/G2) writes.',
        allow_abbrev=False)
    parser.add_argument('--mock', action='store_true', default=argparse.SUPPRESS,
                        help='use the in-memory MockDsp (offline; never opens hardware)')
    parser.add_argument('--mock-bank', type=Path, default=argparse.SUPPRESS, metavar='PATH',
                        help='with --mock: 2960-byte Bank04 file to seed the mock device')
    parser.add_argument('--mock-log', type=Path, default=argparse.SUPPRESS, metavar='PATH',
                        help='with --mock: write the mock protocol log as JSONL')
    parser.add_argument('--serial', default=argparse.SUPPRESS,
                        help='exact USB serial; required if more than one device matches')
    parser.add_argument('--address', type=_address, default=argparse.SUPPRESS,
                        help='one known logical address (hex; default 01); no probing')
    parser.add_argument('--timeout', type=float, default=argparse.SUPPRESS,
                        help='seconds per transaction (0.05-10; default 1.0)')
    parser.add_argument('--json', action='store_true', default=argparse.SUPPRESS,
                        help='emit one JSON document on stdout instead of text')

    sub = parser.add_subparsers(dest='command', required=True)

    # ---- legacy read-only HID commands (unchanged semantics) -------------
    for name, help_text in (('version', 'verify app version'),
                            ('export', 'read the 15 proven slot-0 blocks')):
        p = sub.add_parser(name, parents=[conn], help=help_text, allow_abbrev=False)
        if name == 'export':
            p.add_argument('directory', type=Path, help='new directory, with an existing parent')
    p = sub.add_parser('analyze', help='inspect a local export; no USB I/O', allow_abbrev=False)
    p.add_argument('directory', type=Path)
    p.add_argument('--firmware', type=Path, help='pinned original flash_64k.bin for static comparison')
    p.add_argument('--output', type=Path, help='write JSON to a new file instead of stdout')
    p = sub.add_parser('inspect', help='offline DSP view of a validated local export; no device I/O',
                       allow_abbrev=False)
    p.add_argument('directory', type=Path)
    p.add_argument('--firmware', type=Path, help='pinned original flash_64k.bin for fallback comparison')
    p.add_argument('--format', choices=('text', 'json'), default='text')
    p.add_argument('--output', type=Path, help='write to a new file outside the export instead of stdout')

    # ---- Core SDK v0.1 read commands ------------------------------------
    sub.add_parser('info', parents=[conn], allow_abbrev=False,
                   help='session/device info (read-only)')
    sub.add_parser('status', parents=[conn], allow_abbrev=False,
                   help='version, globals, master volume and source view (read-only)')
    sub.add_parser('source', parents=[conn], allow_abbrev=False,
                   help='read-only input-source view (G0); no switching')

    p = sub.add_parser('backup', parents=[conn], allow_abbrev=False,
                       help='read and save a Bank04 + globals backup (read-only)')
    p.add_argument('directory', type=Path,
                   help='existing directory to write <name>.bin and <name>.json into')
    p.add_argument('--name', default='bank-04', help='basename for the backup files (default bank-04)')
    p.add_argument('--label', default='cli-backup', help='label recorded in the snapshot manifest')

    # ---- channel commands (public channel H1..H10 or 1..10) -------------
    channel = sub.add_parser('channel', parents=[conn], allow_abbrev=False,
                             help='per-output channel commands (public channel H1..H10 or 1..10)')
    channel.add_argument('channel', metavar='CHANNEL',
                         help='public channel id: 1..10 or H1..H10 (block 0..9)')
    ch_sub = channel.add_subparsers(dest='channel_action', required=True)

    show = ch_sub.add_parser('show', parents=[conn], allow_abbrev=False,
                             help='read the channel configuration (read-only)')
    show.add_argument('--eq-band', type=int, metavar='BAND', help='also read EQ band 0..30')

    gain = ch_sub.add_parser('gain', parents=[conn], allow_abbrev=False,
                             help='set output gain in dB (verified window -12.0..0.0)')
    gain.add_argument('--db', type=float, required=True,
                      help='gain in dB; verified window -12.0..0.0 (r31 raw 480..600)')
    _add_write_options(gain)

    for name, help_text in (('mute', 'disable the output (r31+0 = 0x00)'),
                            ('unmute', 'enable the output (r31+0 = 0x01)'),
                            ('enable', 'alias of unmute: enable the output (r31+0 = 0x01)')):
        p = ch_sub.add_parser(name, parents=[conn], allow_abbrev=False, help=help_text)
        _add_write_options(p)

    cross = ch_sub.add_parser('crossover', parents=[conn], allow_abbrev=False,
                              help='set r32 HPF/LPF frequency in Hz (filter-code bytes preserved)')
    cross.add_argument('--hpf', type=int, metavar='HZ', help='HPF frequency 1..20000 Hz')
    cross.add_argument('--lpf', type=int, metavar='HZ', help='LPF frequency 1..20000 Hz')
    _add_write_options(cross)

    routing = ch_sub.add_parser('routing', parents=[conn], allow_abbrev=False,
                                help='set the r33 routing matrix (lanes 0..7 on, others off)')
    routing.add_argument('--lanes', type=_lanes, required=True, metavar='L0,L1',
                         help='comma-separated active lane indices 0..7 (e.g. 0,2; empty = all off)')
    _add_write_options(routing)

    eq = ch_sub.add_parser('eq', parents=[conn], allow_abbrev=False,
                           help='patch one PEQ band (EQ record 0..30); unknown +6..7 preserved')
    eq.add_argument('band', type=int, metavar='BAND', help='EQ band / record index 0..30')
    eq.add_argument('--freq', type=int, metavar='HZ',
                    help='frequency 20..20000 Hz static candidate (raw Hz INFERRED; '
                         'runtime-verified only 775/1250 Hz on H3 r17)')
    eq.add_argument('--db', type=float, metavar='DB',
                    help='gain in dB (INFERRED raw = round((db + 60) * 10); H3 r17 tested raw 540/593)')
    eq.add_argument('--bandwidth', type=float, metavar='OCT',
                    help='bandwidth in octaves (INFERRED raw = round((oct - 0.05) * 100); '
                         'H3 r17 tested raw 112/224)')
    _add_write_options(eq)

    # ---- rollback (dry-run default, confirmation gate) ------------------
    rollback = sub.add_parser('rollback', parents=[conn], allow_abbrev=False,
                              help='restore Bank04 records from a backup file (dry-run default)')
    rollback.add_argument('backup', type=Path, help='backup Bank04 .bin (2960 bytes)')
    rollback.add_argument('--manifest', type=Path,
                          help='backup manifest .json (default: the .bin path with .json suffix)')
    rollback.add_argument('--block', dest='blocks', type=int, action='append', metavar='N',
                          help='limit rollback to block N (0..9); repeatable')
    _add_write_options(rollback)
    return parser


# ---------------------------------------------------------------------------
# Output formatting
# ---------------------------------------------------------------------------
def _scalar(value):
    if value is None:
        return 'null'
    if isinstance(value, bool):
        return 'true' if value else 'false'
    return str(value)


def _render_lines(value, indent=0):
    pad = '  ' * indent
    lines = []
    if isinstance(value, dict):
        if not value:
            return [f'{pad}{{}}']
        for key, item in value.items():
            if isinstance(item, dict):
                if item:
                    lines.append(f'{pad}{key}:')
                    lines.extend(_render_lines(item, indent + 1))
                else:
                    lines.append(f'{pad}{key}: {{}}')
            elif isinstance(item, list):
                if item:
                    lines.append(f'{pad}{key}:')
                    lines.extend(_render_lines(item, indent + 1))
                else:
                    lines.append(f'{pad}{key}: []')
            else:
                lines.append(f'{pad}{key}: {_scalar(item)}')
        return lines
    if isinstance(value, list):
        for item in value:
            if isinstance(item, dict) and item:
                first = True
                for key, sub in item.items():
                    prefix = f'{pad}- ' if first else f'{pad}  '
                    if isinstance(sub, dict):
                        if sub:
                            lines.append(f'{prefix}{key}:')
                            lines.extend(_render_lines(sub, indent + 2))
                        else:
                            lines.append(f'{prefix}{key}: {{}}')
                    elif isinstance(sub, list):
                        if sub:
                            lines.append(f'{prefix}{key}:')
                            lines.extend(_render_lines(sub, indent + 2))
                        else:
                            lines.append(f'{prefix}{key}: []')
                    else:
                        lines.append(f'{prefix}{key}: {_scalar(sub)}')
                    first = False
            else:
                lines.append(f'{pad}- {_scalar(item)}')
        return lines
    return [f'{pad}{_scalar(value)}']


def _render_text(payload):
    return '\n'.join(_render_lines(payload))


def _emit(args, payload):
    if bool(getattr(args, 'json', False)):
        print(json.dumps(payload, indent=2, ensure_ascii=False))
        return
    if isinstance(payload, dict) and payload.get('dry_run') is True:
        print('DRY-RUN: no write frame sent')
    print(_render_text(payload))


# ---------------------------------------------------------------------------
# Connection / write gates
# ---------------------------------------------------------------------------
def _open_dsp(args, holder=None, *, allow_writes=False):
    """Open the mock or real facade.  Writes gates are only armed with allow_writes."""
    from .core import ZAC009
    conn = _connection(args)
    if conn['mock']:
        bank = None
        if conn['mock_bank'] is not None:
            from zac009_sdk.preset import import_preset
            bank = import_preset(Path(conn['mock_bank']).read_bytes())
        dsp = ZAC009.mock(bank04=bank, address=conn['address'], timeout=conn['timeout'],
                          experimental=allow_writes, risk_acknowledged=allow_writes)
    else:
        if conn['mock_bank'] is not None:
            raise _CliError('--mock-bank requires --mock', 2)
        dsp = ZAC009.connect(serial=conn['serial'], address=conn['address'],
                             timeout=conn['timeout'], experimental=allow_writes,
                             risk_acknowledged=allow_writes)
    if holder is not None:
        holder['dsp'] = dsp
    return dsp


def _write_intent(args):
    apply = bool(getattr(args, 'apply', False))
    confirm = bool(getattr(args, 'confirm', False))
    if confirm and not apply:
        raise _CliError('--confirm only applies together with --apply', 2)
    return apply


def _require_confirmation(args, plan_text, what):
    if bool(getattr(args, 'confirm', False)):
        return
    if not sys.stdin or not sys.stdin.isatty():
        raise _CliError(
            f'refusing real {what} without explicit confirmation: pass --confirm '
            '(stdin is not an interactive TTY); no write frame was sent', 2)
    sys.stderr.write(plan_text.rstrip() + '\n')
    sys.stderr.write(f'Type {APPLY_PHRASE} to confirm the real {what} on the device: ')
    sys.stderr.flush()
    answer = sys.stdin.readline()
    if answer.strip() != APPLY_PHRASE:
        raise _CliError('confirmation declined; no write frame was sent', 2)


# ---------------------------------------------------------------------------
# Facade commands (Core SDK v0.1)
# ---------------------------------------------------------------------------
def _dispatch_facade(args, holder):
    command = args.command
    if command == 'info':
        with _open_dsp(args, holder) as dsp:
            return dsp.info()
    if command == 'status':
        with _open_dsp(args, holder) as dsp:
            return dsp.status()
    if command == 'source':
        with _open_dsp(args, holder) as dsp:
            return dsp.source.get_status()
    if command == 'backup':
        return _backup_command(args, holder)
    if command == 'channel':
        return _channel_command(args, holder)
    if command == 'rollback':
        return _rollback_command(args, holder)
    raise _CliError(f'unsupported command: {command}', 2)


def _backup_command(args, holder):
    from zac009_sdk.preset import write_backup
    with _open_dsp(args, holder) as dsp:
        snapshot = dsp.backup(label=args.label)
    metadata = {
        'label': args.label,
        'version_ascii': snapshot.version.decode('ascii', 'replace'),
        'version_hex': snapshot.version.hex(),
        'globals_raw_hex': snapshot.globals_raw.hex() if snapshot.globals_raw is not None else None,
        'globals_status': snapshot.globals_status,
        'mode': snapshot.mode,
        'safety_backup_sha256': snapshot.sha256,
    }
    backup = write_backup(args.directory, snapshot.bank04, name=args.name,
                          source='zac009 CLI backup', metadata=metadata)
    directory = Path(args.directory)
    return {
        'files': {
            'bin': str(directory / f'{args.name}.bin'),
            'manifest': str(directory / f'{args.name}.json'),
        },
        'manifest': backup.to_manifest(),
    }


def _channel_command(args, holder):
    from .core import normalize_channel, normalize_lanes
    action = args.channel_action
    # Reject bad indices before opening a device or sending any frame.
    normalize_channel(args.channel)
    if action == 'routing':
        normalize_lanes(args.lanes)
    if action == 'show':
        with _open_dsp(args, holder) as dsp:
            channel = dsp.channel(args.channel)
            result = channel.read()
            if args.eq_band is not None:
                result = dict(result)
                result['eq_band'] = channel.get_eq(args.eq_band)
            return result

    apply = _write_intent(args)
    if action == 'gain':
        def invoke(channel, **opts):
            return channel.set_gain(args.db, **opts)
    elif action == 'mute':
        def invoke(channel, **opts):
            return channel.set_enabled(False, **opts)
    elif action in ('unmute', 'enable'):
        def invoke(channel, **opts):
            return channel.set_enabled(True, **opts)
    elif action == 'crossover':
        def invoke(channel, **opts):
            return channel.set_crossover(hpf_hz=args.hpf, lpf_hz=args.lpf, **opts)
    elif action == 'routing':
        def invoke(channel, **opts):
            return channel.set_routing(args.lanes, **opts)
    elif action == 'eq':
        def invoke(channel, **opts):
            return channel.set_eq(args.band, freq_hz=args.freq, gain_db=args.db,
                                  bandwidth_oct=args.bandwidth, **opts)
    else:
        raise _CliError(f'unsupported channel action: {action}', 2)

    with _open_dsp(args, holder, allow_writes=apply) as dsp:
        channel = dsp.channel(args.channel)
        plan = invoke(channel, dry_run=True, confirm=False)
        if not apply:
            return plan
        _require_confirmation(args, 'DRY-RUN plan (no write sent yet):\n' + _render_text(plan),
                              'channel write')
        return invoke(channel, dry_run=False, confirm=True)


def _load_backup_snapshot(bin_path, manifest_path=None):
    from zac009_sdk.preset import sha256 as preset_sha256
    from zac009_sdk.safety import BackupSnapshot, verify_backup_integrity
    bin_path = Path(bin_path)
    manifest_path = Path(manifest_path) if manifest_path is not None else bin_path.with_suffix('.json')
    if not bin_path.is_file():
        raise _CliError(f'backup file not found: {bin_path}', 1)
    if not manifest_path.is_file():
        raise _CliError(f'backup manifest not found: {manifest_path}', 1)
    try:
        manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    except (json.JSONDecodeError, UnicodeDecodeError) as exc:
        raise _CliError(f'backup manifest is not valid JSON: {manifest_path} ({exc})', 1) from exc
    if not isinstance(manifest, dict):
        raise _CliError('backup manifest must be a JSON object', 1)
    bank = bin_path.read_bytes()
    if len(bank) != BANK_SIZE:
        raise _CliError(
            f'backup file must be {BANK_SIZE} bytes ({BLOCK_COUNT} x {BLOCK_SIZE}), got {len(bank)}', 1)
    if manifest.get('sha256') != preset_sha256(bank):
        raise _CliError('backup file SHA-256 does not match the manifest; refused', 1)
    block_hashes = tuple(preset_sha256(bank[i * BLOCK_SIZE:(i + 1) * BLOCK_SIZE])
                         for i in range(BLOCK_COUNT))
    if list(block_hashes) != manifest.get('block_sha256'):
        raise _CliError('backup block SHA-256 list does not match the manifest; refused', 1)
    metadata = manifest.get('metadata')
    metadata = metadata if isinstance(metadata, dict) else {}
    version_hex = metadata.get('version_hex')
    if isinstance(version_hex, str) and version_hex:
        try:
            version = bytes.fromhex(version_hex)
        except ValueError as exc:
            raise _CliError(f'backup manifest version_hex is invalid: {exc}', 1) from exc
    elif metadata.get('version_ascii'):
        version = str(metadata['version_ascii']).encode('ascii', 'replace')
    else:
        raise _CliError('backup manifest lacks version_hex / version_ascii; refused', 1)
    globals_raw = None
    globals_hex = metadata.get('globals_raw_hex')
    if isinstance(globals_hex, str) and globals_hex:
        try:
            globals_raw = bytes.fromhex(globals_hex)
        except ValueError as exc:
            raise _CliError(f'backup manifest globals_raw_hex is invalid: {exc}', 1) from exc
        if len(globals_raw) != 24:
            raise _CliError(f'backup globals snapshot must be 24 bytes, got {len(globals_raw)}', 1)
    globals_status = metadata.get('globals_status')
    snapshot = BackupSnapshot(
        bank04=bank,
        sha256=manifest['sha256'],
        block_sha256=block_hashes,
        version=version,
        globals_raw=globals_raw,
        globals_status=globals_status if isinstance(globals_status, dict) else {},
        mode=metadata.get('mode'),
        metadata=metadata,
    )
    verify_backup_integrity(snapshot)
    return snapshot


def _rollback_command(args, holder):
    apply = _write_intent(args)
    snapshot = _load_backup_snapshot(args.backup, args.manifest)
    blocks = None
    if args.blocks:
        blocks = []
        for block in args.blocks:
            if not 0 <= block < BLOCK_COUNT:
                raise _CliError(f'--block {block} outside 0..9', 2)
            if block not in blocks:
                blocks.append(block)
        blocks.sort()
    with _open_dsp(args, holder, allow_writes=apply) as dsp:
        live = dsp.backup(label='rollback-dry-run')
        if snapshot.version != live.version:
            raise _CliError(
                f'backup firmware version {snapshot.version.decode("ascii", "replace")!r} '
                f'does not match live device version '
                f'{live.version.decode("ascii", "replace")!r}; refused, no write frame sent', 1)
        selected = blocks if blocks is not None else list(range(BLOCK_COUNT))
        plan = []
        for block in selected:
            live_block = live.block(block)
            target_block = snapshot.block(block)
            if live_block == target_block:
                continue
            for record in range(RECORDS_PER_BLOCK):
                start = record * RECORD_SIZE
                current = live_block[start:start + RECORD_SIZE]
                target = target_block[start:start + RECORD_SIZE]
                if current != target:
                    plan.append({
                        'block': block,
                        'record': record,
                        'current_record_hex': current.hex(),
                        'target_record_hex': target.hex(),
                        'byte_offsets': [i for i in range(RECORD_SIZE) if current[i] != target[i]],
                    })
        plan_doc = {
            'status': 'dry_run',
            'dry_run': True,
            'written': False,
            'backup_file': str(args.backup),
            'backup_bank_sha256': snapshot.sha256,
            'live_bank_sha256': live.sha256,
            'blocks': selected,
            'changed_records': len(plan),
            'plan': plan,
            'note': ('rollback dry-run: no write frame sent; only records whose bytes differ from '
                     'the backup file are planned for restore'),
            'persisted_verified': False,
            'persistence_note': PERSISTENCE_NOTE,
        }
        if not apply:
            return plan_doc
        _require_confirmation(args, 'DRY-RUN rollback plan (no write sent yet):\n' + _render_text(plan_doc),
                              'rollback')
        result = dsp.safety.rollback(snapshot, blocks=blocks)
        out = dict(result)
        out.update({
            'dry_run': False,
            'written': bool(result.get('writes')),
            'backup_file': str(args.backup),
            'backup': snapshot.to_manifest(),
            'live_bank_sha256_before': live.sha256,
            'dry_run_plan_changed_records': len(plan),
        })
        return out


def _run_facade_command(args):
    from zac009_sdk.errors import SDKError
    conn = _connection(args)
    if not conn['mock'] and (conn['mock_bank'] is not None or conn['mock_log'] is not None):
        raise _CliError('--mock-bank/--mock-log require --mock', 2)
    holder = {}
    payload = None
    failed = None
    try:
        payload = _dispatch_facade(args, holder)
    except SDKError as exc:
        failed = exc
    finally:
        dsp = holder.get('dsp')
        if conn['mock_log'] is not None and dsp is not None and dsp.mock_device is not None:
            dsp.mock_device.log_jsonl(conn['mock_log'])
    if failed is not None:
        print(f'zac009: {failed}', file=sys.stderr)
        return 1
    _emit(args, payload)
    return 0


# ---------------------------------------------------------------------------
# Legacy offline analysis and read-only HID commands
# ---------------------------------------------------------------------------
def _run_offline_command(args):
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


def _run_legacy_device_command(args):
    conn = _connection(args)
    if conn['mock'] or conn['mock_bank'] is not None or conn['mock_log'] is not None:
        raise _CliError("--mock/--mock-bank/--mock-log are not supported for "
                        "'version'/'export'; use info/status/backup/source/channel/rollback", 2)
    if conn['json']:
        raise _CliError("--json is not supported for 'version'/'export'", 2)
    with Hidraw(serial=conn['serial']) as transport:
        client = ReadOnlyClient(transport, address=conn['address'], timeout=conn['timeout'])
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


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.command in ('analyze', 'inspect'):
            return _run_offline_command(args)
        if args.command in ('version', 'export'):
            return _run_legacy_device_command(args)
        return _run_facade_command(args)
    except _CliError as exc:
        print(f'zac009: {exc}', file=sys.stderr)
        return exc.exit_code
    except (OSError, ValueError) as exc:
        print(f'zac009: {exc}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
