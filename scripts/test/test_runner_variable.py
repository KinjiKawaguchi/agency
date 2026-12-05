"""The jobs that may run on the runners on freccia (docs/ci-runners.md) take their runner from the repository variable LINUX_RUNNER, in one expression.

The variable says `freccia-linux` to move them, `trains` to move only the runs of a merge train (a pull request whose head branch starts with `train/`), and anything
else, or nothing, to leave them on the hosted runner each has. A pull request from a fork never moves, whatever its branch is called: it runs code from outside, so it
stays on a hosted runner whatever the variable says. Which jobs may carry the expression (their workflow's triggers, no container,
services, sudo, docker or apt, and read-only permissions) is the check of scripts/test/test_self_hosted_routing.py; this test holds the expression itself, and that
no other job names the variable.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

from test_workflow_concurrency import evaluate

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
EXPRESSION = (
    "${{ (vars.LINUX_RUNNER == 'freccia-linux' || (vars.LINUX_RUNNER == 'trains' && startsWith(github.head_ref, 'train/')))"
    " && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)"
    " && '%s' || '%s' }}"
)
MOVED = 'freccia-linux'
# The jobs that run seconds and only read the event or a small file (docs/ci-runners.md): they move to a label of their own, served by slots of their own, so that they
# never queue behind a Gradle or Rust job.
SMALL_LABEL = 'freccia-small'
SMALL = {
    ('apple.yml', 'apple-scripts'), ('criteria.yml', 'criteria-held'), ('pr-changes.yml', 'pr-changes'), ('pr.yml', 'changes'), ('pr.yml', 'pr-result'),
    ('repo.yml', 'conflict-markers'), ('repo.yml', 'doc-translations'), ('repo.yml', 'vectors-append-only'), ('repo.yml', 'words'), ('workflows.yml', 'workflow-lint'),
}
# The jobs that carry the expression, and the hosted runner each had before: adding one is a decision (the check of which jobs may is test_self_hosted_routing.py).
CARRIERS = {
    ('apple.yml', 'apple-scripts'): 'ubuntu-latest',
    ('criteria.yml', 'criteria-held'): 'ubuntu-24.04', ('mutation-rust.yml', 'plan'): 'ubuntu-latest', ('mutation-rust.yml', 'mutation-rust'): 'ubuntu-latest',
    ('mutation-rust.yml', 'client-protocol'): 'ubuntu-latest', ('mutation-web.yml', 'mutation-web'): 'ubuntu-latest', ('pr-changes.yml', 'pr-changes'): 'ubuntu-latest',
    ('pr.yml', 'changes'): 'ubuntu-latest', ('pr.yml', 'pr-result'): 'ubuntu-latest', ('proto-kani.yml', 'proto-kani'): 'ubuntu-24.04',
    ('repo.yml', 'conflict-markers'): 'ubuntu-latest', ('repo.yml', 'words'): 'ubuntu-latest', ('repo.yml', 'vectors-append-only'): 'ubuntu-latest',
    ('repo.yml', 'doc-translations'): 'ubuntu-latest', ('rust.yml', 'test'): 'ubuntu-latest', ('tla-model.yml', 'held-owner-change'): 'ubuntu-24.04',
    ('web.yml', 'test'): 'ubuntu-latest', ('workflows.yml', 'workflow-lint'): 'ubuntu-latest',
}
REPO = 'acme/app'


def jobs() -> list[tuple[str, str, object]]:
    found = []
    for path in sorted(WORKFLOWS.glob('*.yml')):
        for name, job in (yaml.safe_load(path.read_text()).get('jobs') or {}).items():
            if 'runs-on' in job:
                found.append((path.name, name, job['runs-on']))
    return found


def expression(job: tuple[str, str], hosted: str) -> str:
    return EXPRESSION % (SMALL_LABEL if job in SMALL else MOVED, hosted)


def where(label: str, moved: str = MOVED, **context: str) -> object:
    """What the job's runner is for a context: the variable (unset when absent), the event, and the repository of a pull request's head."""
    return evaluate((EXPRESSION % (moved, label)).strip()[3:-2], {'github.repository': REPO, **context})


class TheJobsThatCarryTheVariable(unittest.TestCase):
    def test_the_jobs_that_name_the_variable_are_the_carriers_and_each_has_the_expression_for_the_hosted_runner_it_had(self):
        carriers = {(workflow, job): value for workflow, job, value in jobs() if 'LINUX_RUNNER' in str(value) or 'freccia' in str(value)}
        self.assertEqual(sorted(carriers), sorted(CARRIERS))
        for key, label in CARRIERS.items():
            with self.subTest(job=key):
                self.assertEqual(carriers[key], expression(key, label))

    def test_every_other_job_names_its_runner_and_nothing_else(self):
        for workflow, job, value in jobs():
            if 'LINUX_RUNNER' in str(value) or 'freccia' in str(value):
                continue
            with self.subTest(workflow=workflow, job=job):
                self.assertRegex(str(value), r'^(ubuntu-(latest|\d\d\.\d\d)|windows-[\w.-]+|macos-[\w.-]+|\$\{\{ matrix\.(os|runner) \}\})$')


class TheSmallJobs(unittest.TestCase):
    def test_every_small_job_carries_the_expression_and_they_are_the_ones_that_name_the_small_label(self):
        self.assertLessEqual(SMALL, set(CARRIERS))
        named = {(workflow, job) for workflow, job, value in jobs() if SMALL_LABEL in str(value)}
        self.assertEqual(named, SMALL)

    def test_the_long_jobs_stay_on_the_label_of_the_big_slots(self):
        long = {key for key in CARRIERS if key not in SMALL}
        self.assertTrue({('rust.yml', 'test'), ('mutation-rust.yml', 'mutation-rust'), ('mutation-web.yml', 'mutation-web'), ('web.yml', 'test')} <= long)
        for workflow, job, value in jobs():
            if (workflow, job) in long and 'LINUX_RUNNER' in str(value):
                with self.subTest(workflow=workflow, job=job):
                    self.assertIn("&& 'freccia-linux' ||", str(value))

    def test_a_small_job_goes_to_its_label_under_the_same_condition_as_the_others(self):
        for event in ('push', 'merge_group'):
            with self.subTest(event=event):
                self.assertEqual(where('ubuntu-latest', SMALL_LABEL, **{'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': event}), SMALL_LABEL)
        context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        self.assertEqual(where('ubuntu-latest', SMALL_LABEL, **context), SMALL_LABEL)

    def test_a_small_job_stays_hosted_for_a_fork_and_when_the_variable_does_not_move_it(self):
        fork = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'mallory/app'}
        self.assertEqual(where('ubuntu-latest', SMALL_LABEL, **fork), 'ubuntu-latest')
        for value in (None, '', 'ubuntu-latest', 'freccia-small', 'freccia'):
            with self.subTest(value=value):
                context = {'github.event_name': 'push'}
                if value is not None:
                    context['vars.LINUX_RUNNER'] = value
                self.assertEqual(where('ubuntu-latest', SMALL_LABEL, **context), 'ubuntu-latest')


class JobsThatRunGradleStayHosted(unittest.TestCase):
    """Gradle fetches from Maven Central while a job runs, and Central answers 429 to the one address the runners on freccia share (docs/ci-runners.md)."""

    @staticmethod
    def runs_gradle(job: dict) -> bool:
        return any(re.search(r'gradlew|gradle_retry', str(step.get('run', ''))) for step in job.get('steps') or [])

    def test_a_job_that_runs_gradle_names_a_hosted_runner_and_not_the_variable(self):
        found = []
        for path in sorted(WORKFLOWS.glob('*.yml')):
            for name, job in (yaml.safe_load(path.read_text()).get('jobs') or {}).items():
                if 'runs-on' in job and self.runs_gradle(job):
                    found.append((path.name, name))
                    with self.subTest(workflow=path.name, job=name):
                        self.assertRegex(str(job['runs-on']), r'^ubuntu-(latest|\d\d\.\d\d)$')
        self.assertIn(('android-inbox.yml', 'compose-inbox'), found)
        self.assertIn(('android-client.yml', 'kotlin-client'), found)

    def test_a_job_that_runs_gradle_is_found_by_its_steps(self):
        self.assertTrue(self.runs_gradle({'steps': [{'run': 'android/gradlew -p android :client:build'}]}))
        self.assertTrue(self.runs_gradle({'steps': [{'run': 'python3 android/tools/gradle_retry.py ./tool :client:build'}]}))
        self.assertFalse(self.runs_gradle({'steps': [{'run': 'npm test'}, {'uses': 'actions/checkout@abc'}]}))


class WhereAJobRuns(unittest.TestCase):
    def test_unset_empty_or_another_value_leaves_the_job_on_its_hosted_runner(self):
        for event in ('pull_request', 'push', 'merge_group'):
            for value in (None, '', 'ubuntu-latest', 'freccia'):
                with self.subTest(event=event, value=value):
                    context = {'github.event_name': event, 'github.event.pull_request.head.repo.full_name': REPO}
                    if value is not None:
                        context['vars.LINUX_RUNNER'] = value
                    self.assertEqual(where('ubuntu-24.04', **context), 'ubuntu-24.04')

    def test_freccia_linux_moves_a_push_a_merge_group_and_a_pull_request_of_this_repository(self):
        for event in ('push', 'merge_group'):
            with self.subTest(event=event):
                self.assertEqual(where('ubuntu-24.04', **{'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': event}), 'freccia-linux')
        context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        self.assertEqual(where('ubuntu-latest', **context), 'freccia-linux')

    def test_a_pull_request_from_a_fork_or_with_no_head_repository_stays_hosted(self):
        for head in ('mallory/app', '', 'acme/app-fork'):
            with self.subTest(head=head):
                context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request'}
                if head:
                    context['github.event.pull_request.head.repo.full_name'] = head
                self.assertEqual(where('ubuntu-24.04', **context), 'ubuntu-24.04')

    def test_trains_moves_a_pull_request_of_this_repository_whose_branch_starts_with_train_and_nothing_else(self):
        train = {'vars.LINUX_RUNNER': 'trains', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        for branch, expected in (('train/1205-210400-1', 'freccia-linux'), ('feat/x', 'ubuntu-24.04'), ('trains/x', 'ubuntu-24.04'), ('xtrain/x', 'ubuntu-24.04'),
                                 ('Train/x', 'ubuntu-24.04'), ('', 'ubuntu-24.04')):
            with self.subTest(branch=branch):
                self.assertEqual(where('ubuntu-24.04', **train, **{'github.head_ref': branch}), expected)

    def test_trains_leaves_a_fork_named_train_a_push_and_a_merge_group_on_the_hosted_runner(self):
        fork = {'vars.LINUX_RUNNER': 'trains', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'mallory/app',
                'github.head_ref': 'train/1205-210400-1'}
        self.assertEqual(where('ubuntu-24.04', **fork), 'ubuntu-24.04')
        self.assertEqual(where('ubuntu-24.04', **{**fork, 'github.event.pull_request.head.repo.full_name': ''}), 'ubuntu-24.04')
        for event in ('push', 'merge_group', 'workflow_dispatch'):
            with self.subTest(event=event):
                # GitHub sets head_ref for a pull request only: a push to a branch called train/x has none.
                self.assertEqual(where('ubuntu-24.04', **{'vars.LINUX_RUNNER': 'trains', 'github.event_name': event, 'github.head_ref': ''}), 'ubuntu-24.04')

    def test_trains_sends_a_small_job_of_a_train_to_the_small_label(self):
        train = {'vars.LINUX_RUNNER': 'trains', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO, 'github.head_ref': 'train/x'}
        self.assertEqual(where('ubuntu-latest', SMALL_LABEL, **train), SMALL_LABEL)

    def test_freccia_linux_still_moves_a_pull_request_whatever_its_branch_is_called(self):
        context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO, 'github.head_ref': 'feat/x'}
        self.assertEqual(where('ubuntu-24.04', **context), 'freccia-linux')


if __name__ == '__main__':
    unittest.main()
