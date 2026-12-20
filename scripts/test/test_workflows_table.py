"""docs/ci-workflows.md lists every workflow of .github/workflows with its triggers (agency#1838)."""

from __future__ import annotations

import re
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
TABLE_FILE = ROOT / 'docs' / 'ci-workflows.md'
ROW = re.compile(r'^\|\s*`([^`|]+\.yml)`\s*\|([^|]*)\|([^|]*)\|(?:[^|]*\|)?\s*$')  # the last cell, what the workflow decides, is scripts/ci/check_workflow_decides.py's
EVENT = re.compile(r'`([a-z_]+)`')


def rows(readme: str) -> dict[str, tuple[set[str], str]]:
    """The table of the file: for each workflow file, the events of its triggers cell and the text of what it does."""
    found: dict[str, tuple[set[str], str]] = {}
    for line in readme.splitlines():
        row = ROW.match(line)
        if row:
            found[row.group(1)] = (set(EVENT.findall(row.group(2))), row.group(3).strip())
    return found


def events_of(path: Path) -> set[str]:
    document = yaml.safe_load(path.read_text())
    triggers = document.get(True, document.get('on'))  # YAML 1.1 reads the key `on` as true
    if isinstance(triggers, str):
        return {triggers}
    return set(triggers)


def every_table(readme: str) -> str:
    """The lines of the doc up to the table of listeners, which has rows of its own for some of the same files."""
    return readme.split('## Listeners to pull requests', 1)[0]


def problems(readme: str, directory: Path) -> list[str]:
    readme = every_table(readme)
    table = rows(readme)
    files = {path.name: path for path in directory.glob('*.yml')}
    found = [f'{name} has no row in docs/ci-workflows.md' for name in sorted(files) if name not in table]
    found += [f'docs/ci-workflows.md has a row for {name}, which is not a workflow here' for name in sorted(table) if name not in files]
    for name in sorted(files.keys() & table.keys()):
        events, what = table[name]
        if events != events_of(files[name]):
            found.append(f'{name}: docs/ci-workflows.md says {sorted(events)}, the file has {sorted(events_of(files[name]))}')
        if not what:
            found.append(f'{name} has a row that says nothing of what it does')
    duplicated = [name for name in sorted(table) if len(re.findall(rf'^\|\s*`{re.escape(name)}`', readme, re.M)) > 1]
    return found + [f'{name} has more than one row' for name in duplicated]


def write(directory: Path, name: str, text: str) -> None:
    (directory / name).write_text(text)


CALLED = 'name: a\non:\n  workflow_call:\n  workflow_dispatch:\njobs: {}\n'
TABLE = '| Workflow | Triggers | What it does |\n| --- | --- | --- |\n'


class WorkflowsReadmeTest(unittest.TestCase):
    def test_every_workflow_has_a_row_with_its_triggers_and_no_row_is_for_a_missing_file(self) -> None:
        self.assertEqual(problems(TABLE_FILE.read_text(), WORKFLOWS), [])

    def test_a_workflow_with_no_row_is_found(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'a.yml', CALLED)
            write(directory, 'b.yml', CALLED)
            readme = TABLE + '| `a.yml` | `workflow_call`, `workflow_dispatch` | Does a. |\n'
            self.assertEqual(problems(readme, directory), ['b.yml has no row in docs/ci-workflows.md'])

    def test_a_row_for_a_file_that_is_not_there_is_found(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'a.yml', CALLED)
            readme = TABLE + '| `a.yml` | `workflow_call`, `workflow_dispatch` | Does a. |\n| `gone.yml` | `push` | Was here. |\n'
            self.assertEqual(problems(readme, directory), ['docs/ci-workflows.md has a row for gone.yml, which is not a workflow here'])

    def test_triggers_that_differ_from_the_file_are_found_whichever_way(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'a.yml', CALLED)
            for cell, said in (('`workflow_call`', ['workflow_call']), ('`workflow_call`, `workflow_dispatch`, `push`', ['push', 'workflow_call', 'workflow_dispatch'])):
                readme = TABLE + f'| `a.yml` | {cell} | Does a. |\n'
                self.assertEqual(problems(readme, directory), [f"a.yml: docs/ci-workflows.md says {said}, the file has ['workflow_call', 'workflow_dispatch']"])

    def test_the_triggers_of_a_file_are_read_in_each_form_yaml_allows(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'one.yml', 'on: push\njobs: {}\n')
            write(directory, 'two.yml', 'on: [push, pull_request]\njobs: {}\n')
            write(directory, 'three.yml', 'on:\n  push:\n    branches: [main]\n  pull_request:\njobs: {}\n')
            self.assertEqual(events_of(directory / 'one.yml'), {'push'})
            self.assertEqual(events_of(directory / 'two.yml'), {'push', 'pull_request'})
            self.assertEqual(events_of(directory / 'three.yml'), {'push', 'pull_request'})

    def test_a_row_that_says_nothing_and_a_workflow_listed_twice_are_found(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'a.yml', CALLED)
            row = '| `a.yml` | `workflow_call`, `workflow_dispatch` | Does a. |\n'
            self.assertEqual(problems(TABLE + '| `a.yml` | `workflow_call`, `workflow_dispatch` |  |\n', directory), ['a.yml has a row that says nothing of what it does'])
            self.assertEqual(problems(TABLE + row + row, directory), ['a.yml has more than one row'])


if __name__ == '__main__':
    unittest.main()
