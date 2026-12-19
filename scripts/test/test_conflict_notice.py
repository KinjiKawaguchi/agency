"""A pull request that conflicts with main is told to its owner once per head (scripts/ci/conflict_notice.py, agency#3258)."""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import contextlib
import io
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import conflict_notice as notice  # noqa: E402

REPO = 'acme/app'
WORKFLOW = ROOT / '.github' / 'workflows' / 'conflict-notice.yml'
QUIET_GIT = {'GIT_CONFIG_GLOBAL': os.devnull, 'GIT_CONFIG_SYSTEM': os.devnull, 'GIT_AUTHOR_NAME': 't', 'GIT_AUTHOR_EMAIL': 't@example.com',
             'GIT_COMMITTER_NAME': 't', 'GIT_COMMITTER_EMAIL': 't@example.com'}


def git(path: str, *args: str) -> str:
    return subprocess.run(['git', '-C', path, *args], check=True, capture_output=True, text=True, env={**os.environ, **QUIET_GIT}).stdout.strip()


class Origin:
    """GitHub's side: main, and each pull request's head under refs/pull/<n>/head."""

    def __init__(self, path: str) -> None:
        self.path = path
        os.mkdir(path)
        git(path, 'init', '-q', '-b', 'main')
        self.commit({'app.txt': 'one\n', 'docs.md': 'one\n', 'other.txt': 'one\n'})

    def commit(self, files: dict[str, str]) -> str:
        for name, content in files.items():
            (Path(self.path) / name).write_text(content)
        git(self.path, 'add', '--', *files)
        git(self.path, 'commit', '-q', '-m', 'change')
        return git(self.path, 'rev-parse', 'HEAD')

    def pull_request(self, number: int, files: dict[str, str]) -> str:
        """The head of a branch cut from main with one commit, under the pull request's ref; main stays where it is."""
        git(self.path, 'checkout', '-q', '-b', f'work-{number}', 'main')
        head = self.commit(files)
        git(self.path, 'checkout', '-q', 'main')
        git(self.path, 'update-ref', f'refs/pull/{number}/head', head)
        return head


def pull(number: int, sha: str, **changes) -> dict:
    base = {'number': number, 'draft': False, 'user': {'login': 'alice'}, 'body': 'Why.\n\nOwner: AgencyOps\n',
            'head': {'ref': f'feat/work-{number}', 'sha': sha}, 'base': {'ref': 'main'}}
    return {**base, **changes}


class FakeGh:
    """The API: the open pull requests, and the comments of each, the ones written here included."""

    def __init__(self, pulls: list[dict], comments: dict[int, list[dict]] | None = None) -> None:
        self.pulls = pulls
        self.comments = comments or {}
        self.written: list[tuple[str, str, dict]] = []

    def pages(self, path: str, key: str | None = None) -> list:
        if path == f'repos/{REPO}/pulls?state=open&base=main&per_page=100':
            return self.pulls
        for number, comments in self.comments.items():
            if path == f'repos/{REPO}/issues/{number}/comments?per_page=100':
                return comments
        for number in {each['number'] for each in self.pulls}:
            if path == f'repos/{REPO}/issues/{number}/comments?per_page=100':
                return []
        raise AssertionError(path)

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        self.written.append((method, path, fields or {}))
        number = int(path.split('/')[-2])
        self.comments.setdefault(number, []).append({'user': {'login': 'github-actions[bot]'}, 'body': (fields or {})['body']})


class Fixture(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.origin = Origin(os.path.join(folder.name, 'origin'))
        self.clone_path = os.path.join(folder.name, 'clone')

    def main_moves(self, files: dict[str, str]) -> str:
        """A merge into main, then the workflow's clone of main as it is now."""
        sha = self.origin.commit(files)
        subprocess.run(['git', 'clone', '-q', f'file://{self.origin.path}', self.clone_path], check=True, capture_output=True, env={**os.environ, **QUIET_GIT})
        return sha

    def notify(self, gh: FakeGh, main_sha: str) -> tuple[list[str], bool]:
        return notice.run(gh, notice.Git(self.clone_path), REPO, main_sha)


class Conflicts(Fixture):
    def test_a_pull_request_that_conflicts_after_a_merge_into_main_gets_one_notice_that_names_its_owner_and_the_files(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n', 'docs.md': 'mine\n', 'other.txt': 'one\nmore\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n', 'docs.md': 'theirs\n'})
        gh = FakeGh([pull(7, head)])
        log, failed = self.notify(gh, main_sha)
        self.assertFalse(failed)
        self.assertEqual(log, [f'#7: conflicts in 2 files, told AgencyOps at {head[:8]}'])
        [(method, path, fields)] = gh.written
        self.assertEqual((method, path), ('POST', f'repos/{REPO}/issues/7/comments'))
        body = fields['body']
        self.assertTrue(body.startswith(f'AgencyOps, the owner of this pull request: its head {head[:8]} conflicts with main at {main_sha[:8]}.'), body)
        self.assertIn('Files in conflict:\n- `app.txt`\n- `docs.md`\n', body)
        self.assertNotIn('other.txt', body)
        self.assertTrue(body.endswith(notice.marker(head)), body)

    def test_the_same_head_is_not_told_twice(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        gh = FakeGh([pull(7, head)])
        self.notify(gh, main_sha)
        log, failed = self.notify(gh, main_sha)
        self.assertEqual(len(gh.written), 1)
        self.assertEqual(log, [f'#7: conflicts, told already at {head[:8]}'])
        self.assertFalse(failed)

    def test_a_new_head_that_still_conflicts_is_told_again(self) -> None:
        old = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        head = self.origin.pull_request(8, {'app.txt': 'mine again\n'})
        git(self.origin.path, 'update-ref', 'refs/pull/7/head', head)
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        told_before = {'user': {'login': 'github-actions[bot]'}, 'body': f'earlier\n\n{notice.marker(old)}'}
        gh = FakeGh([pull(7, head)], {7: [told_before]})
        self.notify(gh, main_sha)
        self.assertEqual(len(gh.written), 1)

    def test_a_marker_written_by_someone_else_does_not_stand_for_a_notice(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        forged = {'user': {'login': 'mallory'}, 'body': notice.marker(head)}
        gh = FakeGh([pull(7, head)], {7: [forged, {'user': None, 'body': None}]})
        self.notify(gh, main_sha)
        self.assertEqual(len(gh.written), 1)

    def test_a_body_without_an_owner_line_names_the_author(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        gh = FakeGh([pull(7, head, body=None)])
        log, _ = self.notify(gh, main_sha)
        self.assertEqual(log, [f'#7: conflicts in 1 files, told alice at {head[:8]}'])
        self.assertTrue(gh.written[0][2]['body'].startswith('The body names no owner (no `Owner:` line), so this is for its author, alice: its head'))

    def test_only_the_first_files_are_listed(self) -> None:
        names = [f'f{index:02}.txt' for index in range(22)]
        self.origin.commit({name: 'one\n' for name in names})
        head = self.origin.pull_request(7, {name: 'mine\n' for name in names})
        main_sha = self.main_moves({name: 'theirs\n' for name in names})
        gh = FakeGh([pull(7, head)])
        self.notify(gh, main_sha)
        body = gh.written[0][2]['body']
        self.assertIn('- `f19.txt`\n- and 2 more\n', body)
        self.assertNotIn('f20.txt', body)

    def test_exactly_as_many_files_as_are_shown_have_no_line_for_more(self) -> None:
        names = [f'f{index:02}.txt' for index in range(20)]
        self.origin.commit({name: 'one\n' for name in names})
        head = self.origin.pull_request(7, {name: 'mine\n' for name in names})
        main_sha = self.main_moves({name: 'theirs\n' for name in names})
        gh = FakeGh([pull(7, head)])
        self.notify(gh, main_sha)
        self.assertNotIn('more', gh.written[0][2]['body'])


class NoNotice(Fixture):
    def test_a_draft_a_bots_pull_request_a_train_another_base_and_one_without_conflict_get_none(self) -> None:
        conflicting = self.origin.pull_request(1, {'app.txt': 'mine\n'})
        clean = self.origin.pull_request(5, {'other.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        gh = FakeGh([
            pull(1, conflicting, draft=True),
            pull(2, conflicting, user={'login': 'renovate[bot]'}),
            pull(3, conflicting, head={'ref': 'train/12', 'sha': conflicting}),
            pull(4, conflicting, base={'ref': 'release'}),
            pull(5, clean),
        ])
        log, failed = self.notify(gh, main_sha)
        self.assertEqual(gh.written, [])
        self.assertEqual(log, ['#1: left out, a draft', "#2: left out, a bot's", '#3: left out, a train', '#4: left out, not into main', '#5: merges with main'])
        self.assertFalse(failed)

    def test_a_head_that_moved_while_it_was_read_is_left_for_the_next_run(self) -> None:
        old = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        self.origin.pull_request(8, {'app.txt': 'newer\n'})
        git(self.origin.path, 'update-ref', 'refs/pull/7/head', git(self.origin.path, 'rev-parse', 'refs/pull/8/head'))
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        gh = FakeGh([pull(7, old)])
        log, failed = self.notify(gh, main_sha)
        self.assertEqual((gh.written, failed), ([], False))
        self.assertEqual(log, ['#7: left for the next run, its head moved while it was read'])

    def test_a_pull_request_that_cannot_be_fetched_fails_the_run_and_the_others_are_still_told(self) -> None:
        head = self.origin.pull_request(8, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        gh = FakeGh([pull(7, head), pull(8, head)])
        log, failed = self.notify(gh, main_sha)
        self.assertTrue(failed)
        self.assertTrue(log[0].startswith('#7: not checked: '), log)
        self.assertEqual(log[1], f'#8: conflicts in 1 files, told AgencyOps at {head[:8]}')

    def test_a_merge_git_cannot_make_fails_the_run(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        log, failed = self.notify(FakeGh([pull(7, head)]), '0' * 40)
        self.assertTrue(failed)
        self.assertTrue(log[0].startswith('#7: not checked: git merge-tree failed (1)'), log)

    def test_a_folder_that_is_no_repository_fails_the_merge(self) -> None:
        with tempfile.TemporaryDirectory() as folder, self.assertRaisesRegex(RuntimeError, r'git merge-tree failed \(128\)'):
            notice.Git(folder).conflicts('main', 'main')


class Main(Fixture):
    def main(self, gh: FakeGh, main_sha: str) -> tuple[int, str]:
        printed, clone = io.StringIO(), notice.Git(self.clone_path)
        with mock.patch.dict(os.environ, {'REPO': REPO, 'MAIN_SHA': main_sha}), mock.patch.object(notice, 'Gh', lambda: gh), \
                mock.patch.object(notice, 'Git', lambda: clone), contextlib.redirect_stdout(printed):
            status = notice.main()
        return status, printed.getvalue()

    def test_the_run_prints_its_log_and_passes_when_each_pull_request_was_looked_at(self) -> None:
        head = self.origin.pull_request(7, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        status, printed = self.main(FakeGh([pull(7, head), pull(8, head, draft=True)]), main_sha)
        self.assertEqual((status, printed), (0, f'#7: conflicts in 1 files, told AgencyOps at {head[:8]}\n#8: left out, a draft\n'))

    def test_the_run_fails_when_a_pull_request_could_not_be_looked_at(self) -> None:
        head = self.origin.pull_request(8, {'app.txt': 'mine\n'})
        main_sha = self.main_moves({'app.txt': 'theirs\n'})
        status, printed = self.main(FakeGh([pull(7, head)]), main_sha)
        self.assertEqual(status, 1)
        self.assertTrue(printed.startswith('#7: not checked: '), printed)

    def test_the_script_says_what_is_not_set(self) -> None:
        environment = {name: value for name, value in os.environ.items() if name not in ('REPO', 'MAIN_SHA')}
        ran = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'conflict_notice.py')], env={**environment, 'REPO': REPO},
                             capture_output=True, text=True, check=False)
        self.assertEqual((ran.returncode, ran.stdout), (1, "conflict_notice: 'MAIN_SHA' is not set\n"))


class Parts(unittest.TestCase):
    def test_left_out_reads_a_missing_user_head_and_base(self) -> None:
        self.assertEqual(notice.left_out({'user': None, 'head': None, 'base': None}), 'not into main')
        self.assertIsNone(notice.left_out(pull(1, 'a' * 40)))

    def test_a_file_name_cannot_leave_its_code_span(self) -> None:
        self.assertEqual(notice.shown('docs/a b`@alice\n.md'), '`docs/a?b??alice?.md`')
        self.assertEqual(notice.shown('crates/x_y-z+1.rs'), '`crates/x_y-z+1.rs`')

    def test_the_owner_is_read_by_the_owner_line_parser(self) -> None:
        self.assertEqual(notice.owner_of('Owner: AgencyCI'), 'AgencyCI')
        self.assertEqual(notice.owner_of('Author: AgencyOps.'), 'AgencyOps')
        self.assertIsNone(notice.owner_of('Owner: <agent name>'))


class TheWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.workflow = yaml.safe_load(WORKFLOW.read_text())
        self.job = self.workflow['jobs']['notice']

    def test_it_runs_after_each_push_to_main_and_on_a_timer(self) -> None:
        triggers = self.workflow[True]
        self.assertEqual(triggers['push'], {'branches': ['main']})
        self.assertIn('schedule', triggers)
        self.assertNotIn('pull_request', triggers)
        self.assertNotIn('pull_request_target', triggers)

    def test_it_writes_only_comments_and_runs_main_s_script_with_main_s_history(self) -> None:
        self.assertEqual(self.workflow['permissions'], {})
        self.assertEqual(self.job['permissions'], {'contents': 'read', 'pull-requests': 'write'})
        self.assertEqual(self.job['if'], "github.ref == 'refs/heads/main'")
        checkout = self.job['steps'][0]
        self.assertEqual(checkout['with'], {'fetch-depth': 0, 'persist-credentials': False})
        self.assertEqual(self.job['steps'][-1]['run'], 'python3 -I -B scripts/ci/conflict_notice.py')

    def test_two_runs_never_write_at_once(self) -> None:
        self.assertEqual(self.workflow['concurrency'], {'group': 'conflict-notice', 'cancel-in-progress': False})


if __name__ == '__main__':
    unittest.main()
