"""scripts/ci/measure_runs.py reads how long the checks of a pull request and of a merge train take (agency#2400)."""

from __future__ import annotations

import io
import json
import subprocess
import sys
import unittest
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import measure_runs as mr  # noqa: E402

REPO = 'acme/app'
NOW = datetime(2026, 12, 5, 12, 0, tzinfo=timezone.utc)


class FakeGh:
    def __init__(self, answers: dict[str, object]) -> None:
        self.answers = answers
        self.asked: list[str] = []

    def get(self, path: str):
        self.asked.append(path)
        return self.answers[path]


def job(name: str, created: str, started: str, completed: str, labels: tuple[str, ...] = ('ubuntu-latest',)) -> dict:
    return {'name': name, 'created_at': created, 'started_at': started, 'completed_at': completed, 'labels': list(labels)}


def run(run_id: int, branch: str, started: str) -> dict:
    return {'id': run_id, 'head_branch': branch, 'head_sha': f'{run_id:040d}', 'created_at': started, 'run_started_at': started}


def jobs_path(one: dict) -> str:
    return f'/repos/{REPO}/actions/runs/{one["id"]}/jobs?per_page=100&filter=latest&head_sha={one["head_sha"]}'


RUNS_PATH = (f'/repos/{REPO}/actions/workflows/pr.yml/runs?event=pull_request&status=completed'
             '&created=2026-12-04T12:00:00Z..2026-12-05T12:00:00Z&per_page=100&page=1')
PULL = run(1, 'feat/x', '2026-12-05T10:00:00Z')
TRAIN = run(2, 'train/1205-100000-1', '2026-12-05T10:30:00Z')
NO_RESULT = run(3, 'feat/y', '2026-12-05T11:00:00Z')


def fake() -> FakeGh:
    answers: dict[str, object] = {RUNS_PATH: {'workflow_runs': [PULL, TRAIN, NO_RESULT]}}
    answers[jobs_path(PULL)] = {'jobs': [
        job('changes', '2026-12-05T10:00:05Z', '2026-12-05T10:00:10Z', '2026-12-05T10:00:40Z'),
        job('area-rust / test', '2026-12-05T10:00:45Z', '2026-12-05T10:01:45Z', '2026-12-05T10:11:45Z'),
        job('area-mutation-rust / mutation-rust / plan', '2026-12-05T10:00:45Z', '2026-12-05T10:00:50Z', '2026-12-05T10:30:50Z'),
        job('pr-result', '2026-12-05T10:11:45Z', '2026-12-05T10:11:50Z', '2026-12-05T10:12:00Z'),
    ]}
    answers[jobs_path(TRAIN)] = {'jobs': [
        job('changes', '2026-12-05T10:30:05Z', '2026-12-05T10:30:10Z', '2026-12-05T10:30:40Z', ('freccia-small',)),
        job('area-desktop-prototype / inbox (windows-2022)', '2026-12-05T10:30:45Z', '2026-12-05T10:30:50Z', '2026-12-05T10:40:50Z'),
        job('pr-result', '2026-12-05T10:41:00Z', '2026-12-05T10:41:00Z', '2026-12-05T10:41:30Z'),
    ]}
    answers[jobs_path(NO_RESULT)] = {'jobs': [job('changes', '2026-12-05T11:00:05Z', '2026-12-05T11:00:10Z', '2026-12-05T11:00:40Z')]}
    return FakeGh(answers)


def output(*argv: str) -> str:
    out = io.StringIO()
    mr.main(['--repo', REPO, *argv], gh=fake(), now=NOW, out=out)
    return out.getvalue()


class TheKindOfARun(unittest.TestCase):
    def test_a_train_branch_is_a_train_and_every_other_branch_a_pull_request(self) -> None:
        self.assertEqual([mr.kind_of(one) for one in (PULL, TRAIN, run(4, 'release-please--branches--main', 'x'), {'head_branch': None})],
                         ['pull request', 'train', 'pull request', 'pull request'])

    def test_a_judged_job_is_changes_or_a_job_of_a_judged_area_and_not_one_that_only_reports(self) -> None:
        self.assertTrue(mr.is_judged('changes'))
        self.assertTrue(mr.is_judged('area-rust / test'))
        self.assertTrue(mr.is_judged('area-desktop-prototype / inbox (windows-2022)'))
        for name in ('pr-result', 'area-mutation-rust / mutation-rust / plan', 'area-macos / test', 'rust / test'):
            with self.subTest(name):
                self.assertFalse(mr.is_judged(name))


class TheMeasure(unittest.TestCase):
    def test_the_time_is_from_the_start_of_the_run_to_the_end_of_pr_result(self) -> None:
        measured = mr.measure_run(fake(), REPO, PULL)
        self.assertEqual(round(measured.to_pr_result, 2), 12.0)
        self.assertEqual((measured.kind, measured.jobs), ('pull request', 4))

    def test_the_jobs_that_only_report_do_not_end_it_however_long_they_take(self) -> None:
        measured = mr.measure_run(fake(), REPO, PULL)
        self.assertEqual([one.name for one in measured.judged], ['changes', 'area-rust / test'])

    def test_a_job_has_its_own_minutes_and_the_wait_for_a_runner(self) -> None:
        rust = next(one for one in mr.measure_run(fake(), REPO, PULL).judged if one.name == 'area-rust / test')
        self.assertEqual((round(rust.minutes, 2), round(rust.waited, 2)), (10.0, 1.0))

    def test_a_run_without_a_finished_pr_result_is_not_measured(self) -> None:
        self.assertIsNone(mr.measure_run(fake(), REPO, NO_RESULT))


class AFakeGhThatCannotGiveOneRunsJobs(FakeGh):
    def get(self, path: str):
        if path == jobs_path(PULL):
            raise subprocess.CalledProcessError(1, ['gh', 'api'], stderr='gh: Server Error (HTTP 502)')
        return super().get(path)


class TheRunGitHubCannotAnswerFor(unittest.TestCase):
    def cannot(self) -> FakeGh:
        gh = fake()
        return AFakeGhThatCannotGiveOneRunsJobs(gh.answers)

    def test_it_is_left_out_as_a_run_without_a_pr_result_is_and_does_not_end_the_count(self) -> None:
        self.assertIsNone(mr.measure_run(self.cannot(), REPO, PULL))
        out = io.StringIO()
        mr.main(['--repo', REPO, '--json'], gh=self.cannot(), now=NOW, out=out)
        answer = json.loads(out.getvalue())
        self.assertEqual([one['kind'] for one in answer['runs']], ['train'])
        self.assertEqual(answer['leftOut'], 2)

    def test_the_report_says_that_their_jobs_could_not_be_read(self) -> None:
        out = io.StringIO()
        mr.main(['--repo', REPO], gh=self.cannot(), now=NOW, out=out)
        self.assertIn('2 runs had no finished `pr-result`, or their jobs could not be read, and are left out.', out.getvalue())

    def test_an_error_that_is_not_a_failed_call_is_not_hidden(self) -> None:
        gh = fake()
        gh.answers.pop(jobs_path(PULL))
        with self.assertRaises(KeyError):
            mr.measure_run(gh, REPO, PULL)


class TheReport(unittest.TestCase):
    def test_it_reports_each_kind_with_its_median_and_its_slowest_judged_jobs(self) -> None:
        text = output()
        self.assertIn('**pull request runs** (1 measured)', text)
        self.assertIn('**train runs** (1 measured)', text)
        self.assertIn('| start of the run to `pr-result` (minutes) | 12.0 | 12.0 |', text)
        self.assertIn('| start of the run to `pr-result` (minutes) | 11.5 | 11.5 |', text)
        self.assertIn('| `area-desktop-prototype / inbox (windows-2022)` | 10.0 | 0.1 | 1 | hosted |', text)
        self.assertIn('1 runs had no finished `pr-result`', text)
        self.assertNotIn('mutation', text)

    def test_the_wait_for_a_runner_is_reported_for_every_job_by_the_kind_of_runner(self) -> None:
        text = output()
        self.assertIn('| hosted | 4 | 0.1 | 1.0 | 1.0 |', text, 'all four jobs of the run of a pull request take a runner, the one that only reports too')
        self.assertIn('| hosted | 2 | 0.0 | 0.1 | 0.1 |', text, 'the train: the desktop job and pr-result')
        self.assertIn('| freccia | 1 | 0.1 | 0.1 | 0.1 |', text, 'the train: changes, on a runner of ours')
        self.assertIn('| `changes` | 0.5 | 0.1 | 1 | freccia |', text)

    def test_a_label_of_ours_is_freccia_and_every_other_label_or_none_is_hosted(self) -> None:
        for labels, expected in ((['freccia-linux'], 'freccia'), (['self-hosted', 'freccia-small'], 'freccia'), (['ubuntu-latest'], 'hosted'),
                                 (['macos-latest'], 'hosted'), ([], 'hosted'), (None, 'hosted'), (['my-freccia-linux'], 'hosted')):
            with self.subTest(labels=labels):
                self.assertEqual(mr.runner_of({'labels': labels}), expected)

    def test_a_job_that_moved_in_the_window_shows_both_runners(self) -> None:
        runs = [mr.Measured('pull request', 5.0, 1, [mr.Job('area-rust / test', 1.0, 0.0, runner)]) for runner in ('hosted', 'freccia', 'hosted')]
        self.assertEqual(mr.runners_of_job(runs, 'area-rust / test'), 'freccia + hosted')

    def test_a_job_is_ranked_by_its_90th_percentile_and_not_its_median(self) -> None:
        runs = [mr.Measured('pull request', 5.0, 1, [mr.Job('area-rust / test', minutes, waited)]) for minutes, waited in
                [(1.0, 0.0)] * 8 + [(2.0, 1.0), (30.0, 40.0)]]
        self.assertEqual(mr.slowest(runs), [('area-rust / test', 2.0, 1.0, 10)])
        self.assertEqual(mr.slowest(runs + runs[-1:] * 5)[0][1:3], (30.0, 40.0))

    def test_the_json_names_each_run(self) -> None:
        answer = json.loads(output('--json'))
        self.assertEqual(answer['runs'], [{'kind': 'pull request', 'toPrResultMinutes': 12.0, 'jobs': 4}, {'kind': 'train', 'toPrResultMinutes': 11.5, 'jobs': 3}])
        self.assertEqual(answer['leftOut'], 1)

    def test_a_sample_reads_the_newest_runs_of_each_kind_only(self) -> None:
        gh = fake()
        out = io.StringIO()
        mr.main(['--repo', REPO, '--sample', '1'], gh=gh, now=NOW, out=out)
        asked = [path for path in gh.asked if '/jobs?' in path]
        self.assertEqual(len(asked), 2)
        self.assertIn(jobs_path(NO_RESULT), asked, 'the newest pull request run')
        self.assertNotIn(jobs_path(PULL), asked)

    def test_the_window_is_the_hours_before_now(self) -> None:
        gh = fake()
        mr.main(['--repo', REPO, '--hours', '24'], gh=gh, now=NOW, out=io.StringIO())
        self.assertEqual(gh.asked[0], RUNS_PATH)


if __name__ == '__main__':
    unittest.main()
