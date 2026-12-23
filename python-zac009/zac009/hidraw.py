"""Linux hidraw transport. Use through ReadOnlyClient for command policy."""
import math
import os
import re
import select
import stat
import sys
import threading
import time
from dataclasses import dataclass
from pathlib import Path

from .frame import REPORT_SIZE, ProtocolError

USB_DESCRIPTORS = bytes.fromhex(
    '12 01 00 02 00 00 00 40 83 04 50 57 00 02 01 02 03 01 '
    '09 02 29 00 01 01 00 c0 32 09 04 00 00 02 03 00 00 00 '
    '09 21 10 01 00 01 22 21 00 07 05 82 03 40 00 01 07 05 01 03 40 00 01')
REPORT_DESCRIPTOR = bytes.fromhex(
    '05 8c 09 01 a1 01 09 03 15 00 26 00 ff 75 08 95 40 81 02 '
    '09 04 15 00 26 00 ff 75 08 95 40 91 02 c0')


@dataclass(frozen=True)
class Device:
    node: Path
    hid_sysfs: Path
    usb_sysfs: Path
    serial: str | None
    devnum: int

    def provenance(self):
        return {'vid': '0483', 'pid': '5750', 'bcdDevice': '0200',
                'product': 'Audio_Equipment', 'serial': self.serial,
                'node_at_open': str(self.node), 'usb_sysfs_at_open': str(self.usb_sysfs),
                'usb_descriptors_hex': USB_DESCRIPTORS.hex(),
                'report_descriptor_hex': REPORT_DESCRIPTOR.hex()}


def _line(path):
    return path.read_bytes().decode('utf-8').removesuffix('\n')


def _optional_line(path):
    try:
        return _line(path)
    except FileNotFoundError:
        return None


def select_device(serial=None, *, sys_class=Path('/sys/class/hidraw'), dev_dir=Path('/dev')) -> Device:
    if serial is not None and (not isinstance(serial, str) or not serial or '\n' in serial or '\0' in serial):
        raise ValueError('serial must be one nonempty exact sysfs value')
    matches = []
    for entry in sorted(Path(sys_class).iterdir()):
        if not re.fullmatch(r'hidraw[0-9]+', entry.name):
            continue
        hid = (entry / 'device').resolve(strict=True)
        iface = hid.parent  # Linux USB HID topology: USB device / interface / HID device
        if _optional_line(iface / 'bInterfaceNumber') != '00':
            continue
        usb = iface.parent
        if (_optional_line(usb / 'idVendor'), _optional_line(usb / 'idProduct')) != ('0483', '5750'):
            continue
        if _line(usb / 'bcdDevice') != '0200' or _line(usb / 'product') != 'Audio_Equipment':
            continue
        unit_serial = _optional_line(usb / 'serial')
        if serial is not None and unit_serial != serial:
            continue
        if ((usb / 'descriptors').read_bytes() != USB_DESCRIPTORS or
                (hid / 'report_descriptor').read_bytes() != REPORT_DESCRIPTOR):
            continue
        major, minor = map(int, _line(entry / 'dev').split(':'))
        matches.append(Device(Path(dev_dir) / entry.name, hid, usb, unit_serial, os.makedev(major, minor)))
    if len(matches) != 1:
        raise OSError(f'expected one exact ZAC009 hidraw match; found {len(matches)}'
                      + ('; specify its exact USB serial' if len(matches) > 1 else ''))
    return matches[0]


def _remaining(deadline):
    seconds = deadline - time.monotonic()
    if seconds <= 0:
        raise TimeoutError('hidraw deadline expired')
    return seconds


class Hidraw:
    def __init__(self, *, serial=None):
        if not sys.platform.startswith('linux'):
            raise OSError('live hidraw transport requires Linux')
        import fcntl
        self.device = select_device(serial)
        fd = os.open(self.device.node, os.O_RDWR | os.O_NONBLOCK | os.O_CLOEXEC | os.O_NOFOLLOW)
        try:
            st = os.fstat(fd)
            if (not stat.S_ISCHR(st.st_mode) or st.st_rdev != self.device.devnum or
                    select_device(serial) != self.device):
                raise OSError('hidraw identity changed while opening')
            # Advisory only; close vendor tools and other readers before use.
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BaseException:
            os.close(fd)
            raise
        self._fd = fd
        self._write_fault = False

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def close(self):
        if self._fd is not None:
            fd, self._fd = self._fd, None
            os.close(fd)

    def _active(self):
        if self._fd is None or self._write_fault:
            raise OSError('hidraw closed or write faulted')
        return self._fd

    def read_report(self, deadline):
        fd = self._active()
        poll = select.poll()
        poll.register(fd, select.POLLIN)
        while True:
            events = poll.poll(math.ceil(1000 * _remaining(deadline)))
            _remaining(deadline)
            if not events:
                continue
            if events[0][1] & (select.POLLERR | select.POLLHUP | select.POLLNVAL):
                raise OSError('hidraw unavailable while reading')
            try:
                # A spare byte detects oversized reports instead of accepting truncation.
                report = os.read(fd, REPORT_SIZE + 1)
            except BlockingIOError:
                continue
            if len(report) != REPORT_SIZE:
                raise ProtocolError(f'hidraw read returned {len(report)} bytes, expected 64')
            return report

    def write_report(self, report, deadline):
        if not isinstance(report, bytes) or len(report) != REPORT_SIZE:
            raise ProtocolError('hidraw output must be exactly 64 wire bytes')
        fd = self._active()
        _remaining(deadline)
        poll = select.poll()
        poll.register(fd, select.POLLIN)
        if poll.poll(0):
            raise ProtocolError('hidraw input already pending or device unavailable before request')

        # The USB write syscall can block in the kernel despite O_NONBLOCK.
        # Bound caller wait; a timed-out in-kernel request may still complete.
        self._write_fault = True
        worker_fd = os.dup(fd)
        done = threading.Event()
        errors = []

        def send():
            try:
                _remaining(deadline)
                if os.write(worker_fd, b'\0' + report) != REPORT_SIZE + 1:
                    raise OSError('short hidraw write; no retry')
            except Exception as exc:
                errors.append(exc)
            finally:
                try:
                    os.close(worker_fd)
                finally:
                    done.set()

        try:
            threading.Thread(target=send, daemon=True).start()
        except BaseException:
            os.close(worker_fd)
            raise
        if not done.wait(_remaining(deadline)):
            raise TimeoutError('hidraw write outcome unknown after deadline; no retry')
        _remaining(deadline)
        if errors:
            raise errors[0]
        self._write_fault = False
