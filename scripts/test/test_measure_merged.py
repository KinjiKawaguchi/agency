"""scripts/ci/measure_merged.py: the checks of the last pull requests merged, push to pr-result, and their slowest steps (agency#1839)."""

from __future__ import annotations

import io
import json
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import measure_ci as mc  # noqa: E402
import measure_merged as mm  # noqa: E402

REPO = 'acme/app'
SHA = 'a' * 40
CHECKS = '.github/workflows/pr.yml'


class FakeGh:
    def __init__(self, answers: dict[str, object]) -> None:
        self.answers, self.asked = answers, []

    def get(self, path: str):
        self.asked.append(path)
        return self.answers[path]

    def pages(self, path: str, key: str | None = None) -> list:
        self.asked.append(path)
        return self.answers[path]


def pulls_page(page: int, per_page: int = 100) -> str:
    return f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page={per_page}&page={page}'


def pull(number: int, merged: str | None, updated: str, ref: str = 'feat/x', sha: str = SHA) -> dict:
    return {'number': number, 'merged_at': merged, 'updated_at': updated, 'head': {'ref': ref, 'sha': sha}}


def runs_path(sha: str = SHA) -> str:
    return f'/repos/{REPO}/actions/runs?head_sha={sha}&per_page=100'


def jobs_path(run_id: int, sha: str = SHA) -> str:
    return f'/repos/{REPO}/actions/runs/{run_id}/jobs?filter=all&per_page=100&head_sha={sha}'


def run(run_id: int, created: str, event: str = 'pull_request', path: str = CHECKS) -> dict:
    return {'id': run_id, 'created_at': created, 'event': event, 'path': path}


def job(name: str, started: str, completed: str, conclusion: str = 'success', attempt: int = 1, steps: list[dict] | None = None) -> dict:
    return {'name': name, 'started_at': started, 'completed_at': completed, 'conclusion': conclusion, 'run_attempt': attempt, 'steps': steps or []}


def step(name: str, started: str, completed: str, conclusion: str = 'success') -> dict:
    return {'name': name, 'started_at': started, 'completed_at': completed, 'conclusion': conclusion}


def checks_run(start: str = '10:00:30', end: str = '10:04:00', attempt: int = 1, result: str = 'success') -> list[dict]:
    """The jobs of one run of the checks: `changes`, one judged job with two steps, one advisory job, and `pr-result`."""
    day = '2026-12-06T'
    return [job('changes', f'{day}{start}Z', f'{day}10:01:00Z', attempt=attempt),
            job('area-rust / test (1)', f'{day}10:01:10Z', f'{day}10:03:40Z', attempt=attempt,
                steps=[step('Run the tests of part 1', f'{day}10:01:20Z', f'{day}10:03:20Z'),
                       step('Restore the cache', f'{day}10:01:10Z', f'{day}10:01:20Z'),
                       step('Upload a failure report', f'{day}10:03:20Z', f'{day}10:03:20Z', conclusion='skipped')]),
            job('area-mutation-rust / mutants', f'{day}10:01:10Z', f'{day}10:31:10Z', attempt=attempt,
                steps=[step('Run cargo-mutants', f'{day}10:01:10Z', f'{day}10:31:00Z')]),
            job('pr-result', f'{day}10:03:50Z', f'{day}{end}Z', conclusion=result, attempt=attempt)]


def mirror_run() -> list[dict]:
    """A run an edit of the body started: no check runs, and pr-result repeats the earlier one."""
    day = '2026-12-06T'
    return [job('changes', f'{day}11:00:00Z', f'{day}11:00:00Z', conclusion='skipped'),
            job('area-rust / test (1)', f'{day}11:00:00Z', f'{day}11:00:00Z', conclusion='skipped'),
            job('pr-result', f'{day}11:00:05Z', f'{day}11:00:15Z')]


class TheLastMerged(unittest.TestCase):
    def test_it_takes_the_newest_merges_and_leaves_the_rest(self) -> None:
        gh = FakeGh({pulls_page(1): [pull(1, '2026-12-06T09:00:00Z', '2026-12-06T12:00:00Z'), pull(2, None, '2026-12-06T11:00:00Z'),
                                     pull(3, '2026-12-06T10:00:00Z', '2026-12-06T10:30:00Z'), pull(4, '2026-12-06T08:00:00Z', '2026-12-06T08:00:00Z')]})
        self.assertEqual([one['number'] for one in mm.last_merged(gh, REPO, 'main', 2)], [3, 1])

    def test_the_branches_of_the_release_tool_and_the_train_are_left_out(self) -> None:
        gh = FakeGh({pulls_page(1): [pull(1, '2026-12-06T09:00:00Z', '2026-12-06T09:00:00Z', ref='train/1206-1'),
                                     pull(2, '2026-12-06T08:00:00Z', '2026-12-06T08:00:00Z', ref='release-please--branches--main'),
                                     pull(3, '2026-12-06T07:00:00Z', '2026-12-06T07:00:00Z', ref='renovate/x')]})
        self.assertEqual([one['number'] for one in mm.last_merged(gh, REPO, 'main', 5)], [3])

    def test_it_reads_on_while_a_later_page_could_hold_a_newer_merge(self) -> None:
        full = [pull(n, None, '2026-12-06T12:00:00Z') for n in range(100, 199)] + [pull(1, '2026-12-06T09:00:00Z', '2026-12-06T10:00:00Z')]
        second = [pull(2, '2026-12-06T09:30:00Z', '2026-12-06T09:40:00Z')]
        gh = FakeGh({pulls_page(1): full, pulls_page(2): second})
        self.assertEqual([one['number'] for one in mm.last_merged(gh, REPO, 'main', 1)], [2])

    def test_it_stops_once_a_page_ends_before_the_last_merge_it_needs(self) -> None:
        full = [pull(n, None, '2026-12-06T12:00:00Z') for n in range(100, 198)] + [
            pull(1, '2026-12-06T09:00:00Z', '2026-12-06T09:00:00Z'), pull(3, None, '2026-12-06T08:00:00Z')]
        gh = FakeGh({pulls_page(1): full})
        self.assertEqual([one['number'] for one in mm.last_merged(gh, REPO, 'main', 1)], [1])
        self.assertEqual(gh.asked, [pulls_page(1)])

    def test_a_full_page_without_enough_merges_is_not_the_end(self) -> None:
        full = [pull(n, None, '2026-12-06T12:00:00Z') for n in range(100, 199)] + [pull(1, '2026-12-06T09:00:00Z', '2026-12-06T01:00:00Z')]
        gh = FakeGh({pulls_page(1): full, pulls_page(2): [pull(2, '2026-12-05T09:00:00Z', '2026-12-05T09:00:00Z')]})
        self.assertEqual([one['number'] for one in mm.last_merged(gh, REPO, 'main', 2)], [1, 2])


def one_pull(runs: list[dict], jobs: dict[int, list[dict]]) -> FakeGh:
    return FakeGh({runs_path(): {'workflow_runs': runs}, **{jobs_path(run_id): every for run_id, every in jobs.items()}})


PULL = pull(7, '2026-12-06T12:00:00Z', '2026-12-06T12:00:00Z')


class APullRequest(unittest.TestCase):
    def test_the_wall_time_runs_from_the_push_to_pr_result(self) -> None:
        result = mm.measure_pull_request(one_pull([run(1, '2026-12-06T10:00:00Z')], {1: checks_run()}), REPO, PULL)
        self.assertEqual(result.wall_minutes, 4.0)

    def test_a_run_an_edit_started_does_not_end_the_wall_time(self) -> None:
        gh = one_pull([run(1, '2026-12-06T10:00:00Z'), run(2, '2026-12-06T11:00:00Z')], {1: checks_run(), 2: mirror_run()})
        self.assertEqual(mm.measure_pull_request(gh, REPO, PULL).wall_minutes, 4.0)

    def test_a_rerun_of_the_checks_ends_it_at_its_latest_attempt(self) -> None:
        jobs = checks_run(result='failure') + checks_run(start='10:20:00', end='10:30:00', attempt=2)
        self.assertEqual(mm.measure_pull_request(one_pull([run(1, '2026-12-06T10:00:00Z')], {1: jobs}), REPO, PULL).wall_minutes, 30.0)

    def test_the_push_is_the_first_pull_request_run_of_the_head_of_any_workflow(self) -> None:
        gh = one_pull([run(1, '2026-12-06T10:00:00Z'), run(2, '2026-12-06T09:58:00Z', path='.github/workflows/criteria.yml'),
                       run(3, '2026-12-06T09:00:00Z', event='push')], {1: checks_run(), 2: []})
        self.assertEqual(mm.measure_pull_request(gh, REPO, PULL).wall_minutes, 6.0)

    def test_runner_minutes_count_every_job_of_every_pull_request_run_and_attempt(self) -> None:
        other = [job('criteria', '2026-12-06T10:00:00Z', '2026-12-06T10:01:00Z')]
        jobs = checks_run(result='failure') + checks_run(attempt=2)
        gh = one_pull([run(1, '2026-12-06T10:00:00Z'), run(2, '2026-12-06T10:00:00Z', path='.github/workflows/criteria.yml')], {1: jobs, 2: other})
        # changes 0.5, test 2.5, mutants 30, pr-result 1/6 for each attempt, and the one minute of criteria.
        self.assertAlmostEqual(mm.measure_pull_request(gh, REPO, PULL).runner_minutes, 2 * (0.5 + 2.5 + 30 + 1 / 6) + 1)

    def test_the_steps_are_those_of_the_judged_jobs_in_the_latest_attempt_that_ran(self) -> None:
        jobs = checks_run(attempt=1, result='failure') + [dict(one, steps=[dict(s, completed_at=s['completed_at'].replace('10:03:20', '10:02:20'))
                                                                            for s in one['steps']]) for one in checks_run(attempt=2)]
        steps = mm.measure_pull_request(one_pull([run(1, '2026-12-06T10:00:00Z')], {1: jobs}), REPO, PULL).steps
        self.assertEqual(sorted(steps), [mm.Step('area-rust / test (1)', 'Restore the cache', 10.0), mm.Step('area-rust / test (1)', 'Run the tests of part 1', 60.0)])

    def test_a_later_run_of_the_checks_ends_it_in_whatever_order_the_runs_are_listed(self) -> None:
        # A change of base runs every check again on the same head.
        later = checks_run(start='10:10:30', end='10:14:00')
        for order in (1, -1):
            with self.subTest(order=order):
                gh = one_pull([run(1, '2026-12-06T10:00:00Z'), run(2, '2026-12-06T10:10:00Z')][::order], {1: checks_run(), 2: later})
                self.assertEqual(mm.measure_pull_request(gh, REPO, PULL).wall_minutes, 14.0)

    def test_only_a_run_of_pr_yml_ends_it(self) -> None:
        other = checks_run(start='10:30:30', end='10:40:00')
        gh = one_pull([run(1, '2026-12-06T10:00:00Z'), run(2, '2026-12-06T10:30:00Z', path='.github/workflows/other.yml')], {1: checks_run(), 2: other})
        self.assertEqual(mm.measure_pull_request(gh, REPO, PULL).wall_minutes, 4.0)

    def test_one_whose_checks_did_not_pass_is_left_out(self) -> None:
        result = mm.measure_pull_request(one_pull([run(1, '2026-12-06T10:00:00Z')], {1: checks_run(result='failure')}), REPO, PULL)
        self.assertEqual(result, mm.Skipped(7, 'pr-result did not pass in the last run of the checks'))

    def test_one_without_a_pull_request_run_is_left_out(self) -> None:
        result = mm.measure_pull_request(one_pull([run(3, '2026-12-06T09:00:00Z', event='push')], {}), REPO, PULL)
        self.assertEqual(result, mm.Skipped(7, 'no pull_request run for the head (expired, or never run)'))

    def test_one_whose_only_run_of_the_checks_was_started_by_an_edit_is_left_out(self) -> None:
        result = mm.measure_pull_request(one_pull([run(2, '2026-12-06T11:00:00Z')], {2: mirror_run()}), REPO, PULL)
        self.assertEqual(result, mm.Skipped(7, 'no run of the checks for the head'))

    def test_a_job_without_its_times_counts_for_nothing(self) -> None:
        jobs = checks_run() + [job('area-web / test', None, None, steps=[step('Run npm test', None, None)])]
        result = mm.measure_pull_request(one_pull([run(1, '2026-12-06T10:00:00Z')], {1: jobs}), REPO, PULL)
        self.assertNotIn('area-web / test', {one.job for one in result.steps})
        self.assertAlmostEqual(result.runner_minutes, 0.5 + 2.5 + 30 + 1 / 6)


def measured(number: int, *steps: tuple[str, str, float]) -> mm.Measured:
    return mm.Measured(number, 4.0, 10.0, tuple(mm.Step(*one) for one in steps))


class TheSlowestSteps(unittest.TestCase):
    def test_they_are_ordered_by_their_median_over_the_pull_requests_they_ran_in(self) -> None:
        rows = mm.slowest_steps([measured(1, ('a', 'build', 100), ('b', 'test', 90)), measured(2, ('a', 'build', 20), ('b', 'test', 80)),
                                 measured(3, ('b', 'test', 70))], 10)
        self.assertEqual(rows, [mm.StepRow('b', 'test', 3, 80, 90), mm.StepRow('a', 'build', 2, 60, 100)])

    def test_a_step_is_known_by_its_job_and_its_name(self) -> None:
        rows = mm.slowest_steps([measured(1, ('a', 'Run the tests', 10), ('b', 'Run the tests', 50))], 10)
        self.assertEqual([(row.job, row.median) for row in rows], [('b', 50), ('a', 10)])

    def test_only_as_many_as_asked_for_are_shown(self) -> None:
        rows = mm.slowest_steps([measured(1, *[('a', f'step {n}', n) for n in range(20)])], 3)
        self.assertEqual([row.name for row in rows], ['step 19', 'step 18', 'step 17'])


class TheCommand(unittest.TestCase):
    def answers(self) -> dict[str, object]:
        return {pulls_page(1): [PULL], runs_path(): {'workflow_runs': [run(1, '2026-12-06T10:00:00Z')]}, jobs_path(1): checks_run()}

    def test_the_report_gives_the_wall_time_against_the_target_and_each_step_as_a_share_of_it(self) -> None:
        out = io.StringIO()
        mm.main(['--repo', REPO, '--last', '1'], FakeGh(self.answers()), out)
        text = out.getvalue()
        self.assertIn('| wall time, push to `pr-result` (minutes) | 4.0 | 4.0 | 4 |', text)
        self.assertIn('| Run the tests of part 1 | `area-rust / test (1)` | 1 | 120 | 120 | 50% |', text)
        self.assertNotIn('cargo-mutants', text)
        self.assertIn('1 measured, 0 left out.', text)

    def test_json_carries_the_same_numbers(self) -> None:
        out = io.StringIO()
        mm.main(['--repo', REPO, '--last', '1', '--target-minutes', '2', '--json'], FakeGh(self.answers()), out)
        document = json.loads(out.getvalue())
        self.assertEqual(document['measured'], [{'number': 7, 'wallMinutes': 4.0, 'runnerMinutes': 33.2}])
        self.assertEqual(document['slowestSteps'][0], {'job': 'area-rust / test (1)', 'step': 'Run the tests of part 1', 'pullRequests': 1,
                                                       'medianSeconds': 120, 'p90Seconds': 120})
        self.assertEqual(document['targetMinutes'], 2.0)

    def test_the_share_is_of_the_target_given(self) -> None:
        out = io.StringIO()
        mm.main(['--repo', REPO, '--last', '1', '--target-minutes', '2'], FakeGh(self.answers()), out)
        self.assertIn('| Run the tests of part 1 | `area-rust / test (1)` | 1 | 120 | 120 | 100% |', out.getvalue())
        self.assertIn('| wall time, push to `pr-result` (minutes) | 4.0 | 4.0 | 2 |', out.getvalue())

    def test_a_second_run_reads_the_heads_from_the_cache(self) -> None:
        inner = FakeGh(self.answers())
        with tempfile.TemporaryDirectory() as folder:
            for _ in range(2):
                mm.main(['--repo', REPO, '--last', '1'], mc.CachedGh(inner, Path(folder)), io.StringIO())
        self.assertEqual(inner.asked, [pulls_page(1), runs_path(), jobs_path(1), pulls_page(1)])

    def test_none_is_refused_as_a_count(self) -> None:
        for flag in ('--last', '--steps'):
            with self.subTest(flag), self.assertRaises(SystemExit), unittest.mock.patch('sys.stderr', io.StringIO()):
                mm.parse(['--repo', REPO, flag, '0'])


if __name__ == '__main__':
    unittest.main()
