"""Import-contract tests for the lazy ZAC009 facade (Core SDK v0.1).

Every scenario runs in a fresh Python subprocess so ``sys.modules`` starts
empty; nothing here touches hardware or opens a device.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
APP_VERSION = b'MLPH-EV1.03'


def run_python(code):
    env = dict(os.environ)
    env['PYTHONPATH'] = str(PROJECT)
    return subprocess.run([sys.executable, '-c', code], cwd=PROJECT, env=env,
                          capture_output=True, text=True, timeout=30)


class ImportContractTests(unittest.TestCase):
    def assert_python_ok(self, code):
        proc = run_python(code)
        self.assertEqual(proc.returncode, 0,
                         f'stdout={proc.stdout}\nstderr={proc.stderr}')
        return proc

    def test_plain_import_is_lazy_and_keeps_sdk_out_of_sys_modules(self):
        self.assert_python_ok("""
import sys
import zac009

assert 'zac009_sdk' not in sys.modules, 'plain import pulled in zac009_sdk'
assert [n for n in sys.modules if n.startswith('zac009_sdk')] == []
assert 'zac009.core' not in sys.modules, 'plain import pulled in zac009.core'
assert zac009.APP_VERSION == b'MLPH-EV1.03'
assert 'ZAC009' in dir(zac009)
print('lazy-import OK')
""")

    def test_lazy_getattr_loads_core_and_sdk_and_unknown_attr_raises(self):
        self.assert_python_ok("""
import sys
import zac009

assert 'zac009_sdk' not in sys.modules
ZAC009 = zac009.ZAC009
assert ZAC009.__name__ == 'ZAC009'
assert 'zac009_sdk' in sys.modules
assert 'zac009.core' in sys.modules
assert zac009.APP_VERSION == b'MLPH-EV1.03'
assert zac009.APP_VERSION is sys.modules['zac009'].APP_VERSION
assert 'ZAC009' in dir(zac009)
try:
    zac009.DOES_NOT_EXIST
except AttributeError as exc:
    assert 'DOES_NOT_EXIST' in str(exc)
else:
    raise AssertionError('unknown attribute did not raise AttributeError')
print('lazy-getattr OK')
""")

    def test_order_zac009_then_zac009_sdk(self):
        self.assert_python_ok("""
import sys
import zac009
assert 'zac009_sdk' not in sys.modules
import zac009_sdk
assert sys.modules['zac009_sdk'] is not None
from zac009 import ZAC009
assert ZAC009.__name__ == 'ZAC009'
assert zac009.APP_VERSION == b'MLPH-EV1.03'
import zac009_sdk.safety as safety
assert safety.APP_VERSION == b'MLPH-EV1.03'
print('order-zac009-then-sdk OK')
""")

    def test_order_zac009_sdk_first(self):
        self.assert_python_ok("""
import sys
import zac009_sdk
from zac009 import APP_VERSION, ZAC009
assert APP_VERSION == b'MLPH-EV1.03', APP_VERSION
assert ZAC009.__name__ == 'ZAC009'
assert 'zac009_sdk' in sys.modules
import zac009
assert zac009.APP_VERSION == b'MLPH-EV1.03'
print('order-sdk-first OK')
""")

    def test_order_mock_dsp_first(self):
        self.assert_python_ok("""
import zac009_sdk.mock_dsp
from zac009 import APP_VERSION, ZAC009
assert APP_VERSION == b'MLPH-EV1.03'
assert ZAC009.__name__ == 'ZAC009'
assert zac009_sdk.mock_dsp.MockDsp is not None
import zac009
assert zac009.APP_VERSION == b'MLPH-EV1.03'
print('order-mock-dsp-first OK')
""")

    def test_order_fresh_from_zac009_import(self):
        self.assert_python_ok("""
from zac009 import APP_VERSION, ZAC009
assert APP_VERSION == b'MLPH-EV1.03', APP_VERSION
assert ZAC009.__name__ == 'ZAC009'
import zac009
assert zac009.APP_VERSION == b'MLPH-EV1.03'
print('order-fresh-from-zac009 OK')
""")

    def test_order_fresh_from_zac009_core(self):
        self.assert_python_ok("""
from zac009.core import CORE_VERSION, ZAC009
import zac009
import zac009_sdk
assert CORE_VERSION == '0.1'
assert zac009.APP_VERSION == b'MLPH-EV1.03'
assert ZAC009.mock is not None
print('order-fresh-from-core OK')
""")

    def test_app_version_matches_legacy_client_and_sdk_safety_in_all_orders(self):
        self.assert_python_ok("""
import zac009
from zac009 import APP_VERSION
from zac009.client import APP_VERSION as CLIENT_APP_VERSION
import zac009_sdk.safety as safety
assert APP_VERSION == CLIENT_APP_VERSION == safety.APP_VERSION == b'MLPH-EV1.03'
assert zac009.APP_VERSION == b'MLPH-EV1.03'
print('app-version OK')
""")


if __name__ == '__main__':
    unittest.main()
