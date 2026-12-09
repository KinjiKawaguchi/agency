"""An edit of a pull request's title or body waits for the run of the same commit instead of taking its place (agency#2222, pr.yml, pr_result.py mirror).

The edit run has a group of its own (test_edit_events.py, test_workflow_concurrency.py), so the push's run is never replaced while it waits. Its `pr-result` then
reads the result of that run, once it has ended: the sequence of the issue (a push, an edit of the body while the run is in progress) ends with the code checks'
result and with no rerun by hand.
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import os
import subprocess
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('pr_result', ROOT / 'scripts' / 'ci' / 'pr_result.py')
RESULT = importlib.util.module_from_spec(spec)
spec.loader.exec_module(RESULT)

PUSH_RUN, EDIT_RUN = 100, 200
# How many times the wait asks for a whole wait: every WAIT_EVERY seconds until SLOW_AFTER, then every SLOW_EVERY seconds, to the limit.
ASKS = RESULT.SLOW_AFTER // RESULT.WAIT_EVERY + (RESULT.WAIT_SECONDS - RESULT.SLOW_AFTER) // RESULT.SLOW_EVERY


def run(identifier: int, status: str, name: str = 'pr') -> dict:
    return {'id': identifier, 'name': name, 'status': status}


def check_run(identifier: int, run_id: int, conclusion: str | None = 'success') -> dict:
    return {'id': identifier, 'name': 'pr-result', 'status': 'completed' if conclusion else 'in_progress', 'conclusion': conclusion,
            'details_url': f'https://github.com/o/r/actions/runs/{run_id}/job/{identifier}'}


class TheRunsThatAreStillGoing(unittest.TestCase):
    def test_another_run_of_the_workflow_that_has_not_ended_is_one_to_wait_for(self) -> None:
        for status in ('queued', 'in_progress', 'waiting', 'pending', 'requested'):
            with self.subTest(status):
                self.assertEqual(RESULT.unfinished_runs([run(PUSH_RUN, status)], str(EDIT_RUN), 'pr'), [run(PUSH_RUN, status)])

    def test_a_run_that_ended_this_run_itself_and_another_workflow_are_not(self) -> None:
        runs = [run(PUSH_RUN, 'completed'), run(EDIT_RUN, 'in_progress'), run(300, 'in_progress', name='pr-changes'), run(301, 'in_progress', name='pr-advisory')]
        self.assertEqual(RESULT.unfinished_runs(runs, str(EDIT_RUN), 'pr'), [])

    def test_a_run_is_told_from_another_by_the_whole_number(self) -> None:
        self.assertEqual(RESULT.unfinished_runs([run(20, 'queued')], '200', 'pr'), [run(20, 'queued')])
        self.assertEqual(RESULT.unfinished_runs([run(2001, 'queued')], '200', 'pr'), [], 'a later run, though its number starts with this one')

    def test_only_a_run_before_this_one_is_waited_for_so_that_two_edits_do_not_wait_for_each_other(self) -> None:
        runs = [run(PUSH_RUN, 'in_progress'), run(150, 'in_progress'), run(250, 'queued')]
        self.assertEqual(RESULT.unfinished_runs(runs, str(EDIT_RUN), 'pr'), [run(PUSH_RUN, 'in_progress'), run(150, 'in_progress')])
        self.assertEqual(RESULT.unfinished_runs(runs, '150', 'pr'), [run(PUSH_RUN, 'in_progress')])

    def test_the_report_of_pr_changes_follows_the_runs_of_its_own_workflow(self) -> None:
        runs = [run(PUSH_RUN, 'in_progress', name='pr-changes'), run(110, 'in_progress', name='pr'), run(120, 'queued', name='criteria')]
        self.assertEqual(RESULT.unfinished_runs(runs, str(EDIT_RUN), 'pr-changes'), [run(PUSH_RUN, 'in_progress', name='pr-changes')])


class TheWait(unittest.TestCase):
    def wait(self, answers: list[list[dict]], **limits: int) -> tuple[list[dict], list[float]]:
        slept: list[float] = []
        reads = iter(answers)
        left = RESULT.wait_for_earlier_runs(lambda: next(reads, answers[-1]), str(EDIT_RUN), 'pr', slept.append, **limits)
        return left, slept

    def test_it_asks_again_until_the_run_has_ended(self) -> None:
        left, slept = self.wait([[run(PUSH_RUN, 'queued')], [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'completed')]])
        self.assertEqual((left, slept), ([], [RESULT.WAIT_EVERY, RESULT.WAIT_EVERY]))

    def test_it_does_not_wait_for_a_run_that_has_ended(self) -> None:
        self.assertEqual(self.wait([[run(PUSH_RUN, 'completed')]]), ([], []))
        self.assertEqual(self.wait([[]]), ([], []))

    def test_it_gives_up_at_its_limit_and_names_what_is_still_going(self) -> None:
        left, slept = self.wait([[run(PUSH_RUN, 'in_progress')]], limit=60, every=15)
        self.assertEqual(left, [run(PUSH_RUN, 'in_progress')])
        self.assertEqual(slept, [15, 15, 15, 15])

    def test_it_asks_once_more_after_the_last_wait_so_that_a_run_that_ended_meanwhile_counts(self) -> None:
        reads = [[run(PUSH_RUN, 'in_progress')]] * 4 + [[run(PUSH_RUN, 'completed')]]
        left, slept = self.wait(reads, limit=60, every=15)
        self.assertEqual((left, len(slept)), ([], 4))


class TheWaitOfALongRun(unittest.TestCase):
    """A run of an Apple change lasts well over the quarter of an hour the wait once had (agency#2222): the edit follows it however long it takes, to the cap of its job."""

    @staticmethod
    def clock_with_a_run_that_ends_at(ends_at: float) -> tuple[list[float], object, object]:
        """A clock that only the waits move, and the runs of the commit as they are at its time: going until `ends_at`, ended after."""
        now = [0.0]
        asked: list[float] = []

        def read() -> list[dict]:
            asked.append(now[0])
            return [run(PUSH_RUN, 'in_progress' if now[0] < ends_at else 'completed')]

        return asked, read, lambda seconds: now.__setitem__(0, now[0] + seconds)

    def test_the_wait_and_its_pace_are_the_decided_ones(self) -> None:
        """Three hours (an Apple change's run takes up to an hour and more), 15 s for the first 5 minutes, a minute after, and three failed reads in a row."""
        self.assertEqual((RESULT.WAIT_SECONDS, RESULT.WAIT_EVERY, RESULT.SLOW_AFTER, RESULT.SLOW_EVERY, RESULT.MAX_FAILED_READS), (10_800, 15, 300, 60, 3))

    def test_the_wait_is_longer_than_the_longest_job_a_run_holds_and_the_jobs_that_wait_allow_it_with_a_margin(self) -> None:
        self.assertGreaterEqual(RESULT.WAIT_SECONDS, 3 * 60 * 60)
        for name, job in (('pr.yml', 'pr-result'), ('pr-changes.yml', 'pr-changes')):
            with self.subTest(workflow=name):
                timeout = yaml.safe_load((ROOT / '.github' / 'workflows' / name).read_text())['jobs'][job]['timeout-minutes']
                self.assertGreaterEqual(timeout * 60, RESULT.WAIT_SECONDS + 15 * 60, 'the job must outlast the wait, or the runner cuts it before it can say what it saw')

    def test_a_run_that_lasts_an_hour_and_a_half_is_waited_for_and_ends_the_wait(self) -> None:
        asked, read, sleep = self.clock_with_a_run_that_ends_at(90 * 60)
        left = RESULT.wait_for_earlier_runs(read, str(EDIT_RUN), 'pr', sleep)
        self.assertEqual(left, [])
        self.assertGreaterEqual(asked[-1], 90 * 60)
        self.assertLess(asked[-1], 90 * 60 + RESULT.SLOW_EVERY, 'it asks again soon after the run ended, not at the limit')

    def test_a_run_that_ends_at_the_very_limit_still_counts(self) -> None:
        asked, read, sleep = self.clock_with_a_run_that_ends_at(RESULT.WAIT_SECONDS)
        self.assertEqual(RESULT.wait_for_earlier_runs(read, str(EDIT_RUN), 'pr', sleep), [])
        self.assertEqual(asked[-1], RESULT.WAIT_SECONDS)

    def test_a_run_that_outlasts_the_limit_is_still_going_and_is_named(self) -> None:
        asked, read, sleep = self.clock_with_a_run_that_ends_at(RESULT.WAIT_SECONDS + 1)
        self.assertEqual(RESULT.wait_for_earlier_runs(read, str(EDIT_RUN), 'pr', sleep), [run(PUSH_RUN, 'in_progress')])
        self.assertLessEqual(asked[-1], RESULT.WAIT_SECONDS)

    def test_it_asks_often_while_an_ordinary_run_may_end_and_then_once_a_minute_never_in_a_tight_loop(self) -> None:
        asked, read, sleep = self.clock_with_a_run_that_ends_at(10**9)
        RESULT.wait_for_earlier_runs(read, str(EDIT_RUN), 'pr', sleep)
        gaps = [later - earlier for earlier, later in zip(asked, asked[1:])]
        self.assertEqual(len(asked), ASKS + 1)
        self.assertEqual(gaps, [RESULT.WAIT_EVERY] * (RESULT.SLOW_AFTER // RESULT.WAIT_EVERY) + [RESULT.SLOW_EVERY] * ((RESULT.WAIT_SECONDS - RESULT.SLOW_AFTER) // RESULT.SLOW_EVERY))
        self.assertLessEqual(len(asked), 250, 'a wait of three hours is a couple of hundred reads of the runs of one commit')

    @staticmethod
    def reads(*answers: object) -> object:
        queue = list(answers)

        def read() -> list[dict]:
            answer = queue.pop(0) if len(queue) > 1 else queue[0]
            if isinstance(answer, Exception):
                raise answer
            return answer  # type: ignore[return-value]

        return read

    def test_a_read_that_fails_in_the_middle_of_the_wait_is_asked_again_and_does_not_end_it(self) -> None:
        going, ended = [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'completed')]
        for failure in (subprocess.CalledProcessError(1, 'gh'), ValueError('not json')):
            with self.subTest(failure=type(failure).__name__):
                slept: list[float] = []
                self.assertEqual(RESULT.wait_for_earlier_runs(self.reads(going, failure, going, failure, ended), str(EDIT_RUN), 'pr', slept.append), [])
                self.assertEqual(slept, [RESULT.WAIT_EVERY] * 4)

    def test_the_failures_in_a_row_that_are_let_through_are_one_fewer_than_the_most_and_a_read_that_succeeds_counts_them_again(self) -> None:
        going, ended, failure = [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'completed')], ValueError('not json')
        slept: list[float] = []
        reads = self.reads(going, failure, failure, going, failure, failure, ended)
        self.assertEqual(RESULT.wait_for_earlier_runs(reads, str(EDIT_RUN), 'pr', slept.append), [])
        self.assertEqual(len(slept), 6)

    def test_the_first_read_that_fails_is_an_error_at_once_since_nothing_is_known_of_the_runs(self) -> None:
        slept: list[float] = []
        with self.assertRaises(subprocess.CalledProcessError):
            RESULT.wait_for_earlier_runs(self.reads(subprocess.CalledProcessError(1, 'gh')), str(EDIT_RUN), 'pr', slept.append)
        self.assertEqual(slept, [])

    def test_reads_that_keep_failing_are_an_error_after_a_few_in_a_row_and_not_a_wait_to_the_limit(self) -> None:
        slept: list[float] = []
        reads = self.reads([run(PUSH_RUN, 'in_progress')], ValueError('not json'))
        with self.assertRaises(ValueError):
            RESULT.wait_for_earlier_runs(reads, str(EDIT_RUN), 'pr', slept.append)
        self.assertEqual(len(slept), RESULT.MAX_FAILED_READS)

    def test_a_read_that_fails_at_the_limit_is_an_error_whatever_came_before(self) -> None:
        reads = self.reads([run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'in_progress')], ValueError('x'))
        with self.assertRaises(ValueError):
            RESULT.wait_for_earlier_runs(reads, str(EDIT_RUN), 'pr', lambda seconds: None, limit=60, every=15)

    def test_a_run_that_has_ended_when_the_wait_began_is_not_waited_for(self) -> None:
        asked, read, sleep = self.clock_with_a_run_that_ends_at(0)
        self.assertEqual(RESULT.wait_for_earlier_runs(read, str(EDIT_RUN), 'pr', sleep), [])
        self.assertEqual(asked, [0.0])


class TheSequenceOfTheIssue(unittest.TestCase):
    """A push, then an edit of the body while the push's run is going; the edit's pr-result ends with what the code checks came to."""

    def mirror(self, runs_seen: list[list[dict]], check_runs: list[dict], areas: str = 'success') -> tuple[int, str, int]:
        reads = iter(runs_seen)
        slept: list[float] = []
        environment = {'REPO': 'o/r', 'HEAD_SHA': 'abc', 'RUN_ID': str(EDIT_RUN), 'GITHUB_WORKFLOW': 'pr'}
        out = io.StringIO()
        with mock.patch.dict(os.environ, environment), mock.patch.object(RESULT.time, 'sleep', slept.append), \
                mock.patch.object(RESULT, 'read_runs', lambda repo, sha: next(reads, runs_seen[-1])), \
                mock.patch.object(RESULT, 'read_check_runs', lambda repo, sha, name='pr-result': check_runs), \
                mock.patch.object(RESULT, 'read_steps', lambda repo, check: [{'name': RESULT.VERDICT_STEP, 'conclusion': areas}]), \
                contextlib.redirect_stdout(out):
            code = RESULT.main(['pr_result.py', 'mirror'])
        return code, out.getvalue(), len(slept)

    def test_the_edit_waits_for_the_pushs_run_and_follows_it_when_the_checks_passed(self) -> None:
        code, said, waits = self.mirror([[run(PUSH_RUN, 'queued')], [run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'completed')]], [check_run(7, PUSH_RUN)])
        self.assertEqual((code, waits), (0, 2), said)

    def test_the_edit_follows_a_failure_of_the_pushs_run_too(self) -> None:
        code, said, _ = self.mirror([[run(PUSH_RUN, 'in_progress')], [run(PUSH_RUN, 'completed')]], [check_run(7, PUSH_RUN, 'failure')], areas='failure')
        self.assertEqual(code, 1, said)

    def test_the_edit_follows_a_run_that_lasts_an_hour_and_a_half_with_no_rerun_by_hand(self) -> None:
        asks_in_90_minutes = RESULT.SLOW_AFTER // RESULT.WAIT_EVERY + (90 * 60 - RESULT.SLOW_AFTER) // RESULT.SLOW_EVERY
        going = [[run(PUSH_RUN, 'in_progress')]] * asks_in_90_minutes
        code, said, waits = self.mirror(going + [[run(PUSH_RUN, 'completed')]], [check_run(7, PUSH_RUN)])
        self.assertEqual((code, waits), (0, asks_in_90_minutes), said)
        code, said, _ = self.mirror(going + [[run(PUSH_RUN, 'completed')]], [check_run(7, PUSH_RUN, 'failure')], areas='failure')
        self.assertEqual(code, 1, said)
        self.assertIn('not a pass', said)

    def test_a_run_that_does_not_end_in_time_is_no_result_and_the_edit_fails_saying_so(self) -> None:
        code, said, waits = self.mirror([[run(PUSH_RUN, 'in_progress')]], [])
        self.assertEqual(code, 1)
        self.assertEqual(waits, ASKS)
        self.assertIn(f'has not ended in {RESULT.WAIT_SECONDS // 60} minutes', said)
        self.assertIn(str(PUSH_RUN), said)

    def test_a_cancelled_edit_run_is_not_the_result_to_follow_the_push_runs_is(self) -> None:
        older_edit = check_run(9, 150, 'cancelled')
        code, said, _ = self.mirror([[run(PUSH_RUN, 'completed')]], [check_run(7, PUSH_RUN), older_edit])
        self.assertEqual(code, 0, said)

    def test_with_only_cancelled_results_there_is_nothing_to_follow(self) -> None:
        code, said, _ = self.mirror([[run(PUSH_RUN, 'completed')]], [check_run(9, 150, 'cancelled')])
        self.assertEqual(code, 1)
        self.assertIn('no earlier result', said)

    def mirror_of_pr_changes(self, runs_seen: list[list[dict]], conclusion: str = 'success') -> tuple[int, str, int]:
        reads = iter(runs_seen)
        slept: list[float] = []
        environment = {'REPO': 'o/r', 'HEAD_SHA': 'abc', 'RUN_ID': str(EDIT_RUN), 'CHECK': 'pr-changes', 'GITHUB_WORKFLOW': 'pr-changes'}
        out = io.StringIO()
        with mock.patch.dict(os.environ, environment), mock.patch.object(RESULT.time, 'sleep', slept.append), \
                mock.patch.object(RESULT, 'read_runs', lambda repo, sha: next(reads, runs_seen[-1])), \
                mock.patch.object(RESULT, 'read_check_runs', lambda repo, sha, name='pr-result': [{**check_run(7, PUSH_RUN, conclusion), 'name': 'pr-changes'}]), \
                contextlib.redirect_stdout(out):
            code = RESULT.main(['pr_result.py', 'mirror'])
        return code, out.getvalue(), len(slept)

    def test_pr_changes_waits_for_the_pushs_run_of_its_own_workflow_and_follows_its_result(self) -> None:
        code, said, waits = self.mirror_of_pr_changes([[run(PUSH_RUN, 'queued', 'pr-changes')], [run(PUSH_RUN, 'in_progress', 'pr-changes')], [run(PUSH_RUN, 'completed', 'pr-changes')]])
        self.assertEqual((code, waits), (0, 2), said)
        code, said, _ = self.mirror_of_pr_changes([[run(PUSH_RUN, 'in_progress', 'pr-changes')], [run(PUSH_RUN, 'completed', 'pr-changes')]], conclusion='failure')
        self.assertEqual(code, 1, said)

    def test_pr_changes_does_not_wait_for_the_runs_of_pr_and_says_its_own_name_when_it_gives_up(self) -> None:
        code, _, waits = self.mirror_of_pr_changes([[run(PUSH_RUN, 'in_progress', 'pr')]])
        self.assertEqual((code, waits), (0, 0))
        code, said, waits = self.mirror_of_pr_changes([[run(PUSH_RUN, 'in_progress', 'pr-changes')]])
        self.assertEqual((code, waits), (1, ASKS))
        self.assertTrue(said.startswith('pr-changes: the earlier run of this commit has not ended'), said)


if __name__ == '__main__':
    unittest.main()
