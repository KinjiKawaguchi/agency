"""The retry rule of sdkmanager_retry.py, against a fake sdkmanager that prints what a run prints and fails as it is told."""

from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sdkmanager_retry

ZIP = "Warning: An error occurred while preparing SDK package Android Emulator: Error reading Zip content from a SeekableByteChannel"


class RetryRule(unittest.TestCase):
    def invoke(self, outputs: list[str], statuses: list[int]) -> tuple[int, list[list[str]], list[int], str]:
        """Run main against a fake sdkmanager whose n-th run prints outputs[n] and exits statuses[n] (the last of each repeats)."""
        waits: list[int] = []
        with tempfile.TemporaryDirectory() as directory:
            home = Path(directory)
            binary = home / "cmdline-tools" / "latest" / "bin" / "sdkmanager"
            binary.parent.mkdir(parents=True)
            binary.write_text(
                "#!/usr/bin/env python3\n"
                "import json, pathlib, sys\n"
                f"state = pathlib.Path({str(home / 'calls')!r})\n"
                "calls = json.loads(state.read_text()) if state.exists() else []\n"
                "calls.append(sys.argv[1:])\n"
                "state.write_text(json.dumps(calls))\n"
                f"outputs, statuses = {outputs!r}, {statuses!r}\n"
                "n = len(calls) - 1\n"
                "print(outputs[min(n, len(outputs) - 1)])\n"
                "sys.exit(statuses[min(n, len(statuses) - 1)])\n")
            binary.chmod(0o755)
            buffer = io.StringIO()
            with patch.dict(os.environ, ANDROID_HOME=str(home)), redirect_stdout(buffer):
                status = sdkmanager_retry.main(["emulator", "system-images;android-35;google_apis;x86_64"], sleep=waits.append)
            calls = json.loads((home / "calls").read_text())
        return status, calls, waits, buffer.getvalue()

    def test_a_run_that_succeeds_is_run_once(self) -> None:
        status, calls, waits, _ = self.invoke(["done"], [0])
        self.assertEqual((status, len(calls), waits), (0, 1, []))

    def test_the_arguments_reach_sdkmanager(self) -> None:
        _, calls, _, _ = self.invoke(["done"], [0])
        self.assertEqual(calls, [["emulator", "system-images;android-35;google_apis;x86_64"]])

    def test_a_zip_that_cannot_be_read_is_run_again_and_the_second_run_ends_it(self) -> None:
        status, calls, waits, output = self.invoke([ZIP, "done"], [1, 0])
        self.assertEqual((status, len(calls), waits), (0, 2, [10]))
        self.assertIn("transient fault (Error reading Zip content)", output)

    def test_a_checksum_that_does_not_match_is_run_again(self) -> None:
        status, calls, _, _ = self.invoke(["Checksum failed for archive.zip", "done"], [1, 0])
        self.assertEqual((status, len(calls)), (0, 2))

    def test_a_cut_ndk_download_retries_within_the_three_run_limit(self) -> None:
        cut = "An error occurred while preparing SDK package NDK (Side by side) 28.2.13676358: Premature EOF."
        status, calls, waits, output = self.invoke([cut, cut, "done"], [1, 1, 0])
        self.assertEqual((status, len(calls), waits), (0, 3, [10, 30]))
        self.assertIn("transient fault (Premature EOF)", output)

    def test_another_ndk_preparation_error_stops_at_once(self) -> None:
        denied = "An error occurred while preparing SDK package NDK (Side by side) 28.2.13676358: Permission denied."
        status, calls, waits, _ = self.invoke([denied], [3])
        self.assertEqual((status, len(calls), waits), (3, 1, []))

    def test_each_listed_fault_counts(self) -> None:
        for text in ("Connection reset", "Read timed out", "Connect timed out", "Premature end of Content-Length delimited message body", "Unexpected end of ZLIB input stream",
                     "Remote host terminated the handshake", "javax.net.ssl.SSLException: x"):
            with self.subTest(text):
                self.assertEqual(len(self.invoke([text, "done"], [1, 0])[1]), 2)

    def test_three_runs_at_most_with_the_waits_between_them_and_the_last_exit_code(self) -> None:
        status, calls, waits, output = self.invoke([ZIP], [1])
        self.assertEqual((status, len(calls), waits), (1, 3, [10, 30]))
        self.assertIn("still failing after 3 runs", output)

    def test_the_third_run_may_succeed(self) -> None:
        status, calls, waits, _ = self.invoke([ZIP, ZIP, "done"], [1, 1, 0])
        self.assertEqual((status, len(calls), waits), (0, 3, [10, 30]))

    def test_any_other_failure_ends_at_once_with_its_exit_code(self) -> None:
        status, calls, waits, _ = self.invoke(["Failed to find package 'nothing'"], [4])
        self.assertEqual((status, len(calls), waits), (4, 1, []))

    def test_a_fault_in_the_output_of_a_run_that_succeeded_is_not_a_failure(self) -> None:
        status, calls, _, _ = self.invoke([ZIP], [0])
        self.assertEqual((status, len(calls)), (0, 1))

    def test_the_output_is_printed_as_it_comes(self) -> None:
        _, _, _, output = self.invoke(["Installing Android Emulator", ], [0])
        self.assertIn("Installing Android Emulator", output)


if __name__ == "__main__":
    unittest.main()
