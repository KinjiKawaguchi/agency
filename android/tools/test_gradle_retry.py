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

    LIMITED = ("* What went wrong:\nCould not resolve org.robolectric:robolectric:4.18.1.\n"
               "Could not GET 'https://repo.maven.apache.org/maven2/a/b.pom'. Received status code 429 from server: Too Many Requests\n* Try:\n")

    MIRROR = ['-PcentralMirror=google']

    def test_a_429_is_retried_at_once_on_the_mirror_of_central(self):
        # Central kept answering 429 for six minutes of waits on two pull requests in one day (agency#4493); the mirror does not limit a runner's address.
        with patch.object(gradle_retry, 'wait_for', side_effect=lambda address, fallback: fallback):
            status, attempts, summary, output, sleeps, calls = self.invoke(self.LIMITED)
        self.assertEqual((status, attempts), (0, 2))
        self.assertEqual(sleeps, [], 'the mirror is not the address that was throttled')
        self.assertEqual([call[2:] for call in calls], [[], self.MIRROR], 'no --refresh-dependencies: it would ask again for everything the cache holds')
        self.assertIn('answered 429', summary)
        self.assertIn('Recovered on retry.', summary)

    def test_a_mirror_that_fails_to_fetch_is_waited_for_three_times_and_then_the_check_fails(self):
        with patch.object(gradle_retry, 'wait_for', side_effect=lambda address, fallback: fallback):
            status, attempts, summary, _, sleeps, calls = self.invoke(self.LIMITED, second=23, fails=9)
        self.assertEqual((status, attempts), (7, 5))
        self.assertEqual([call.args for call in sleeps], [(60,), (120,), (180,)])
        self.assertEqual([call[2:] for call in calls], [[]] + [self.MIRROR] * 4)
        self.assertIn('Retry failed; failing the check.', summary)

    def test_a_mirror_that_recovers_after_a_wait_ends_the_retries(self):
        with patch.object(gradle_retry, 'wait_for', side_effect=lambda address, fallback: fallback):
            status, attempts, summary, _, sleeps, _ = self.invoke(self.LIMITED, fails=2)
        self.assertEqual((status, attempts), (0, 3))
        self.assertEqual([call.args for call in sleeps], [(60,)])
        self.assertIn('Recovered on retry.', summary)

    def test_a_retry_that_fails_for_another_reason_stops_the_waiting(self):
        with patch.object(gradle_retry, 'wait_for', side_effect=lambda address, fallback: fallback):
            status, attempts, _, _, sleeps, _ = self.invoke(self.LIMITED, fails=9, later='* What went wrong:\nThere were failing tests.\n* Try:\n')
        self.assertEqual((status, attempts), (7, 2))
        self.assertEqual(sleeps, [])

    def test_a_mirror_that_answers_at_once_after_a_failure_is_asked_again_at_once(self):
        with patch.object(gradle_retry, 'wait_for', return_value=0):
            status, attempts, _, _, sleeps, _ = self.invoke(self.LIMITED, fails=2)
        self.assertEqual((status, attempts, sleeps), (0, 3, []))

    def test_the_mirror_is_a_repository_whose_refusal_is_waited_for(self):
        address = 'https://maven-central.storage-download.googleapis.com/maven2/a/b.pom'
        failure = f"* What went wrong:\nCould not GET '{address}'. Received status code 429 from server\n* Try:\n"
        self.assertEqual(gradle_retry.throttled_address(failure), address)

    def test_the_build_asks_the_mirror_for_what_it_asks_central_for_when_told(self):
        settings = (Path(__file__).resolve().parents[1] / 'settings.gradle.kts').read_text()
        self.assertEqual(gradle_retry.CENTRAL_MIRROR, '-PcentralMirror=google')
        self.assertEqual(settings.count('providers.gradleProperty("centralMirror").orNull == "google"'), 2, 'the plugins and the libraries')
        self.assertEqual(settings.count('maven("https://maven-central.storage-download.googleapis.com/maven2/")'), 2)
        self.assertEqual(settings.count('mavenCentral {'), 2)

    def test_the_address_that_was_refused_is_read_from_the_failure_and_only_when_it_is_a_repository_of_the_build(self):
        self.assertEqual(gradle_retry.throttled_address(self.LIMITED), 'https://repo.maven.apache.org/maven2/a/b.pom')
        for address in ('http://repo.maven.apache.org/a.pom', 'https://internal.example/a.pom', 'file:///etc/passwd'):
            failure = f"* What went wrong:\nCould not GET '{address}'. Received status code 429 from server\n* Try:\n"
            self.assertIsNone(gradle_retry.throttled_address(failure), address)
        self.assertIsNone(gradle_retry.throttled_address('* What went wrong:\nCould not download a.jar. Received status code 429\n* Try:\n'))

    def test_the_wait_is_the_retry_after_of_that_address_and_at_most_three_minutes(self):
        def refused(headers):
            return gradle_retry.urllib.error.HTTPError('https://repo.maven.apache.org/a', 429, 'Too Many Requests', headers, None)
        address = 'https://repo.maven.apache.org/maven2/a/b.pom'
        for headers, expected in (({'Retry-After': '45'}, 45), ({'Retry-After': '9999'}, 180), ({'Retry-After': '0'}, 1), ({}, 90), ({'Retry-After': 'soon'}, 90)):
            with self.subTest(headers=headers), patch.object(gradle_retry.urllib.request, 'urlopen', side_effect=refused(headers)):
                self.assertEqual(gradle_retry.wait_for(address, 90), expected)
        with patch.object(gradle_retry.urllib.request, 'urlopen', side_effect=gradle_retry.urllib.error.HTTPError(address, 404, 'Not Found', {}, None)):
            self.assertEqual(gradle_retry.wait_for(address, 90), 0, 'it is not throttled any more')
        with patch.object(gradle_retry.urllib.request, 'urlopen', side_effect=OSError('no route')):
            self.assertEqual(gradle_retry.wait_for(address, 90), 90)
        self.assertEqual(gradle_retry.wait_for(None, 60), 60)
        with patch.object(gradle_retry.urllib.request, 'urlopen') as ask:
            ask.return_value.__enter__.return_value = object()
            self.assertEqual(gradle_retry.wait_for(address, 90), 0)

    def test_a_retry_after_date_is_the_seconds_until_it(self):
        with patch.object(gradle_retry.time, 'time', return_value=1_000_000.0):
            self.assertEqual(gradle_retry.seconds_of('Mon, 12 Jan 1970 13:47:10 GMT'), 30)
            self.assertEqual(gradle_retry.seconds_of('Mon, 12 Jan 1970 13:00:00 GMT'), 0)
        self.assertIsNone(gradle_retry.seconds_of(None))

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
