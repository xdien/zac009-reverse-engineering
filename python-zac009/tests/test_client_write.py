import unittest

from zac009 import APP_VERSION, Frame, ProtocolError, Client, encode_reports

VERSION_RSP = encode_reports(Frame(0x53, 1, 0, 9, 4, 0, b'\0\0', APP_VERSION))[0]
EXPECTED_WRITE_R33 = bytes.fromhex(
    '77 77 77 ee a1 01 00 04 00 21 00 00 08 00 64 00 00 00 00 00 00 00 e9 aa')


def ack_report(block=0, record=0x21, slot=0, group=4, address=1, echo=b'\0\0'):
    return encode_reports(Frame(0x51, address, slot, group, block, record, echo, b''))[0]


class Fake:
    def __init__(self, replies=()):
        self.replies = list(replies)
        self.sent = []

    def write_report(self, report, deadline):
        self.sent.append(report)

    def read_report(self, deadline):
        if not self.replies:
            raise TimeoutError('no synthetic reply')
        return self.replies.pop(0)


class ClientWrite(unittest.TestCase):
    def test_write_r33_frame_exact_and_ack(self):
        fake = Fake([VERSION_RSP, ack_report()])
        client = Client(fake)
        self.assertEqual(client.read_version(), APP_VERSION)
        response = client.write_r33(4, 0, bytes.fromhex('64 00 00 00 00 00 00 00'))
        self.assertEqual(fake.sent[1][:len(EXPECTED_WRITE_R33)], EXPECTED_WRITE_R33)
        self.assertEqual(fake.sent[1][len(EXPECTED_WRITE_R33):], bytes(64 - len(EXPECTED_WRITE_R33)))
        self.assertEqual(response['type'], 0x51)
        self.assertEqual(response['block'], 0)
        self.assertEqual(response['record'], 0x21)
        self.assertEqual(response['echo'], '0000')

    def test_write_r33_allowlist_blocks_experimental_value_without_send(self):
        fake = Fake([VERSION_RSP])
        client = Client(fake)
        client.read_version()
        with self.assertRaisesRegex(ValueError, 'not in allowed'):
            client.write_r33(4, 0, bytes.fromhex('32 64 64 64 64 64 64 64'))
        self.assertEqual(len(fake.sent), 1)  # only version was sent

    def test_write_record_requires_experimental_and_valid_target(self):
        fake = Fake([VERSION_RSP])
        client = Client(fake)
        client.read_version()
        payload = bytes.fromhex('0100580200000006')
        with self.assertRaisesRegex(ValueError, 'experimental=True'):
            client.write_record(4, 7, 31, payload)
        for args in ((3, 0, 31, payload), (4, 10, 31, payload), (4, 7, 0x25, payload),
                     (4, 7, 31, b'1234567'), (4, 7, -1, payload)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                client.write_record(*args, experimental=True)
        self.assertEqual(len(fake.sent), 1)

        fake.replies.append(ack_report(block=7, record=31))
        result = client.write_record(4, 7, 31, payload, experimental=True)
        expected = encode_reports(Frame(0xa1, 1, 0, 4, 7, 31, b'\0\0', payload))[0]
        self.assertEqual(fake.sent[1], expected)
        self.assertEqual(result['type'], 0x51)
        self.assertEqual(result['block'], 7)
        self.assertEqual(result['record'], 31)

    def test_write_ack_corruption_rejected_and_session_faulted(self):
        cases = {
            'bad_xor': lambda r: bytes(bytearray(r[:14]) + bytes([r[14] ^ 1]) + r[15:]),
            'bad_echo': lambda r: bytes(bytearray(r[:8]) + bytes([r[8] ^ 1]) + r[9:]),
            'bad_terminator': lambda r: bytes(bytearray(r[:15]) + b'\x00' + r[16:]),
            'bad_type_52': lambda r: bytes(bytearray(r[:4]) + b'\x52' + r[5:]),
            'bad_type_50': lambda r: bytes(bytearray(r[:4]) + b'\x50' + r[5:]),
            'bad_length': lambda r: bytes(bytearray(r[:12]) + b'\x01\x00' + r[14:]),
            'bad_padding': lambda r: bytes(bytearray(r[:16]) + b'\x01' + r[17:]),
        }
        for name, mutate in cases.items():
            with self.subTest(name=name):
                ack = mutate(ack_report())
                fake = Fake([VERSION_RSP, ack])
                client = Client(fake)
                client.read_version()
                with self.assertRaises(ProtocolError):
                    client.write_r33(4, 0, bytes.fromhex('64 00 00 00 00 00 00 00'))
                self.assertEqual(len(fake.sent), 2)  # version + one write, no retry
                with self.assertRaisesRegex(ProtocolError, 'faulted'):
                    client.write_r33(4, 0, bytes.fromhex('64 00 00 00 00 00 00 00'))
                self.assertEqual(len(fake.sent), 2)


if __name__ == '__main__':
    unittest.main()
