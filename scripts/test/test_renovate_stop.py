"""A Renovate branch that is red the same way twice stops being rebased (scripts/ci/renovate_stop.py, the `renovate-stop` job of pr.yml, agency#2540)."""
from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import renovate_stop as stop  # noqa: E402

REPO = 'acme/app'
BRANCH = 'renovate/lib-1.x'
CURRENT_RUN, PREVIOUS_RUN = 200, 100
CURRENT_SHA, PREVIOUS_SHA = 'bbb', 'aaa'
GRADLE_LOG = (
    '2026-12-05T10:00:00.0000000Z > Task :inbox:checkDebugAarMetadata FAILED\n'
    '2026-12-05T10:00:00.1000000Z * What went wrong:\n'
    "2026-12-05T10:00:00.2000000Z Execution failed for task ':inbox:checkDebugAarMetadata'.\n"
    '2026-12-05T10:00:00.3000000Z > 22 issues were found when checking AAR metadata\n'
    '2026-12-05T10:00:00.4000000Z ##[error]Process completed with exit code 1.\n'
)


def job(name: str, conclusion: str, step: str = 'Build', job_id: int = 1) -> dict:
    return {'id': job_id, 'name': name, 'conclusion': conclusion, 'steps': [{'name': 'Set up job', 'conclusion': 'success'}, {'name': step, 'conclusion': conclusion}]}


def run_of(run_id: int, sha: str, created: str, status: str = 'completed', path: str = '.github/workflows/pr.yml', repository: str = REPO, pulls: tuple[int, ...] = (7,)) -> dict:
    return {'id': run_id, 'path': path, 'head_sha': sha, 'created_at': created, 'status': status, 'conclusion': 'failure',
            'head_repository': {'full_name': repository}, 'pull_requests': [{'number': number} for number in pulls]}


class FakeGh:
    """The answers of the endpoints the script reads, and what it wrote."""

    def __init__(self, current: list[dict], previous: list[dict] | None, main_conclusions: list[str] = ('success',), labels: list[str] = ('dependencies',), log: str = GRADLE_LOG) -> None:
        self.jobs = {CURRENT_RUN: current, PREVIOUS_RUN: previous}
        self.main = [{'conclusion': conclusion, 'created_at': f'2026-12-05T0{index}:00:00Z'} for index, conclusion in enumerate(main_conclusions)]
        self.old_main: list[dict] = []
        self.labels = list(labels)
        self.log = log
        self.written: list[tuple[str, str, dict]] = []

    def runs_of_the_branch(self) -> list[dict]:
        runs = [run_of(CURRENT_RUN, CURRENT_SHA, '2026-12-05T10:10:00Z', 'in_progress')]
        if self.jobs[PREVIOUS_RUN] is not None:
            runs += [run_of(PREVIOUS_RUN, PREVIOUS_SHA, '2026-12-05T10:00:00Z'), run_of(50, 'zzz', '2026-12-05T09:00:00Z', path='.github/workflows/criteria.yml')]
        return runs

    def get(self, path: str):
        if '/actions/workflows/main.yml/runs' in path:
            return {'workflow_runs': self.main}
        if '/actions/workflows/ci.yml/runs' in path:
            return {'workflow_runs': self.old_main}
        if '/actions/runs?' in path:
            return {'workflow_runs': self.runs_of_the_branch()}
        if '/issues/' in path:
            return {'labels': [{'name': name} for name in self.labels]}
        raise AssertionError(path)

    def pages(self, path: str, key: str | None = None) -> list:
        run_id = int(path.split('/runs/')[1].split('/')[0])
        return self.jobs[run_id]

    def text(self, path: str) -> str:
        return self.log

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        self.written.append((method, path, fields or {}))


def decide(gh: FakeGh) -> str:
    return stop.run(gh, REPO, '7', str(CURRENT_RUN), BRANCH, CURRENT_SHA)


INBOX = 'area-android-inbox / compose-inbox'
RED_BUILD = [job(INBOX, 'failure', 'Build and test the Compose inbox and app', 11), job('area-repo / words', 'success', 'x', 12)]


class TheDecision(unittest.TestCase):
    def test_the_same_job_failing_in_the_same_step_on_two_pushes_stops_the_branch(self) -> None:
        gh = FakeGh(RED_BUILD, RED_BUILD)
        self.assertTrue(decide(gh).startswith('labeled stop-updating'))
        label, comment = gh.written
        self.assertEqual(label, ('POST', f'repos/{REPO}/issues/7/labels', {'labels[]': 'stop-updating'}))
        self.assertEqual(comment[1], f'repos/{REPO}/issues/7/comments')

    def test_a_first_failure_is_left_to_renovate(self) -> None:
        gh = FakeGh(RED_BUILD, None)
        self.assertEqual(decide(gh), 'a first push: nothing to compare with')
        self.assertEqual(gh.written, [])

    def test_another_job_or_another_step_than_the_previous_push_is_left_to_renovate(self) -> None:
        for previous in ([job('area-android-inbox / mock-webview', 'failure', 'Build and test the Compose inbox and app', 21)], [job(INBOX, 'failure', 'Another step', 22)],
                         [job(INBOX, 'success', 'Build and test the Compose inbox and app', 23)]):
            with self.subTest(previous=previous):
                gh = FakeGh(RED_BUILD, previous)
                decide(gh)
                self.assertEqual(gh.written, [])

    def test_a_job_that_only_reports_does_not_stop_it(self) -> None:
        advisory = [job('area-desktop-mutants / mutants (mutants)', 'failure', 'Run', 31), job('area-mutation-rust / mutation-rust (0/1)', 'failure', 'Run', 32)]
        gh = FakeGh(advisory, advisory)
        self.assertEqual(decide(gh), 'no judged job failed in this run')
        self.assertEqual(gh.written, [])

    def test_a_red_main_is_a_reason_outside_the_change(self) -> None:
        for conclusions in (['success', 'failure'], ['failure']):
            gh = FakeGh(RED_BUILD, RED_BUILD, main_conclusions=conclusions)
            decide(gh)
            self.assertEqual(gh.written, [], conclusions)
        gh = FakeGh(RED_BUILD, RED_BUILD, main_conclusions=['failure', 'success'])
        self.assertTrue(decide(gh).startswith('labeled'), 'the newest run of main says it, not an older one')

    def test_the_newest_run_of_main_is_read_under_either_name_of_its_workflow(self) -> None:
        gh = FakeGh(RED_BUILD, RED_BUILD, main_conclusions=['success'])
        gh.old_main = [{'conclusion': 'failure', 'created_at': '2026-12-05T05:00:00Z'}]
        decide(gh)
        self.assertEqual(gh.written, [], 'the red run of the old name is the newest')
        gh = FakeGh(RED_BUILD, RED_BUILD, main_conclusions=['success'])
        gh.old_main = [{'conclusion': 'failure', 'created_at': '2026-12-04T05:00:00Z'}]
        self.assertTrue(decide(gh).startswith('labeled'), 'an older red run of the old name does not say it')

    def test_a_branch_that_has_the_label_is_not_labeled_or_commented_again(self) -> None:
        gh = FakeGh(RED_BUILD, RED_BUILD, labels=['dependencies', 'stop-updating'])
        decide(gh)
        self.assertEqual(gh.written, [])

    def test_the_run_of_a_title_edit_is_not_the_previous_push(self) -> None:
        runs = [run_of(1, CURRENT_SHA, '2026-12-05T10:05:00Z'), run_of(3, 'ccc', '2026-12-05T10:01:00Z', 'in_progress')]
        self.assertIsNone(stop.previous_run(runs, CURRENT_SHA, REPO, '7'))
        runs += [run_of(4, PREVIOUS_SHA, '2026-12-05T09:00:00Z'), run_of(5, 'ddd', '2026-12-05T09:30:00Z')]
        self.assertEqual(stop.previous_run(runs, CURRENT_SHA, REPO, '7')['id'], 5, 'the newest earlier push')

    def test_only_runs_of_this_repositorys_pr_yml_for_this_pull_request_count(self) -> None:
        others = [
            run_of(10, 'e1', '2026-12-05T10:08:00Z', repository='someone/app'),
            run_of(11, 'e2', '2026-12-05T10:07:00Z', path='.github/workflows/criteria.yml'),
            run_of(12, 'e3', '2026-12-05T10:06:00Z', path='.github/workflows/other/pr.yml'),
            run_of(13, 'e4', '2026-12-05T10:05:00Z', pulls=(8,)),
            run_of(14, 'e5', '2026-12-05T10:04:00Z', pulls=()),
            {**run_of(15, 'e6', '2026-12-05T10:03:00Z'), 'head_repository': None},
        ]
        self.assertIsNone(stop.previous_run(others, CURRENT_SHA, REPO, '7'))
        own = run_of(16, PREVIOUS_SHA, '2026-12-05T09:00:00Z', pulls=(3, 7))
        self.assertEqual(stop.previous_run(others + [own], CURRENT_SHA, REPO, '7')['id'], 16)

    def test_a_run_of_another_repository_on_the_same_branch_does_not_make_a_first_failure_the_second(self) -> None:
        gh = FakeGh(RED_BUILD, RED_BUILD)
        gh.runs_of_the_branch = lambda: [run_of(CURRENT_RUN, CURRENT_SHA, '2026-12-05T10:10:00Z', 'in_progress'), run_of(PREVIOUS_RUN, PREVIOUS_SHA, '2026-12-05T10:00:00Z', repository='someone/app')]
        self.assertEqual(decide(gh), 'a first push: nothing to compare with')
        self.assertEqual(gh.written, [])

    def test_the_label_names_only_the_failures_that_repeat(self) -> None:
        current = [job(INBOX, 'failure', 'Build and test the Compose inbox and app', 11), job('area-rust / test', 'failure', 'Run cargo clippy', 13)]
        gh = FakeGh(current, [job(INBOX, 'failure', 'Build and test the Compose inbox and app', 41)])
        self.assertEqual(decide(gh), 'labeled stop-updating: area-android-inbox / compose-inbox / Build and test the Compose inbox and app')
        self.assertNotIn('area-rust', gh.written[1][2]['body'])


class TheComment(unittest.TestCase):
    def body(self, log: str) -> str:
        gh = FakeGh(RED_BUILD, RED_BUILD, log=log)
        decide(gh)
        return gh.written[1][2]['body']

    def test_it_names_the_job_the_step_the_first_error_the_run_and_how_to_undo_it(self) -> None:
        body = self.body(GRADLE_LOG)
        for text in ('`area-android-inbox / compose-inbox`', 'step `Build and test the Compose inbox and app`', "Execution failed for task ':inbox:checkDebugAarMetadata'.",
                     '22 issues were found', f'https://github.com/{REPO}/actions/runs/{CURRENT_RUN}', 'remove the `stop-updating` label', 'Nothing removes the label by itself'):
            self.assertIn(text, body)
        self.assertNotIn('Process completed', body, 'the line that only says a step ended')

    def test_a_line_of_the_log_cannot_leave_its_code_block_or_start_a_command(self) -> None:
        body = self.body('error: ``` ::set-output name=a::b\x1b[31m `rm` @everyone\u2028next\n')
        self.assertEqual(body.count('```'), 2, 'one code block, which the log cannot close')
        self.assertNotIn('\x1b', body)
        self.assertNotIn(' ', body)

    def test_the_controls_that_change_how_a_line_reads_are_removed(self) -> None:
        marks = '\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069'
        body = self.body(f'error: a{marks}b\n')
        for mark in marks:
            self.assertNotIn(mark, body)
        self.assertIn('error: a         b', body)

    def test_a_log_with_no_error_line_says_so(self) -> None:
        self.assertIn('no error line found', self.body('2026-12-05T10:00:00.0000000Z all fine\n'))

    def test_the_first_error_of_each_kind_of_log(self) -> None:
        self.assertEqual(stop.first_error('2026-12-05T10:00:00.0000000Z error[E0425]: cannot find value `ENOATTR`\n   --> a.rs:1\n'), ["error[E0425]: cannot find value 'ENOATTR'", '--> a.rs:1'])
        self.assertEqual(stop.first_error('##[error]no repository served the jar\n##[error]Process completed with exit code 1.\n'), ['##[error]no repository served the jar'])
        self.assertEqual(stop.first_error('FAIL: a download that matches its pin is kept\n'), ['FAIL: a download that matches its pin is kept'])
        self.assertEqual(stop.first_error('nothing\n'), [])
        self.assertEqual(stop.first_error('2026-12-05T10:00:00.0000000Z \x1b[1m\x1b[31merror\x1b[0m: boom\n'), ['error: boom'], 'a log with colors')

    def test_a_long_line_is_cut(self) -> None:
        self.assertEqual(len(stop.safe('x' * 1000)), stop.SHOWN_WIDTH)


class TheSettingsThisRepositoryOwns(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.job = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr.yml').read_text())['jobs']['renovate-stop']

    def test_renovate_stops_updating_a_branch_for_the_label_the_script_puts_on(self) -> None:
        self.assertEqual(json.loads((ROOT / 'renovate.json').read_text())['stopUpdatingLabel'], stop.STOP_LABEL)

    def test_the_job_runs_after_pr_result_only_for_a_renovate_pull_request_whose_result_is_red_and_not_for_a_title_edit(self) -> None:
        self.assertEqual(self.job['needs'], 'pr-result')
        condition = self.job['if']
        for text in ("github.event_name == 'pull_request'", "github.event.pull_request.user.login == 'renovate[bot]'", "needs.pr-result.result == 'failure'",
                     "!(github.event.action == 'edited' && !github.event.changes.base)"):
            self.assertIn(text, condition)
        self.assertTrue(condition.startswith('${{ always() && '), 'a failed pr-result would otherwise skip it')

    def test_the_job_may_write_labels_and_comments_and_read_runs_and_nothing_else_and_runs_hosted(self) -> None:
        self.assertEqual(self.job['permissions'], {'contents': 'read', 'actions': 'read', 'pull-requests': 'write'})
        self.assertRegex(self.job['runs-on'], r'^ubuntu-(latest|\d\d\.\d\d)$', 'a job that writes is not one for the runners on freccia (docs/ci-runners.md)')

    def test_the_job_runs_no_action_since_its_file_comes_from_the_pull_request_and_the_job_holds_a_token_that_writes(self) -> None:
        for step in self.job['steps']:
            with self.subTest(step=step.get('name')):
                self.assertNotIn('uses', step)
                self.assertIn('run', step)

    def test_the_script_that_runs_is_the_default_branchs_and_the_branch_name_comes_through_the_environment(self) -> None:
        steps = self.job['steps']
        self.assertIn('git checkout -q --detach FETCH_HEAD^1', ' '.join(step.get('run', '') for step in steps))
        step = next(step for step in steps if 'renovate_stop.py' in step.get('run', ''))
        self.assertEqual(step['run'], 'python3 -I -B scripts/ci/renovate_stop.py')
        self.assertEqual(set(step['env']), {'GH_TOKEN', 'REPO', 'PR', 'RUN_ID', 'HEAD_BRANCH', 'HEAD_SHA'})


if __name__ == '__main__':
    unittest.main()
