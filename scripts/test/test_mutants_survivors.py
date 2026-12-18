"""scripts/ci/mutants_survivors.py: the survivors of the nightly mutants, kept in one open issue per area (agency#3083, agency#4922).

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

Mutant = survivors.Mutant
Item = survivors.Item
Issue = survivors.Issue
CORE = 'test(core): pin or name the surviving mutants of agency-core'
WEB = 'test(web): pin or name the surviving mutants of the web client'


def rust_outcome(name: str, summary: str) -> dict:
    return {'scenario': {'Mutant': {'name': name}}, 'summary': summary}


def never_gone(file: str) -> bool:
    return False


class ReadTests(unittest.TestCase):
    def test_rust_survivors_timeouts_unconfirmed_caught_and_unviable_mutants_are_judged_and_the_rest_is_not(self):
        outcomes = {'outcomes': [
            rust_outcome('crates/a/src/x.rs:12:5: replace f -> bool with true', 'MissedMutant'),
            rust_outcome('crates/a/src/x.rs:20:9: replace == with !=', 'Timeout'),
            rust_outcome('crates/a/src/y.rs:3:1: delete !', 'Unconfirmed'),
            rust_outcome('crates/a/src/y.rs:4:1: delete !', 'CaughtMutant'),
            rust_outcome('crates/a/src/y.rs:5:1: delete !', 'Unviable'),
            rust_outcome('crates/a/src/y.rs:6:1: delete !', 'Failure'),
            {'scenario': 'Baseline', 'summary': 'Success'},
        ]}
        self.assertEqual(survivors.rust_mutants(outcomes), [
            Mutant('crates/a/src/x.rs', 12, 'replace f -> bool with true', 'survived'),
            Mutant('crates/a/src/x.rs', 20, 'replace == with !=', 'timed out'),
            Mutant('crates/a/src/y.rs', 3, 'delete !', 'not confirmed by the tests of the whole workspace'),
            Mutant('crates/a/src/y.rs', 4, 'delete !', ''),
            Mutant('crates/a/src/y.rs', 5, 'delete !', ''),
        ])

    def test_a_name_that_is_not_a_mutant_name_is_left_out(self):
        self.assertEqual(survivors.rust_mutants({'outcomes': [rust_outcome('no line here', 'MissedMutant')]}), [])

    def test_a_report_with_no_outcomes_has_no_mutant(self):
        self.assertEqual(survivors.rust_mutants({}), [])

    def test_web_mutants_that_were_judged_are_listed_with_the_folder_of_the_client_and_one_no_test_covers_is_not(self):
        def mutant(status, line, replacement='x'):
            return {'status': status, 'mutatorName': 'M', 'replacement': replacement, 'location': {'start': {'line': line}}}
        report = {'files': {'src/a.ts': {'mutants': [
            mutant('Survived', 7, '!=='), mutant('Timeout', 9), mutant('Killed', 11), mutant('CompileError', 12), mutant('RuntimeError', 13),
            mutant('Ignored', 14), mutant('NoCoverage', 15), mutant('Pending', 16),
        ]}}}
        self.assertEqual(survivors.web_mutants(report), [
            Mutant('web/src/a.ts', 7, 'M to !==', 'survived'), Mutant('web/src/a.ts', 9, 'M to x', 'timed out'),
            Mutant('web/src/a.ts', 11, 'M to x', ''), Mutant('web/src/a.ts', 12, 'M to x', ''),
            Mutant('web/src/a.ts', 13, 'M to x', ''), Mutant('web/src/a.ts', 14, 'M to x', ''),
        ])

    def test_a_web_mutant_with_no_names_still_has_a_text(self):
        report = {'files': {'src/a.ts': {'mutants': [{'status': 'Survived', 'location': {'start': {'line': 1}}}]}}}
        self.assertEqual(survivors.web_mutants(report), [Mutant('web/src/a.ts', 1, 'mutation to ?', 'survived')])

    def test_a_web_report_with_no_files_has_no_mutant(self):
        self.assertEqual(survivors.web_mutants({}), [])
        self.assertEqual(survivors.web_mutants({'files': None}), [])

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


class AreaTests(unittest.TestCase):
    def test_a_crate_is_an_area_and_so_is_the_web_client_and_any_other_first_folder(self):
        self.assertEqual(survivors.area_of('crates/agency-core/src/a.rs'), 'agency-core')
        self.assertEqual(survivors.area_of('web/src/a.ts'), 'web')
        self.assertEqual(survivors.area_of('android/client/a.kt'), 'android')
        self.assertEqual(survivors.area_of('crates/agency-x/lib.rs'), 'agency-x')
        self.assertEqual(survivors.area_of('crates/a.rs'), 'crates')
        self.assertEqual(survivors.area_of('build.rs'), 'build.rs')

    def test_the_titles_are_those_of_the_area_issues_that_are_open(self):
        self.assertEqual(survivors.title_of('agency-core'), CORE)
        self.assertEqual(survivors.title_of('agency-proto'), 'test(proto): pin or name the surviving mutants of agency-proto')
        self.assertEqual(survivors.title_of('web'), WEB)
        self.assertEqual(survivors.title_of('android'), 'test(android): pin or name the surviving mutants of android')

    def test_a_title_gives_its_area_back_and_any_other_title_none(self):
        for area in ('agency-core', 'web', 'android'):
            self.assertEqual(survivors.area_of_title(survivors.title_of(area)), area)
        self.assertIsNone(survivors.area_of_title('mutants: lines of #11 that no test pins'))
        self.assertIsNone(survivors.area_of_title('test(x): pin or name the surviving mutants of agency-core'))
        self.assertIsNone(survivors.area_of_title('fix(core): pin or name the surviving mutants of agency-core'))


BODY = '''## Why

Gathered.

## Lines (3 in 2 files)


### `crates/agency-core/src/a.rs`

- [ ] 10: replace == with != in f (survived)
- [x] 12: delete ! in g (survived) (#77)

### `crates/agency-core/src/b.rs`

- [ ] 5: replace f -> bool with true (timed out)

## Done when

- Every line above is ticked.

Gathered from: #1 #2
'''


class BodyTests(unittest.TestCase):
    def test_the_lines_of_each_file_are_read_with_their_marks_and_the_text_around_them_is_kept(self):
        issue = survivors.parse_body(BODY)
        self.assertEqual(issue.before, '## Why\n\nGathered.')
        self.assertEqual(issue.after, '## Done when\n\n- Every line above is ticked.\n\nGathered from: #1 #2')
        self.assertEqual(issue.files, {
            'crates/agency-core/src/a.rs': (Item(False, 10, 'replace == with != in f (survived)'), Item(True, 12, 'delete ! in g (survived) (#77)')),
            'crates/agency-core/src/b.rs': (Item(False, 5, 'replace f -> bool with true (timed out)'),),
        })

    def test_a_body_written_on_the_web_with_crlf_and_a_capital_x_reads_the_same(self):
        issue = survivors.parse_body(BODY.replace('[x]', '[X]').replace('\n', '\r\n'))
        self.assertEqual(issue, survivors.parse_body(BODY))

    def test_a_file_named_twice_keeps_the_lines_of_both_and_a_line_before_any_file_is_left_out(self):
        issue = survivors.parse_body('## Lines\n- [ ] 1: stray (survived)\n### `a.rs`\n- [ ] 2: x (survived)\nnote\n### `a.rs`\n- [ ] 3: y (survived)\n### `b.rs`\n')
        self.assertEqual(issue.files, {'a.rs': (Item(False, 2, 'x (survived)'), Item(False, 3, 'y (survived)')), 'b.rs': ()})
        self.assertEqual((issue.before, issue.after), ('', ''))

    def test_a_heading_right_after_the_lines_heading_ends_an_empty_section(self):
        self.assertEqual(survivors.parse_body('## Lines (0 in 0 files)\n## Done when\n'), Issue('', {}, '## Done when'))

    def test_a_body_with_no_lines_section_is_all_before_it(self):
        self.assertEqual(survivors.parse_body('\n## Why\n\nNothing.\n'), Issue('## Why\n\nNothing.', {}, ''))

    def test_the_section_ends_at_the_next_heading_of_its_level_not_at_a_file(self):
        issue = survivors.parse_body('## Lines\n### `a.rs`\n- [ ] 1: x (survived)\n## After\n### `b.rs`\n- [ ] 2: y (survived)')
        self.assertEqual(list(issue.files), ['a.rs'])
        self.assertEqual(issue.after, '## After\n### `b.rs`\n- [ ] 2: y (survived)')

    def test_it_is_written_back_as_it_was_read_with_the_count_of_its_lines_and_files(self):
        self.assertEqual(survivors.render(survivors.parse_body(BODY)), BODY.replace('(3 in 2 files)\n\n\n', '(3 in 2 files)\n\n'))

    def test_the_files_are_written_in_order_of_their_names(self):
        text = survivors.render(Issue('', {'b.rs': (Item(False, 1, 'x'),), 'a.rs': (Item(True, 2, 'y'),)}, ''))
        self.assertEqual(text, '## Lines (2 in 2 files)\n\n### `a.rs`\n\n- [x] 2: y\n\n### `b.rs`\n\n- [ ] 1: x\n')


class UpdateTests(unittest.TestCase):
    A = 'crates/agency-core/src/a.rs'
    B = 'crates/agency-core/src/b.rs'

    def update(self, mutants, gone=never_gone):
        return survivors.updated(survivors.parse_body(BODY), mutants, gone).files

    def test_a_listed_line_whose_mutant_a_test_now_catches_is_ticked(self):
        files = self.update([Mutant(self.A, 10, 'replace == with != in f', '')])
        self.assertEqual(files[self.A][0], Item(True, 10, 'replace == with != in f (survived)'))

    def test_a_listed_line_the_run_judged_with_no_such_mutant_any_more_is_ticked(self):
        files = self.update([Mutant(self.A, 10, 'replace < with <= in f', '')])
        self.assertTrue(files[self.A][0].ticked)

    def test_a_listed_line_whose_mutant_survives_again_stays_open_and_is_not_listed_twice(self):
        files = self.update([Mutant(self.A, 10, 'replace == with != in f', 'timed out')])
        self.assertEqual(files[self.A][:1], (Item(False, 10, 'replace == with != in f (survived)'),))
        self.assertEqual(len(files[self.A]), 2)

    def test_a_ticked_line_whose_mutant_survives_again_is_unticked(self):
        files = self.update([Mutant(self.A, 12, 'delete ! in g', 'survived')])
        self.assertEqual(files[self.A][1], Item(False, 12, 'delete ! in g (survived) (#77)'))

    def test_a_line_names_a_mutant_of_its_line_and_change_only(self):
        item = Item(False, 10, 'delete ! in g (survived) (#77)')
        self.assertTrue(item.names(Mutant('a.rs', 10, 'delete ! in g', '')))
        self.assertFalse(item.names(Mutant('a.rs', 11, 'delete ! in g', '')))
        self.assertFalse(item.names(Mutant('a.rs', 10, 'delete !', '')))
        self.assertFalse(item.names(Mutant('a.rs', 11, 'delete !', '')))

    def test_a_mutant_with_the_same_change_on_another_line_does_not_name_a_listed_line(self):
        files = self.update([Mutant(self.A, 11, 'replace == with != in f', '')])
        self.assertFalse(files[self.A][0].ticked)

    def test_a_line_the_run_did_not_judge_is_left_as_it_is(self):
        before = survivors.parse_body(BODY).files
        self.assertEqual(self.update([Mutant(self.B, 6, 'x', '')]), before)
        self.assertEqual(self.update([]), before)

    def test_a_new_survivor_is_added_under_its_file_in_line_order_once(self):
        files = self.update([Mutant(self.A, 11, 'replace + with -', 'survived'), Mutant(self.A, 11, 'replace + with -', 'survived'),
                             Mutant(self.A, 1, 'delete !', 'timed out')])
        self.assertEqual([item.line for item in files[self.A]], [1, 10, 11, 12])
        self.assertEqual(files[self.A][0], Item(False, 1, 'delete ! (timed out)'))

    def test_a_new_survivor_of_a_file_not_listed_gets_its_file_and_a_caught_one_does_not(self):
        files = self.update([Mutant('crates/agency-core/src/c.rs', 4, 'delete !', 'survived'), Mutant('crates/agency-core/src/d.rs', 4, 'delete !', '')])
        self.assertEqual(files['crates/agency-core/src/c.rs'], (Item(False, 4, 'delete ! (survived)'),))
        self.assertNotIn('crates/agency-core/src/d.rs', files)

    def test_the_lines_of_a_file_that_is_gone_are_ticked_and_those_of_a_file_that_is_not_are_not(self):
        files = self.update([], gone=lambda file: file == self.B)
        self.assertEqual(files[self.B], (Item(True, 5, 'replace f -> bool with true (timed out)'),))
        self.assertFalse(files[self.A][0].ticked)

    def test_whether_a_file_is_gone_is_asked_only_of_a_listed_file(self):
        asked = []
        survivors.updated(Issue('', {}, ''), [Mutant('c.rs', 1, 'x', 'survived')], lambda file: asked.append(file) or True)
        self.assertEqual(asked, [])

    def test_the_change_says_how_many_lines_were_added_ticked_and_unticked(self):
        before = survivors.parse_body(BODY)
        after = survivors.updated(before, [Mutant(self.A, 10, 'replace == with != in f', ''), Mutant(self.A, 12, 'delete ! in g', 'survived'),
                                           Mutant(self.A, 3, 'x', 'survived'), Mutant(self.A, 4, 'y', 'survived')], never_gone)
        self.assertEqual(survivors.changes(before, after), '2 added, 1 ticked, 1 unticked')
        self.assertEqual(survivors.changes(before, before), '0 added, 0 ticked, 0 unticked')


class FakeGitHub:
    """Answers the calls of Gh as GitHub and git would, keeps the open issues, and records the calls that write."""

    def __init__(self, issues: list, files: tuple = ()):
        self.issues, self.files, self.writes, self.calls = issues, files, [], []

    def __call__(self, arguments: list) -> str:
        self.calls.append(arguments)
        if arguments[:3] == ['gh', 'issue', 'list']:
            return json.dumps(self.issues)
        if arguments[:3] == ['git', 'ls-tree', '--name-only']:
            return arguments[-1] + '\n' if arguments[-1] in self.files else ''
        if arguments[:3] == ['gh', 'issue', 'create']:
            self.writes.append(arguments)
            self.issues.append({'number': 100 + len(self.writes), 'title': arguments[arguments.index('--title') + 1], 'body': arguments[-1]})
            return ''
        if arguments[:3] == ['gh', 'issue', 'edit']:
            self.writes.append(arguments)
            next(issue for issue in self.issues if str(issue['number']) == arguments[3])['body'] = arguments[-1]
            return ''
        raise AssertionError(f'unexpected call {arguments}')


def night(github: FakeGitHub, mutants: list) -> str:
    """One nightly run's issue step on these mutants, with `github` as GitHub and git; what it printed."""
    with tempfile.TemporaryDirectory() as folder:
        shard = pathlib.Path(folder) / 'shard'
        shard.mkdir()
        outcomes = [rust_outcome(f'{m.file}:{m.line}:1: {m.change}', 'MissedMutant' if m.kind else 'CaughtMutant') for m in mutants]
        (shard / 'outcomes.json').write_text(json.dumps({'outcomes': outcomes}))
        original, survivors.shell = survivors.shell, github
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                status = survivors.main(['issues', '--repo', 'acme/app', '--head', 'H', '--rust', str(shard)])
        finally:
            survivors.shell = original
        assert status == 0
        return out.getvalue()


class NightTests(unittest.TestCase):
    A = 'crates/agency-core/src/a.rs'

    def test_a_second_night_with_new_survivors_edits_the_open_area_issue_files_nothing_new_and_ticks_a_line_now_caught(self):
        github = FakeGitHub([{'number': 5, 'title': 'other', 'body': ''}], files=(self.A,))
        first = night(github, [Mutant(self.A, 10, 'replace == with != in f', 'survived')])
        self.assertEqual(first.splitlines()[0], f'opened: {CORE}')
        self.assertEqual([write[:3] for write in github.writes], [['gh', 'issue', 'create']])
        second = night(github, [Mutant(self.A, 10, 'replace == with != in f', ''), Mutant(self.A, 30, 'delete !', 'survived'),
                                Mutant('crates/agency-core/src/b.rs', 2, 'replace + with -', 'survived')])
        self.assertEqual(second.splitlines()[0], f'edited #101: {CORE} (2 added, 1 ticked, 0 unticked)')
        self.assertEqual([write[:4] for write in github.writes], [['gh', 'issue', 'create', '--repo'], ['gh', 'issue', 'edit', '101']])
        self.assertEqual(len([issue for issue in github.issues if issue['title'] == CORE]), 1)
        body = github.issues[-1]['body']
        self.assertIn('- [x] 10: replace == with != in f (survived)', body)
        self.assertIn('- [ ] 30: delete ! (survived)', body)
        self.assertIn('### `crates/agency-core/src/b.rs`\n\n- [ ] 2: replace + with - (survived)', body)
        self.assertIn('## Lines (3 in 2 files)', body)

    def test_each_area_has_its_own_issue_and_one_already_open_is_edited_not_opened(self):
        github = FakeGitHub([{'number': 7, 'title': CORE, 'body': BODY}], files=(self.A, 'crates/agency-core/src/b.rs'))
        said = night(github, [Mutant(self.A, 40, 'x', 'survived'), Mutant('crates/agency-proto/src/p.rs', 1, 'y', 'survived')])
        self.assertIn(f'edited #7: {CORE} (1 added, 0 ticked, 0 unticked)', said)
        self.assertIn('opened: test(proto): pin or name the surviving mutants of agency-proto', said)
        self.assertEqual(github.writes[0][:7], ['gh', 'issue', 'edit', '7', '--repo', 'acme/app', '--body'])
        self.assertEqual(github.writes[1][:6], ['gh', 'issue', 'create', '--repo', 'acme/app', '--title'])

    def test_an_open_area_issue_with_nothing_to_change_is_not_edited(self):
        github = FakeGitHub([{'number': 7, 'title': CORE, 'body': BODY}], files=(self.A, 'crates/agency-core/src/b.rs'))
        said = night(github, [Mutant(self.A, 10, 'replace == with != in f', 'survived'), Mutant('web/src/a.ts', 3, 'x', '')])
        self.assertEqual(said.splitlines(), [f'unchanged #7: {CORE}', '1 survivors of 2 judged'])
        self.assertEqual(github.writes, [])

    def test_an_open_area_issue_the_night_judged_nothing_of_still_has_a_gone_file_ticked(self):
        github = FakeGitHub([{'number': 7, 'title': CORE, 'body': BODY}], files=(self.A,))
        said = night(github, [Mutant('web/src/a.ts', 3, 'x', '')])
        self.assertEqual(said.splitlines()[0], f'edited #7: {CORE} (0 added, 1 ticked, 0 unticked)')
        self.assertIn('- [x] 5: replace f -> bool with true (timed out)', github.issues[0]['body'])
        self.assertIn(['git', 'ls-tree', '--name-only', 'H', '--', 'crates/agency-core/src/b.rs'], github.calls)

    def test_an_issue_with_a_body_of_null_is_read_as_empty_and_the_first_of_two_with_one_title_is_kept(self):
        github = FakeGitHub([{'number': 7, 'title': CORE, 'body': None}, {'number': 8, 'title': CORE, 'body': BODY}])
        said = night(github, [Mutant(self.A, 1, 'x', 'survived')])
        self.assertIn(f'edited #7: {CORE} (1 added, 0 ticked, 0 unticked)', said)
        self.assertEqual(github.issues[0]['body'], '## Lines (1 in 1 files)\n\n### `crates/agency-core/src/a.rs`\n\n- [ ] 1: x (survived)\n')

    def test_a_new_area_issue_says_why_what_and_when_it_is_done_and_nothing_of_what_a_survivor_allows(self):
        github = FakeGitHub([])
        night(github, [Mutant(self.A, 3, 'delete !', 'survived')])
        body = github.writes[0][-1]
        self.assertTrue(body.startswith('## Why\n\nThe nightly mutants run changed each of these lines'))
        self.assertIn('- [ ] 3: delete ! (survived)', body)
        self.assertTrue(body.endswith('## Done when\n\n- Every line above is ticked, and the next nightly run files nothing new for these files.\n'))
        for word in ('exploit', 'attack', 'bypass', 'vulnerab'):
            self.assertNotIn(word, body.lower())

    def test_an_area_with_no_open_issue_and_no_survivor_gets_none(self):
        github = FakeGitHub([])
        self.assertEqual(night(github, [Mutant(self.A, 3, 'delete !', '')]).strip(), '0 survivors of 1 judged')
        self.assertEqual(github.writes, [])

    def test_the_search_asks_for_the_open_area_issues_with_their_bodies(self):
        github = FakeGitHub([])
        survivors.Gh('acme/app', 'H', github).open_issues()
        self.assertEqual(github.calls[0], ['gh', 'issue', 'list', '--repo', 'acme/app', '--state', 'open', '--search',
                                           '"pin or name the surviving mutants of" in:title', '--limit', '200', '--json', 'number,title,body'])

    def test_an_empty_answer_of_the_search_is_no_issue(self):
        self.assertEqual(survivors.Gh('acme/app', 'H', lambda arguments: '').open_issues(), {})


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

    def test_run_as_a_script_with_nothing_judged_it_asks_github_nothing_and_ends_well(self):
        result = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'mutants_survivors.py'), 'issues', '--repo', 'r', '--head', 'h'],
                                capture_output=True, text=True, check=False)
        self.assertEqual((result.returncode, result.stdout.strip()), (0, '0 survivors of 0 judged'))


if __name__ == '__main__':
    unittest.main()
