"""`.github/advisory-checks`: the one list of checks that do not stop a merge by themselves (agency#1835).

The merge daemon reads the file from main. A name in it that no workflow produces any more (a job renamed or split without this file) would
silently make nothing advisory under that name, so every name must be a check some workflow can produce.
"""

from __future__ import annotations

import re
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
LIST = ROOT / '.github' / 'advisory-checks'
WORKFLOWS = ROOT / '.github' / 'workflows'
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import pr_areas  # noqa: E402


def names_of(text: str) -> list[str]:
    """One name per line; a line starting with `#` and a blank line are not names."""
    stripped = (line.strip() for line in text.splitlines())
    return [line for line in stripped if line and not line.startswith('#')]


def job_name(job_id: str, job: dict) -> str:
    return str(job.get('name', job_id))


def is_only_called(document: dict) -> bool:
    """A workflow that another one calls shows its jobs under the caller's key, never under their own name when a pull request runs it.

    A run by hand (`workflow_dispatch`) is not a pull request's: it does not make the jobs a check of one.
    """
    triggers = document.get('on', document.get(True))  # YAML reads a key `on` as true
    return isinstance(triggers, dict) and set(triggers) - {'workflow_dispatch'} == {'workflow_call'}


def called_workflow(job: dict, folder: Path) -> dict | None:
    uses = job.get('uses', '')
    if not uses.startswith('./.github/workflows/'):
        return None
    return yaml.safe_load((folder / Path(uses).name).read_text())['jobs']


def check_names(folder: Path) -> set[str]:
    """Every check name the workflows in a folder can produce for a pull request.

    A job gives its `name` (its key when it has none); a job that calls a workflow of the repository gives `<its key> / <called job>` for each job
    of the called one, and no name of its own: a caller's key alone is not a check. A name with an expression in it (a matrix value) stands for every value, written here as `*`; the leg of a matrix job
    (`name (leg)`) is covered by the name, not listed.
    """
    names: set[str] = set()
    for path in sorted(folder.glob('*.yml')):
        document = yaml.safe_load(path.read_text())
        for job_id, job in (document.get('jobs') or {}).items():
            called = called_workflow(job, folder)
            if called is None:
                if not is_only_called(document):
                    names.add(job_name(job_id, job))
                continue
            names.update(f'{job_id} / {job_name(inner_id, inner)}' for inner_id, inner in called.items())
    return {re.sub(r'\$\{\{.*?\}\}', '*', name) for name in names}


def unknown(listed: list[str], folder: Path) -> list[str]:
    patterns = [re.compile('.*'.join(re.escape(part) for part in produced.split('*')) + '$') for produced in check_names(folder)]
    return [name for name in listed if not any(pattern.match(name) for pattern in patterns)]


class AdvisoryChecksFile(unittest.TestCase):
    def test_every_name_is_a_check_a_workflow_produces(self) -> None:
        self.assertEqual(unknown(names_of(LIST.read_text()), WORKFLOWS), [], 'a name that no workflow produces: rename it here with the job')

    def test_a_name_is_listed_once_and_is_one_line_of_plain_text(self) -> None:
        listed = names_of(LIST.read_text())
        self.assertEqual(len(listed), len(set(listed)), 'a name twice')
        self.assertEqual([name for name in listed if re.search(r'[\t,]|  ', name)], [], 'a tab, a comma or a double space in a name')


def covers(listed: str, check: str) -> bool:
    """What the merge daemon's matcher takes for a listed name: the check itself, its legs `name (`, and the jobs of a called workflow `name / `."""
    return check == listed or check.startswith(listed + ' (') or check.startswith(listed + ' / ')


class TheEntryIsJudged(unittest.TestCase):
    """pr-result is the one required check (agency#1837): what it stands for is judged, and only the mutants (the desktop's too) and the macOS tests report beside it."""

    # The jobs of the areas of pr-advisory.yml: an area there reports beside pr-result, so the merge daemon must not wait for its checks either.
    ADVISORY_JOBS = pr_areas.read_areas(WORKFLOWS).advisory_jobs

    def test_only_the_checks_of_the_mutation_and_macos_jobs_of_the_entry_are_advisory(self) -> None:
        produced = {name for name in check_names(WORKFLOWS) if name.startswith('area-') or name in ('changes', 'pr-result')}
        listed = names_of(LIST.read_text())
        advisory = {name for name in produced if any(covers(entry, name) for entry in listed)}
        self.assertEqual(advisory, {name for name in produced if name.split(' / ')[0] in self.ADVISORY_JOBS})
        self.assertTrue(advisory, 'the mutants and the macOS tests are not listed by the names pr.yml gives them')

    def test_pr_result_is_not_listed(self) -> None:
        self.assertEqual([entry for entry in names_of(LIST.read_text()) if covers(entry, 'pr-result') or covers(entry, 'changes')], [])


class WhatCountsAsACheck(unittest.TestCase):
    def folder(self, files: dict[str, str]) -> Path:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        for name, text in files.items():
            (Path(directory.name) / name).write_text(text)
        return Path(directory.name)

    def test_the_lines_of_the_file(self) -> None:
        self.assertEqual(names_of('# a comment\n\n  proto-kani  \n# another\ne2e / nodes\n'), ['proto-kani', 'e2e / nodes'])

    def test_a_job_is_its_name_or_its_key(self) -> None:
        folder = self.folder({'a.yml': 'jobs:\n  lint:\n    runs-on: x\n  build:\n    name: build it\n    runs-on: x\n'})
        self.assertEqual(unknown(['lint', 'build it', 'build'], folder), ['build'])

    def test_a_matrix_name_is_the_name_before_the_leg(self) -> None:
        folder = self.folder({'a.yml': 'jobs:\n  mutation:\n    runs-on: x\n    strategy:\n      matrix:\n        leg: [1, 2]\n'})
        self.assertEqual(unknown(['mutation'], folder), [])

    def test_a_name_with_a_matrix_value_stands_for_every_value(self) -> None:
        folder = self.folder({'a.yml': 'jobs:\n  linux:\n    name: linux-${{ matrix.arch }}\n    runs-on: x\n'})
        self.assertEqual(unknown(['linux-arm64', 'linux-'], folder), [])
        self.assertEqual(unknown(['windows-arm64', 'x-linux-arm64'], folder), ['windows-arm64', 'x-linux-arm64'])

    def test_a_called_workflows_job_is_the_callers_key_and_its_own(self) -> None:
        folder = self.folder({
            'ci.yml': 'jobs:\n  e2e:\n    uses: ./.github/workflows/e2e.yml\n',
            'e2e.yml': 'on:\n  workflow_call:\njobs:\n  nodes:\n    runs-on: x\n  browser:\n    runs-on: x\n',
        })
        self.assertEqual(unknown(['e2e / nodes', 'e2e / browser'], folder), [])
        self.assertEqual(unknown(['nodes', 'e2e / other'], folder), ['nodes', 'e2e / other'])

    def test_a_callers_key_alone_is_not_a_check(self) -> None:
        folder = self.folder({
            'ci.yml': 'jobs:\n  e2e:\n    uses: ./.github/workflows/e2e.yml\n',
            'e2e.yml': 'on:\n  workflow_call:\njobs:\n  nodes:\n    runs-on: x\n',
        })
        self.assertEqual(unknown(['e2e'], folder), ['e2e'])

    def test_a_called_workflow_that_can_also_be_run_by_hand_still_shows_only_under_its_caller(self) -> None:
        folder = self.folder({
            'pr.yml': 'jobs:\n  workflows:\n    uses: ./.github/workflows/lint.yml\n',
            'lint.yml': 'on:\n  workflow_call:\n  workflow_dispatch:\njobs:\n  workflow-lint:\n    runs-on: x\n',
        })
        self.assertEqual(unknown(['workflows / workflow-lint'], folder), [])
        self.assertEqual(unknown(['workflow-lint'], folder), ['workflow-lint'])

    def test_a_workflow_that_a_pull_request_also_triggers_shows_its_own_names(self) -> None:
        folder = self.folder({
            'a.yml': 'on:\n  workflow_call:\n  pull_request:\njobs:\n  lint:\n    runs-on: x\n',
        })
        self.assertEqual(unknown(['lint'], folder), [])

    def test_a_name_no_workflow_produces_is_found(self) -> None:
        folder = self.folder({'a.yml': 'jobs:\n  lint:\n    runs-on: x\n'})
        self.assertEqual(unknown(['lint', 'held-owner-change'], folder), ['held-owner-change'])


if __name__ == '__main__':
    unittest.main()
