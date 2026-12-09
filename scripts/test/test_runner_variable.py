"""The jobs that may run on the runners on freccia (docs/ci-runners.md) take their runner from a repository variable, in one expression: the small jobs and the mutants from
LINUX_RUNNER, the heavy jobs of a pull request (the Rust and web tests, the model checks) from HEAVY_LINUX_RUNNER.

The variable says `freccia-linux` to move them and anything else, or nothing, to leave them on the hosted runner each has. The heavy jobs are on the hosted runner unless
HEAVY_LINUX_RUNNER says `freccia-linux`, whatever LINUX_RUNNER says: the lab's slots wait 2 to 3.5 minutes for a train's heavy jobs, a hosted runner 1 to 3 seconds. A pull request from a fork never moves: it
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
    "${{ vars.%s == 'freccia-linux' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)"
    " && '%s' || '%s' }}"
)
MOVED = 'freccia-linux'
# The jobs that run seconds and only read the event or a small file (docs/ci-runners.md): they move to a label of their own, served by slots of their own, so that they
# never queue behind a Gradle or Rust job.
SMALL_LABEL = 'freccia-small'
SMALL = {
    ('apple.yml', 'apple-scripts'), ('criteria.yml', 'criteria-held'), ('pr-advisory.yml', 'pick-advisory'), ('pr-changes.yml', 'pr-changes'), ('pr.yml', 'changes'), ('pr.yml', 'cross-area-reads'), ('pr.yml', 'pr-result'),
    ('repo.yml', 'conflict-markers'), ('repo.yml', 'doc-translations'), ('repo.yml', 'linux-packaging-scripts'), ('repo.yml', 'linux-release-scripts'), ('repo.yml', 'linux-scripts'),
    ('repo.yml', 'vectors-append-only'), ('repo.yml', 'words'), ('workflows.yml', 'workflow-lint'),
}
# The heavy jobs of a pull request and of a train: hosted unless HEAVY_LINUX_RUNNER moves them back to the big slots (a train waited 2.3 to 3.5 minutes at the 90th percentile for one).
HEAVY_VARIABLE = 'HEAVY_LINUX_RUNNER'
HEAVY = {('rust.yml', 'lint'), ('rust.yml', 'test'), ('web.yml', 'test'), ('tla-model.yml', 'held-owner-change')}
# The advisory jobs that hold a runner for tens of minutes (the shards of the mutants, the web mutants): they move to slots of their own, so that a pull request's
# six shards never hold the slots that the required checks of a train wait for.
MUTANTS_LABEL = 'agency-mutants'
MUTANTS = {('mutation-rust.yml', 'mutation-rust'),
           ('mutation-nightly.yml', 'plan'), ('mutation-nightly.yml', 'rust'), ('mutation-nightly.yml', 'web')}
# The jobs that carry the expression, and the hosted runner each had before: adding one is a decision (the check of which jobs may is test_self_hosted_routing.py).
CARRIERS = {
    ('apple.yml', 'apple-scripts'): 'ubuntu-latest',
    ('criteria.yml', 'criteria-held'): 'ubuntu-latest', ('mutation-rust.yml', 'plan'): 'ubuntu-latest', ('mutation-rust.yml', 'mutation-rust'): 'ubuntu-latest',
    ('pr-advisory.yml', 'pick-advisory'): 'ubuntu-latest', ('pr-changes.yml', 'pr-changes'): 'ubuntu-latest',
    ('pr.yml', 'changes'): 'ubuntu-latest', ('pr.yml', 'cross-area-reads'): 'ubuntu-latest', ('pr.yml', 'pr-result'): 'ubuntu-latest',
    ('repo.yml', 'conflict-markers'): 'ubuntu-latest', ('repo.yml', 'words'): 'ubuntu-latest', ('repo.yml', 'vectors-append-only'): 'ubuntu-latest',
    ('repo.yml', 'doc-translations'): 'ubuntu-latest', ('repo.yml', 'linux-packaging-scripts'): 'ubuntu-latest', ('repo.yml', 'linux-release-scripts'): 'ubuntu-latest',
    ('repo.yml', 'linux-scripts'): 'ubuntu-latest', ('rust.yml', 'lint'): 'ubuntu-latest', ('rust.yml', 'test'): 'ubuntu-latest', ('tla-model.yml', 'held-owner-change'): 'ubuntu-latest',
    ('web.yml', 'test'): 'ubuntu-latest', ('workflows.yml', 'workflow-lint'): 'ubuntu-latest',
    ('mutation-nightly.yml', 'plan'): 'ubuntu-latest', ('mutation-nightly.yml', 'rust'): 'ubuntu-latest', ('mutation-nightly.yml', 'web'): 'ubuntu-latest',
}
# The jobs whose run only waits when the event is a plain edit (they wait for the run they follow, up to three hours, pr_result.py WAIT_SECONDS): that event stays on the
# hosted runner, so that the wait holds no small slot. The condition is added to the expression before the label (scripts/test/test_edit_events.py runs it).
EDIT_STAYS_HOSTED = {
    ('pr.yml', 'pr-result'): "!(github.event.action == 'edited' && !github.event.changes.base)",
    ('pr-changes.yml', 'pr-changes'): "!((github.event.action == 'edited' && !github.event.changes.title && !github.event.changes.base) || ((github.event.action == 'labeled' || github.event.action == 'unlabeled') && !(startsWith(github.event.label.name, 'area:') || github.event.label.name == 'reversal:intended')))",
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
    variable = HEAVY_VARIABLE if job in HEAVY else 'LINUX_RUNNER'
    label = SMALL_LABEL if job in SMALL else MUTANTS_LABEL if job in MUTANTS else MOVED
    text = EXPRESSION % (variable, label, hosted)
    if job in EDIT_STAYS_HOSTED:
        text = text.replace(f" && '{label}' ||", f" && {EDIT_STAYS_HOSTED[job]} && '{label}' ||", 1)
    return text


def where(label: str, moved: str = MOVED, variable: str = 'LINUX_RUNNER', **context: str) -> object:
    """What the job's runner is for a context: the variable (unset when absent), the event, and the repository of a pull request's head."""
    return evaluate((EXPRESSION % (variable, moved, label)).strip()[3:-2], {'github.repository': REPO, **context})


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
                self.assertRegex(str(value), r'^(ubuntu-(latest|\d\d\.\d\d)|windows-[\w.-]+|macos-[\w.-]+|xcode-[\w.-]+|\$\{\{ matrix\.(os|runner) \}\})$')


class TheJobsThatOnlyWait(unittest.TestCase):
    def test_they_are_small_jobs_and_their_runner_names_the_edit_it_leaves_on_the_hosted_runner(self):
        self.assertLessEqual(set(EDIT_STAYS_HOSTED), SMALL)
        for key, condition in EDIT_STAYS_HOSTED.items():
            with self.subTest(job=key):
                value = next(value for workflow, job, value in jobs() if (workflow, job) == key)
                self.assertIn(f" && {condition} && '{SMALL_LABEL}' || 'ubuntu-latest' }}}}", value)


class TheProofs(unittest.TestCase):
    def test_the_kani_proofs_run_on_a_hosted_runner_whatever_the_variable_says(self):
        runs_on = {(workflow, job): value for workflow, job, value in jobs()}[('proto-kani.yml', 'proto-kani')]
        self.assertEqual(runs_on, 'ubuntu-latest', 'it waited 64 to 90 s for a slot on freccia and proves as fast on a hosted runner (docs/ci-runners.md)')


class TheSmallJobs(unittest.TestCase):
    def test_every_small_job_carries_the_expression_and_they_are_the_ones_that_name_the_small_label(self):
        self.assertLessEqual(SMALL, set(CARRIERS))
        named = {(workflow, job) for workflow, job, value in jobs() if SMALL_LABEL in str(value)}
        self.assertEqual(named, SMALL)

    def test_the_long_jobs_stay_on_the_label_of_the_big_slots(self):
        long = {key for key in CARRIERS if key not in SMALL and key not in MUTANTS}
        self.assertTrue({('rust.yml', 'test'), ('mutation-rust.yml', 'plan'), ('web.yml', 'test'), ('tla-model.yml', 'held-owner-change')} <= long)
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


class TheHeavyJobs(unittest.TestCase):
    """The Rust and web tests and the model checks are hosted by default and go back to the big slots only by their own variable."""

    def test_they_are_the_jobs_that_name_the_heavy_variable_and_none_of_them_names_the_other_one(self):
        named = {(workflow, job) for workflow, job, value in jobs() if HEAVY_VARIABLE in str(value)}
        self.assertEqual(named, HEAVY)
        self.assertLessEqual(HEAVY, set(CARRIERS))
        self.assertFalse(HEAVY & (SMALL | MUTANTS))
        for workflow, job, value in jobs():
            if (workflow, job) in HEAVY:
                with self.subTest(workflow=workflow, job=job):
                    self.assertNotIn('vars.LINUX_RUNNER', str(value))

    def test_with_no_variable_set_they_are_hosted_whatever_the_event(self):
        for event in ('pull_request', 'push', 'merge_group'):
            with self.subTest(event=event):
                context = {'github.event_name': event, 'github.event.pull_request.head.repo.full_name': REPO}
                self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **context), 'ubuntu-latest')

    def test_the_variable_of_the_other_jobs_does_not_move_them(self):
        for event in ('pull_request', 'push', 'merge_group'):
            with self.subTest(event=event):
                context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': event, 'github.event.pull_request.head.repo.full_name': REPO}
                self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **context), 'ubuntu-latest')

    def test_their_own_variable_moves_a_push_a_merge_group_and_a_pull_request_of_this_repository_back_to_the_big_slots(self):
        for event in ('push', 'merge_group'):
            with self.subTest(event=event):
                self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **{'vars.HEAVY_LINUX_RUNNER': 'freccia-linux', 'github.event_name': event}), 'freccia-linux')
        context = {'vars.HEAVY_LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **context), 'freccia-linux')

    def test_a_pull_request_from_a_fork_stays_hosted_and_so_does_any_other_value(self):
        fork = {'vars.HEAVY_LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'mallory/app'}
        self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **fork), 'ubuntu-latest')
        for value in ('', 'ubuntu-latest', 'freccia', 'freccia-small'):
            with self.subTest(value=value):
                self.assertEqual(where('ubuntu-latest', variable=HEAVY_VARIABLE, **{'vars.HEAVY_LINUX_RUNNER': value, 'github.event_name': 'push'}), 'ubuntu-latest')


class TheMutationJobs(unittest.TestCase):
    def test_they_carry_the_expression_and_are_the_ones_that_name_the_mutants_label(self):
        self.assertLessEqual(MUTANTS, set(CARRIERS))
        self.assertFalse(MUTANTS & SMALL)
        named = {(workflow, job) for workflow, job, value in jobs() if MUTANTS_LABEL in str(value)}
        self.assertEqual(named, MUTANTS)

    def test_the_shards_and_the_web_mutants_are_on_it_and_no_job_that_a_check_requires_is(self):
        self.assertEqual(MUTANTS - {key for key in MUTANTS if key[0] == 'mutation-nightly.yml'}, {('mutation-rust.yml', 'mutation-rust')})
        for key in (('rust.yml', 'test'), ('web.yml', 'test'), ('proto-kani.yml', 'proto-kani'), ('tla-model.yml', 'held-owner-change'), ('mutation-rust.yml', 'plan')):
            self.assertNotIn(key, MUTANTS)

    def test_the_client_protocol_mutants_of_a_pull_request_are_always_hosted(self):
        document = yaml.safe_load((WORKFLOWS / 'mutation-rust.yml').read_text())
        self.assertEqual(document['jobs']['client-protocol']['runs-on'], 'ubuntu-latest', "the runners of agency-mutants are the nightly run's (agency#1736)")

    def test_a_mutation_job_goes_to_its_label_under_the_same_condition_as_the_others(self):
        for event in ('push', 'merge_group'):
            self.assertEqual(where('ubuntu-latest', MUTANTS_LABEL, **{'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': event}), MUTANTS_LABEL)
        context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        self.assertEqual(where('ubuntu-latest', MUTANTS_LABEL, **context), MUTANTS_LABEL)

    def test_a_mutation_job_stays_hosted_for_a_fork_and_when_the_variable_does_not_move_it(self):
        fork = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': 'mallory/app'}
        self.assertEqual(where('ubuntu-latest', MUTANTS_LABEL, **fork), 'ubuntu-latest')
        for value in (None, '', 'ubuntu-latest', 'agency-mutants', 'freccia'):
            with self.subTest(value=value):
                context = {'github.event_name': 'push'}
                if value is not None:
                    context['vars.LINUX_RUNNER'] = value
                self.assertEqual(where('ubuntu-latest', MUTANTS_LABEL, **context), 'ubuntu-latest')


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
                    self.assertEqual(where('ubuntu-latest', **context), 'ubuntu-latest')

    def test_freccia_linux_moves_a_push_a_merge_group_and_a_pull_request_of_this_repository(self):
        for event in ('push', 'merge_group'):
            with self.subTest(event=event):
                self.assertEqual(where('ubuntu-latest', **{'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': event}), 'freccia-linux')
        context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request', 'github.event.pull_request.head.repo.full_name': REPO}
        self.assertEqual(where('ubuntu-latest', **context), 'freccia-linux')

    def test_a_pull_request_from_a_fork_or_with_no_head_repository_stays_hosted(self):
        for head in ('mallory/app', '', 'acme/app-fork'):
            with self.subTest(head=head):
                context = {'vars.LINUX_RUNNER': 'freccia-linux', 'github.event_name': 'pull_request'}
                if head:
                    context['github.event.pull_request.head.repo.full_name'] = head
                self.assertEqual(where('ubuntu-latest', **context), 'ubuntu-latest')


if __name__ == '__main__':
    unittest.main()
