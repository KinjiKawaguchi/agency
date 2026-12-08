"""The check that stops a pull request which puts back an older version of files main changed after its base (scripts/ci/check_put_back.py, agency#3592).

Each test builds a small repository: main's squash commits, a pull request branch cut from one of them, and the merge commit of the run (its first parent
is main, its second the head), as the run of a pull request has it.
"""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import check_put_back as PUT_BACK  # noqa: E402

PR_YML = ROOT / '.github' / 'workflows' / 'pr.yml'
QUIET_GIT = {'GIT_CONFIG_GLOBAL': os.devnull, 'GIT_CONFIG_SYSTEM': os.devnull, 'GIT_AUTHOR_NAME': 't', 'GIT_AUTHOR_EMAIL': 't@example.com',
             'GIT_COMMITTER_NAME': 't', 'GIT_COMMITTER_EMAIL': 't@example.com'}


class Repo:
    """A repository on disk with the commands a test needs."""

    def __init__(self, path: str) -> None:
        self.path = path
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'commit.gpgsign', 'false')
        self.git('config', 'uploadpack.allowFilter', 'true')
        self.git('config', 'uploadpack.allowAnySHA1InWant', 'true')

    def git(self, *args: str) -> str:
        return subprocess.run(['git', '-C', self.path, *args], check=True, capture_output=True, text=True, env={**os.environ, **QUIET_GIT}).stdout.strip()

    def commit(self, subject: str, files: dict[str, str | None]) -> str:
        """A commit on the checked out branch that writes each file (None deletes it)."""
        for name, content in files.items():
            target = Path(self.path) / name
            if content is None:
                target.unlink()
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(content)
        self.git('add', '--', *files)
        self.git('commit', '-q', '-m', subject)
        return self.git('rev-parse', 'HEAD')

    def pull_request(self, base: str, files: dict[str, str | None], name: str = 'pr') -> str:
        """The head of a branch cut from `base` with one commit; main stays where it is."""
        tip = self.git('rev-parse', 'main')
        self.git('checkout', '-q', '-b', name, base)
        head = self.commit(f'work of {name}', files)
        self.git('checkout', '-q', 'main')
        assert self.git('rev-parse', 'main') == tip
        return head

    def merge_commit(self, head: str) -> str:
        """The commit a pull request run checks out: main's tip and the head as parents."""
        return self.git('commit-tree', f'{head}^{{tree}}', '-p', 'main', '-p', head, '-m', 'merge')


class Fixture(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.repo = Repo(folder.name)

    def found(self, merge: str) -> list[PUT_BACK.PutBack]:
        return PUT_BACK.found_in(self.repo.path, merge)

    def run_main(self, merge: str, title: str | None, body: str = '') -> tuple[int, str]:
        """The run for a pull request with this title and body (None: the API could not be read)."""
        out = io.StringIO()
        with mock.patch.object(PUT_BACK, 'read_pull_request', return_value=None if title is None else (title, body)), contextlib.redirect_stdout(out):
            return PUT_BACK.main([merge], {}, self.repo.path), out.getvalue()


class WhatIsListed(Fixture):
    def test_a_file_put_back_that_a_merged_pull_request_deleted(self):
        self.repo.commit('feat: add the notes (#10)', {'notes.md': 'first\n', 'keep.txt': 'k\n'})
        self.repo.commit('chore: remove the notes (#11)', {'notes.md': None})
        base = self.repo.commit('feat: something else (#12)', {'other.txt': 'o\n'})
        head = self.repo.pull_request(base, {'notes.md': 'first\n'})
        self.repo.commit('feat: main goes on (#13)', {'other.txt': 'o2\n'})
        found = self.found(self.repo.merge_commit(head))
        self.assertEqual([(each.path, each.is_added, [PUT_BACK.pull_request_of(c) for c in each.since]) for each in found], [('notes.md', True, ['#11'])])

    def test_an_older_content_put_back_names_every_pull_request_that_changed_it_since_oldest_first(self):
        self.repo.commit('feat: the limit (#20)', {'limit.txt': '10\n'})
        self.repo.commit('fix: raise the limit (#21)', {'limit.txt': '20\n'})
        base = self.repo.commit('fix: raise it again (#22)', {'limit.txt': '30\n'})
        head = self.repo.pull_request(base, {'limit.txt': '10\n'})
        found = self.found(self.repo.merge_commit(head))
        self.assertEqual([(each.path, each.is_added, [PUT_BACK.pull_request_of(c) for c in each.since]) for each in found], [('limit.txt', False, ['#21', '#22'])])

    def test_the_nearest_older_version_is_the_one_named(self):
        self.repo.commit('feat: a (#30)', {'f.txt': 'a\n'})
        self.repo.commit('feat: b (#31)', {'f.txt': 'b\n'})
        self.repo.commit('feat: a again (#32)', {'f.txt': 'a\n'})
        base = self.repo.commit('feat: c (#33)', {'f.txt': 'c\n'})
        found = self.found(self.repo.merge_commit(self.repo.pull_request(base, {'f.txt': 'a\n'})))
        self.assertEqual([[PUT_BACK.pull_request_of(c) for c in each.since] for each in found], [['#33']])

    def test_a_normal_change_of_a_file_main_changed_before_is_not_listed(self):
        self.repo.commit('feat: the limit (#40)', {'limit.txt': '10\n'})
        base = self.repo.commit('fix: raise the limit (#41)', {'limit.txt': '20\n'})
        head = self.repo.pull_request(base, {'limit.txt': '25\n', 'new.txt': 'n\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_new_file_and_a_file_main_never_changed_are_not_listed(self):
        base = self.repo.commit('feat: start (#50)', {'a.txt': 'a\n'})
        head = self.repo.pull_request(base, {'a.txt': 'a2\n', 'b.txt': 'b\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_deleted_file_is_never_listed_since_every_file_was_absent_before_it_was_made(self):
        self.repo.commit('feat: add (#60)', {'gone.txt': 'g\n'})
        base = self.repo.commit('feat: more (#61)', {'more.txt': 'm\n'})
        head = self.repo.pull_request(base, {'gone.txt': None})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_content_main_got_only_after_the_base_is_not_older_than_the_base(self):
        self.repo.commit('feat: v1 (#70)', {'f.txt': 'v1\n'})
        base = self.repo.commit('feat: v2 (#71)', {'f.txt': 'v2\n'})
        head = self.repo.pull_request(base, {'f.txt': 'v3\n'})
        self.repo.commit('feat: v3 (#72)', {'f.txt': 'v3\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_content_that_main_had_after_the_base_and_replaced_since_is_not_older_than_the_base(self):
        self.repo.commit('feat: v1 (#75)', {'f.txt': 'v1\n'})
        base = self.repo.commit('feat: start (#76)', {'a.txt': 'a\n'})
        head = self.repo.pull_request(base, {'f.txt': 'v2\n'})
        self.repo.commit('feat: v2 (#77)', {'f.txt': 'v2\n'})
        self.repo.commit('feat: v3 (#78)', {'f.txt': 'v3\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_the_files_are_listed_in_the_order_of_their_paths(self):
        self.repo.commit('feat: one (#80)', {'b.txt': '1\n', 'a.txt': '1\n'})
        base = self.repo.commit('feat: two (#81)', {'b.txt': '2\n', 'a.txt': '2\n'})
        found = self.found(self.repo.merge_commit(self.repo.pull_request(base, {'b.txt': '1\n', 'a.txt': '1\n'})))
        self.assertEqual([each.path for each in found], ['a.txt', 'b.txt'])

    def test_a_file_whose_name_has_a_space_or_a_line_break_is_read_whole(self):
        self.repo.commit('feat: one (#90)', {'my notes.txt': '1\n', 'odd\nname.txt': '1\n'})
        base = self.repo.commit('feat: two (#91)', {'my notes.txt': '2\n', 'odd\nname.txt': '2\n'})
        found = self.found(self.repo.merge_commit(self.repo.pull_request(base, {'my notes.txt': '1\n', 'odd\nname.txt': '1\n'})))
        self.assertEqual([each.path for each in found], ['my notes.txt', 'odd\nname.txt'])

    def test_a_squash_commit_without_a_number_is_named_by_its_short_id(self):
        sha = self.repo.commit('feat: one', {'f.txt': '1\n'})
        base = self.repo.commit('feat: two (#100)', {'f.txt': '2\n'})
        found = self.found(self.repo.merge_commit(self.repo.pull_request(base, {'f.txt': '1\n'})))
        self.assertEqual(PUT_BACK.pull_request_of(PUT_BACK.Commit(sha, 'feat: one', ())), sha[:9])
        self.assertEqual([PUT_BACK.pull_request_of(c) for c in found[0].since], ['#100'])

    def test_a_file_main_deleted_and_made_again_that_the_pull_request_deletes_is_not_listed(self):
        self.repo.commit('feat: add (#150)', {'f.txt': 'x\n'})
        self.repo.commit('chore: remove (#151)', {'f.txt': None})
        base = self.repo.commit('feat: make it again (#152)', {'f.txt': 'y\n'})
        head = self.repo.pull_request(base, {'f.txt': None})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_file_main_changed_after_the_branch_point_that_the_pull_request_did_not_touch_is_not_listed(self):
        self.repo.commit('feat: g (#160)', {'g.txt': 'g1\n'})
        base = self.repo.commit('feat: start (#161)', {'a.txt': 'a\n'})
        head = self.repo.pull_request(base, {'b.txt': 'b\n'})
        self.repo.commit('feat: g again (#162)', {'g.txt': 'g2\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_file_that_main_moved_away_is_put_back_by_a_pull_request_that_adds_it_again(self):
        self.repo.commit('feat: old place (#170)', {'old.txt': 'content\nof the file\nwith lines\n'})
        base = self.repo.commit('refactor: move it (#171)', {'old.txt': None, 'new.txt': 'content\nof the file\nwith lines\n'})
        head = self.repo.pull_request(base, {'old.txt': 'content\nof the file\nwith lines\n'})
        found = self.found(self.repo.merge_commit(head))
        self.assertEqual([(each.path, each.is_added, [PUT_BACK.pull_request_of(c) for c in each.since]) for each in found], [('old.txt', True, ['#171'])])

    def test_a_content_that_only_a_side_branch_of_a_merge_had_was_never_on_main(self):
        self.repo.commit('feat: start (#180)', {'f.txt': 'start\n'})
        self.repo.git('checkout', '-q', '-b', 'side')
        self.repo.commit('wip: side one', {'f.txt': 'side\n'})
        self.repo.commit('wip: side two', {'f.txt': 'final\n'})
        self.repo.git('checkout', '-q', 'main')
        self.repo.git('merge', '-q', '--no-ff', '-m', 'feat: the side branch (#181)', 'side')
        base = self.repo.git('rev-parse', 'main')
        head = self.repo.pull_request(base, {'f.txt': 'side\n'})
        self.assertEqual(self.found(self.repo.merge_commit(head)), [])

    def test_a_change_to_the_content_the_base_already_has_puts_nothing_back(self):
        commit = PUT_BACK.Commit('a' * 40, 'feat: x (#1)', (('f.txt', 'blob'),))
        self.assertEqual(PUT_BACK.put_back([PUT_BACK.Change('f.txt', 'blob', 'blob')], [commit]), [])

    def test_the_result_is_in_the_order_of_the_paths_whatever_the_order_of_the_changes(self):
        history = [PUT_BACK.Commit('2' * 40, 'feat: two (#2)', (('b.txt', 'b2'), ('a.txt', 'a2'))), PUT_BACK.Commit('1' * 40, 'feat: one (#1)', (('b.txt', 'b1'), ('a.txt', 'a1')))]
        changes = [PUT_BACK.Change('b.txt', 'b2', 'b1'), PUT_BACK.Change('a.txt', 'a2', 'a1')]
        self.assertEqual([each.path for each in PUT_BACK.put_back(changes, history)], ['a.txt', 'b.txt'])

    def test_a_number_in_the_middle_of_a_title_is_not_the_number_of_the_pull_request(self):
        commit = PUT_BACK.Commit('b' * 40, 'fix: handle (#5) tags', ())
        self.assertEqual(PUT_BACK.pull_request_of(commit), 'b' * 9)


class WhatIsSaid(unittest.TestCase):
    @staticmethod
    def put_back(path: str, since: int = 1, is_added: bool = False) -> PUT_BACK.PutBack:
        return PUT_BACK.PutBack(path, is_added, tuple(PUT_BACK.Commit(f'{number:040x}', f'feat: x (#{number})', ()) for number in range(1, since + 1)))

    def test_names_each_file_and_the_pull_requests_that_changed_it(self):
        text = PUT_BACK.report([self.put_back('a.txt', 2), self.put_back('b.txt', 1, is_added=True)])
        self.assertEqual(text.splitlines(), ['"a.txt": this pull request puts back an older content of a file; main changed it since in #1, #2.',
                                             '"b.txt": this pull request adds again a file that main deleted; main changed it since in #1.'])

    def test_names_at_most_five_pull_requests_and_counts_the_rest(self):
        text = PUT_BACK.report([self.put_back('a.txt', 8)])
        self.assertIn('in #1, #2, #3, #4, #5 and 3 more.', text)
        self.assertNotIn('#6', text)
        self.assertNotIn('more', PUT_BACK.report([self.put_back('a.txt', 5)]))

    def test_a_file_name_cannot_start_a_line_or_a_workflow_command(self):
        text = PUT_BACK.report([self.put_back('::error::x\n::warning::y')])
        for line in text.splitlines():
            self.assertFalse(line.startswith('::'), line)
        self.assertIn('\\n', text)

    def test_never_says_the_title_of_a_commit(self):
        commit = PUT_BACK.Commit('a' * 40, '::error::feat: wicked (#7)', ())
        self.assertNotIn('wicked', PUT_BACK.report([PUT_BACK.PutBack('f.txt', False, (commit,))]))


class TheRevertTitle(unittest.TestCase):
    def test_a_title_that_starts_with_revert_is_one(self):
        for title in ('revert: feat(web): a thing', 'Revert "feat(web): a thing"', 'REVERT(web): x', '  revert: x', 'revert'):
            with self.subTest(title=title):
                self.assertTrue(PUT_BACK.is_revert(title))

    def test_any_other_title_is_not(self):
        for title in ('feat: revert the thing', 'fix: x', 'reverting: x', 'unrevert: x', ''):
            with self.subTest(title=title):
                self.assertFalse(PUT_BACK.is_revert(title))


class TheVerdict(Fixture):
    def stale_pull_request(self) -> str:
        self.repo.commit('feat: the limit (#110)', {'limit.txt': '10\n'})
        base = self.repo.commit('fix: raise the limit (#111)', {'limit.txt': '20\n'})
        return self.repo.merge_commit(self.repo.pull_request(base, {'limit.txt': '10\n'}))

    def test_a_pull_request_that_puts_files_back_fails_and_says_which(self):
        code, text = self.run_main(self.stale_pull_request(), 'feat: something')
        self.assertEqual(code, 1)
        self.assertIn('"limit.txt": this pull request puts back an older content of a file; main changed it since in #111.', text)

    def test_a_title_that_starts_with_revert_passes_and_still_lists_the_files(self):
        code, text = self.run_main(self.stale_pull_request(), 'Revert "fix: raise the limit"')
        self.assertEqual(code, 0)
        self.assertIn('"limit.txt"', text)
        self.assertIn('on purpose', text)

    def test_a_title_that_cannot_be_read_fails(self):
        code, text = self.run_main(self.stale_pull_request(), None)
        self.assertEqual(code, 1)
        self.assertIn('could not be read', text)

    def two_files_put_back(self) -> str:
        self.repo.commit('feat: one (#112)', {'one.txt': '1\n', 'two.txt': '1\n'})
        base = self.repo.commit('feat: two (#113)', {'one.txt': '2\n', 'two.txt': '2\n'})
        return self.repo.merge_commit(self.repo.pull_request(base, {'one.txt': '1\n', 'two.txt': '1\n'}))

    def test_a_body_line_that_names_the_file_lets_it_through_and_the_list_still_says_it(self):
        code, text = self.run_main(self.stale_pull_request(), 'feat: something', 'Why\n\nPuts back on purpose: limit.txt (the old limit was right)\n')
        self.assertEqual(code, 0)
        self.assertIn('"limit.txt": this pull request puts back', text)
        self.assertIn('names each of these files', text)

    def test_a_pull_request_with_no_such_line_fails_whatever_else_its_body_says(self):
        code, text = self.run_main(self.stale_pull_request(), 'feat: something', 'It puts back on purpose limit.txt (why)\nPuts back on purpose limit.txt\n')
        self.assertEqual(code, 1)

    def test_a_line_that_names_another_file_does_not_cover_this_one(self):
        code, text = self.run_main(self.stale_pull_request(), 'feat: something', 'Puts back on purpose: other.txt (why)')
        self.assertEqual(code, 1)
        self.assertIn('Not named: "limit.txt".', text)

    def test_a_file_put_back_and_not_named_fails_while_the_named_one_is_let_through(self):
        merge = self.two_files_put_back()
        code, text = self.run_main(merge, 'feat: something', 'Puts back on purpose: one.txt (why)')
        self.assertEqual(code, 1)
        self.assertIn('"one.txt": this pull request puts back', text)
        self.assertIn('"two.txt": this pull request puts back', text)
        self.assertIn('Not named: "two.txt".', text)
        self.assertEqual(self.run_main(merge, 'feat: something', 'Puts back on purpose: one.txt, `two.txt` (why)')[0], 0)

    def test_the_lines_of_a_body_add_up(self):
        merge = self.two_files_put_back()
        body = 'Puts back on purpose: one.txt (why)\r\nPuts back on purpose: two.txt (and why)\r\n'
        self.assertEqual(self.run_main(merge, 'feat: something', body)[0], 0)

    def test_a_line_with_no_reason_lets_nothing_through(self):
        merge = self.stale_pull_request()
        for body in ('Puts back on purpose: limit.txt', 'Puts back on purpose: limit.txt ()', 'Puts back on purpose: limit.txt ( )', 'Puts back on purpose: (why)'):
            with self.subTest(body=body):
                self.assertEqual(self.run_main(merge, 'feat: something', body)[0], 1)

    def test_a_revert_title_still_passes_with_no_line_in_the_body(self):
        self.assertEqual(self.run_main(self.two_files_put_back(), 'revert: feat: one', '')[0], 0)

    def test_a_pull_request_that_puts_nothing_back_passes_and_never_reads_the_title(self):
        base = self.repo.commit('feat: start (#120)', {'a.txt': 'a\n'})
        merge = self.repo.merge_commit(self.repo.pull_request(base, {'a.txt': 'b\n'}))
        out = io.StringIO()
        with mock.patch.object(PUT_BACK, 'read_pull_request', side_effect=AssertionError('the title was read')), contextlib.redirect_stdout(out):
            self.assertEqual(PUT_BACK.main([merge], {}, self.repo.path), 0)
        self.assertIn('No file is put back', out.getvalue())

    def test_without_the_merge_commit_it_says_how_to_call_it(self):
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(PUT_BACK.main([], {}), 2)
        self.assertIn('check_put_back.py <merge-commit>', err.getvalue())


class TheNamedFiles(unittest.TestCase):
    def test_reads_each_file_of_each_line_and_not_the_reason(self):
        body = 'Intro\nPuts back on purpose: a.txt, `b/c.txt`, "d e.txt" (because (it) was wrong)\nPuts back on purpose: f.txt (why)\n'
        self.assertEqual(PUT_BACK.named_files(body), {'a.txt', 'b/c.txt', 'd e.txt', 'f.txt'})

    def test_a_line_that_does_not_start_the_line_names_nothing(self):
        self.assertEqual(PUT_BACK.named_files('- Puts back on purpose: a.txt (why)\nnot Puts back on purpose: b.txt (why)'), set())

    def test_a_name_with_parentheses_in_its_path_is_kept(self):
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose: web/(app)/page.tsx (why)'), {'web/(app)/page.tsx'})

    def test_an_empty_name_between_commas_is_no_name(self):
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose: a.txt,, ,b.txt (why)'), {'a.txt', 'b.txt'})
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose: \'\', `` (why)'), set())

    def test_a_name_and_its_reason_are_on_one_line(self):
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose: a.txt\n(why)'), set())
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose:\na.txt (why)'), set())

    def test_the_reason_has_to_be_there(self):
        self.assertEqual(PUT_BACK.named_files('Puts back on purpose: a.txt'), set())


class TheTextOfTheApi(unittest.TestCase):
    def test_reads_the_title_and_the_body_of_the_pull_request_from_the_api_as_they_are_now(self):
        asked = []

        class Api:
            def get(self, path):
                asked.append(path)
                return {'title': 'revert: x', 'body': 'text'}

        with mock.patch.object(PUT_BACK, 'Gh', Api):
            self.assertEqual(PUT_BACK.read_pull_request({'PR_REPO': 'acme/app', 'PR_NUMBER': '7'}), ('revert: x', 'text'))
        self.assertEqual(asked, ['repos/acme/app/pulls/7'])

    def test_a_pull_request_with_no_body_has_an_empty_one(self):
        class Api:
            def get(self, path):
                return {'title': 'feat: x', 'body': None}

        with mock.patch.object(PUT_BACK, 'Gh', Api):
            self.assertEqual(PUT_BACK.read_pull_request({'PR_REPO': 'acme/app', 'PR_NUMBER': '7'}), ('feat: x', ''))

    def test_a_text_that_cannot_be_read_is_none_never_the_event_s(self):
        class Broken:
            def get(self, path):
                raise subprocess.CalledProcessError(1, 'gh')

        with mock.patch.object(PUT_BACK, 'Gh', Broken):
            self.assertIsNone(PUT_BACK.read_pull_request({'PR_REPO': 'acme/app', 'PR_NUMBER': '7'}))
        self.assertIsNone(PUT_BACK.read_pull_request({}))


class TheRunsCheckout(Fixture):
    def test_a_shallow_checkout_is_deepened_without_a_blob_and_then_read(self):
        self.repo.commit('feat: the limit (#130)', {'limit.txt': '10\n'})
        base = self.repo.commit('fix: raise the limit (#131)', {'limit.txt': '20\n'})
        merge = self.repo.merge_commit(self.repo.pull_request(base, {'limit.txt': '10\n'}))
        self.repo.git('update-ref', 'refs/heads/merge-run', merge)
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        clone = Path(folder.name) / 'run'
        subprocess.run(['git', 'clone', '-q', '--depth=2', '--branch', 'merge-run', f'file://{self.repo.path}', str(clone)], check=True, capture_output=True,
                       env={**os.environ, **QUIET_GIT})
        self.assertEqual(PUT_BACK.git(str(clone), 'rev-parse', '--is-shallow-repository').strip(), b'true')
        PUT_BACK.deepen(str(clone), merge)
        self.assertEqual(PUT_BACK.git(str(clone), 'rev-parse', '--is-shallow-repository').strip(), b'false')
        self.assertEqual([each.path for each in PUT_BACK.found_in(str(clone), merge)], ['limit.txt'])

    def test_a_complete_checkout_is_left_as_it_is(self):
        self.repo.commit('feat: one (#140)', {'a.txt': 'a\n'})
        with mock.patch.object(PUT_BACK, 'git', wraps=PUT_BACK.git) as git:
            PUT_BACK.deepen(self.repo.path, 'HEAD')
        self.assertEqual([call.args[1] for call in git.call_args_list], ['rev-parse'])

    def test_the_deepened_history_holds_no_blob(self):
        self.repo.commit('feat: one (#190)', {'a.txt': 'a\n'})
        self.repo.commit('feat: two (#191)', {'a.txt': 'b\n'})
        merge = self.repo.merge_commit(self.repo.pull_request(self.repo.git('rev-parse', 'main'), {'a.txt': 'c\n'}))
        self.repo.git('update-ref', 'refs/heads/merge-run', merge)
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        clone = Path(folder.name) / 'run'
        subprocess.run(['git', 'clone', '-q', '--depth=1', '--branch', 'merge-run', f'file://{self.repo.path}', str(clone)], check=True, capture_output=True,
                       env={**os.environ, **QUIET_GIT})
        PUT_BACK.deepen(str(clone), merge)
        listing = PUT_BACK.git(str(clone), 'rev-list', '--all', '--objects', '--missing=print').decode()
        self.assertIn('\n?', '\n' + listing, 'every blob of the older commits was fetched')

    def test_a_fetch_that_fails_is_asked_again_and_the_last_failure_is_raised(self):
        failing = subprocess.CalledProcessError(128, 'git')

        def git(repo, *args):
            if args[0] == 'rev-parse':
                return b'true\n'
            raise failing

        with mock.patch.object(PUT_BACK, 'git', side_effect=git) as called, mock.patch.object(PUT_BACK.time, 'sleep') as slept:
            with self.assertRaises(subprocess.CalledProcessError):
                PUT_BACK.deepen('.', 'abc')
        self.assertEqual([call.args[1] for call in called.call_args_list].count('fetch'), PUT_BACK.FETCH_ATTEMPTS)
        self.assertEqual(slept.call_count, PUT_BACK.FETCH_ATTEMPTS - 1)

    def test_a_fetch_that_works_at_the_second_try_is_the_end_of_it(self):
        asked = []

        def git(repo, *args):
            asked.append(args[0])
            if args[0] == 'rev-parse':
                return b'true\n'
            if asked.count('fetch') < 2:
                raise subprocess.CalledProcessError(128, 'git')
            return b''

        with mock.patch.object(PUT_BACK, 'git', side_effect=git), mock.patch.object(PUT_BACK.time, 'sleep'):
            PUT_BACK.deepen('.', 'abc')
        self.assertEqual(asked.count('fetch'), 2)


class TheWiringInThePullRequestRun(unittest.TestCase):
    """pr.yml runs it in `pr-result`, with the default branch's copy, whatever the other steps said, and again for an edit (the title may now revert)."""

    @classmethod
    def setUpClass(cls) -> None:
        import yaml
        cls.steps = yaml.safe_load(PR_YML.read_text())['jobs']['pr-result']['steps']
        cls.step = next(step for step in cls.steps if 'check_put_back.py' in step.get('run', ''))

    def test_it_runs_after_the_move_to_the_default_branch_for_a_pull_request_only(self):
        back = next(step for step in self.steps if step.get('id') == 'base')
        self.assertLess(self.steps.index(back), self.steps.index(self.step))
        self.assertEqual(self.step['if'], "${{ always() && github.event_name == 'pull_request' && steps.base.outcome == 'success' && hashFiles('scripts/ci/check_put_back.py') != '' }}")

    def test_it_reads_the_merge_commit_and_the_title_from_the_api(self):
        self.assertEqual(self.step['run'], 'python3 -I -B scripts/ci/check_put_back.py "$GITHUB_SHA"')
        self.assertEqual(self.step['env']['PR_NUMBER'], '${{ github.event.pull_request.number }}')
        self.assertEqual(self.step['env']['PR_REPO'], '${{ github.repository }}')
        self.assertEqual(self.step['env']['GH_TOKEN'], '${{ github.token }}')


if __name__ == '__main__':
    unittest.main()
