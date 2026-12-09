"""scripts/ci/measure_caches.py reads from the logs how often the caches of a job hit, and what the job takes in each case (agency#2400)."""

from __future__ import annotations

import io
import json
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import measure_caches as mc  # noqa: E402

REPO = 'acme/app'
NOW = datetime(2026, 12, 5, 12, 0, tzinfo=timezone.utc)
STAMP = '2026-12-05T10:00:00.1234567Z'


def line(text: str) -> str:
    return f'{STAMP} {text}'


ACTIONS_CACHE_EXACT = '\n'.join([line('  key: gradle-Linux-aaa111'), line('  restore-keys: gradle-Linux-'), line('Cache hit for: gradle-Linux-aaa111'), line('Cache restored successfully')])
ACTIONS_CACHE_FALLBACK = '\n'.join([line('  key: gradle-Linux-bbb222'), line('Cache hit for: gradle-Linux-aaa111')])
ACTIONS_CACHE_NONE = '\n'.join([line('  key: gradle-Linux-ccc333'), line('Cache not found for input keys: gradle-Linux-ccc333, gradle-Linux-')])
RUST_CACHE = '\n'.join([line('  shared-key: rust'), line('Restore Key:'), line('    v0-rust-rust-Linux-x64-0c0b627b'), line('Cache Key:'), line('    v0-rust-rust-Linux-x64-0c0b627b-bd31effc'),
                        line('... Restoring cache ...'), line('Cache hit for: %s')])


class WhatALogShows(unittest.TestCase):
    def test_a_hit_on_the_key_asked_for_is_exact_and_one_on_another_key_is_a_fallback(self) -> None:
        self.assertEqual([hit.case for hit in mc.cache_hits(ACTIONS_CACHE_EXACT)], ['exact'])
        self.assertEqual([hit.case for hit in mc.cache_hits(ACTIONS_CACHE_FALLBACK)], ['fallback'])

    def test_nothing_found_is_none_and_names_the_key_asked_for(self) -> None:
        self.assertEqual(mc.cache_hits(ACTIONS_CACHE_NONE), [mc.Hit('none', 'gradle-Linux-ccc333')])

    def test_rust_cache_names_its_key_on_the_line_after_its_label(self) -> None:
        self.assertEqual([hit.case for hit in mc.cache_hits(RUST_CACHE % 'v0-rust-rust-Linux-x64-0c0b627b-bd31effc')], ['exact'])
        self.assertEqual([hit.case for hit in mc.cache_hits(RUST_CACHE % 'v0-rust-rust-Linux-x64-0c0b627b-11111111')], ['fallback'])

    def test_a_job_with_several_caches_gives_each_and_counts_as_the_worst(self) -> None:
        hits = mc.cache_hits('\n'.join([ACTIONS_CACHE_EXACT, ACTIONS_CACHE_NONE, ACTIONS_CACHE_FALLBACK]))
        self.assertEqual([hit.case for hit in hits], ['exact', 'none', 'fallback'])
        self.assertEqual(mc.worst(hits), 'none')
        self.assertEqual(mc.worst(hits[:1] + hits[2:]), 'fallback')
        self.assertIsNone(mc.worst([]))

    def test_colour_codes_and_a_log_without_a_cache_are_read_as_they_are(self) -> None:
        self.assertEqual([hit.case for hit in mc.cache_hits(ACTIONS_CACHE_EXACT.replace('Cache hit', '\x1b[36;1mCache hit').replace('aaa111\nCache', 'aaa111\x1b[0m\nCache'))], ['exact'])
        self.assertEqual(mc.cache_hits(line('Run cargo test')), [])

    def test_the_key_of_one_step_is_not_taken_for_the_key_of_the_next(self) -> None:
        log = '\n'.join([ACTIONS_CACHE_EXACT, line('  key: gradle-Linux-ddd444'), line('Cache hit for: gradle-Linux-ddd444')])
        self.assertEqual([hit.case for hit in mc.cache_hits(log)], ['exact', 'exact'])


class TheKindOfARun(unittest.TestCase):
    def test_a_push_is_main_a_train_branch_is_a_train_and_the_rest_are_pull_requests(self) -> None:
        self.assertEqual([mc.kind_of(run) for run in ({'event': 'push', 'head_branch': 'main'}, {'event': 'pull_request', 'head_branch': 'train/x'},
                                                      {'event': 'pull_request', 'head_branch': 'feat/x'}, {'event': 'pull_request', 'head_branch': None})],
                         ['main push', 'train', 'pull request', 'pull request'])

    def test_a_sample_is_spread_over_the_window_and_all_of_a_short_list_is_kept(self) -> None:
        self.assertEqual(mc.evenly(list(range(10)), 5), [0, 2, 4, 6, 8])
        self.assertEqual(mc.evenly(list(range(3)), 5), [0, 1, 2])
        self.assertEqual(mc.evenly(list(range(10)), None), list(range(10)))


class TheWindow(unittest.TestCase):
    def test_a_window_is_read_in_parts_of_a_day_and_the_last_part_ends_where_the_window_does(self) -> None:
        start = datetime(2026, 12, 1, 6, 0, tzinfo=timezone.utc)
        parts = mc.days_between(start, datetime(2026, 12, 3, 12, 0, tzinfo=timezone.utc))
        self.assertEqual([(a.day, a.hour, b.day, b.hour) for a, b in parts], [(1, 6, 2, 6), (2, 6, 3, 6), (3, 6, 3, 12)])
        self.assertEqual(mc.days_between(start, start), [])

    def test_every_part_is_asked_for_each_workflow(self) -> None:
        gh = FakeGh()
        mc.runs_in(gh, REPO, datetime(2026, 12, 3, 0, 0, tzinfo=timezone.utc), datetime(2026, 12, 5, 0, 0, tzinfo=timezone.utc))
        self.assertEqual(len(gh.asked), 6)
        self.assertEqual(sorted({path.split('/workflows/')[1].split('/')[0] for path in gh.asked}), ['ci.yml', 'main.yml', 'pr.yml'])
        self.assertIn('created=2026-12-03T00:00:00Z..2026-12-04T00:00:00Z', gh.asked[0])
        self.assertIn('created=2026-12-04T00:00:00Z..2026-12-05T00:00:00Z', gh.asked[3])


class FakeGh:
    def __init__(self) -> None:
        self.asked: list[str] = []

    def get(self, path: str):
        self.asked.append(path)
        if '/workflows/pr.yml/runs' in path:
            return {'workflow_runs': [run(1, 'pull_request', 'feat/x', '2026-12-05T09:00:00Z'), run(2, 'pull_request', 'train/t', '2026-12-05T09:30:00Z')]}
        if '/workflows/main.yml/runs' in path:
            return {'workflow_runs': [run(3, 'push', 'main', '2026-12-05T10:00:00Z')]}
        if '/workflows/ci.yml/runs' in path:
            return {'workflow_runs': []}
        run_id = int(path.split('/runs/')[1].split('/')[0])
        return {'jobs': JOBS[run_id]}


def run(run_id: int, event: str, branch: str, created: str) -> dict:
    return {'id': run_id, 'event': event, 'head_branch': branch, 'head_sha': f'{run_id:040d}', 'created_at': created}


def job(job_id: int, name: str, minutes: int, conclusion: str = 'success') -> dict:
    return {'id': job_id, 'name': name, 'conclusion': conclusion, 'started_at': '2026-12-05T09:00:00Z', 'completed_at': f'2026-12-05T09:{minutes:02d}:00Z'}


JOBS = {
    1: [job(11, 'area-rust / test', 14), job(12, 'changes', 0), job(13, 'area-web / test', 5, 'failure')],
    2: [job(21, 'area-rust / test', 6)],
    3: [job(31, 'rust / test', 5)],
}
LOGS = {11: ACTIONS_CACHE_NONE, 21: RUST_CACHE % 'v0-rust-rust-Linux-x64-0c0b627b-bd31effc', 31: ACTIONS_CACHE_FALLBACK, 12: ACTIONS_CACHE_EXACT, 13: ACTIONS_CACHE_EXACT}


class FakeLogs(mc.Logs):
    def __init__(self) -> None:
        super().__init__(None)
        self.read: list[int] = []

    def hits(self, repo: str, job_id: int):
        self.read.append(job_id)
        return mc.cache_hits(LOGS[job_id])


def output(*argv: str) -> tuple[str, FakeLogs]:
    out, logs = io.StringIO(), FakeLogs()
    mc.main(['--repo', REPO, *argv], gh=FakeGh(), logs=logs, now=NOW, out=out)
    return out.getvalue(), logs


class TheReport(unittest.TestCase):
    def test_each_job_with_a_cache_has_its_case_and_its_minutes_for_its_kind_of_run(self) -> None:
        text, _ = output()
        self.assertIn('| pull request | `rust / test` | 0 | 0 | 1 | - | - | 14.0 |', text)
        self.assertIn('| train | `rust / test` | 1 | 0 | 0 | 6.0 | - | - |', text)
        self.assertIn('| main push | `rust / test` | 0 | 1 | 0 | - | 5.0 | - |', text)

    def test_only_a_successful_job_that_took_the_least_minutes_has_its_log_read(self) -> None:
        _, logs = output()
        self.assertEqual(sorted(logs.read), [11, 21, 31], 'not `changes` (under a minute) and not the job that failed')
        _, logs = output('--least', '10')
        self.assertEqual(logs.read, [11])

    def test_the_json_names_each_job(self) -> None:
        answer = json.loads(output('--json')[0])
        self.assertEqual([(one['kind'], one['case'], one['minutes']) for one in answer['jobs']], [('pull request', 'none', 14.0), ('train', 'exact', 6.0), ('main push', 'fallback', 5.0)])

    def test_a_sample_of_one_reads_one_run_of_each_kind(self) -> None:
        _, logs = output('--sample', '1')
        self.assertEqual(sorted(logs.read), [11, 21, 31])


class AFakeGhThatCannotGiveOneRunsJobs(FakeGh):
    def get(self, path: str):
        if '/runs/1/jobs' in path:
            raise subprocess.CalledProcessError(1, ['gh', 'api'], stderr='gh: Server Error (HTTP 502)')
        return super().get(path)


class TheRunGitHubCannotAnswerFor(unittest.TestCase):
    def output(self, *argv: str) -> tuple[str, FakeLogs]:
        out, logs = io.StringIO(), FakeLogs()
        mc.main(['--repo', REPO, *argv], gh=AFakeGhThatCannotGiveOneRunsJobs(), logs=logs, now=NOW, out=out)
        return out.getvalue(), logs

    def test_it_is_left_out_and_the_others_are_counted(self) -> None:
        text, logs = self.output()
        self.assertEqual(sorted(logs.read), [21, 31])
        self.assertIn('2 runs read, 2 jobs with a cache. 1 runs are left out: GitHub could not give their jobs.', text)
        self.assertNotIn('| pull request |', text)

    def test_the_json_counts_the_runs_read_and_the_runs_left_out(self) -> None:
        answer = json.loads(self.output('--json')[0])
        self.assertEqual((answer['runs'], answer['leftOut']), (2, 1))

    def test_a_report_asked_without_a_count_of_runs_left_out_says_none_are(self) -> None:
        self.assertNotIn('left out', mc.report([], REPO, NOW, NOW, 0))

    def test_a_report_with_none_left_out_says_nothing_of_it(self) -> None:
        text, _ = output()
        self.assertNotIn('left out', text)
        self.assertIn('3 runs read, 3 jobs with a cache.', text)


class GitHubThroughGh:
    """Stands in for `subprocess.run` of `gh api`: each call is counted and answered from the fakes of this file."""

    def __init__(self) -> None:
        self.commands: list[list[str]] = []

    def __call__(self, command, **_):
        self.commands.append(command)
        path = command[-1]
        if '/logs' in path:
            return subprocess.CompletedProcess(command, 0, stdout=LOGS[int(path.split('/jobs/')[1].split('/')[0])], stderr='')
        return subprocess.CompletedProcess(command, 0, stdout=json.dumps(FakeGh().get(path)), stderr='')


class TheBoundOnCalls(unittest.TestCase):
    def run_main(self, *argv: str) -> tuple[dict, GitHubThroughGh]:
        asked, out = GitHubThroughGh(), io.StringIO()
        with tempfile.TemporaryDirectory() as folder, mock.patch('subprocess.run', asked):
            mc.main(['--repo', REPO, '--json', '--cache', folder, *argv], now=NOW, out=out)
        return json.loads(out.getvalue()), asked

    def test_no_call_passes_the_bound_and_what_was_read_is_called_partial(self) -> None:
        for most in (1, 3, 6, 8):
            answer, asked = self.run_main('--max-calls', str(most))
            self.assertLessEqual(len(asked.commands), most)
            self.assertEqual((answer['calls'], answer['maxCalls'], answer['partial']), (len(asked.commands), most, True))

    def test_a_count_that_needed_no_more_is_whole_and_says_how_many_calls_it_made(self) -> None:
        answer, asked = self.run_main('--max-calls', '300')
        self.assertEqual((answer['partial'], answer['stoppedWhile'], answer['calls']), (False, None, len(asked.commands)))
        self.assertEqual(self.run_main('--max-calls', str(answer['calls']))[0]['partial'], False, 'a bound that is met exactly is not passed')
        self.assertEqual(answer['runs'], 3)

    def test_the_text_report_says_it_is_partial_first_and_how_far_it_got(self) -> None:
        out = io.StringIO()
        with tempfile.TemporaryDirectory() as folder, mock.patch('subprocess.run', GitHubThroughGh()):
            mc.main(['--repo', REPO, '--cache', folder, '--max-calls', '5'], now=NOW, out=out)
        lines = out.getvalue().splitlines()
        self.assertTrue(lines[2].startswith('**Partial: stopped after 5 of the 5 calls allowed, '), lines[2])
        self.assertIn('Calls to GitHub: 5 of at most 5', out.getvalue())

    def test_a_bound_that_stops_the_list_of_runs_reads_no_run(self) -> None:
        answer, _ = self.run_main('--max-calls', '2')
        self.assertEqual((answer['partial'], answer['runs'], answer['stoppedWhile']), (True, 0, 'while it listed the runs'))


class TheKeptAnswers(unittest.TestCase):
    def test_the_jobs_of_a_run_are_asked_for_once_and_kept_for_a_recount(self) -> None:
        gh = FakeGh()
        counts = []
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(mc, 'Gh', lambda calls=None: gh):
            for _ in range(2):
                mc.main(['--repo', REPO, '--cache', folder], logs=FakeLogs(), now=NOW, out=io.StringIO())
                counts.append((len([path for path in gh.asked if '/jobs?' in path]), len([path for path in gh.asked if '/runs?' in path])))
        self.assertEqual(counts[0][0], 3, 'one call for each of the three runs')
        self.assertEqual(counts[1][0], 3, 'a recount asks for no run again')
        self.assertGreater(counts[1][1], counts[0][1], 'the lists of runs are asked for again')

    def test_the_answer_for_a_job_is_read_from_the_folder_the_second_time(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            logs = mc.Logs(Path(folder))
            path = Path(folder) / 'acme_app-5.json'
            path.parent.mkdir(exist_ok=True)
            path.write_text(json.dumps([['fallback', 'k']]))
            self.assertEqual(logs.hits(REPO, 5), [mc.Hit('fallback', 'k')])


if __name__ == '__main__':
    unittest.main()
