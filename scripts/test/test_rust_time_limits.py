"""A test or a job of the Rust checks that stops answering ends in minutes and does not hold its runner, and the merge train behind it, for the six hours
a job has by default (agency#3266): nextest ends a test that has run too long (.config/nextest.toml), and each job of rust.yml has a time limit."""

from __future__ import annotations

import tomllib
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
NEXTEST = ROOT / '.config' / 'nextest.toml'
WORKFLOW = ROOT / '.github' / 'workflows' / 'rust.yml'

# The slowest test alone takes 33 s (the comment of the profile): a limit below that ends tests that are fine.
SLOWEST_TEST_SECONDS = 33
# A hung test is out of the way within this many seconds, and a job that stalled within this many minutes.
LONGEST_HUNG_TEST_SECONDS = 300
LONGEST_JOB_MINUTES = 30


class SlowTimeout(unittest.TestCase):
    def setUp(self) -> None:
        profile = tomllib.loads(NEXTEST.read_text())['profile']['ci']
        self.slow = profile['slow-timeout']

    def test_the_ci_profile_ends_a_test_that_runs_on(self) -> None:
        self.assertIn('terminate-after', self.slow, 'without terminate-after nextest only says SLOW and never ends the test')
        self.assertGreaterEqual(self.slow['terminate-after'], 1)

    def test_the_limit_is_above_the_slowest_test_and_a_hang_does_not_last(self) -> None:
        period = int(self.slow['period'].removesuffix('s'))
        limit = period * self.slow['terminate-after']
        self.assertGreater(limit, SLOWEST_TEST_SECONDS * 2, 'a test that is slow under load would be ended')
        self.assertLessEqual(limit, LONGEST_HUNG_TEST_SECONDS)


class JobLimits(unittest.TestCase):
    def test_each_job_has_a_time_limit_in_minutes_that_is_no_hour_long(self) -> None:
        jobs = yaml.safe_load(WORKFLOW.read_text())['jobs']
        self.assertTrue(jobs)
        for name, job in jobs.items():
            with self.subTest(job=name):
                self.assertIn('timeout-minutes', job)
                self.assertIsInstance(job['timeout-minutes'], int)
                self.assertGreaterEqual(job['timeout-minutes'], 5)
                self.assertLessEqual(job['timeout-minutes'], LONGEST_JOB_MINUTES)


if __name__ == '__main__':
    unittest.main()
