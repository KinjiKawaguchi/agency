"""Exercise the process boundary without downloading dependencies or running tests twice."""

from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import gradle_retry


PLUGIN = ("Plugin [id: 'com.android.application', version: '8.13.2', apply: false] was not found in any of the following sources:\n"
          "- Plugin Repositories (could not resolve plugin artifact 'com.android.application:com.android.application.gradle.plugin:8.13.2')")


class RetryTests(unittest.TestCase):
    def invoke(self, first, second=0, fails=1, later=None):
        """Run main against a fake Gradle that prints `first` and fails `fails` times (printing `later` after the first), then exits `second`."""
        later = first if later is None else later
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            script = root / "fake gradle.py"
            script.write_text(
                "import json, pathlib, sys\n"
                "p = pathlib.Path('attempts')\n"
                "calls = json.loads(p.read_text()) if p.exists() else []\n"
                "calls.append(sys.argv[1:])\n"
                "p.write_text(json.dumps(calls))\n"
                "n = len(calls)\n"
                f"print({first!r} if n == 1 else {later!r})\n"
                f"sys.exit(7 if n <= {fails} else {second})\n")
            summary = root / "summary"
            previous = Path.cwd()
            try:
                os.chdir(root)
                with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary)), \
                        patch.object(gradle_retry.time, "sleep") as sleep, \
                        redirect_stdout(io.StringIO()) as output:
                    status = gradle_retry.main([sys.executable, str(script),
                                                'argument with spaces', ':client:build'])
                calls = json.loads((root / 'attempts').read_text())
                self.assertTrue(all(call[:2] == ['argument with spaces', ':client:build'] for call in calls))
                return (status, len(calls),
                        summary.read_text() if summary.exists() else '',
                        output.getvalue(), sleep.call_args_list, calls)
            finally:
                os.chdir(previous)

    def test_resolution_failures_recover_and_are_reported(self):
        for message in [
            "Could not resolve all files for configuration ':classpath'.",
            "Could not download example.jar\nReceived status code 429 from server",
            "Could not find com.example:missing:1.",
            "Could not GET 'https://example.test/a.pom'. Read timed out",
        ]:
            with self.subTest(message=message):
                status, attempts, summary, output, sleeps, calls = self.invoke(
                    '* What went wrong:\n' + message + '\n* Try:\n')
                self.assertEqual((status, attempts), (0, 2))
                self.assertIn('Recovered on retry.', summary)
                self.assertIn('retrying once', summary)
                self.assertIn(message, output)
                self.assertEqual([call.args for call in sleeps], [(10,)])
                self.assertEqual(calls[1][2:], ['--refresh-dependencies'])

    def test_a_plugin_is_asked_again_as_it_was_after_a_longer_wait(self):
        status, attempts, summary, output, sleeps, calls = self.invoke('* What went wrong:\n' + PLUGIN + '\n* Try:\n')
        self.assertEqual((status, attempts), (0, 2))
        self.assertEqual([call.args for call in sleeps], [(30,)])
        self.assertEqual([call[2:] for call in calls], [[], []])
        self.assertIn('A plugin could not be fetched; trying again in 30 seconds.', summary)
        self.assertIn('Recovered on retry.', summary)
        self.assertIn('was not found in any of the following sources', output)

    def test_a_plugin_repository_down_for_minutes_is_waited_out(self):
        status, attempts, summary, _, sleeps, calls = self.invoke('* What went wrong:\n' + PLUGIN + '\n* Try:\n', fails=3)
        self.assertEqual((status, attempts), (0, 4))
        self.assertEqual([call.args for call in sleeps], [(30,), (60,), (120,)])
        self.assertTrue(all('--refresh-dependencies' not in call for call in calls))
        self.assertIn('Recovered on retry.', summary)

    def test_a_plugin_that_never_comes_fails_after_the_last_wait(self):
        status, attempts, summary, _, sleeps, _ = self.invoke('* What went wrong:\n' + PLUGIN + '\n* Try:\n', second=23, fails=9)
        self.assertEqual((status, attempts), (7, 4))
        self.assertEqual([call.args for call in sleeps], [(30,), (60,), (120,)])
        self.assertIn('Retry failed; failing the check.', summary)
        self.assertNotIn('Recovered', summary)

    def test_a_plugin_retry_that_fails_for_another_reason_stops_there(self):
        status, attempts, summary, _, sleeps, _ = self.invoke('* What went wrong:\n' + PLUGIN + '\n* Try:\n', fails=9,
                                                               later='* What went wrong:\nThere were failing tests.\n* Try:\n')
        self.assertEqual((status, attempts), (7, 2))
        self.assertEqual([call.args for call in sleeps], [(30,)])
        self.assertIn('Retry failed; failing the check.', summary)

    def test_a_plugin_retry_that_meets_another_fetch_failure_keeps_waiting(self):
        status, attempts, _, _, sleeps, calls = self.invoke('* What went wrong:\n' + PLUGIN + '\n* Try:\n', fails=2,
                                                             later='* What went wrong:\nCould not GET a.pom. Read timed out\n* Try:\n')
        self.assertEqual((status, attempts), (0, 3))
        self.assertEqual([call.args for call in sleeps], [(30,), (60,)])
        self.assertTrue(all('--refresh-dependencies' not in call for call in calls))

    def test_a_plugin_line_printed_by_a_test_is_no_plugin_failure(self):
        status, attempts, _, _, sleeps, _ = self.invoke(PLUGIN + '\n* What went wrong:\nCould not download example.jar\n* Try:\n')
        self.assertEqual((status, attempts), (0, 2))
        self.assertEqual([call.args for call in sleeps], [(10,)])

    def test_persistent_failure_stops_after_second_attempt(self):
        result = self.invoke('* What went wrong:\nCould not download example.jar', 23, fails=1)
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
                result = self.invoke(message, fails=9)
                self.assertEqual(result[:3], (7, 1, ''))
                self.assertEqual(result[4], [])

    def test_first_success_does_not_retry_even_with_fetch_text(self):
        with patch.object(gradle_retry, 'run', return_value=(0, '* What went wrong:\nCould not download x')) as run:
            self.assertEqual(gradle_retry.main(['gradlew']), 0)
            run.assert_called_once()


if __name__ == '__main__':
    unittest.main()
