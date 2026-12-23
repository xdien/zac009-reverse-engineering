import json
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest.mock import patch

from zac009 import (APP_VERSION, Frame, ProtocolError, ReadOnlyClient,
                   Reassembler, decode_frame, encode_frame, encode_reports)
from zac009.analysis import analyze_export
from zac009.export import export_banks, sha256
from zac009.hidraw import Hidraw, REPORT_DESCRIPTOR, USB_DESCRIPTORS, select_device

PROJECT = Path(__file__).resolve().parents[1]
ROOT = PROJECT.parent
FIXTURE = json.loads(Path(__file__).with_name('version_fixture.json').read_text())
VERSION_REQ = bytes.fromhex(FIXTURE['request'])
VERSION_RSP = bytes.fromhex(FIXTURE['response'])


def synthetic_reports(header, payload):
    """Synthetic wire fixtures; independently built, not hardware captures."""
    body = header + len(payload).to_bytes(2, 'little') + payload
    check = 0
    for b in body:
        check ^= b
    frame = b'\x77\x77\x77\xee' + body + bytes((check, 0xaa))
    return [frame[i:i+64].ljust(64, b'\0') for i in range(0, len(frame), 64)]


def synthetic_payload(group, index):
    size = {3: 288, 4: 296}[group]
    return bytes((j + 11 * group + 17 * index) % 256 for j in range(size))


def bank_reports(group, index):
    return synthetic_reports(bytes((0x53, 1, 0, group, index, 0x77, 0, 0)), synthetic_payload(group, index))


class Fake:
    def __init__(self, replies=()):
        self.replies = list(replies)
        self.sent = []
        self.deadlines = []

    def write_report(self, report, deadline):
        self.sent.append(report)
        self.deadlines.append(deadline)

    def read_report(self, deadline):
        self.deadlines.append(deadline)
        if not self.replies:
            raise TimeoutError('synthetic missing report')
        return self.replies.pop(0)


class Frames(unittest.TestCase):
    def test_version_byte_exact(self):
        self.assertEqual(len(VERSION_REQ), 64)
        self.assertEqual(len(VERSION_RSP), 64)
        if (ROOT / 'security-deliverables/evidence/fixtures.json').exists():
            base = json.loads((ROOT / 'security-deliverables/evidence/fixtures.json').read_text())
            self.assertEqual(VERSION_REQ, bytes.fromhex(base['app_version_request_example']['report_64_bytes']))
            self.assertEqual(VERSION_RSP, bytes.fromhex(base['app_version_response']['report_64_bytes']))
        self.assertEqual(encode_reports(Frame(0xa2, 1, 0, 9, 4)), (VERSION_REQ,))
        self.assertEqual(decode_frame(VERSION_RSP[:27]), Frame(0x53, 1, 0, 9, 4, payload=APP_VERSION))
        self.assertEqual(encode_reports(decode_frame(VERSION_RSP[:27])), (VERSION_RSP,))

    def test_exact_multiple_and_tail(self):
        for payload_size, count, pad in ((47, 1, 1), (48, 1, 0), (49, 2, 63),
                                          (112, 2, 0), (288, 5, 16), (296, 5, 8)):
            with self.subTest(n=payload_size):
                frame = Frame(0x53, 1, 0, 3, 0, 0x77, payload=b'\xff' * payload_size)
                reports = encode_reports(frame)
                self.assertEqual(len(reports), count)
                self.assertEqual(reports[-1][-1-pad], 0xaa)
                self.assertEqual(reports[-1][64-pad:], bytes(pad))
                reader = Reassembler()
                for report in reports[:-1]:
                    self.assertIsNone(reader.feed(report))
                self.assertEqual(reader.feed(reports[-1]), frame)
                self.assertEqual(reader.finish(), frame)
                with self.assertRaisesRegex(ProtocolError, 'unexpected report'):
                    reader.feed(bytes(64))

    def test_corruption_and_bounds(self):
        with self.assertRaisesRegex(ProtocolError, 'XOR'):
            decode_frame(VERSION_RSP[:25] + b'\x00\xaa')
        with self.assertRaisesRegex(ProtocolError, 'terminator'):
            decode_frame(VERSION_RSP[:26] + b'\0')
        with self.assertRaisesRegex(ProtocolError, 'bad sync'):
            Reassembler().feed(bytes(64))
        with self.assertRaisesRegex(ProtocolError, 'padding'):
            Reassembler().feed(VERSION_RSP[:-1] + b'\1')
        for report in (VERSION_RSP[:-1], b'\0' + VERSION_RSP, b''):
            with self.assertRaisesRegex(ProtocolError, '64-byte'):
                Reassembler().feed(report)
        with self.assertRaisesRegex(ProtocolError, 'bound'):
            Reassembler(10).feed(VERSION_RSP)
        reasm = Reassembler()
        reasm.feed(bank_reports(3, 0)[0])
        with self.assertRaisesRegex(ProtocolError, 'incomplete'):
            reasm.finish()


class Client(unittest.TestCase):
    def test_allowlist_rejections_never_send(self):
        fake = Fake([VERSION_RSP])
        client = ReadOnlyClient(fake)
        with self.assertRaisesRegex(ProtocolError, 'version'):
            client.read_block(3, 0)
        self.assertEqual(fake.sent, [])
        client.read_version()
        for group, index, slot in ((3, -1, 0), (3, 5, 0), (4, -1, 0), (4, 10, 0),
                                   (4, 255, 0), (9, 4, 0), (3, True, 0), (4, 0, 1),
                                   (4, 0, 7), (3, 0, False), ('03', 0, 0)):
            with self.subTest(request=(group, index, slot)), self.assertRaises(ValueError):
                client.read_block(group, index, slot=slot)
        self.assertEqual(fake.sent, [VERSION_REQ])
        for value in (-1, 256, True, '1'):
            with self.assertRaises(ValueError):
                ReadOnlyClient(fake, address=value)
        for value in (0, float('nan'), float('inf'), 11):
            with self.assertRaises(ValueError):
                ReadOnlyClient(fake, timeout=value)

    def test_bad_version_never_enables_banks(self):
        rsp = synthetic_reports(b'\x53\x01\x00\x09\x04\x00\x00\x00', b'MLPH-EV1.04')
        fake = Fake(rsp)
        client = ReadOnlyClient(fake)
        with self.assertRaisesRegex(ProtocolError, 'unsupported app version'):
            client.read_version()
        with self.assertRaisesRegex(ProtocolError, 'faulted'):
            client.read_block(3, 0)
        self.assertEqual(fake.sent, [VERSION_REQ])

    def test_length_and_every_echo_byte(self):
        header = b'\x53\x01\x00\x04\x09\x77\x00\x00'
        for i in range(8):
            corrupted = bytearray(header)
            corrupted[i] ^= 1
            fake = Fake([VERSION_RSP] + synthetic_reports(bytes(corrupted), synthetic_payload(4, 9)))
            client = ReadOnlyClient(fake)
            client.read_version()
            with self.assertRaisesRegex(ProtocolError, 'type' if i == 0 else 'echo'):
                client.read_block(4, 9)
        fake = Fake([VERSION_RSP] + synthetic_reports(header, bytes(295)))
        client = ReadOnlyClient(fake)
        client.read_version()
        with self.assertRaisesRegex(ProtocolError, 'length mismatch'):
            client.read_block(4, 9)

    def test_partial_and_common_deadline(self):
        fake = Fake([VERSION_RSP] + bank_reports(4, 0)[:2])
        client = ReadOnlyClient(fake)
        client.read_version()
        with self.assertRaises(TimeoutError):
            client.read_block(4, 0)
        self.assertEqual(len(set(fake.deadlines[2:])), 1)
        with self.assertRaisesRegex(ProtocolError, 'faulted'):
            client.read_block(4, 1)
        self.assertEqual(len(fake.sent), 2)

    def test_late_report_is_rejected(self):
        fake = Fake([VERSION_RSP])
        with patch('zac009.client.time.monotonic', side_effect=[10.0, 10.0, 10.0, 11.1]):
            with self.assertRaises(TimeoutError):
                ReadOnlyClient(fake).read_version()


class Export(unittest.TestCase):
    def make_full(self, path):
        keys = [(3, i) for i in range(5)] + [(4, i) for i in range(10)]
        fake = Fake([VERSION_RSP] + [r for g, i in keys for r in bank_reports(g, i)])
        manifest = export_banks(ReadOnlyClient(fake), path, source='synthetic tests; NOT a capture')
        self.assertEqual(len(fake.sent), 16)
        self.assertEqual(fake.replies, [])
        for sent, (g, i) in zip(fake.sent[1:], keys):
            self.assertEqual(sent, synthetic_reports(bytes((0xa2, 1, 0, g, i, 0x77, 0, 0)), b'')[0])
        return manifest, keys

    def test_full_export_offline_and_cli(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'export'
            manifest, keys = self.make_full(path)
            all_raw = b''.join(synthetic_payload(*k) for k in keys)
            self.assertEqual((path / 'all-banks.bin').read_bytes(), all_raw)
            self.assertEqual((path / 'bank-03.bin').read_bytes(), all_raw[:1440])
            self.assertEqual((path / 'bank-04.bin').read_bytes(), all_raw[1440:])
            self.assertTrue(manifest['complete'])
            self.assertEqual(manifest['aggregate']['size'], 4400)
            self.assertEqual(manifest['aggregate']['sha256'], sha256(all_raw))
            with self.assertRaises(FileExistsError):
                export_banks(ReadOnlyClient(Fake()), path)
            output = Path(tmp) / 'records.json'
            run = subprocess.run([sys.executable, '-m', 'zac009', 'analyze', str(path), '--output', str(output)],
                                 cwd=PROJECT, capture_output=True, text=True, timeout=5)
            self.assertEqual(run.returncode, 0, run.stderr)
            analysis = json.loads(output.read_text())
            self.assertTrue(analysis['complete'])
            row = analysis['banks']['04']['blocks'][9]
            self.assertEqual(len(row['records']), 37)
            self.assertEqual(row['records'][-1]['logical_offset'], 4392)
            self.assertEqual(row['records'][-1]['hex'], synthetic_payload(4, 9)[-8:].hex())
            self.assertEqual(len(analysis['banks']['03']['blocks'][0]['records']), 36)
            (path / 'bank-04.bin').write_bytes(bytes(2960))
            with self.assertRaisesRegex(ValueError, 'SHA-256 mismatch'):
                analyze_export(path)

    def test_pinned_defaults(self):
        fw = ROOT / 'input/flash_64k.bin'
        if not fw.exists():
            self.skipTest('optional original firmware is not distributed with library')
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'export'
            self.make_full(path)
            report = analyze_export(path, firmware=fw)
            flash = fw.read_bytes()
            self.assertEqual(flash[0xc46c:0xc4a7], USB_DESCRIPTORS)
            self.assertEqual(flash[0xc4a7:0xc4c8], REPORT_DESCRIPTOR)
            self.assertEqual(flash[0x3d78:0x3db3], USB_DESCRIPTORS)
            self.assertEqual(flash[0x3db3:0x3dd4], REPORT_DESCRIPTOR)
            for group, base, step in (('03', 0xd23e, 0), ('04', 0xc58e, 0x128)):
                for i, row in enumerate(report['banks'][group]['blocks']):
                    start = (0xd11e if group == '03' and i else base + i * step)
                    self.assertEqual(row['records'][0]['default_hex'], flash[start:start+8].hex())
                    self.assertEqual(row['static_reference']['address'], f'0x{0x08000000+start:08X}')
                    self.assertFalse(row['static_reference']['matches_block'])
            with self.assertRaisesRegex(ValueError, 'pinned original'):
                analyze_export(path, firmware=path / 'all-banks.bin')

    def test_failed_and_unattempted_export(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Fake([VERSION_RSP] + bank_reports(3, 0) + bank_reports(3, 1)[:1])
            path = Path(tmp) / 'partial'
            m = export_banks(ReadOnlyClient(fake), path, source='synthetic tests; NOT a capture')
            rows = m['banks']['03']['blocks']
            self.assertEqual([r['status'] for r in rows], ['ok', 'failed'] + ['not_attempted'] * 3)
            self.assertEqual(rows[1]['error_type'], 'TimeoutError')
            self.assertEqual(len(fake.sent), 3)
            self.assertEqual((path / 'all-banks.bin').read_bytes(), synthetic_payload(3, 0))
            self.assertFalse(analyze_export(path)['complete'])
            path = Path(tmp) / 'no-version'
            m = export_banks(ReadOnlyClient(Fake()), path)
            self.assertEqual(m['version']['status'], 'failed')
            self.assertEqual((path / 'all-banks.bin').read_bytes(), b'')
            self.assertFalse(analyze_export(path)['complete'])


class LinuxTransport(unittest.TestCase):
    def test_sysfs_exact_identity_and_ambiguity(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cls = root / 'class'
            cls.mkdir()
            attrs = {'idVendor': '0483', 'idProduct': '5750', 'bcdDevice': '0200', 'product': 'Audio_Equipment'}
            for i in (1, 2):
                usb = root / f'usb{i}'
                iface = usb / 'interface'
                hid = iface / 'hid'
                hid.mkdir(parents=True)
                for name, value in dict(attrs, serial=f'S{i}').items():
                    (usb / name).write_text(value + '\n')
                (usb / 'descriptors').write_bytes(USB_DESCRIPTORS)
                (iface / 'bInterfaceNumber').write_text('00\n')
                (hid / 'report_descriptor').write_bytes(REPORT_DESCRIPTOR)
                entry = cls / f'hidraw{i}'
                entry.mkdir()
                (entry / 'device').symlink_to(hid)
                (entry / 'dev').write_text(f'240:{i}\n')
            with self.assertRaisesRegex(OSError, 'found 2'):
                select_device(sys_class=cls)
            self.assertEqual(select_device('S2', sys_class=cls).node.name, 'hidraw2')
            with self.assertRaisesRegex(OSError, 'found 0'):
                select_device('s2', sys_class=cls)
            (root / 'usb2/descriptors').write_bytes(USB_DESCRIPTORS[:-1])
            self.assertEqual(select_device(sys_class=cls).serial, 'S1')
            (root / 'usb1/interface/hid/report_descriptor').write_bytes(REPORT_DESCRIPTOR + b'\0')
            with self.assertRaisesRegex(OSError, 'found 0'):
                select_device(sys_class=cls)

    @unittest.skipUnless(sys.platform.startswith('linux'), 'Linux-specific transport')
    def test_os_prefix_and_strict_report_using_local_socket(self):
        left, right = socket.socketpair(type=socket.SOCK_DGRAM)
        with left, right:
            transport = object.__new__(Hidraw)
            transport._fd = left.fileno()
            transport._write_fault = False
            right.settimeout(1)
            transport.write_report(VERSION_REQ, time.monotonic() + 1)
            self.assertEqual(right.recv(256), b'\0' + VERSION_REQ)
            right.send(VERSION_RSP)
            with self.assertRaisesRegex(ProtocolError, 'already pending'):
                transport.write_report(VERSION_REQ, time.monotonic() + 1)
            self.assertEqual(transport.read_report(time.monotonic() + 1), VERSION_RSP)
            for bad in (b'\0' + VERSION_RSP, VERSION_RSP[:-1]):
                right.send(bad)
                with self.assertRaisesRegex(ProtocolError, 'expected 64'):
                    transport.read_report(time.monotonic() + 1)
            with self.assertRaises(TimeoutError):
                transport.read_report(time.monotonic() + 0.01)

    @unittest.skipUnless(sys.platform.startswith('linux'), 'Linux-specific transport')
    def test_blocked_os_write_faults_transport_without_retry(self):
        left, right = socket.socketpair(type=socket.SOCK_DGRAM)
        with left, right:
            transport = object.__new__(Hidraw)
            transport._fd = left.fileno()
            transport._write_fault = False
            entered, release, completed = (threading.Event() for _ in range(3))

            def slow_write(fd, data):
                entered.set()
                release.wait(2)
                completed.set()
                return len(data)

            with patch('zac009.hidraw.os.write', side_effect=slow_write) as writer:
                try:
                    with self.assertRaises(TimeoutError):
                        transport.write_report(VERSION_REQ, time.monotonic() + 0.15)
                    self.assertTrue(entered.is_set())
                    self.assertFalse(completed.is_set())
                    with self.assertRaisesRegex(OSError, 'write faulted'):
                        transport.write_report(VERSION_REQ, time.monotonic() + 1)
                    self.assertEqual(writer.call_count, 1)
                finally:
                    release.set()
                self.assertTrue(completed.wait(1))


if __name__ == '__main__':
    unittest.main()
