"""scripts/ci/measure_ci.py reads the cost of CI from GitHub's REST API (agency#1839, a condition of agency#1823)."""

from __future__ import annotations

import io
import json
import sys
import tempfile
import unittest
from datetime import date, datetime, timedelta, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import measure_ci as mc  # noqa: E402
from github_api import Calls  # noqa: E402

REPO = 'acme/app'
UTC = timezone.utc


def at(text: str) -> datetime:
    return datetime.fromisoformat(text.replace('Z', '+00:00'))


class FakeGh:
    """A GitHub that answers from a table of path -> answer, and counts how often each path was asked for."""

    def __init__(self, answers: dict[str, object]) -> None:
        self.answers = answers
        self.asked: list[str] = []

    def get(self, path: str):
        self.asked.append(path)
        return self.answers[path]

    def pages(self, path: str, key: str | None = None) -> list:
        self.asked.append(path)
        return self.answers[path]


def check(name: str, started: str, completed: str, app: str = 'github-actions', conclusion: str = 'success') -> dict:
    return {'name': name, 'started_at': started, 'completed_at': completed, 'conclusion': conclusion, 'status': 'completed', 'app': {'slug': app}}


SHA = 'a' * 40
RUNS = f'/repos/{REPO}/actions/runs?head_sha={SHA}&per_page=100'
CHECKS = f'/repos/{REPO}/commits/{SHA}/check-runs?filter=all&per_page=100'
PULL = {'number': 7, 'head': {'sha': SHA, 'ref': 'feat/x'}, 'merged_at': '2026-12-02T03:00:00Z', 'updated_at': '2026-12-02T03:00:01Z'}


def run(created: str, event: str = 'pull_request') -> dict:
    return {'created_at': created, 'event': event}


class TheWindow(unittest.TestCase):
    def test_it_is_the_last_working_days_before_today_in_the_offset_given(self) -> None:
        start, end = mc.working_days_window(date(2026, 12, 4), 3, timezone(timedelta(hours=9)))  # a Friday
        self.assertEqual((start.isoformat(), end.isoformat()), ('2026-12-01T00:00:00+09:00', '2026-12-04T00:00:00+09:00'))

    def test_a_weekend_is_not_a_working_day(self) -> None:
        start, end = mc.working_days_window(date(2026, 12, 7), 3, UTC)  # a Monday: Wednesday to Friday
        self.assertEqual((start.date(), end.date()), (date(2026, 12, 2), date(2026, 12, 5)))

    def test_one_day_is_the_day_before(self) -> None:
        start, end = mc.working_days_window(date(2026, 12, 3), 1, UTC)
        self.assertEqual((start.date(), end.date()), (date(2026, 12, 2), date(2026, 12, 3)))

    def test_it_needs_at_least_one_day(self) -> None:
        with self.assertRaises(ValueError):
            mc.working_days_window(date(2026, 12, 3), 0, UTC)


class TheNumbers(unittest.TestCase):
    def test_the_median_of_an_even_count_is_the_mean_of_the_middle_two(self) -> None:
        self.assertEqual(mc.median([4.0, 1.0, 3.0, 2.0]), 2.5)
        self.assertEqual(mc.median([5.0, 1.0, 3.0]), 3.0)

    def test_there_is_no_median_of_nothing(self) -> None:
        self.assertIsNone(mc.median([]))

    def test_the_ninetieth_percentile_is_the_nearest_rank(self) -> None:
        self.assertEqual(mc.percentile(list(map(float, range(1, 11))), 90), 9.0)
        self.assertEqual(mc.percentile([7.0], 90), 7.0)
        self.assertIsNone(mc.percentile([], 90))


class OnePullRequest(unittest.TestCase):
    def measure(self, runs: list[dict], checks: list[dict], required: list[str]):
        gh = FakeGh({RUNS: {'workflow_runs': runs}, CHECKS: checks})
        return mc.measure_pull_request(gh, REPO, PULL, required)

    def test_the_wall_time_runs_from_the_first_run_to_the_last_required_check(self) -> None:
        done = self.measure(
            [run('2026-12-02T02:00:00Z'), run('2026-12-02T02:00:05Z')],
            [check('rust / test', '2026-12-02T02:00:30Z', '2026-12-02T02:10:00Z'), check('web / test', '2026-12-02T02:00:30Z', '2026-12-02T02:04:00Z')],
            ['rust / test', 'web / test'],
        )
        self.assertEqual(done.wall_minutes, 10.0)

    def test_a_check_that_is_not_required_does_not_end_the_wall_time_but_costs_minutes(self) -> None:
        done = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:05:00Z'), check('mutation-rust (0/1)', '2026-12-02T02:00:00Z', '2026-12-02T02:30:00Z')],
            ['rust / test'],
        )
        self.assertEqual((done.wall_minutes, done.runner_minutes), (5.0, 35.0))

    def test_the_runner_minutes_are_the_sum_of_the_jobs_of_every_attempt(self) -> None:
        done = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z', conclusion='failure'), check('rust / test', '2026-12-02T02:10:00Z', '2026-12-02T02:13:00Z')],
            ['rust / test'],
        )
        self.assertEqual(done.runner_minutes, 5.0)
        self.assertEqual(done.wall_minutes, 13.0, 'the check that counts is the latest, and the wall time includes the wait for the rerun')

    def test_the_latest_attempt_of_a_required_check_must_have_passed(self) -> None:
        failed = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z'), check('rust / test', '2026-12-02T02:10:00Z', '2026-12-02T02:13:00Z', conclusion='failure')],
            ['rust / test'],
        )
        self.assertEqual(failed, mc.Skipped(7, 'rust / test did not pass at the head'))

    def test_the_latest_attempt_is_the_one_that_finished_last(self) -> None:
        failed_last = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:20:00Z', conclusion='failure'), check('rust / test', '2026-12-02T02:10:00Z', '2026-12-02T02:12:00Z')],
            ['rust / test'],
        )
        self.assertEqual(failed_last, mc.Skipped(7, 'rust / test did not pass at the head'))

    def test_a_required_check_that_never_reported_leaves_the_pull_request_out_and_says_which(self) -> None:
        missing = self.measure([run('2026-12-02T02:00:00Z')], [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z')], ['rust / test', 'web / test'])
        self.assertEqual(missing, mc.Skipped(7, 'web / test did not report at the head'))

    def test_a_skipped_required_check_counts_as_passed_with_its_own_time(self) -> None:
        done = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z'), check('web / test', '2026-12-02T02:00:01Z', '2026-12-02T02:00:01Z', conclusion='skipped')],
            ['rust / test', 'web / test'],
        )
        self.assertEqual(done.wall_minutes, 2.0)

    def test_a_check_of_another_app_is_neither_a_runner_minute_nor_a_required_check_of_this_repository(self) -> None:
        done = self.measure(
            [run('2026-12-02T02:00:00Z')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z'), check('codecov', '2026-12-02T02:00:00Z', '2026-12-02T03:00:00Z', app='codecov')],
            ['rust / test'],
        )
        self.assertEqual((done.wall_minutes, done.runner_minutes), (2.0, 2.0))

    def test_only_the_runs_of_a_pull_request_say_when_it_was_pushed(self) -> None:
        done = self.measure(
            [run('2026-12-02T01:00:00Z', 'push'), run('2026-12-02T02:00:00Z'), run('2026-12-02T01:30:00Z', 'merge_group')],
            [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:02:00Z')],
            ['rust / test'],
        )
        self.assertEqual(done.wall_minutes, 2.0)

    def test_a_head_that_no_pull_request_run_names_is_left_out(self) -> None:
        self.assertEqual(self.measure([run('2026-12-02T02:00:00Z', 'push')], [], ['rust / test']), mc.Skipped(7, 'no pull_request run for the head (expired, or never run)'))

    def test_a_check_that_has_not_finished_is_not_a_pass(self) -> None:
        pending = {'name': 'rust / test', 'started_at': '2026-12-02T02:00:00Z', 'completed_at': None, 'conclusion': None, 'status': 'in_progress', 'app': {'slug': 'github-actions'}}
        self.assertEqual(self.measure([run('2026-12-02T02:00:00Z')], [pending], ['rust / test']), mc.Skipped(7, 'rust / test did not report at the head'))


def pull(number: int, merged: str | None, updated: str, ref: str = 'feat/x') -> dict:
    return {'number': number, 'merged_at': merged, 'updated_at': updated, 'head': {'ref': ref, 'sha': f'{number:040x}'}}


class WhichPullRequests(unittest.TestCase):
    START, END = at('2026-12-01T00:00:00Z'), at('2026-12-04T00:00:00Z')

    def list_path(self, page: int) -> str:
        return f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page={page}'

    def test_those_merged_in_the_window_and_not_the_closed_or_the_other_days(self) -> None:
        gh = FakeGh({self.list_path(1): [
            pull(5, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z'),
            pull(4, None, '2026-12-03T09:00:00Z'),
            pull(3, '2026-12-04T00:00:00Z', '2026-12-04T00:00:01Z'),
            pull(2, '2026-12-01T00:00:00Z', '2026-12-01T00:00:01Z'),
            pull(1, '2026-11-30T23:59:59Z', '2026-11-30T23:59:59Z'),
        ]})
        found = mc.merged_in(gh, REPO, 'main', self.START, self.END, ('release-please--', 'train/'))
        self.assertEqual([one['number'] for one in found], [5, 2], 'the end is not in the window, the start is')

    def test_it_stops_paging_at_the_first_page_that_was_last_updated_before_the_window(self) -> None:
        filler = [pull(100 + n, None, '2026-12-03T09:00:00Z') for n in range(mc.PER_PAGE - 1)]
        gh = FakeGh({
            self.list_path(1): [pull(9, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z'), *filler],
            self.list_path(2): [pull(8, '2026-12-02T10:00:00Z', '2026-12-02T10:00:01Z'), pull(7, '2026-11-20T10:00:00Z', '2026-11-20T10:00:01Z'), *filler[:-1]],
            self.list_path(3): [pull(6, '2026-11-19T10:00:00Z', '2026-11-19T10:00:01Z')],
        })
        found = mc.merged_in(gh, REPO, 'main', self.START, self.END, ())
        self.assertEqual([one['number'] for one in found], [9, 8])
        self.assertEqual(len(gh.asked), 2, 'a page that holds a pull request last updated before the window is the last')

    def test_a_page_that_is_not_full_is_the_last(self) -> None:
        gh = FakeGh({self.list_path(1): [pull(9, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z')]})
        self.assertEqual([one['number'] for one in mc.merged_in(gh, REPO, 'main', self.START, self.END, ())], [9])
        self.assertEqual(len(gh.asked), 1)

    def test_an_empty_page_is_the_last(self) -> None:
        gh = FakeGh({self.list_path(1): []})
        self.assertEqual(mc.merged_in(gh, REPO, 'main', self.START, self.END, ()), [])
        self.assertEqual(len(gh.asked), 1)

    def test_branches_of_the_release_tool_and_the_train_are_left_out(self) -> None:
        gh = FakeGh({self.list_path(1): [
            pull(3, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z', ref='release-please--branches--main'),
            pull(2, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z', ref='train/main-1'),
            pull(1, '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z', ref='feat/trains'),
        ]})
        self.assertEqual([one['number'] for one in mc.merged_in(gh, REPO, 'main', self.START, self.END, ('release-please--', 'train/'))], [1])


class TheRequiredChecks(unittest.TestCase):
    def test_they_are_the_contexts_of_the_rule_of_the_branch(self) -> None:
        rules = [{'type': 'deletion'}, {'type': 'required_status_checks', 'parameters': {'required_status_checks': [{'context': 'rust / test'}, {'context': 'web / test'}]}}]
        gh = FakeGh({f'/repos/{REPO}/rules/branches/main': rules})
        self.assertEqual(mc.required_checks(gh, REPO, 'main'), ['rust / test', 'web / test'])

    def test_a_branch_with_no_such_rule_is_an_error_and_not_no_checks(self) -> None:
        gh = FakeGh({f'/repos/{REPO}/rules/branches/main': [{'type': 'deletion'}]})
        with self.assertRaises(ValueError):
            mc.required_checks(gh, REPO, 'main')


class TheCache(unittest.TestCase):
    def test_what_is_known_of_a_head_is_asked_for_once(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            inner = FakeGh({RUNS: {'workflow_runs': []}, CHECKS: [{'name': 'x'}]})
            cached = mc.CachedGh(inner, Path(folder))
            self.assertEqual(cached.get(RUNS), {'workflow_runs': []})
            self.assertEqual(cached.pages(CHECKS, 'check_runs'), [{'name': 'x'}])
            again = mc.CachedGh(FakeGh({}), Path(folder))
            self.assertEqual(again.get(RUNS), {'workflow_runs': []})
            self.assertEqual(again.pages(CHECKS, 'check_runs'), [{'name': 'x'}])
            self.assertEqual(inner.asked, [RUNS, CHECKS])

    def test_a_list_that_still_changes_is_not_kept(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = f'/repos/{REPO}/pulls?state=closed&page=1'
            inner = FakeGh({path: [1]})
            cached = mc.CachedGh(inner, Path(folder))
            cached.get(path)
            cached.get(path)
            self.assertEqual(inner.asked, [path, path])
            self.assertEqual(list(Path(folder).iterdir()), [])


class TheReport(unittest.TestCase):
    def done(self, number: int, wall: float, minutes: float) -> mc.Measured:
        return mc.Measured(number, wall, minutes, at("2026-12-01T00:00:00Z"), at("2026-12-01T00:10:00Z"))

    def test_it_says_the_median_and_the_ninetieth_percentile_of_both_and_the_totals(self) -> None:
        text = mc.report([self.done(1, 10.0, 100.0), self.done(2, 20.0, 200.0), self.done(3, 60.0, 300.0)], [mc.Skipped(4, 'rust / test did not pass at the head')],
                         ['rust / test'], 'acme/app', 'main', at('2026-12-01T00:00:00Z'), at('2026-12-04T00:00:00Z'), 3)
        self.assertIn('3 pull requests measured, 1 left out', text)
        self.assertIn('| wall time, push to the last required check (minutes) | 20.0 | 60.0 |', text)
        self.assertIn('| runner minutes of the head | 200.0 | 300.0 |', text)
        self.assertIn('600.0 runner minutes in all', text)
        self.assertIn('`rust / test`', text)
        self.assertIn('#4: rust / test did not pass at the head', text)

    def test_with_no_pull_request_it_says_so_and_no_number(self) -> None:
        text = mc.report([], [], ['rust / test'], 'acme/app', 'main', at('2026-12-01T00:00:00Z'), at('2026-12-04T00:00:00Z'), 3)
        self.assertIn('0 pull requests measured', text)
        self.assertNotIn('None', text)


class TheCommand(unittest.TestCase):
    def test_it_reads_measures_and_prints_the_report(self) -> None:
        gh = FakeGh({
            f'/repos/{REPO}/rules/branches/main': [{'type': 'required_status_checks', 'parameters': {'required_status_checks': [{'context': 'rust / test'}]}}],
            f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': [pull(1, '2026-12-02T03:00:00Z', '2026-12-02T03:00:01Z')],
            f'/repos/{REPO}/actions/runs?head_sha={1:040x}&per_page=100': {'workflow_runs': [run('2026-12-02T02:00:00Z')]},
            f'/repos/{REPO}/commits/{1:040x}/check-runs?filter=all&per_page=100': [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:12:00Z')],
        })
        out = io.StringIO()
        status = mc.main(['--repo', REPO, '--working-days', '3'], gh=gh, today=date(2026, 12, 4), out=out)
        self.assertEqual(status, 0)
        self.assertIn('1 pull requests measured, 0 left out', out.getvalue())
        self.assertIn('| 12.0 | 12.0 |', out.getvalue())

    def test_the_branches_of_the_release_tool_and_the_merge_train_are_not_measured(self) -> None:
        gh = FakeGh({
            f'/repos/{REPO}/rules/branches/main': [{'type': 'required_status_checks', 'parameters': {'required_status_checks': [{'context': 'rust / test'}]}}],
            f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': [
                pull(1, '2026-12-02T03:00:00Z', '2026-12-02T03:00:01Z'),
                pull(2, '2026-12-02T03:00:00Z', '2026-12-02T03:00:01Z', ref='release-please--branches--main'),
                pull(3, '2026-12-02T03:00:00Z', '2026-12-02T03:00:01Z', ref='train/1204-120000-1'),
            ],
            f'/repos/{REPO}/actions/runs?head_sha={1:040x}&per_page=100': {'workflow_runs': [run('2026-12-02T02:00:00Z')]},
            f'/repos/{REPO}/commits/{1:040x}/check-runs?filter=all&per_page=100': [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:12:00Z')],
        })
        out = io.StringIO()
        self.assertEqual(mc.main(['--repo', REPO, '--working-days', '3'], gh=gh, today=date(2026, 12, 4), out=out), 0)
        self.assertIn('1 pull requests measured, 0 left out', out.getvalue())

    def test_it_can_print_the_numbers_as_json_for_the_comparison_after(self) -> None:
        gh = FakeGh({
            f'/repos/{REPO}/rules/branches/main': [{'type': 'required_status_checks', 'parameters': {'required_status_checks': [{'context': 'rust / test'}]}}],
            f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': [pull(1, '2026-12-02T03:00:00Z', '2026-12-02T03:00:01Z')],
            f'/repos/{REPO}/actions/runs?head_sha={1:040x}&per_page=100': {'workflow_runs': [run('2026-12-02T02:00:00Z')]},
            f'/repos/{REPO}/commits/{1:040x}/check-runs?filter=all&per_page=100': [check('rust / test', '2026-12-02T02:00:00Z', '2026-12-02T02:12:00Z')],
        })
        out = io.StringIO()
        self.assertEqual(mc.main(['--repo', REPO, '--json'], gh=gh, today=date(2026, 12, 4), out=out), 0)
        numbers = json.loads(out.getvalue())
        self.assertEqual(numbers['measured'], [{'number': 1, 'wallMinutes': 12.0, 'runnerMinutes': 12.0}])
        self.assertEqual((numbers['required'], numbers['skipped']), (['rust / test'], []))

    def test_the_required_checks_can_be_named_for_a_comparison_with_another_set(self) -> None:
        gh = FakeGh({
            f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': [],
        })
        out = io.StringIO()
        self.assertEqual(mc.main(['--repo', REPO, '--required', 'a,b'], gh=gh, today=date(2026, 12, 4), out=out), 0)
        self.assertIn('`a`, `b`', out.getvalue())
        self.assertNotIn('rules/branches', ' '.join(gh.asked))

    def test_a_window_can_start_and_end_at_a_time_of_day_and_names_no_working_days(self) -> None:
        gh = FakeGh({f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': []})
        out = io.StringIO()
        args = ['--repo', REPO, '--required', 'a', '--utc-offset', '9', '--from', '2026-12-01', '--to', '2026-12-03T13:00']
        self.assertEqual(mc.main(args, gh=gh, today=date(2026, 12, 4), out=out), 0)
        self.assertIn('Window: 2026-12-01T00:00:00+09:00 up to 2026-12-03T13:00:00+09:00. 0 pull requests', out.getvalue())

    def test_a_window_is_refused_when_its_end_is_not_after_its_start(self) -> None:
        for start, end in (('2026-12-04', '2026-12-01'), ('2026-12-04', '2026-12-04')):
            with self.subTest(start=start, end=end), self.assertRaises(SystemExit):
                mc.main(['--repo', REPO, '--from', start, '--to', end], gh=FakeGh({}), today=date(2026, 12, 4), out=io.StringIO())


def measured_at(number: int, pushed: str, finished: str) -> mc.Measured:
    return mc.Measured(number, 1.0, 2.0, at(pushed), at(finished))


class TheSplit(unittest.TestCase):
    SPLIT = at('2026-12-05T00:00:00Z')

    def periods(self, measured: list[mc.Measured], skipped_pulls: list[tuple[dict, mc.Skipped]] = ()):
        pulls = [pull(one.number, '2026-12-04T23:00:00Z', '2026-12-04T23:00:01Z') for one in measured] + [one[0] for one in skipped_pulls]
        results = [*measured, *[one[1] for one in skipped_pulls]]
        return mc.periods_around(self.SPLIT, at('2026-12-04T00:00:00Z'), at('2026-12-06T00:00:00Z'), pulls, results)

    def test_a_pull_request_finished_before_the_split_is_before_and_one_pushed_at_it_is_after(self) -> None:
        (before, after), straddling = self.periods([measured_at(1, '2026-12-04T10:00:00Z', '2026-12-04T10:10:00Z'), measured_at(2, '2026-12-05T00:00:00Z', '2026-12-05T00:10:00Z')])
        self.assertEqual(([one.number for one in before.measured], [one.number for one in after.measured], straddling), ([1], [2], []))

    def test_one_that_finished_at_the_split_is_not_before(self) -> None:
        (before, after), straddling = self.periods([measured_at(1, '2026-12-04T23:50:00Z', '2026-12-05T00:00:00Z')])
        self.assertEqual((before.measured, after.measured, [one.number for one in straddling]), ([], [], [1]))

    def test_one_pushed_before_and_finished_after_is_in_neither_period(self) -> None:
        (before, after), straddling = self.periods([measured_at(3, '2026-12-04T23:55:00Z', '2026-12-05T00:05:00Z')])
        self.assertEqual((before.measured, after.measured, [one.number for one in straddling]), ([], [], [3]))

    def test_a_left_out_pull_request_goes_by_the_moment_it_was_merged(self) -> None:
        early = (pull(8, '2026-12-04T23:59:59Z', '2026-12-05T00:00:01Z'), mc.Skipped(8, 'x'))
        late = (pull(9, '2026-12-05T00:00:00Z', '2026-12-05T00:00:01Z'), mc.Skipped(9, 'y'))
        (before, after), _ = self.periods([], [early, late])
        self.assertEqual(([one.number for one in before.skipped], [one.number for one in after.skipped]), ([8], [9]))

    def test_the_split_must_be_inside_the_window(self) -> None:
        start, end = at('2026-12-04T00:00:00Z'), at('2026-12-06T00:00:00Z')
        for moment in (start, end, at('2026-12-07T00:00:00Z')):
            with self.subTest(moment=moment), self.assertRaises(SystemExit):
                mc.split_window(moment, start, end, UTC)

    def test_a_split_without_an_offset_is_read_at_the_offset_given(self) -> None:
        moment = mc.split_window(datetime(2026, 12, 5, 4, 45), at('2026-12-04T00:00:00Z'), at('2026-12-06T00:00:00Z'), timezone(timedelta(hours=9)))
        self.assertEqual(moment, at('2026-12-04T19:45:00Z'))


class TheSplitCommand(unittest.TestCase):
    def gh(self) -> FakeGh:
        answers = {
            f'/repos/{REPO}/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=1': [
                pull(1, '2026-12-04T10:00:00Z', '2026-12-04T10:00:01Z'), pull(2, '2026-12-05T02:00:00Z', '2026-12-05T02:00:01Z')],
        }
        for number, start, end in ((1, '2026-12-04T09:00:00Z', '2026-12-04T09:20:00Z'), (2, '2026-12-05T01:00:00Z', '2026-12-05T01:05:00Z')):
            answers[f'/repos/{REPO}/actions/runs?head_sha={number:040x}&per_page=100'] = {'workflow_runs': [run(start)]}
            answers[f'/repos/{REPO}/commits/{number:040x}/check-runs?filter=all&per_page=100'] = [check('rust / test', start, end)]
        return FakeGh(answers)

    def test_it_reports_the_two_periods_with_their_own_numbers(self) -> None:
        out = io.StringIO()
        args = ['--repo', REPO, '--required', 'rust / test', '--from', '2026-12-04', '--to', '2026-12-06', '--split', '2026-12-05T00:00:00']
        self.assertEqual(mc.main(args, gh=self.gh(), today=date(2026, 12, 6), out=out), 0)
        text = out.getvalue()
        before, after = text.split('(after the split)')
        self.assertIn('(before the split)', before)
        self.assertIn('| wall time, push to the last required check (minutes) | 20.0 | 20.0 |', before)
        self.assertIn('| wall time, push to the last required check (minutes) | 5.0 | 5.0 |', after)

    def test_the_json_names_the_split_and_each_period(self) -> None:
        out = io.StringIO()
        args = ['--repo', REPO, '--required', 'rust / test', '--from', '2026-12-04', '--to', '2026-12-06', '--split', '2026-12-05T00:00:00', '--json']
        self.assertEqual(mc.main(args, gh=self.gh(), today=date(2026, 12, 6), out=out), 0)
        numbers = json.loads(out.getvalue())
        self.assertEqual(numbers['split'], '2026-12-05T00:00:00+00:00')
        self.assertEqual([[one['number'] for one in period['measured']] for period in numbers['periods']], [[1], [2]])
        self.assertEqual(numbers['straddling'], [])

    def test_the_calls_it_made_and_the_cache_answered_are_counted(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            gh = mc.CachedGh(self.gh(), Path(folder))
            args = ['--repo', REPO, '--required', 'rust / test', '--from', '2026-12-04', '--to', '2026-12-06']
            mc.main(args, gh=gh, today=date(2026, 12, 6), out=io.StringIO())
            self.assertEqual((gh.asked, gh.answered_from_cache), (5, 0))
            out = io.StringIO()
            mc.main(args, gh=gh, today=date(2026, 12, 6), out=out)
            self.assertEqual((gh.asked, gh.answered_from_cache), (6, 4))
            self.assertIn('6 calls to the REST API, 4 answered from the cache.', out.getvalue())


class TheBoundOnCalls(unittest.TestCase):
    """What the two measuring scripts share about their bound on calls (agency#3515): the default, and the two sentences every report says about it."""

    def test_the_default_is_three_hundred_calls(self) -> None:
        self.assertEqual(mc.DEFAULT_MAX_CALLS, 300)

    def test_a_partial_report_says_first_how_far_it_got_and_that_its_figures_are_of_what_was_read(self) -> None:
        calls = Calls(5)
        for _ in range(5):
            calls.spend()
        self.assertEqual(mc.partial_notice(calls, 'while it listed the runs'),
                         '**Partial: stopped after 5 of the 5 calls allowed, while it listed the runs. The figures below are of what was read before that, not of the whole window.**')

    def test_every_report_ends_with_the_calls_it_made_of_the_bound(self) -> None:
        calls = Calls(300)
        for _ in range(7):
            calls.spend()
        self.assertEqual(mc.calls_text(calls), 'Calls to GitHub: 7 of at most 300 (what a folder of kept answers gave is not counted).')


if __name__ == '__main__':
    unittest.main()
