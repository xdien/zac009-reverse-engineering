import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from zac009_sdk import ValidationError, preset as sp
from zac009_sdk.routing import patch_r33

ROOT = Path(__file__).resolve().parents[2]
BANK_MODE4 = (ROOT / 'preset-mode4/bank-04.bin').read_bytes()


class PresetTests(unittest.TestCase):
    def test_export_import_validation(self):
        self.assertEqual(sp.export_preset(BANK_MODE4), BANK_MODE4)
        self.assertEqual(sp.import_preset(BANK_MODE4), BANK_MODE4)
        for bad in (b'', BANK_MODE4[:-1], BANK_MODE4 + b'\0'):
            with self.subTest(size=len(bad)), self.assertRaises(ValidationError):
                sp.import_preset(bad)

    def test_file_export_import_no_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / 'bank-04.bin'
            sp.write_preset_file(target, BANK_MODE4)
            self.assertEqual(sp.read_preset_file(target), BANK_MODE4)
            with self.assertRaises(FileExistsError):
                sp.write_preset_file(target, BANK_MODE4)
            sp.write_preset_file(target, BANK_MODE4, overwrite=True)

    def test_backup_manifest_and_files(self):
        backup = sp.make_backup(BANK_MODE4, source='unit test')
        self.assertEqual(backup.size if hasattr(backup, 'size') else len(backup.raw), 2960)
        self.assertEqual(backup.sha256, hashlib.sha256(BANK_MODE4).hexdigest())
        self.assertEqual(len(backup.block_sha256), 10)
        manifest = backup.to_manifest()
        self.assertEqual(manifest['schema'], 'zac009-sdk-preset-backup-v1')
        self.assertEqual(manifest['metadata']['source'], 'unit test')
        self.assertNotIn('raw_base64', manifest)
        self.assertIn('raw_base64', backup.to_dict())

        with tempfile.TemporaryDirectory() as tmp:
            written = sp.write_backup(tmp, BANK_MODE4, name='bank-04')
            self.assertEqual(written.sha256, backup.sha256)
            self.assertEqual((Path(tmp) / 'bank-04.bin').read_bytes(), BANK_MODE4)
            meta = json.loads((Path(tmp) / 'bank-04.json').read_text())
            self.assertEqual(meta['sha256'], backup.sha256)
            self.assertEqual(meta['size'], 2960)
            with self.assertRaises(FileExistsError):
                sp.write_backup(tmp, BANK_MODE4, name='bank-04')
        with self.assertRaises(FileNotFoundError):
            sp.write_backup('/nonexistent-zac-dir', BANK_MODE4)

    def test_diff_block_record_byte(self):
        modified = bytearray(BANK_MODE4)
        old_record = bytes(modified[7 * 296 + 264:7 * 296 + 272])
        new_record = patch_r33(old_record, 0, 0x32)
        modified[7 * 296 + 264:7 * 296 + 272] = new_record
        modified = bytes(modified)
        # Also change one byte in another block/record to test grouping.
        modified = modified[:2 * 296 + 5] + bytes([modified[2 * 296 + 5] ^ 0x01]) + modified[2 * 296 + 6:]

        diffs = sp.diff_banks(BANK_MODE4, modified)
        self.assertEqual(len(diffs), 2)
        first = [d for d in diffs if d['block'] == 7][0]
        self.assertEqual(first['record'], 33)
        self.assertEqual(first['bank_offset'], 7 * 296 + 264)
        self.assertEqual(first['block_offset'], 264)
        self.assertEqual(first['record_offset'], 0)
        self.assertEqual(first['old_hex'], '64')
        self.assertEqual(first['new_hex'], '32')
        self.assertEqual(first['old_record_hex'], '6464646464646464')
        self.assertEqual(first['new_record_hex'], '3264646464646464')
        second = [d for d in diffs if d['block'] == 2][0]
        self.assertEqual((second['record'], second['record_offset']), (0, 5))

        blocks = sp.diff_blocks(BANK_MODE4, modified)
        self.assertEqual([b['block'] for b in blocks], [2, 7])
        records = sp.diff_records(BANK_MODE4, modified)
        self.assertEqual([(r['block'], r['record']) for r in records], [(2, 0), (7, 33)])
        self.assertEqual(sp.diff_banks(BANK_MODE4, BANK_MODE4), [])

    def test_rollback_restore_pure(self):
        modified = bytearray(BANK_MODE4)
        old = bytes(modified[7 * 296 + 264:7 * 296 + 272])
        modified[7 * 296 + 264:7 * 296 + 272] = patch_r33(old, 0, 0x32)
        modified = bytes(modified)
        plan = sp.plan_rollback(modified, BANK_MODE4)
        self.assertEqual(len(plan), 1)
        self.assertEqual(plan[0]['block'], 7)
        self.assertEqual(plan[0]['record'], 33)
        self.assertEqual(plan[0]['target_payload'], old)
        self.assertEqual(plan[0]['current_payload'][0], 0x32)
        restored = sp.restore_from_backup(modified, BANK_MODE4)
        self.assertEqual(restored, BANK_MODE4)
        self.assertEqual(sp.diff_banks(restored, BANK_MODE4), [])


if __name__ == '__main__':
    unittest.main()
