"""The Linux jobs of the checks run on the runner the repository variable CI_LINUX_RUNNER names, and on a hosted one when it is empty or unset.

One variable moves them (`gh variable set CI_LINUX_RUNNER --body '["self-hosted","linux"]'`) and one flip moves them back (`gh variable delete CI_LINUX_RUNNER`).
A pull request from a fork never moves: it runs code from outside, so it stays on a hosted runner whatever the variable says. The workflows that make a
release or sign, and those that act on a pull request with write rights from another run, are always hosted.

The test reads the workflows as they are: every `runs-on` of a Linux job is the one expression of a workflow that moves, or a literal hosted label of one that does
not, and the expression is evaluated for the events and the repositories the jobs run for.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

from test_workflow_concurrency import evaluate

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# Workflows whose Linux jobs follow the variable: the checks of a pull request or of main, and the scheduled runs of the tests.
MOVES = {
    'android-client', 'android-inbox', 'android-protocol', 'apple', 'ci', 'criteria', 'desktop-prototype', 'e2e', 'flaky-weekly', 'mutation-rust', 'mutation-web',
    'pr', 'pr-changes', 'proto-kani', 'repo', 'rust', 'shifted-clock', 'tla-model', 'web', 'workflows',
}
# Workflows whose jobs are always hosted, and why: a release builds and signs what people install (and `release.yml` is the one the glibc floor is measured on), the
# approvals and labels act with write rights from the run of another workflow (`workflow_run`), and `pr-title` goes when `pr-result` takes its check.
HOSTED = {
    'android-play-internal': 'publishes to Google Play',
    'android-release': 'builds and signs the Android release',
    'approve-release-checks': 'approves a held run, from a `workflow_run`',
    'desktop-release': 'builds and signs the desktop release',
    'desktop-windows-installer': 'a Windows job',
    'machine-ready': 'sets a label with write rights, from a `workflow_run`',
    'pr-title': 'goes when `pr-result` takes its check',
    'release': 'builds and signs the node release',
    'release-please': 'tags and calls the release workflows',
    'release-snapshot': 'writes what a release kept',
    'resolve-ref': 'names the commit a release builds',
    'sbom': 'the lists of what a release is made of',
}
LINUX = re.compile(r'ubuntu')
EXPRESSION = (
    "${{ vars.CI_LINUX_RUNNER && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)"
    " && fromJSON(vars.CI_LINUX_RUNNER) || '%s' }}"
)
DESKTOP = (
    "${{ matrix.os == 'windows-2022' && matrix.os || vars.CI_LINUX_RUNNER && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name"
    " == github.repository) && fromJSON(vars.CI_LINUX_RUNNER) || matrix.os }}"
)
SELF = ['self-hosted', 'linux', 'freccia']
SELF_JSON = '["self-hosted", "linux", "freccia"]'
REPO = 'acme/app'


def runs_on(name: str) -> dict[str, object]:
    jobs = yaml.safe_load((WORKFLOWS / f'{name}.yml').read_text())['jobs']
    return {job: body['runs-on'] for job, body in jobs.items() if 'runs-on' in body}


def where(expression: str, **context: str) -> object:
    """What the expression gives for a context: the variable (or '' unset), the event, and the repository of a pull request's head."""
    return evaluate(expression.strip()[3:-2], {'github.repository': REPO, **context})


class EveryWorkflowIsDecided(unittest.TestCase):
    def test_a_workflow_moves_or_is_always_hosted_and_a_new_one_is_a_decision(self):
        names = {path.stem for path in WORKFLOWS.glob('*.yml')}
        self.assertEqual(MOVES & set(HOSTED), set())
        self.assertEqual(sorted(names - MOVES - set(HOSTED)), [], 'a workflow with no decision: list it in MOVES or in HOSTED, with the reason')
        self.assertEqual(sorted((MOVES | set(HOSTED)) - names), [], 'a name of no workflow')

    def test_the_jobs_of_a_workflow_that_moves_all_carry_the_expression_for_their_hosted_label(self):
        for name in sorted(MOVES):
            for job, value in runs_on(name).items():
                with self.subTest(name=name, job=job):
                    if name == 'desktop-prototype':
                        self.assertEqual(value, DESKTOP)
                        continue
                    self.assertIsInstance(value, str)
                    label = re.search(r"\|\| '([^']+)' \}\}$", value)
                    self.assertIsNotNone(label, value)
                    self.assertRegex(label.group(1), LINUX)
                    self.assertEqual(value, EXPRESSION % label.group(1))

    def test_a_job_of_a_workflow_that_stays_hosted_names_its_runner(self):
        for name in sorted(HOSTED):
            for job, value in runs_on(name).items():
                with self.subTest(name=name, job=job):
                    self.assertNotIn('CI_LINUX_RUNNER', str(value))


class WhereAJobRuns(unittest.TestCase):
    expression = EXPRESSION % 'ubuntu-24.04'

    def test_unset_or_empty_the_variable_leaves_every_job_hosted(self):
        for event in ('pull_request', 'push', 'workflow_dispatch', 'schedule'):
            with self.subTest(event=event):
                self.assertEqual(where(self.expression, **{'github.event_name': event, 'github.event.pull_request.head.repo.full_name': REPO}), 'ubuntu-24.04')
                self.assertEqual(where(self.expression, **{'vars.CI_LINUX_RUNNER': '', 'github.event_name': event}), 'ubuntu-24.04')

    def test_set_the_variable_moves_a_push_a_schedule_and_a_pull_request_of_this_repository(self):
        for event in ('push', 'schedule', 'workflow_dispatch', 'merge_group'):
            with self.subTest(event=event):
                self.assertEqual(where(self.expression, **{'vars.CI_LINUX_RUNNER': SELF_JSON, 'github.event_name': event}), SELF)
        self.assertEqual(where(self.expression, **{'vars.CI_LINUX_RUNNER': SELF_JSON, 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}), SELF)

    def test_a_pull_request_from_a_fork_or_with_no_head_repository_stays_hosted(self):
        for head in ('mallory/app', '', 'acme/app-fork'):
            with self.subTest(head=head):
                context = {'vars.CI_LINUX_RUNNER': SELF_JSON, 'github.event_name': 'pull_request'}
                if head:
                    context['github.event.pull_request.head.repo.full_name'] = head
                self.assertEqual(where(self.expression, **context), 'ubuntu-24.04')

    def test_the_desktop_matrix_moves_its_linux_leg_only(self):
        context = {'vars.CI_LINUX_RUNNER': SELF_JSON, 'github.event_name': 'push'}
        self.assertEqual(where(DESKTOP, **context, **{'matrix.os': 'ubuntu-24.04'}), SELF)
        self.assertEqual(where(DESKTOP, **context, **{'matrix.os': 'windows-2022'}), 'windows-2022')
        self.assertEqual(where(DESKTOP, **{'github.event_name': 'push', 'matrix.os': 'ubuntu-24.04'}), 'ubuntu-24.04')
        fork = {**context, 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'mallory/app'}
        self.assertEqual(where(DESKTOP, **fork, **{'matrix.os': 'ubuntu-24.04'}), 'ubuntu-24.04')


if __name__ == '__main__':
    unittest.main()
