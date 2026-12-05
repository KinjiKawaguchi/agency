"""The jobs that may run on the runners on freccia (docs/ci-runners.md) take their runner from the repository variable LINUX_RUNNER, in one expression.

The variable says `freccia-linux` to move them and anything else, or nothing, to leave them on the hosted runner each has. A pull request from a fork never moves: it
runs code from outside, so it stays on a hosted runner whatever the variable says. Which jobs may carry the expression (their workflow's triggers, no container,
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
    "${{ vars.LINUX_RUNNER == 'freccia-linux' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)"
    " && 'freccia-linux' || '%s' }}"
)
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


def where(label: str, **context: str) -> object:
    """What the job's runner is for a context: the variable (unset when absent), the event, and the repository of a pull request's head."""
    return evaluate((EXPRESSION % label).strip()[3:-2], {'github.repository': REPO, **context})


class TheJobsThatCarryTheVariable(unittest.TestCase):
    def test_the_jobs_that_name_the_variable_are_the_carriers_and_each_has_the_expression_for_the_hosted_runner_it_had(self):
        carriers = {(workflow, job): value for workflow, job, value in jobs() if 'LINUX_RUNNER' in str(value) or 'freccia' in str(value)}
        self.assertEqual(sorted(carriers), sorted(CARRIERS))
        for key, label in CARRIERS.items():
            with self.subTest(job=key):
                self.assertEqual(carriers[key], EXPRESSION % label)

    def test_every_other_job_names_its_runner_and_nothing_else(self):
        for workflow, job, value in jobs():
            if 'LINUX_RUNNER' in str(value) or 'freccia' in str(value):
                continue
            with self.subTest(workflow=workflow, job=job):
                self.assertRegex(str(value), r'^(ubuntu-(latest|\d\d\.\d\d)|windows-[\w.-]+|macos-[\w.-]+|\$\{\{ matrix\.(os|runner) \}\})$')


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


if __name__ == '__main__':
    unittest.main()
