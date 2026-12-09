"""scripts/ci/github_api.py asks a read again when GitHub answers it with a server error, and never asks a write again (agency#2400)."""

from __future__ import annotations

import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import github_api  # noqa: E402


def failure(status: int) -> subprocess.CalledProcessError:
    return subprocess.CalledProcessError(1, ['gh', 'api'], stderr=f'gh: Server Error (HTTP {status})')


class Runs:
    """Stands in for `Gh._run`: each call answers the next of `answers`, a text or the error to raise."""

    def __init__(self, *answers):
        self.answers = list(answers)
        self.commands: list[list[str]] = []

    def __call__(self, command):
        self.commands.append(command)
        answer = self.answers.pop(0)
        if isinstance(answer, Exception):
            raise answer
        return answer


def gh_with(runs: Runs):
    gh = github_api.Gh()
    patches = [mock.patch.object(github_api.Gh, '_run', staticmethod(runs)), mock.patch.object(github_api.time, 'sleep')]
    return gh, patches


class ReadRetryTests(unittest.TestCase):
    def read_with(self, *answers):
        runs = Runs(*answers)
        gh, (run_patch, sleep_patch) = gh_with(runs)
        with run_patch, sleep_patch as sleep:
            try:
                result = gh.get('/repos/o/r/actions/runs/1/jobs')
            except subprocess.CalledProcessError as failed:
                result = failed
        return result, runs, [call.args[0] for call in sleep.call_args_list]

    def test_a_read_that_meets_a_server_error_is_asked_again_after_two_seconds_and_gives_the_answer(self):
        result, runs, pauses = self.read_with(failure(502), '{"jobs": []}')
        self.assertEqual(result, {'jobs': []})
        self.assertEqual(len(runs.commands), 2)
        self.assertEqual(pauses, [2])

    def test_each_server_error_status_is_asked_again(self):
        for status in (500, 502, 503, 504):
            result, runs, _ = self.read_with(failure(status), '{"ok": true}')
            self.assertEqual(result, {'ok': True}, status)

    def test_the_pause_doubles_and_the_third_failure_is_raised(self):
        result, runs, pauses = self.read_with(failure(502), failure(503), failure(504))
        self.assertIsInstance(result, subprocess.CalledProcessError)
        self.assertEqual(len(runs.commands), 3)
        self.assertEqual(pauses, [2, 4])

    def test_an_error_that_is_not_the_servers_is_raised_at_once(self):
        for status in (401, 403, 404, 422):
            result, runs, pauses = self.read_with(failure(status))
            self.assertIsInstance(result, subprocess.CalledProcessError, status)
            self.assertEqual(len(runs.commands), 1, status)
            self.assertEqual(pauses, [], status)

    def test_an_error_with_no_text_is_raised_at_once(self):
        result, runs, _ = self.read_with(subprocess.CalledProcessError(1, ['gh', 'api'], stderr=None))
        self.assertIsInstance(result, subprocess.CalledProcessError)
        self.assertEqual(len(runs.commands), 1)

    def test_a_list_and_a_log_are_reads_too(self):
        runs = Runs(failure(502), '{"id": 1}\n{"id": 2}\n', failure(502), 'log text')
        gh, (run_patch, sleep_patch) = gh_with(runs)
        with run_patch, sleep_patch:
            self.assertEqual(gh.pages('/repos/o/r/caches', 'actions_caches'), [{'id': 1}, {'id': 2}])
            self.assertEqual(gh.text('/repos/o/r/actions/jobs/1/logs'), 'log text')
        self.assertEqual(len(runs.commands), 4)

    def test_a_write_is_never_asked_again(self):
        runs = Runs(failure(502), '')
        gh, (run_patch, sleep_patch) = gh_with(runs)
        with run_patch, sleep_patch as sleep:
            with self.assertRaises(subprocess.CalledProcessError):
                gh.write('POST', '/repos/o/r/issues/1/comments', {'body': 'x'})
        self.assertEqual(len(runs.commands), 1)
        sleep.assert_not_called()


class TheBoundOnCalls(unittest.TestCase):
    def test_every_attempt_of_a_read_is_spent_and_the_one_past_the_bound_is_refused_unasked(self):
        runs = Runs(failure(502), failure(502), '{"id": 1}')
        calls = github_api.Calls(2)
        gh, (run_patch, sleep_patch) = gh_with(runs)
        gh.bound = calls
        with run_patch, sleep_patch:
            with self.assertRaises(github_api.CallsExhausted):
                gh.get('/repos/o/r/runs')
        self.assertEqual((calls.made, len(runs.commands)), (2, 2))

    def test_a_subclass_that_keeps_a_list_named_calls_still_works_with_and_without_a_bound(self):
        # test_pr_result.py's double keeps the paths it was asked in `calls`: the bound is not stored under that name.
        class Keeper(github_api.Gh):
            calls: list[str] = []

            def _run(self, command):
                self.calls.append(command[-1])
                return '{"id": 1}'

        for bound in (None, github_api.Calls(3)):
            with self.subTest(bound=bound):
                Keeper.calls = []
                self.assertEqual(Keeper(bound).get('/repos/o/r/runs'), {'id': 1})
                self.assertEqual(Keeper.calls, ['/repos/o/r/runs'])
        self.assertEqual(bound.made, 1)

    def test_a_read_without_a_bound_is_not_counted(self):
        runs = Runs('{"id": 1}')
        gh, (run_patch, sleep_patch) = gh_with(runs)
        with run_patch, sleep_patch:
            self.assertEqual(gh.get('/repos/o/r/runs'), {'id': 1})

    def test_a_write_is_not_spent_from_the_bound(self):
        runs = Runs('')
        calls = github_api.Calls(0)
        gh, (run_patch, sleep_patch) = gh_with(runs)
        gh.bound = calls
        with run_patch, sleep_patch:
            gh.write('POST', '/repos/o/r/issues/1/comments', {'body': 'x'})
        self.assertEqual(calls.made, 0)


if __name__ == '__main__':
    unittest.main()
