import unittest
from pathlib import Path

from zac009 import Client, ReadOnlyClient
from zac009_sdk import (ExperimentalGateError, HidrawTransport, MockDsp, MockTransport,
                        SafetyLayer, SafetyViolation)

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()


class FakeClient:
    def __init__(self, *, globals_supported=True):
        self.address = 1
        self.writes = []
        self.globals_supported = globals_supported

    def read_version(self):
        return b'MLPH-EV1.03'

    def read_block(self, group, index):
        if group == 4:
            return BANK_MODE4[index * 296:(index + 1) * 296]
        return bytes(288)

    def read_global(self, index):
        if not self.globals_supported:
            raise AttributeError
        return bytes([index]) * 8

    def write_record(self, group, index, record, payload, *, experimental=False):
        if not experimental:
            raise ValueError('experimental=True required')
        self.writes.append((group, index, record, payload))
        return {'type': 0x51}


class TransportTests(unittest.TestCase):
    def test_transport_never_opens_device_and_validates_group(self):
        transport = HidrawTransport(FakeClient())
        self.assertEqual(transport.read_version(), b'MLPH-EV1.03')
        self.assertEqual(transport.read_block(4, 7), BANK_MODE4[7 * 296:8 * 296])
        self.assertEqual(len(transport.read_block(3, 0)), 288)
        with self.assertRaises(SafetyViolation):
            transport.read_block(5, 0)
        with self.assertRaises(SafetyViolation):
            transport.read_block(9, 0)
        self.assertEqual(transport.read_globals()['raw'][:8], bytes([2]) * 8)
        with self.assertRaises(SafetyViolation):
            transport.write_record(3, 0, 0, b'12345678')
        with self.assertRaises(SafetyViolation):
            transport.write_record(9, 0, 0, b'12345678')
        result = transport.write_record(4, 7, 33, b'\x64' * 8)
        self.assertEqual(result['type'], 0x51)
        with self.assertRaises(ValueError):
            HidrawTransport(None)

    def test_transport_requires_writable_client_for_write(self):
        read_only = ReadOnlyClient(MockTransport(MockDsp(bank04=BANK_MODE4)))
        transport = HidrawTransport(read_only)
        transport.read_version()
        self.assertTrue(transport.read_globals()['status'] == 'ok')
        with self.assertRaises(SafetyViolation):
            transport.write_record(4, 7, 33, b'\x64' * 8)

    def test_globals_unavailable_is_reported_not_invented(self):
        class NoGlobalsClient:
            address = 1

            def read_version(self):
                return b'MLPH-EV1.03'

            def read_block(self, group, index):
                return bytes(296 if group == 4 else 288)

        transport = HidrawTransport(NoGlobalsClient())
        self.assertEqual(transport.read_globals()['status'], 'unavailable')

    def test_safety_layer_over_hidraw_transport_wrapping_client(self):
        mock = MockTransport(MockDsp(bank04=BANK_MODE4))
        client = Client(mock)
        client.read_version()
        transport = HidrawTransport(client)
        layer = SafetyLayer(transport, experimental=True, risk_acknowledged=True)
        result = layer.write_record(block=7, record=31, payload=bytes.fromhex('01003a0200000006'))
        self.assertEqual(result['status'], 'verified')
        self.assertEqual(result['readback_record_hex'], '01003a0200000006')
        self.assertEqual(transport.address, 1)


if __name__ == '__main__':
    unittest.main()
