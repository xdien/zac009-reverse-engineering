import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from zac009 import (APP_VERSION, Client, Frame, ProtocolError, ReadOnlyClient, encode_reports)
from zac009_sdk import MockDsp, MockTransport

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()
BANK03 = (ROOT / 'python-zac009/export-01/bank-03.bin').read_bytes()
VERSION_REQ = encode_reports(Frame(0xa2, 1, 0, 9, 4, 0))[0]
VERSION_FIXTURE = bytes.fromhex(
    '77 77 77 EE 53 01 00 09 04 00 00 00 0B 00 4D 4C 50 48 2D 45 56 31 2E 30 33 6F AA')


def raw_request(transport, frame):
    transport.write_report(encode_reports(frame)[0], deadline=0)
    return transport.read_report(deadline=0)


class MockVersionAndReads(unittest.TestCase):
    def test_version_report_is_byte_exact_fixture(self):
        transport = MockTransport()
        transport.write_report(VERSION_REQ, 0)
        reply = transport.read_report(0)
        self.assertEqual(reply, VERSION_FIXTURE.ljust(64, b'\0'))
        client = ReadOnlyClient(MockTransport(MockDsp()))
        self.assertEqual(client.read_version(), APP_VERSION)

    def test_bank_reads_and_bounds(self):
        device = MockDsp(bank04=BANK_MODE4, bank03=BANK03)
        transport = MockTransport(device)
        client = ReadOnlyClient(transport)
        with self.assertRaisesRegex(ProtocolError, 'version'):
            client.read_block(4, 0)
        self.assertEqual(transport.sent_reports, [])
        self.assertEqual(client.read_version(), APP_VERSION)
        for block in range(10):
            data = client.read_block(4, block)
            self.assertEqual(len(data), 296)
            self.assertEqual(data, BANK_MODE4[block * 296:(block + 1) * 296])
        for block in range(5):
            data = client.read_block(3, block)
            self.assertEqual(len(data), 288)
            self.assertEqual(data, BANK03[block * 288:(block + 1) * 288])
        for bad in ((4, 10), (4, -1), (3, 5), (5, 0)):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                client.read_block(*bad)
        globals_raw = client.read_global(2) + client.read_global(5) + client.read_global(6)
        self.assertEqual(len(globals_raw), 24)
        self.assertEqual(globals_raw[0], 4)   # G0.mode default
        self.assertEqual(globals_raw[8:10], bytes.fromhex('3c00'))  # G1.level 60
        self.assertEqual(globals_raw[16:24], bytes.fromhex('060c0f1216170000'))
        with self.assertRaises(ValueError):
            client.read_global(4)

    def test_wrong_selector_and_group_rejected(self):
        transport = MockTransport()
        transport.write_report(VERSION_REQ, 0)
        transport.read_report(0)
        for frame in (Frame(0xa2, 1, 0, 4, 0, 0x00), Frame(0xa2, 1, 0, 7, 0, 0x77),
                      Frame(0xa2, 1, 0, 4, 10, 0x77), Frame(0xa1, 1, 0, 4, 10, 33, b'\0\0', b'12345678')):
            reply = raw_request(transport, frame)
            self.assertEqual(reply[4], 0x52)
            self.assertEqual(reply[0:4], b'\x77\x77\x77\xee')


class MockWritesAndPersistence(unittest.TestCase):
    def test_write_ack_rmw_and_async_eeprom(self):
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        payload = bytes.fromhex('6464000064646464')
        result = client.write_record(4, 7, 33, payload, experimental=True)
        self.assertEqual(result['type'], 0x51)
        self.assertEqual(result['block'], 7)
        self.assertEqual(result['record'], 33)
        self.assertEqual(result['echo'], '0000')
        # RAM updated immediately; EEPROM still old until flush.
        self.assertEqual(device.read_bank4_block(7)[264:272], payload)
        self.assertTrue(device.pending_flush)
        self.assertEqual(device.dirty_mask, 1 << 7)
        self.assertEqual(device.eeprom_bank04[7 * 296 + 264:7 * 296 + 272], b'\x64' * 8)
        self.assertEqual(client.read_block(4, 7)[264:272], payload)
        # Power loss before flush loses the change.
        snapshot = bytes(device.bank04)
        device.reload_from_eeprom()
        self.assertEqual(device.read_bank4_block(7)[264:272], b'\x64' * 8)
        # Write again, flush, then reload persists.
        client.restart = getattr(client, '_faulted', False)
        transport.reset_session()
        client = Client(transport)
        client.read_version()
        client.write_record(4, 7, 33, payload, experimental=True)
        committed = device.flush_eeprom()
        self.assertEqual(committed['blocks'], [7])
        self.assertFalse(device.pending_flush)
        device.reload_from_eeprom()
        self.assertEqual(device.read_bank4_block(7)[264:272], payload)
        self.assertEqual(len(snapshot), 2960)

    def test_legacy_write_r33_uses_mock_ack(self):
        device = MockDsp(bank04=BANK_MODE4)
        client = Client(MockTransport(device))
        client.read_version()
        response = client.write_r33(4, 7, bytes.fromhex('6400640064006400'))
        self.assertEqual(response['type'], 0x51)
        self.assertEqual(device.read_bank4_block(7)[264:272], bytes.fromhex('6400640064006400'))

    def test_globals_write_read_and_gate_serialization(self):
        device = MockDsp()
        transport = MockTransport(device)
        transport.write_report(VERSION_REQ, 0)
        transport.read_report(0)
        ack = raw_request(transport, Frame(0xa1, 1, 0, 9, 5, 0, b'\0\0',
                                           bytes.fromhex('4200190000320100')))
        self.assertEqual(ack[4], 0x51)
        self.assertEqual(device.read_globals_raw()[8:16].hex(), '4200190000320100')
        self.assertTrue(device.globals_dirty)
        device.flush_eeprom()
        device.reload_from_eeprom()
        self.assertEqual(device.read_globals_raw()[8:16].hex(), '4200190000320100')
        # Gate==0 forces zero low level byte in serializer/observed write path.
        raw_request(transport, Frame(0xa1, 1, 0, 9, 5, 0, b'\0\0',
                                     bytes.fromhex('4200190000320000')))
        self.assertEqual(device.read_globals_raw()[8:16].hex(), '0000190000320000')

    def test_invalid_writes_rejected_by_device_0x52(self):
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        transport.write_report(VERSION_REQ, 0)
        transport.read_report(0)
        before = bytes(device.bank04)
        bad_frames = [
            Frame(0xa1, 1, 0, 3, 0, 0, b'\0\0', b'12345678'),   # Bank03 group rejected
            Frame(0xa1, 1, 0, 4, 10, 0, b'\0\0', b'12345678'),  # block 10
            Frame(0xa1, 1, 0, 4, 0, 37, b'\0\0', b'12345678'),  # record 37
            Frame(0xa1, 1, 0, 4, 0, 0, b'\0\0', b'1234'),       # N != 8
            Frame(0xa1, 1, 1, 4, 0, 0, b'\0\0', b'12345678'),   # slot 1
        ]
        for frame in bad_frames:
            with self.subTest(kind=frame.kind, group=frame.group, index=frame.index, selector=frame.selector):
                reply = raw_request(transport, frame)
                self.assertEqual(reply[4], 0x52)
        self.assertEqual(bytes(device.bank04), before)
        self.assertEqual(device.dirty_mask, 0)


class MockFaultsAndLog(unittest.TestCase):
    def test_fault_injection_variants(self):
        # NACK leaves state unchanged.
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        device.inject_fault('nack')
        before = bytes(device.bank04)
        with self.assertRaisesRegex(ProtocolError, '0x52'):
            client.write_record(4, 7, 33, b'\x00' * 8, experimental=True)
        self.assertEqual(bytes(device.bank04), before)
        transport.reset_session()

        # Timeout on write: no retry, session faulted.
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        device.inject_fault('timeout', target='write')
        with self.assertRaises(TimeoutError):
            client.write_record(4, 7, 33, b'\x00' * 8, experimental=True)
        writes = [r for r in transport.sent_reports if r[4] == 0xa1]
        self.assertEqual(len(writes), 1)
        with self.assertRaisesRegex(ProtocolError, 'faulted'):
            client.write_record(4, 7, 33, b'\x00' * 8, experimental=True)

        # Disconnect raises OSError on the next write.
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        device.inject_fault('disconnect')
        with self.assertRaisesRegex(OSError, 'disconnected'):
            client.read_block(4, 0)

    def test_response_corruption_rejected(self):
        cases = ('bad_checksum', 'bad_echo', 'malformed_length', 'drop_report')
        for kind in cases:
            with self.subTest(kind=kind):
                device = MockDsp()
                transport = MockTransport(device)
                device.inject_fault(kind)
                client = ReadOnlyClient(transport)
                if kind == 'drop_report':
                    with self.assertRaises(TimeoutError):
                        client.read_version()
                else:
                    with self.assertRaises(ProtocolError):
                        client.read_version()

    def test_corrupt_read_payload_changes_content(self):
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        device.inject_fault('corrupt_read', offset=0, xor=0xFF)
        data = client.read_block(4, 0)
        self.assertEqual(data[0], BANK_MODE4[0] ^ 0xFF)
        self.assertEqual(data[1:], BANK_MODE4[1:296])

    def test_protocol_log_and_jsonl(self):
        device = MockDsp(bank04=BANK_MODE4)
        transport = MockTransport(device)
        client = Client(transport)
        client.read_version()
        client.read_block(4, 0)
        client.write_record(4, 0, 31, bytes.fromhex('0100580200000006'), experimental=True)
        directions = {entry['direction'] for entry in device.log}
        self.assertTrue({'request', 'reply'} <= directions)
        self.assertTrue(any(entry['direction'] == 'wire_tx' for entry in device.log))
        with tempfile.TemporaryDirectory() as tmp:
            path = device.log_jsonl(Path(tmp) / 'proto.jsonl')
            rows = [json.loads(line) for line in path.read_text().splitlines()]
            self.assertEqual(len(rows), len(device.log))
            self.assertTrue(all('seq' in row and 'hex' in row for row in rows))

    def test_mock_cli_offline(self):
        run = subprocess.run(
            [sys.executable, '-m', 'zac009_sdk.mock_dsp', '--json', '--preset',
             str(ROOT / 'preset-mode4/bank-04.bin')],
            cwd=Path(__file__).resolve().parents[1], capture_output=True, text=True, timeout=20)
        self.assertEqual(run.returncode, 0, run.stderr)
        result = json.loads(run.stdout)
        self.assertTrue(result['mock'])
        self.assertEqual(result['version'], 'MLPH-EV1.03')
        self.assertEqual(result['block7_sha256'],
                         'f30966f5e5d9430b8771fd635a894e24b58f59d2541fc679058fbc5705ba13e4')
        self.assertEqual(result['r33_readback_hex'], '6464646464646464')
        self.assertIn('NOT evidence', result['warning'])
        self.assertFalse(result['eeprom_pending_after_flush'])

    def test_sdk_modules_have_no_hardware_access_path(self):
        sdk = Path(__file__).resolve().parents[1] / 'zac009_sdk'
        for path in sdk.glob('*.py'):
            text = path.read_text(encoding='utf-8')
            for forbidden in ('os.open(', 'os.read(', '/dev/hidraw', 'Hidraw(', 'serial.Serial',
                              'ttyS', 'open("/dev', "open('/dev"):
                with self.subTest(file=path.name, forbidden=forbidden):
                    self.assertNotIn(forbidden, text)


if __name__ == '__main__':
    unittest.main()
