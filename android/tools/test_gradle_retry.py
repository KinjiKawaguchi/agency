"""Exercise the process boundary without downloading dependencies or running tests twice."""

from contextlib import redirect_stdout
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import gradle_retry


class RetryTests(unittest.TestCase):
    def invoke(self, first, second=0):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            script = root / "fake gradle.py"
            script.write_text(
                "import pathlib, sys\n"
                "p = pathlib.Path('attempts')\n"
                "n = int(p.read_text()) + 1 if p.exists() else 1\n"
                "p.write_text(str(n))\n"
                "assert sys.argv[1:] == ['argument with spaces', ':client:build'] + (['--refresh-dependencies'] if n > 1 else [])\n"
                f"print({first!r})\n"
                f"sys.exit(7 if n == 1 else {second})\n")
            summary = root / "summary"
            previous = Path.cwd()
            try:
                os.chdir(root)
                with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary)), \
                        patch.object(gradle_retry.time, "sleep") as sleep, \
                        redirect_stdout(io.StringIO()) as output:
                    status = gradle_retry.main([sys.executable, str(script),
                                                'argument with spaces', ':client:build'])
                return (status, int((root / 'attempts').read_text()),
                        summary.read_text() if summary.exists() else '',
                        output.getvalue(), sleep.call_args_list)
            finally:
                os.chdir(previous)

    def test_resolution_failures_recover_and_are_reported(self):
        for message in [
            "- Plugin Repositories (could not resolve plugin artifact 'org.example:p:1')",
            "Could not resolve all files for configuration ':classpath'.",
            "Could not download example.jar\nReceived status code 429 from server",
            "Could not find com.example:missing:1.",
            "Could not GET 'https://example.test/a.pom'. Read timed out",
        ]:
            with self.subTest(message=message):
                status, attempts, summary, output, sleeps = self.invoke(
                    '* What went wrong:\n' + message + '\n* Try:\n')
                self.assertEqual((status, attempts), (0, 2))
                self.assertIn('Recovered on retry.', summary)
                self.assertIn('retrying once', summary)
                self.assertIn(message, output)
                self.assertEqual([call.args for call in sleeps], [(10,)])

    def test_persistent_failure_stops_after_second_attempt(self):
        result = self.invoke('* What went wrong:\nCould not download example.jar', 23)
        self.assertEqual(result[:2], (23, 2))
        self.assertIn('Retry failed; failing the check.', result[2])
        self.assertNotIn('Recovered', result[2])

    def test_build_test_and_unrelated_network_failures_are_not_retried(self):
        for message in [
            '* What went wrong:\nThere were failing tests.',
            '* What went wrong:\nCompilation error. See log for more details',
            'Could not download example.jar\n* What went wrong:\nThere were failing tests.',
            '* What went wrong:\nCould not resolve all files\nThere were failing tests.',
            '* What went wrong:\nCould not resolve all files\nCompilation failed',
            '* What went wrong:\nOutOfMemoryError\nCould not download example.jar',
            'java.net.SocketTimeoutException: Read timed out',
            '* What went wrong:\nTask compile does not exist\n* Try:\nCould not download example.jar',
        ]:
            with self.subTest(message=message):
                result = self.invoke(message)
                self.assertEqual(result[:3], (7, 1, ''))
                self.assertEqual(result[4], [])

    def test_first_success_does_not_retry_even_with_fetch_text(self):
        with patch.object(gradle_retry, 'run', return_value=(0, '* What went wrong:\nCould not download x')) as run:
            self.assertEqual(gradle_retry.main(['gradlew']), 0)
            run.assert_called_once()


if __name__ == '__main__':
    unittest.main()
