"""The check that .github/workflows/README.md accounts for every workflow and every listener to pull requests (scripts/ci/check_workflow_readme.py, agency#4916)."""

from __future__ import annotations

import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import check_workflow_readme as check  # noqa: E402

PUSH = 'name: a\non:\n  push:\n    branches: [main]\njobs: {}\n'
PULL = 'name: a\non:\n  pull_request:\n  workflow_dispatch:\njobs: {}\n'
EVERY = '## Every workflow\n\n| Workflow | Triggers | Decides |\n| --- | --- | --- |\n'
LISTENERS = '\n## Listeners to pull requests other than pr.yml\n\n| Workflow | Reason | Issue |\n| --- | --- | --- |\n'


def readme(every: str = '', listeners: str = '') -> str:
    return EVERY + every + LISTENERS + listeners


def run(readme_text: str, **workflows: str) -> list[str]:
    with tempfile.TemporaryDirectory() as folder:
        for name, text in workflows.items():
            (Path(folder) / f'{name}.yml').write_text(text)
        return check.problems(readme_text, Path(folder))


class TheRealTree(unittest.TestCase):
    def test_every_workflow_and_every_listener_is_accounted_for(self) -> None:
        self.assertEqual(check.problems(check.README.read_text(), check.WORKFLOWS), [])

    def test_the_only_required_row_is_the_entry_workflow(self) -> None:
        rows = check.sections(check.README.read_text())[check.EVERY_HEADING]
        self.assertEqual([name for name, cells in rows if cells[1] == '`required`'], [check.ENTRY])

    def test_the_script_passes_on_the_tree_and_says_so(self) -> None:
        done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'check_workflow_readme.py')], capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stdout.strip()), (0, 'Every workflow has a row, and every listener to pull requests has a reason.'))


class TheTriggersOfAFile(unittest.TestCase):
    def test_each_form_yaml_allows_is_read(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            for name, text, expected in (
                ('one', 'on: push\njobs: {}\n', {'push'}),
                ('two', 'on: [push, pull_request]\njobs: {}\n', {'push', 'pull_request'}),
                ('three', 'on:\n  push:\n    branches: [main]\n  pull_request:\njobs: {}\n', {'push', 'pull_request'}),
            ):
                path = Path(folder) / f'{name}.yml'
                path.write_text(text)
                with self.subTest(name):
                    self.assertEqual(check.events_of(path), expected)


class TheRowsOfASection(unittest.TestCase):
    def test_rows_are_read_by_section_in_order_with_trimmed_cells(self) -> None:
        text = '# Title\n| `x.yml` | `push` | `report` |\n## One\n| `a.yml` | `push` |  `report` |\n| `b.yml` | cell | other |\nprose | `c.yml` | no |\n## Two\n| `d.yml` | why | — |\n'
        self.assertEqual(check.sections(text), {
            '## One': [('a.yml', ['`push`', '`report`']), ('b.yml', ['cell', 'other'])],
            '## Two': [('d.yml', ['why', '—'])],
        })

    def test_a_heading_that_is_not_second_level_is_no_section(self) -> None:
        self.assertEqual(check.sections('## One\n### Not\n| `a.yml` | x |\n'), {'## One': [('a.yml', ['x'])]})


class TheTableOfEveryWorkflow(unittest.TestCase):
    ROW = '| `a.yml` | `push` | `report` |\n'

    def test_a_row_that_matches_its_file_is_no_problem(self) -> None:
        self.assertEqual(run(readme(self.ROW), a=PUSH), [])

    def test_a_workflow_with_no_row_is_found(self) -> None:
        self.assertEqual(run(readme(self.ROW), a=PUSH, b=PUSH), ['b.yml has no row in the table of every workflow'])

    def test_a_row_for_a_file_that_is_not_there_is_found(self) -> None:
        self.assertEqual(run(readme(self.ROW + '| `gone.yml` | `push` | `report` |\n'), a=PUSH),
                         ['the table of every workflow has a row for gone.yml, which is not a workflow here'])

    def test_triggers_that_differ_are_found_in_both_directions(self) -> None:
        self.assertEqual(run(readme('| `a.yml` | `push`, `schedule` | `report` |\n'), a=PUSH), ["a.yml: the README says ['push', 'schedule'], the file has ['push']"])
        self.assertEqual(run(readme('| `a.yml` | `push` | `report` |\n'), a=PULL), ["a.yml: the README says ['push'], the file has ['pull_request', 'workflow_dispatch']"] + [
            'a.yml listens to pull requests and has no row in the table of listeners'])

    def test_a_workflow_listed_twice_is_found(self) -> None:
        self.assertEqual(run(readme(self.ROW + self.ROW), a=PUSH), ['a.yml has more than one row in the table of every workflow'])

    def test_a_row_without_both_cells_is_found(self) -> None:
        for row in ('| `a.yml` | `push` |\n', '| `a.yml` | `push` | `report` | extra |\n'):
            with self.subTest(row):
                self.assertEqual(run(readme(row), a=PUSH), ['a.yml: its row in the table of every workflow needs a triggers cell and a decides cell'])

    def test_each_word_of_decides_is_accepted_and_another_is_found(self) -> None:
        for word in check.DECIDES[1:]:
            with self.subTest(word):
                self.assertEqual(run(readme(f'| `a.yml` | `push` | `{word}` |\n'), a=PUSH), [])
        for cell in ('`maybe`', 'report', '`report` and more', ''):
            with self.subTest(cell):
                self.assertEqual(run(readme(f'| `a.yml` | `push` | {cell} |\n'), a=PUSH),
                                 [f'a.yml: what it decides is `{cell}`, which is none of {", ".join(check.DECIDES)}'])

    def test_only_the_entry_workflow_can_be_required(self) -> None:
        self.assertEqual(run(readme('| `a.yml` | `push` | `required` |\n'), a=PUSH), ['a.yml is marked required, and only pr.yml is (pr-result)'])
        self.assertEqual(run(readme(f'| `{check.ENTRY}` | `push` | `required` |\n'), **{'pr': PUSH}), [])

    def test_the_decides_cell_may_not_hide_behind_the_triggers_cell(self) -> None:
        self.assertEqual(run(readme('| `a.yml` | `push` `report` | ok |\n'), a=PUSH), [
            "a.yml: the README says ['push', 'report'], the file has ['push']",
            f'a.yml: what it decides is `ok`, which is none of {", ".join(check.DECIDES)}',
        ])


class TheTableOfListeners(unittest.TestCase):
    EVERY = '| `a.yml` | `pull_request`, `workflow_dispatch` | `release` |\n'

    def test_a_listener_with_a_reason_and_an_issue_is_no_problem(self) -> None:
        self.assertEqual(run(readme(self.EVERY, '| `a.yml` | Tests the file before merge. | — |\n'), a=PULL), [])

    def test_a_listener_with_no_row_is_found(self) -> None:
        self.assertEqual(run(readme(self.EVERY), a=PULL), ['a.yml listens to pull requests and has no row in the table of listeners'])

    def test_the_entry_workflow_needs_no_row(self) -> None:
        self.assertEqual(run(readme(f'| `{check.ENTRY}` | `pull_request`, `workflow_dispatch` | `required` |\n'), **{'pr': PULL}), [])

    def test_pull_request_target_is_a_listener_too(self) -> None:
        target = 'name: a\non:\n  pull_request_target:\njobs: {}\n'
        self.assertEqual(run(readme('| `a.yml` | `pull_request_target` | `report` |\n'), a=target), ['a.yml listens to pull requests and has no row in the table of listeners'])

    def test_a_workflow_that_does_not_listen_is_no_listener(self) -> None:
        self.assertEqual(run(readme('| `a.yml` | `push` | `report` |\n'), a=PUSH), [])

    def test_a_row_for_a_workflow_that_does_not_listen_is_found(self) -> None:
        self.assertEqual(run(readme('| `a.yml` | `push` | `report` |\n', '| `a.yml` | Why. | — |\n'), a=PUSH),
                         ['the table of listeners has a row for a.yml, which does not listen to pull requests'])
        self.assertEqual(run(readme('', '| `gone.yml` | Why. | — |\n')), ['the table of listeners has a row for gone.yml, which does not listen to pull requests'])

    def test_a_row_with_no_reason_or_no_issue_is_found(self) -> None:
        wrong = 'a.yml: its row in the table of listeners needs a reason and an issue (`—` for none)'
        for row in ('| `a.yml` |  | — |\n', '| `a.yml` | Why. |  |\n', '| `a.yml` | Why. |\n', '| `a.yml` | Why. | — | extra |\n'):
            with self.subTest(row):
                self.assertEqual(run(readme(self.EVERY, row), a=PULL), [wrong])

    def test_a_listener_listed_twice_is_found(self) -> None:
        row = '| `a.yml` | Why. | — |\n'
        self.assertEqual(run(readme(self.EVERY, row + row), a=PULL), ['a.yml has more than one row in the table of listeners'])


class TheSections(unittest.TestCase):
    def test_a_missing_section_is_named_and_nothing_else_is_judged(self) -> None:
        self.assertEqual(run('# Workflows\n', a=PUSH), [f'the README has no section "{check.EVERY_HEADING}"', f'the README has no section "{check.LISTENERS_HEADING}"'])
        self.assertEqual(run(EVERY + '| `a.yml` | `push` | `report` |\n', a=PUSH), [f'the README has no section "{check.LISTENERS_HEADING}"'])
        self.assertEqual(run(LISTENERS, a=PUSH), [f'the README has no section "{check.EVERY_HEADING}"'])


class TheScript(unittest.TestCase):
    def call(self, argv: list[str], found: list[str]) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(check, 'problems', return_value=found), mock.patch.object(Path, 'read_text', return_value=''), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = check.main(argv)
        return code, out.getvalue(), err.getvalue()

    def test_a_problem_fails_and_is_printed_with_what_to_do(self) -> None:
        code, out, err = self.call([], ['b.yml has no row in the table of every workflow'])
        self.assertEqual(code, 1)
        self.assertEqual(out.splitlines()[0], 'b.yml has no row in the table of every workflow')
        self.assertIn('Fix .github/workflows/README.md', out.splitlines()[-1])
        self.assertEqual(err, '')

    def test_no_problem_passes(self) -> None:
        self.assertEqual(self.call([], []), (0, 'Every workflow has a row, and every listener to pull requests has a reason.\n', ''))

    def test_the_script_refuses_an_argument_given_on_its_command_line(self) -> None:
        done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'check_workflow_readme.py'), 'x'], capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stdout, done.stderr.strip()), (2, '', 'check_workflow_readme.py'))

    def test_an_argument_is_refused_with_the_usage(self) -> None:
        code, out, err = self.call(['x'], [])
        self.assertEqual((code, out), (2, ''))
        self.assertEqual(err.strip(), 'check_workflow_readme.py')


if __name__ == '__main__':
    unittest.main()
