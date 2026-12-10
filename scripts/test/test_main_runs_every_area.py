"""The run after a push to main checks every area that a pull request can be checked in (agency#1838).

The merge daemon reads one run to know whether main is red: `main.yml`. An area that `pr.yml` calls and `main.yml` does not was red on main with nobody told:
the Android tests failed on main for hours, since the run the daemon reads did not run them and their own run on the push was nobody's to read. So `main.yml`
calls every workflow `pr.yml` calls, with no condition, and a workflow it calls does not start on a push to main of its own (a second run of the commit, which no one reads).
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts' / 'ci'))

import main_reuse  # noqa: E402

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def called(document: dict) -> set[str]:
    """The files of the workflows the jobs of the document call."""
    return {Path(job['uses']).name for job in (document.get('jobs') or {}).values() if job.get('uses', '').startswith('./.github/workflows/')}


def triggers(document: dict) -> dict:
    on = document.get('on', document.get(True))
    return {on: None} if isinstance(on, str) else (on if isinstance(on, dict) else {name: None for name in on})


# The areas that judge only the lines a pull request changes: a push to main has none, so main would run them to judge nothing.
PULL_REQUEST_ONLY = {'mutation-python.yml', 'mutation-client-protocol.yml'}

# The workflows a pull request calls that main runs after a push of its own: desktop-windows.yml calls the installer check (and the desktop's checks on Windows, which main.yml
# calls for Linux), and opens an issue for the desktop when one fails.
RUN_BY_ANOTHER_WORKFLOW_ON_MAIN = {'desktop-windows-installer.yml'}


def not_called(entry: dict, other: dict) -> set[str]:
    """What `entry` calls that `other` does not."""
    return called(entry) - called(other)


def called_with_a_push_of_their_own(entry: dict, files: dict[str, dict]) -> set[str]:
    """The workflows `entry` calls that also start on a push."""
    return {name for name in called(entry) if 'push' in triggers(files[name])}


def with_a_condition(document: dict) -> set[str]:
    """The jobs that a condition or another job holds back: a run of everything has neither."""
    return {name for name, job in (document.get('jobs') or {}).items() if 'if' in job or 'needs' in job}


class TheChecks(unittest.TestCase):
    PR = {'jobs': {'area-a': {'uses': './.github/workflows/a.yml'}, 'area-b': {'uses': './.github/workflows/b.yml'}, 'pr-result': {'runs-on': 'x'}}}

    def test_an_area_the_other_run_lacks_is_found(self) -> None:
        main = {'jobs': {'a': {'uses': './.github/workflows/a.yml'}}}
        self.assertEqual(not_called(self.PR, main), {'b.yml'})
        self.assertEqual(not_called(self.PR, {'jobs': {'a': {'uses': './.github/workflows/a.yml'}, 'b': {'uses': './.github/workflows/b.yml'}}}), set())

    def test_a_called_workflow_that_starts_on_a_push_of_its_own_is_found(self) -> None:
        main = {'jobs': {'a': {'uses': './.github/workflows/a.yml'}, 'b': {'uses': './.github/workflows/b.yml'}}}
        files = {'a.yml': {'on': {'push': {'branches': ['main']}, 'workflow_call': None}}, 'b.yml': {'on': {'workflow_call': None, 'schedule': [{'cron': '1 1 * * *'}]}}}
        self.assertEqual(called_with_a_push_of_their_own(main, files), {'a.yml'})
        self.assertEqual(called_with_a_push_of_their_own(main, {**files, 'a.yml': {'on': ['workflow_call']}}), set())

    def test_a_job_with_a_condition_or_a_need_is_found(self) -> None:
        document = {'jobs': {'a': {'uses': 'x'}, 'b': {'uses': 'x', 'if': 'false'}, 'c': {'uses': 'x', 'needs': 'a'}}}
        self.assertEqual(with_a_condition(document), {'b', 'c'})


class MainRunsWhatPullRequestsRun(unittest.TestCase):
    def test_every_workflow_that_pr_yml_calls_is_called_by_main_yml(self) -> None:
        self.assertEqual(not_called(load('pr.yml'), load('main.yml')) - PULL_REQUEST_ONLY - RUN_BY_ANOTHER_WORKFLOW_ON_MAIN, set(), 'an area of pull requests that the run of main does not call: a break there is red on main and nobody is told')

    def test_the_areas_main_leaves_out_are_ones_pr_yml_calls(self) -> None:
        self.assertLessEqual(PULL_REQUEST_ONLY, called(load('pr.yml')))

    def test_a_workflow_main_leaves_to_another_workflow_is_called_by_that_one_and_by_pr_yml(self) -> None:
        for name in RUN_BY_ANOTHER_WORKFLOW_ON_MAIN:
            with self.subTest(name):
                self.assertIn(name, called(load('pr.yml')))
                self.assertIn(name, called(load('desktop-windows.yml')))
                self.assertNotIn(name, called(load('main.yml')))
                self.assertIn('push', triggers(load('desktop-windows.yml')))

    def test_main_yml_calls_each_area_and_only_the_areas_a_merge_train_may_have_passed_have_a_condition(self) -> None:
        jobs = load('main.yml')['jobs']
        areas = {name: job for name, job in jobs.items() if 'uses' in job}
        self.assertEqual(with_a_condition({'jobs': areas}), set(main_reuse.SKIPPABLE), 'the other areas are run whatever a train passed (scripts/ci/main_reuse.py says why)')
        self.assertEqual(set(jobs) - set(areas), {'reuse', 'night-red'}, 'a job that is not a call of an area')
        for name in main_reuse.SKIPPABLE:
            self.assertEqual(areas[name]['needs'], 'reuse', name)
            self.assertEqual(areas[name]['if'], "${{ !cancelled() && !contains(fromJSON(needs.reuse.outputs.skip || '[]'), '%s') }}" % name,
                             f'{name}: the run goes on when `reuse` failed (an empty output) and stops when the run is cancelled')

    def test_a_workflow_called_by_main_yml_does_not_start_on_a_push_to_main_of_its_own(self) -> None:
        files = {name: load(name) for name in called(load('main.yml'))}
        self.assertEqual(called_with_a_push_of_their_own(load('main.yml'), files), set(), 'its run is a second one of the commit, which the merge daemon does not read')

    def test_main_yml_starts_on_a_push_to_main_only(self) -> None:
        on = triggers(load('main.yml'))
        self.assertEqual(on['push'], {'branches': ['main']})


if __name__ == '__main__':
    unittest.main()
