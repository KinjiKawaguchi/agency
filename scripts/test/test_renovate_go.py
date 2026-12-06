"""A pull request of Renovate that has passed is given the go that an author gives at green (scripts/ci/renovate_go.py, agency#2588)."""
from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import renovate_go as go  # noqa: E402

REPO = 'acme/app'
HEAD = 'a1b2c3d4e5f60718293a4b5c6d7e8f9012345678'
OTHER_HEAD = 'ffffffff00000000000000000000000000000000'


def pull(**changes) -> dict:
    base = {'state': 'open', 'draft': False, 'user': {'login': 'renovate[bot]'}, 'labels': [{'name': 'dependencies'}, {'name': 'merge-by-queue'}],
            'head': {'ref': 'renovate/lib-1.x', 'sha': HEAD, 'repo': {'full_name': REPO}}}
    return {**base, **changes}


def commit(login: str = 'renovate[bot]', verified: bool = True, sha: str = '1111111122222222') -> dict:
    return {'sha': sha, 'author': {'login': login}, 'commit': {'verification': {'verified': verified}}}


def check(name: str = 'pr-result', status: str = 'completed', conclusion: str | None = 'success', started: str = '2026-12-06T10:00:00Z', app: str = 'github-actions') -> dict:
    return {'name': name, 'status': status, 'conclusion': conclusion, 'started_at': started, 'app': {'slug': app}}


class FakeGh:
    def __init__(self, pull_request: dict | None = None, commits: list[dict] | None = None, checks: list[dict] | None = None, comments: list[dict] | None = None) -> None:
        self.pull = pull_request or pull()
        self.commits = [commit()] if commits is None else commits
        self.checks = [check()] if checks is None else checks
        self.comments = comments or []
        self.written: list[tuple[str, str, dict]] = []
        self.head_after_read: str | None = None

    def get(self, path: str):
        assert path == f'repos/{REPO}/pulls/7', path
        if self.head_after_read is not None and getattr(self, 'read_once', False):
            return {**self.pull, 'head': {**self.pull['head'], 'sha': self.head_after_read}}
        self.read_once = True
        return self.pull

    def pages(self, path: str, key: str | None = None) -> list:
        if '/commits?' in path and '/pulls/' in path:
            return self.commits
        if '/check-runs' in path:
            assert key == 'check_runs'
            return self.checks
        if '/comments' in path:
            return self.comments
        raise AssertionError(path)

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        self.written.append((method, path, fields or {}))


def run(gh: FakeGh) -> str:
    return go.run(gh, REPO, '7')


class TheGo(unittest.TestCase):
    def test_a_pull_request_that_has_passed_gets_a_comment_that_names_the_head_and_then_the_label(self) -> None:
        gh = FakeGh()
        self.assertEqual(run(gh), 'go given at a1b2c3d4')
        comment, label = gh.written
        self.assertEqual(comment[:2], ('POST', f'repos/{REPO}/issues/7/comments'))
        self.assertIn('go at a1b2c3d4', comment[2]['body'])
        self.assertIn(go.marker(HEAD), comment[2]['body'])
        self.assertEqual(label, ('POST', f'repos/{REPO}/issues/7/labels', {'labels[]': 'merge-ready'}))

    def test_a_head_that_has_the_label_from_an_earlier_go_loses_it_before_the_comment_and_the_new_label_goes_on_last(self) -> None:
        gh = FakeGh(pull(labels=[{'name': 'merge-by-queue'}, {'name': 'merge-ready'}]))
        run(gh)
        self.assertEqual([(method, path.rsplit('/', 1)[-1]) for method, path, _ in gh.written], [('DELETE', 'merge-ready'), ('POST', 'comments'), ('POST', 'labels')])

    def test_the_go_given_for_this_head_is_not_given_again_and_a_new_head_gets_one(self) -> None:
        given = {'user': {'login': 'github-actions[bot]'}, 'body': go.go_comment(HEAD)}
        gh = FakeGh(pull(labels=[{'name': 'merge-by-queue'}, {'name': 'merge-ready'}]), comments=[given])
        self.assertIn('given already', run(gh))
        self.assertEqual(gh.written, [])
        older = {'user': {'login': 'github-actions[bot]'}, 'body': go.go_comment(OTHER_HEAD)}
        self.assertTrue(run(FakeGh(comments=[older])).startswith('go given'))

    def test_a_comment_whose_label_never_went_on_is_given_again(self) -> None:
        # a run cancelled between the comment and the label leaves the comment alone
        given = {'user': {'login': 'github-actions[bot]'}, 'body': go.go_comment(HEAD)}
        self.assertTrue(run(FakeGh(comments=[given])).startswith('go given'))

    def test_a_marker_in_a_comment_of_a_person_is_not_a_go_given(self) -> None:
        forged = {'user': {'login': 'someone'}, 'body': go.go_comment(HEAD)}
        self.assertTrue(run(FakeGh(comments=[forged])).startswith('go given'))

    def test_the_head_moving_while_it_is_read_gives_nothing(self) -> None:
        gh = FakeGh()
        gh.head_after_read = OTHER_HEAD
        self.assertEqual(run(gh), 'no go: the head moved while it was read')
        self.assertEqual(gh.written, [])


class TheConditions(unittest.TestCase):
    def refused(self, gh: FakeGh, reason: str) -> None:
        message = run(gh)
        self.assertTrue(message.startswith('no go:'), message)
        self.assertIn(reason, message)
        self.assertEqual(gh.written, [])

    def test_a_pull_request_that_is_closed_or_a_draft_is_refused(self) -> None:
        self.refused(FakeGh(pull(state='closed')), 'not open')
        self.refused(FakeGh(pull(draft=True)), 'draft')

    def test_a_pull_request_that_is_not_a_branch_of_renovate_is_refused(self) -> None:
        self.refused(FakeGh(pull(user={'login': 'someone'})), 'not a branch of Renovate')
        self.refused(FakeGh(pull(head={'ref': 'feat/x', 'sha': HEAD, 'repo': {'full_name': REPO}})), 'not a branch of Renovate')
        self.refused(FakeGh(pull(head={'ref': 'renovate/x', 'sha': HEAD, 'repo': {'full_name': 'someone/app'}})), 'not in this repository')
        self.refused(FakeGh(pull(head={'ref': 'renovate/x', 'sha': HEAD, 'repo': None})), 'not in this repository')

    def test_the_labels_that_hold_a_pull_request_back_are_refused(self) -> None:
        for label in ('hold', 'stop-updating'):
            with self.subTest(label=label):
                self.refused(FakeGh(pull(labels=[{'name': 'merge-by-queue'}, {'name': label}])), f'the label {label}')

    def test_a_pull_request_that_renovate_would_not_merge_is_refused(self) -> None:
        self.refused(FakeGh(pull(labels=[{'name': 'dependencies'}, {'name': 'major'}])), 'merge-by-queue')

    def test_a_commit_that_is_not_renovates_or_not_signed_by_github_is_refused(self) -> None:
        self.refused(FakeGh(commits=[commit(), commit(login='someone', sha='2222222233333333')]), 'commit 22222222')
        self.refused(FakeGh(commits=[commit(verified=False)]), 'commit 11111111')
        self.refused(FakeGh(commits=[{'sha': '3333333344444444', 'author': None, 'commit': {}}]), 'commit 33333333')
        self.refused(FakeGh(commits=[]), 'no commits')

    def test_a_result_that_has_not_passed_at_the_head_is_refused(self) -> None:
        for checks in ([], [check(conclusion='failure')], [check(status='in_progress', conclusion=None)], [check(name='other')], [check(app='someone')]):
            with self.subTest(checks=checks):
                self.refused(FakeGh(checks=checks), 'pr-result has not passed')

    def test_the_newest_result_of_the_head_counts_since_an_edit_writes_another(self) -> None:
        self.assertTrue(run(FakeGh(checks=[check(conclusion='failure', started='2026-12-06T09:00:00Z'), check(started='2026-12-06T10:00:00Z')])).startswith('go given'))
        self.refused(FakeGh(checks=[check(started='2026-12-06T09:00:00Z'), check(conclusion='failure', started='2026-12-06T10:00:00Z')]), 'pr-result has not passed')

    def test_every_reason_is_said_not_only_the_first(self) -> None:
        message = run(FakeGh(pull(draft=True, labels=[{'name': 'hold'}]), commits=[commit(login='someone')], checks=[]))
        for text in ('draft', 'the label hold', 'merge-by-queue', 'commit 11111111', 'pr-result has not passed'):
            self.assertIn(text, message)

    def test_a_number_that_is_not_one_is_refused_before_it_is_read(self) -> None:
        gh = FakeGh()
        self.assertIn('not a pull request number', go.run(gh, REPO, '7/../../x'))
        self.assertEqual(gh.written, [])


class TheSettingsThisRepositoryOwns(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.renovate = json.loads((ROOT / 'renovate.json').read_text())
        cls.pr_job = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr.yml').read_text())['jobs']['renovate-go']
        cls.workflow = yaml.safe_load((ROOT / '.github' / 'workflows' / 'renovate-go.yml').read_text())
        cls.label_job = cls.workflow['jobs']['renovate-go']

    def test_renovate_puts_on_the_label_the_script_asks_for_and_does_not_merge_nor_rebase_a_branch_that_is_waiting(self) -> None:
        self.assertEqual(self.renovate['automergeType'], 'label')
        self.assertEqual(self.renovate['automergeLabel'], go.MERGE_LABEL)
        self.assertIs(self.renovate['platformAutomerge'], False)
        self.assertEqual(self.renovate['rebaseWhen'], 'conflicted', 'a rebase by Renovate gives the branch a new head and voids the go')

    def test_the_labels_that_hold_a_branch_back_are_the_ones_renovate_and_the_team_use(self) -> None:
        self.assertEqual(self.renovate['stopUpdatingLabel'], 'stop-updating')
        self.assertIn(self.renovate['stopUpdatingLabel'], go.HELD_LABELS)

    def test_the_job_of_pr_yml_runs_after_a_passed_result_of_a_renovate_pull_request_and_not_for_a_title_edit(self) -> None:
        self.assertEqual(self.pr_job['needs'], 'pr-result')
        condition = self.pr_job['if']
        for text in ("github.event_name == 'pull_request'", "github.event.pull_request.user.login == 'renovate[bot]'", "needs.pr-result.result == 'success'",
                     "!(github.event.action == 'edited' && !github.event.changes.base)"):
            self.assertIn(text, condition)
        self.assertTrue(condition.startswith('${{ always() && '))

    def test_the_workflow_runs_when_renovate_puts_the_label_on_and_for_that_label_only(self) -> None:
        self.assertEqual(self.workflow.get('on', self.workflow.get(True)), {'pull_request': {'types': ['labeled']}})
        condition = self.label_job['if']
        for text in (f"github.event.label.name == '{go.MERGE_LABEL}'", "github.event.sender.login == 'renovate[bot]'", "github.event.pull_request.user.login == 'renovate[bot]'"):
            self.assertIn(text, condition)

    def test_both_jobs_hold_the_token_that_writes_only_for_the_pull_request_and_run_no_action(self) -> None:
        for name, job in (('pr.yml', self.pr_job), ('renovate-go.yml', self.label_job)):
            with self.subTest(job=name):
                self.assertEqual(job['permissions'], {'contents': 'read', 'checks': 'read', 'pull-requests': 'write'})
                self.assertRegex(job['runs-on'], r'^ubuntu-(latest|\d\d\.\d\d)$', 'a job that writes is not one for the runners on freccia (docs/ci-runners.md)')
                self.assertTrue(all('uses' not in step for step in job['steps']), 'the token writes to the pull request, and the file comes from it')
                run_step = next(step for step in job['steps'] if 'renovate_go.py' in step.get('run', ''))
                self.assertEqual(run_step['run'], 'python3 -I -B scripts/ci/renovate_go.py')
                self.assertEqual(set(run_step['env']), {'GH_TOKEN', 'REPO', 'PR'})
                self.assertIn('FETCH_HEAD^1', ' '.join(step.get('run', '') for step in job['steps']), 'the script is the default branch\'s: the first parent of the merge commit')

    def test_the_workflow_grants_nothing_at_its_top(self) -> None:
        self.assertEqual(self.workflow['permissions'], {})

    def test_the_two_share_one_group_for_a_pull_request_so_that_they_never_write_at_once(self) -> None:
        group = 'renovate-go-${{ github.event.pull_request.number }}'
        self.assertEqual(self.workflow['concurrency'], {'group': group, 'cancel-in-progress': True})
        self.assertEqual(self.pr_job['concurrency'], {'group': group, 'cancel-in-progress': False})


if __name__ == '__main__':
    unittest.main()
