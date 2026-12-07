"""Every job that runs steps has a time limit of its own (agency#3274).

A job without `timeout-minutes` has GitHub's default of 6 hours, so one that stalls holds its runner, and the merge train that waits for it, until someone ends
it (#3266: a hung test held a train for 24 minutes). A job that only calls a reusable workflow (`uses:`) cannot carry the key: the jobs of the workflow it calls do.
Each limit is set from the job's own measured times: three times the 99th percentile of its recent runs, rounded up to 5 minutes, and more for a job that is run
rarely or that builds from nothing when a cache is lost (the numbers are in the pull request that set them).
"""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'


def jobs_without_a_limit(document: dict) -> list[str]:
    """The jobs of the workflow that run steps and have no positive whole number of minutes as their limit."""
    missing = []
    for name, job in (document.get('jobs') or {}).items():
        if 'uses' in job:
            continue
        minutes = job.get('timeout-minutes')
        if isinstance(minutes, bool) or not isinstance(minutes, int) or minutes < 1:
            missing.append(name)
    return missing


class TheCheck(unittest.TestCase):
    def test_a_job_without_a_limit_is_found(self) -> None:
        document = {'jobs': {'build': {'runs-on': 'x', 'steps': []}, 'test': {'runs-on': 'x', 'timeout-minutes': 10, 'steps': []}}}
        self.assertEqual(jobs_without_a_limit(document), ['build'])

    def test_a_job_that_calls_a_workflow_is_not_asked_for_one_since_the_key_is_not_allowed_on_it(self) -> None:
        self.assertEqual(jobs_without_a_limit({'jobs': {'call': {'uses': './.github/workflows/rust.yml'}}}), [])

    def test_a_limit_that_is_not_a_positive_whole_number_is_none(self) -> None:
        for value in (0, -5, 'ten', 2.5, True, None):
            with self.subTest(value=value):
                self.assertEqual(jobs_without_a_limit({'jobs': {'job': {'runs-on': 'x', 'timeout-minutes': value, 'steps': []}}}), ['job'])

    def test_a_workflow_without_jobs_has_none_to_miss(self) -> None:
        self.assertEqual(jobs_without_a_limit({'on': 'push'}), [])


class TheWorkflows(unittest.TestCase):
    def test_every_job_that_runs_steps_has_a_limit(self) -> None:
        missing = {}
        for path in sorted(WORKFLOWS.glob('*.yml')):
            found = jobs_without_a_limit(yaml.safe_load(path.read_text()))
            if found:
                missing[path.name] = found
        self.assertEqual(missing, {}, 'a job without `timeout-minutes` runs for up to 6 hours when it stalls: give it the p99 of its recent runs times three, to 5 minutes')


if __name__ == '__main__':
    unittest.main()
