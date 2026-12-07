"""scripts/ci/mutants_survivors.py: the survivors of the nightly mutants as issues for the owner of the change that wrote their lines (agency#3083).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_survivors.py
"""
import contextlib
import io
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import mutants_survivors as survivors  # noqa: E402

Survivor = survivors.Survivor
Change = survivors.Change


def rust_outcome(name: str, summary: str) -> dict:
    return {'scenario': {'Mutant': {'name': name}}, 'summary': summary}


class ReadTests(unittest.TestCase):
    def test_a_rust_survivor_a_timeout_and_a_mutant_not_confirmed_are_listed_and_the_rest_is_not(self):
        outcomes = {'outcomes': [
            rust_outcome('crates/a/src/x.rs:12:5: replace f -> bool with true', 'MissedMutant'),
            rust_outcome('crates/a/src/x.rs:20:9: replace == with !=', 'Timeout'),
            rust_outcome('crates/a/src/y.rs:3:1: delete !', 'Unconfirmed'),
            rust_outcome('crates/a/src/y.rs:4:1: delete !', 'CaughtMutant'),
            rust_outcome('crates/a/src/y.rs:5:1: delete !', 'Unviable'),
            {'scenario': 'Baseline', 'summary': 'Success'},
        ]}
        self.assertEqual(survivors.rust_survivors(outcomes), [
            Survivor('crates/a/src/x.rs', 12, 'replace f -> bool with true', 'survived'),
            Survivor('crates/a/src/x.rs', 20, 'replace == with !=', 'timed out'),
            Survivor('crates/a/src/y.rs', 3, 'delete !', 'not confirmed by the tests of the whole workspace'),
        ])

    def test_a_name_that_is_not_a_mutant_name_is_left_out(self):
        self.assertEqual(survivors.rust_survivors({'outcomes': [rust_outcome('no line here', 'MissedMutant')]}), [])

    def test_a_report_with_no_outcomes_has_no_survivor(self):
        self.assertEqual(survivors.rust_survivors({}), [])

    def test_a_web_survivor_and_a_timeout_are_listed_with_the_folder_of_the_client(self):
        report = {'files': {'src/a.ts': {'mutants': [
            {'status': 'Survived', 'mutatorName': 'EqualityOperator', 'replacement': '!==', 'location': {'start': {'line': 7}}},
            {'status': 'Timeout', 'mutatorName': 'BooleanLiteral', 'replacement': 'true', 'location': {'start': {'line': 9}}},
            {'status': 'Killed', 'mutatorName': 'BooleanLiteral', 'replacement': 'false', 'location': {'start': {'line': 11}}},
            {'status': 'NoCoverage', 'mutatorName': 'BooleanLiteral', 'replacement': 'false', 'location': {'start': {'line': 13}}},
        ]}}}
        self.assertEqual(survivors.web_survivors(report), [
            Survivor('web/src/a.ts', 7, 'EqualityOperator to !==', 'survived'),
            Survivor('web/src/a.ts', 9, 'BooleanLiteral to true', 'timed out'),
        ])

    def test_a_web_mutant_with_no_names_still_has_a_text(self):
        report = {'files': {'src/a.ts': {'mutants': [{'status': 'Survived', 'location': {'start': {'line': 1}}}]}}}
        self.assertEqual(survivors.web_survivors(report), [Survivor('web/src/a.ts', 1, 'mutation to ?', 'survived')])

    def test_a_web_report_with_no_files_has_no_survivor(self):
        self.assertEqual(survivors.web_survivors({}), [])
        self.assertEqual(survivors.web_survivors({'files': None}), [])

    def test_the_folders_of_the_shards_and_the_web_report_are_read_and_a_missing_file_is_skipped(self):
        with tempfile.TemporaryDirectory() as folder:
            shard = pathlib.Path(folder) / 'shard'
            shard.mkdir()
            (shard / 'outcomes.json').write_text(json.dumps({'outcomes': [rust_outcome('a.rs:1:1: x', 'MissedMutant')]}))
            web = pathlib.Path(folder) / 'web.json'
            web.write_text(json.dumps({'files': {'src/b.ts': {'mutants': [{'status': 'Survived', 'location': {'start': {'line': 2}}}]}}}))
            found = survivors.collect([str(shard), str(pathlib.Path(folder) / 'none')], str(web))
            self.assertEqual([item.file for item in found], ['a.rs', 'web/src/b.ts'])
            self.assertEqual(survivors.collect([], str(pathlib.Path(folder) / 'none.json')), [])
            self.assertEqual(survivors.collect([], None), [])


class OwnerTests(unittest.TestCase):
    def test_the_owner_line_of_the_body_wins_over_the_author(self):
        self.assertEqual(survivors.owner_of('Owner of this change: AgencyCore\n\nWhy', 'alice'), 'AgencyCore')

    def test_the_owner_line_may_come_after_other_lines_and_loses_its_trailing_spaces(self):
        self.assertEqual(survivors.owner_of('Hello\nOwner of this change:   AgencyCore  \nMore', 'alice'), 'AgencyCore')

    def test_the_line_must_start_the_line(self):
        self.assertEqual(survivors.owner_of('See the Owner of this change: AgencyCore', 'alice'), 'alice')

    def test_with_no_owner_line_the_author_is_the_owner(self):
        self.assertEqual(survivors.owner_of('no line', 'alice'), 'alice')
        self.assertEqual(survivors.owner_of(None, 'alice'), 'alice')

    def test_with_neither_it_says_it_is_not_known(self):
        self.assertEqual(survivors.owner_of(None, None), 'not known')


class GroupTests(unittest.TestCase):
    def test_the_survivors_of_one_change_are_one_group_in_file_and_line_order(self):
        change_one, change_two = Change(11, 'a' * 40, 'x'), Change(12, 'b' * 40, 'y')
        lookup = {('b.rs', 2): change_one, ('a.rs', 9): change_two, ('a.rs', 3): change_one}
        found = [Survivor('b.rs', 2, 'm', 'survived'), Survivor('a.rs', 9, 'n', 'survived'), Survivor('a.rs', 3, 'o', 'survived')]
        groups = survivors.group_by_change(found, lambda file, line: lookup[(file, line)])
        self.assertEqual(list(groups), [change_one, change_two])
        self.assertEqual([item.line for item in groups[change_one]], [3, 2])

    def test_two_changes_of_one_pull_request_with_the_same_owner_are_one_issue(self):
        first, second = Change(11, 'a' * 40, 'x'), Change(11, 'a' * 40, 'x')
        groups = survivors.group_by_change([Survivor('a.rs', 1, 'm', 'survived'), Survivor('a.rs', 2, 'm', 'survived')], lambda file, line: first if line == 1 else second)
        self.assertEqual(len(groups), 1)


class TextTests(unittest.TestCase):
    def test_the_title_names_the_pull_request_or_else_the_commit(self):
        self.assertEqual(survivors.title_of(Change(11, 'c' * 40, 'x')), 'mutants: lines of #11 that no test pins')
        self.assertEqual(survivors.title_of(Change(None, 'cafe12345678' + '0' * 28, 'x')), 'mutants: lines of commit cafe12345 that no test pins')

    def test_the_body_starts_with_the_owner_line_and_lists_each_survivor(self):
        body = survivors.body_of(Change(11, 'c' * 40, 'AgencyCore'), [Survivor('a.rs', 3, 'delete !', 'survived'), Survivor('b.rs', 4, 'x', 'timed out')])
        lines = body.split('\n')
        self.assertEqual(lines[0], 'Owner of this change: AgencyCore')
        self.assertIn('- `a.rs:3`: delete ! (survived)', lines)
        self.assertIn('- `b.rs:4`: x (timed out)', lines)
        self.assertTrue(body.endswith('\n'))

    def test_the_body_says_what_is_not_pinned_and_nothing_of_what_it_allows(self):
        body = survivors.body_of(Change(11, 'c' * 40, 'x'), [Survivor('a.rs', 3, 'delete !', 'survived')]).lower()
        self.assertIn('no test failed', body)
        for word in ('exploit', 'attack', 'bypass', 'vulnerab'):
            self.assertNotIn(word, body)


class FakeRun:
    """Answers the calls of Gh by their first words and keeps the ones that write."""

    def __init__(self, answers: dict):
        self.answers, self.writes = answers, []

    def __call__(self, arguments: list) -> str:
        key = ' '.join(arguments[:3])
        if arguments[:2] in (['gh', 'issue'],) and arguments[2] in ('create', 'comment'):
            self.writes.append(arguments)
            return ''
        for prefix, answer in self.answers.items():
            if key.startswith(prefix):
                return answer
        raise AssertionError(f'unexpected call {arguments}')


class GhTests(unittest.TestCase):
    COMMIT = 'f' * 40

    def gh(self, answers: dict) -> tuple:
        run = FakeRun({'git blame --porcelain': f'{self.COMMIT} 3 3 1\nauthor x\n', **answers})
        return survivors.Gh('acme/app', 'HEADSHA', run), run

    def test_a_line_is_traced_to_the_pull_request_of_its_commit_and_its_owner_line(self):
        pulls = [{'number': 11, 'body': 'Owner of this change: AgencyCore', 'user': {'login': 'alice'}}]
        gh, run = self.gh({'gh api repos/acme/app/commits/' + self.COMMIT + '/pulls': json.dumps(pulls)})
        self.assertEqual(gh.change_of('a.rs', 3), Change(11, self.COMMIT, 'AgencyCore'))

    def test_the_blame_reads_that_line_of_the_head_of_the_run(self):
        seen = []
        run = FakeRun({'git blame --porcelain': f'{self.COMMIT} 3 3 1\n', 'gh api': '[{"number": 1, "body": "", "user": {"login": "a"}}]'})
        survivors.Gh('acme/app', 'HEADSHA', lambda arguments: (seen.append(arguments), run(arguments))[1]).change_of('crates/a.rs', 3)
        self.assertEqual(seen[0], ['git', 'blame', '--porcelain', '-L', '3,3', 'HEADSHA', '--', 'crates/a.rs'])

    def test_a_pull_request_with_no_owner_line_is_the_authors(self):
        pulls = [{'number': 11, 'body': 'no line', 'user': {'login': 'alice'}}]
        gh, _ = self.gh({'gh api': json.dumps(pulls)})
        self.assertEqual(gh.change_of('a.rs', 3).owner, 'alice')

    def test_a_pull_request_with_no_user_is_not_known(self):
        gh, _ = self.gh({'gh api': json.dumps([{'number': 11, 'body': None, 'user': None}])})
        self.assertEqual(gh.change_of('a.rs', 3), Change(11, self.COMMIT, 'not known'))

    def test_a_commit_with_no_pull_request_is_owed_to_its_author(self):
        answers = {'gh api repos/acme/app/commits/' + self.COMMIT + '/pulls': '[]', 'gh api repos/acme/app/commits/' + self.COMMIT: json.dumps({'author': {'login': 'bob'}})}
        gh, _ = self.gh(answers)
        self.assertEqual(gh.change_of('a.rs', 3), Change(None, self.COMMIT, 'bob'))

    def test_a_commit_with_no_pull_request_and_no_known_author_is_not_known(self):
        gh, _ = self.gh({'gh api repos/acme/app/commits/' + self.COMMIT + '/pulls': '', 'gh api repos/acme/app/commits/' + self.COMMIT: '{"author": null}'})
        self.assertEqual(gh.change_of('a.rs', 3).owner, 'not known')

    def test_an_open_issue_with_the_title_gets_a_comment(self):
        title = survivors.title_of(Change(11, self.COMMIT, 'x'))
        gh, run = self.gh({'gh issue list': json.dumps([{'number': 5, 'title': 'other'}, {'number': 7, 'title': title}])})
        said = gh.file(Change(11, self.COMMIT, 'AgencyCore'), [Survivor('a.rs', 3, 'delete !', 'survived')])
        self.assertEqual(said, f'commented on #7: {title}')
        self.assertEqual(run.writes[0][:6], ['gh', 'issue', 'comment', '7', '--repo', 'acme/app'])
        self.assertIn('a.rs:3', run.writes[0][-1])

    def test_no_open_issue_with_the_title_opens_one(self):
        title = survivors.title_of(Change(11, self.COMMIT, 'x'))
        gh, run = self.gh({'gh issue list': json.dumps([{'number': 5, 'title': 'other'}])})
        said = gh.file(Change(11, self.COMMIT, 'AgencyCore'), [Survivor('a.rs', 3, 'delete !', 'survived')])
        self.assertEqual(said, f'opened: {title}')
        arguments = run.writes[0]
        self.assertEqual(arguments[:6], ['gh', 'issue', 'create', '--repo', 'acme/app', '--title'])
        self.assertEqual(arguments[6], title)
        self.assertTrue(arguments[-1].startswith('Owner of this change: AgencyCore'))

    def test_the_search_asks_for_open_issues_by_title(self):
        seen = []
        survivors.Gh('acme/app', 'H', lambda arguments: (seen.append(arguments), '[]')[1]).open_issue('t')
        self.assertEqual(seen[0][:7], ['gh', 'issue', 'list', '--repo', 'acme/app', '--state', 'open'])
        self.assertIn('"t" in:title', seen[0])


class ShellTests(unittest.TestCase):
    def test_it_returns_what_the_command_wrote_as_text(self):
        self.assertEqual(survivors.shell(['echo', 'hi']), 'hi\n')

    def test_a_command_that_fails_stops_the_run(self):
        with self.assertRaises(subprocess.CalledProcessError):
            survivors.shell(['false'])


class MainTests(unittest.TestCase):
    def test_both_options_are_required(self):
        for arguments in (['issues', '--head', 'h'], ['issues', '--repo', 'r'], []):
            with self.subTest(arguments), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                survivors.main(arguments)

    def test_run_as_a_script_it_prints_its_answer_and_ends_well(self):
        result = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'mutants_survivors.py'), 'issues', '--repo', 'r', '--head', 'h'],
                                capture_output=True, text=True, check=False)
        self.assertEqual((result.returncode, result.stdout.strip()), (0, '0 survivors'))

    def test_the_commit_of_a_blame_is_its_first_word_whatever_follows(self):
        run = FakeRun({'git blame --porcelain': 'abc 3 3 1 extra words\n', 'gh api': '[{"number": 1, "body": "", "user": {"login": "a"}}]'})
        self.assertEqual(survivors.Gh('r', 'H', run).change_of('a.rs', 3).commit, 'abc')

    def test_the_survivors_of_the_shards_become_issues_and_are_counted(self):
        with tempfile.TemporaryDirectory() as folder:
            shard = pathlib.Path(folder) / 'shard'
            shard.mkdir()
            (shard / 'outcomes.json').write_text(json.dumps({'outcomes': [rust_outcome('a.rs:3:1: x', 'MissedMutant')]}))
            calls = []

            def run(arguments: list) -> str:
                calls.append(arguments[:3])
                return {'git': 'c' * 40 + ' 3 3 1\n', 'api': '[{"number": 4, "body": "Owner of this change: Z", "user": null}]', 'list': '[]'}.get(
                    arguments[0] if arguments[0] == 'git' else arguments[1] if arguments[1] == 'api' else arguments[2], '')

            original, survivors.shell = survivors.shell, run
            self.addCleanup(setattr, survivors, 'shell', original)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                status = survivors.main(['issues', '--repo', 'acme/app', '--head', 'H', '--rust', str(shard)])
            self.assertEqual(status, 0)
            self.assertIn('opened: mutants: lines of #4 that no test pins', out.getvalue())
            self.assertIn('1 survivors', out.getvalue())

    def test_no_survivor_writes_nothing(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            survivors.main(['issues', '--repo', 'acme/app', '--head', 'H'])
        self.assertEqual(out.getvalue().strip(), '0 survivors')


if __name__ == '__main__':
    unittest.main()
