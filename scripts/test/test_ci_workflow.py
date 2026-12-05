"""ci.yml runs every area after a push to main, in a merge group and by hand, and on a pull request only for a release's: pr.yml is a pull request's checks."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

from test_workflow_concurrency import evaluate

ROOT = Path(__file__).resolve().parents[2]
CI = yaml.safe_load((ROOT / '.github' / 'workflows' / 'ci.yml').read_text())
RELEASE_BRANCH = 'release-please--branches--main'


def runs(event: str, head_ref: str = '') -> bool:
    """Whether a job of ci.yml runs for the event (`head_ref` is the branch of a pull request), by the `if` every job of it carries."""
    conditions = {job['if'] for job in CI['jobs'].values()}
    assert len(conditions) == 1, conditions
    expression = re.fullmatch(r'\$\{\{(.*)\}\}', conditions.pop().strip(), re.S).group(1).strip()
    return bool(evaluate(expression, {'github.event_name': event, 'github.head_ref': head_ref}))


class WhatCiRunsOnAPullRequest(unittest.TestCase):
    def test_every_job_has_the_same_condition(self):
        self.assertGreaterEqual(len(CI['jobs']), 6)
        for name, job in CI['jobs'].items():
            with self.subTest(job=name):
                self.assertIn('if', job)
        runs('push')  # one condition in all of them (asserted inside)

    def test_a_pull_request_of_an_ordinary_branch_runs_nothing(self):
        for branch in ('feat/web-talk', 'fix/x', 'train/1', 'release-please', 'my-release-please--branches--main', 'chore/release-please--x'):
            with self.subTest(branch=branch):
                self.assertFalse(runs('pull_request', branch))

    def test_a_release_pull_request_runs_everything_as_it_did(self):
        for branch in (RELEASE_BRANCH, RELEASE_BRANCH + '--components--node'):
            with self.subTest(branch=branch):
                self.assertTrue(runs('pull_request', branch))

    def test_a_push_a_merge_group_and_a_run_by_hand_run_everything(self):
        for event in ('push', 'merge_group', 'workflow_dispatch'):
            with self.subTest(event=event):
                self.assertTrue(runs(event))

    def test_the_snapshot_branch_gets_the_run_its_checks_job_counts(self):
        # release-snapshot.yml starts the checks of a snapshot pull request (branch test/keep-data-v<version>) by dispatching ci.yml and pr.yml on the branch, and counts
        # only those runs (gh run list --event workflow_dispatch): the held pull_request run of the same branch is not what it counts, so that one may be skipped.
        self.assertTrue(runs('workflow_dispatch', ''))
        self.assertFalse(runs('pull_request', 'test/keep-data-v0.8.0'))

    def test_the_triggers_are_still_there(self):
        triggers = CI.get(True, CI.get('on'))
        self.assertEqual(set(triggers), {'pull_request', 'push', 'workflow_dispatch', 'merge_group'})
        self.assertEqual(triggers['push'], {'branches': ['main']})


if __name__ == '__main__':
    unittest.main()
