"""Corrupt real probe artifacts so the measurement checks must reject them."""

import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
import zipfile

from measure import MAX_ADDED_BYTES, check_elf, check_size, check_zip


class PackagingChecksTest(unittest.TestCase):
    def setUp(self):
        output = Path(os.environ["PROBE_OUTPUT_DIR"])
        self.apk = output / "apks/app-ffi-x86_64-release.apk"
        self.zipalign = Path(os.environ["ANDROID_HOME"]) / "build-tools/36.0.0/zipalign"
        with zipfile.ZipFile(self.apk) as archive:
            self.library = archive.read("lib/x86_64/libagency_client_protocol.so")
            self.jna = archive.read("lib/x86_64/libjnidispatch.so")

    def test_accepts_aligned_relro_with_trailing_writable_data(self):
        check_elf(self.jna)

    def test_rejects_relro_that_protects_a_writable_byte(self):
        changed = bytearray(self.jna)
        offset = struct.unpack_from("<Q", changed, 32)[0]
        entry_size, count = struct.unpack_from("<HH", changed, 54)
        for index in range(count):
            location = offset + index * entry_size
            if struct.unpack_from("<I", changed, location)[0] == 0x6474E552:
                length = struct.unpack_from("<Q", changed, location + 40)[0]
                struct.pack_into("<Q", changed, location + 40, length - 1)
        with self.assertRaisesRegex(ValueError, "RELRO protection"):
            check_elf(changed)

    def test_rejects_four_kilobyte_load_segments(self):
        changed = bytearray(self.library)
        offset = struct.unpack_from("<Q", changed, 32)[0]
        entry_size, count = struct.unpack_from("<HH", changed, 54)
        for index in range(count):
            location = offset + index * entry_size
            if struct.unpack_from("<I", changed, location)[0] == 1:
                struct.pack_into("<Q", changed, location + 48, 4096)
        check_elf(self.library)
        with self.assertRaisesRegex(ValueError, "LOAD alignment"):
            check_elf(changed)

    def test_rejects_unaligned_uncompressed_library_in_zip(self):
        with tempfile.TemporaryDirectory(dir=os.environ["PROBE_OUTPUT_DIR"]) as temporary:
            apk = Path(temporary) / "unaligned.apk"
            with zipfile.ZipFile(apk, "w") as archive:
                archive.writestr("lib/x86_64/libagency_client_protocol.so", self.library)
            with self.assertRaises(subprocess.CalledProcessError):
                check_zip(apk, self.zipalign)

    def test_rejects_excessive_added_size(self):
        self.assertEqual(check_size(20_000, 800_000), 780_000)
        with self.assertRaises(ValueError):
            check_size(20_000, 20_001 + MAX_ADDED_BYTES)


if __name__ == "__main__":
    unittest.main()
