"""An edit of a pull request while its checks run repeats the result of those checks, and does not cancel them or fail before they end (#2222).

pr.yml runs an edit in a group of its own (test_workflow_concurrency.py), so the push's run goes on; `pr_result.py mirror` then waits until the earlier runs
of the commit have ended, since the `pr-result` of a run exists only when its areas have ended. This reproduces the sequence: a push, an edit of the body
while the run is in progress, and the edit's `pr-result` ending as the checks of the push did.
"""

from __future__ import annotations

import importlib.util
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import test_workflow_concurrency as concurrency

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'ci' / 'pr_result.py'


def result_module():
    spec = importlib.util.spec_from_file_location('pr_result', SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESULT = result_module()
PUSH, EDIT = 10, 20


class GitHub:
    """What the API answers for one commit as time passes: the run of the push is going until `ends_at` seconds, and its `pr-result` is there from then."""

    def __init__(self, ends_at: int, conclusion: str = 'success', run_ends_as: str | None = None) -> None:
        self.now = 0.0
        self.ends_at = ends_at
        self.conclusion = conclusion
        self.run_ends_as = run_ends_as or ('cancelled' if conclusion == 'cancelled' else 'completed')
        self.listed = 0
        self.slept = 0.0

    def clock(self) -> float:
        return self.now

    def sleep(self, seconds: float) -> None:
        self.now += seconds
        self.slept += seconds

    def runs(self) -> list[dict]:
        self.listed += 1
        done = self.now >= self.ends_at
        return [
            {'id': PUSH, 'status': 'completed' if done else 'in_progress', 'conclusion': self.run_ends_as if done else None},
            {'id': EDIT, 'status': 'in_progress', 'conclusion': None},
        ]

    def checks(self) -> list[dict]:
        if self.now < self.ends_at or self.conclusion == 'cancelled':
            return []
        return [{'id': 5, 'name': 'pr-result', 'status': 'completed', 'conclusion': self.conclusion, 'details_url': f'https://github.com/o/r/actions/runs/{PUSH}/job/5'}]

    def follow(self, **options) -> tuple[bool, str]:
        return RESULT.follow(self.runs, self.checks, str(EDIT), sleep=self.sleep, clock=self.clock, say=lambda line: None, **options)


class PushThenEditDuringTheRun(unittest.TestCase):
    def test_the_edit_ends_green_when_the_checks_of_the_push_pass(self) -> None:
        github = GitHub(ends_at=40 * 60)
        ok, line = github.follow()
        self.assertTrue(ok, line)
        self.assertGreaterEqual(github.now, 40 * 60, 'it answered before the run ended')

    def test_the_edit_ends_red_when_the_checks_of_the_push_fail(self) -> None:
        ok, line = GitHub(ends_at=40 * 60, conclusion='failure').follow()
        self.assertFalse(ok)
        self.assertIn('failure', line)

    def test_a_run_that_has_ended_is_not_waited_for(self) -> None:
        github = GitHub(ends_at=0)
        self.assertTrue(github.follow()[0])
        self.assertEqual(github.slept, 0)

    def test_a_run_that_ends_cancelled_leaves_no_result_and_the_edit_says_so(self) -> None:
        ok, line = GitHub(ends_at=60, conclusion='cancelled').follow()
        self.assertFalse(ok)
        self.assertIn('no earlier result', line)

    def test_a_run_that_does_not_end_is_a_failure_after_the_time_it_may_take(self) -> None:
        github = GitHub(ends_at=10 ** 9)
        ok, line = github.follow(wait_minutes=30)
        self.assertFalse(ok)
        self.assertIn('still going after 30 minutes', line)
        self.assertIn(str(PUSH), line)
        self.assertGreaterEqual(github.now, 30 * 60)
        self.assertLess(github.now, 30 * 60 + 2 * RESULT.POLL_SECONDS, 'it went on waiting after the limit')

    def test_the_results_are_read_only_after_the_runs_have_ended(self) -> None:
        github = GitHub(ends_at=5 * 60)
        asked = []
        original = github.checks
        github.checks = lambda: (asked.append(github.now), original())[1]
        github.follow()
        self.assertEqual(len(asked), 1)
        self.assertGreaterEqual(asked[0], 5 * 60)

    def test_it_waits_for_the_older_runs_only(self) -> None:
        runs = [{'id': 30, 'status': 'in_progress'}, {'id': EDIT, 'status': 'in_progress'}, {'id': 5, 'status': 'completed'}, {'id': 6, 'status': 'queued'}]
        self.assertEqual([run['id'] for run in RESULT.running_before(runs, str(EDIT))], [6])
        for status in ('queued', 'in_progress', 'waiting', 'pending', 'requested'):
            self.assertEqual(len(RESULT.running_before([{'id': 6, 'status': status}], str(EDIT))), 1, status)
        for status in ('completed', 'skipped', None):
            self.assertEqual(RESULT.running_before([{'id': 6, 'status': status}], str(EDIT)), [], status)

    def test_with_no_workflow_to_wait_for_it_reads_the_results_at_once(self) -> None:
        github = GitHub(ends_at=10 ** 9)
        ok, line = RESULT.follow(None, lambda: [{'id': 5, 'name': 'pr-result', 'status': 'completed', 'conclusion': 'success', 'details_url': f'/actions/runs/{PUSH}/job/5'}],
                                 str(EDIT), sleep=github.sleep, clock=github.clock)
        self.assertTrue(ok, line)
        self.assertEqual(github.slept, 0)

    def test_it_says_once_what_it_waits_for(self) -> None:
        github = GitHub(ends_at=10 * 60)
        said: list[str] = []
        RESULT.follow(github.runs, github.checks, str(EDIT), sleep=github.sleep, clock=github.clock, say=said.append)
        self.assertEqual(len(said), 1)
        self.assertIn(str(PUSH), said[0])

    def test_the_two_runs_of_the_sequence_both_go_on(self) -> None:
        arrivals = concurrency.WhatGitHubDoesWithAGroup().arrivals('pr.yml', concurrency.WhatGitHubDoesWithAGroup.SEQUENCE)
        self.assertEqual(concurrency.WhatGitHubDoesWithAGroup.runs_that_test_code(arrivals), ['push', 'edit'])


class TheCommand(unittest.TestCase):
    """`pr_result.py mirror` with a stand-in for gh: it asks for the runs of the workflow of the commit, then for its check runs."""

    def run_mirror(self, runs: str, checks: str, **env: str) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as folder:
            bin_dir = Path(folder)
            asked = bin_dir / 'asked'
            gh = bin_dir / 'gh'
            gh.write_text(
                '#!/bin/bash\n'
                f'echo "$*" >> "{asked}"\n'
                'case "$*" in\n'
                f"  *workflows/*) cat <<'JSON'\n{runs}\nJSON\n;;\n"
                f"  *check-runs*) cat <<'JSON'\n{checks}\nJSON\n;;\n"
                f"  *) cat <<'JSON'\n{self.A_RUN}\nJSON\n;;\n"
                'esac\n')
            gh.chmod(gh.stat().st_mode | stat.S_IXUSR)
            base = {'REPO': 'o/r', 'HEAD_SHA': 'abc123', 'RUN_ID': str(EDIT), 'PATH': f'{bin_dir}:{os.environ["PATH"]}'}
            done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env={**base, **env}, capture_output=True, text=True)
            return done.returncode, done.stdout, asked.read_text() if asked.exists() else ''

    A_RUN = '{"id":10,"event":"pull_request","path":".github/workflows/pr.yml","head_sha":"abc123"}'
    PASSED = '{"id":5,"name":"pr-result","status":"completed","conclusion":"success","details_url":"https://x/actions/runs/10/job/5"}'
    ENDED = '{"id":10,"status":"completed","conclusion":"success"}'

    def test_it_asks_for_the_runs_of_the_workflow_for_that_commit_and_then_follows_the_result(self) -> None:
        code, out, asked = self.run_mirror(self.ENDED, self.PASSED, WORKFLOW='pr.yml')
        self.assertEqual(code, 0, out)
        self.assertIn('repos/o/r/actions/workflows/pr.yml/runs?head_sha=abc123&event=pull_request', asked)

    def test_without_a_workflow_it_fails_before_anything_is_asked(self) -> None:
        code, out, asked = self.run_mirror(self.ENDED, self.PASSED)
        self.assertEqual((code, asked), (1, ''))

    def test_a_workflow_that_is_not_a_file_name_is_refused_before_anything_is_asked(self) -> None:
        for workflow in ('../x.yml', 'pr.yml?x=1', 'pr', 'Pr.yml', 'pr.yml\nx'):
            with self.subTest(workflow):
                code, out, asked = self.run_mirror(self.ENDED, self.PASSED, WORKFLOW=workflow)
                self.assertEqual((code, asked), (1, ''))
                self.assertIn('cannot be read', out)

    def test_a_wait_that_is_not_a_whole_number_of_minutes_is_refused(self) -> None:
        for wait in ('1; rm', '-5', '1.5', ' 3'):
            with self.subTest(wait):
                code, out, asked = self.run_mirror(self.ENDED, self.PASSED, WORKFLOW='pr.yml', WAIT_MINUTES=wait)
                self.assertEqual((code, asked), (1, ''))


if __name__ == '__main__':
    unittest.main()
