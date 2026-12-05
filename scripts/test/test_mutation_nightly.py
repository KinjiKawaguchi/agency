"""The mutation runs are a night's work on main and a run by hand: no pull request starts them or waits for them."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
NAMES = ('mutation-rust.yml', 'mutation-web.yml')
# 03:00 in Tokyo, which has no summer time, is 18:00 UTC of the day before.
NIGHT_TOKYO_IN_UTC = '0 18 * * *'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document.get('on')


class TheNightlyMutationRuns(unittest.TestCase):
    def test_they_start_by_the_clock_and_by_hand_and_by_nothing_else(self) -> None:
        for name in NAMES:
            with self.subTest(name):
                self.assertEqual(set(triggers(load(name))), {'schedule', 'workflow_dispatch'})

    def test_the_clock_is_three_in_the_morning_in_tokyo(self) -> None:
        for name in NAMES:
            with self.subTest(name):
                self.assertEqual(triggers(load(name))['schedule'], [{'cron': NIGHT_TOKYO_IN_UTC}])

    def test_a_run_by_hand_may_name_the_base_and_may_leave_it_out(self) -> None:
        for name in NAMES:
            with self.subTest(name):
                base = triggers(load(name))['workflow_dispatch']['inputs']['base']
                self.assertFalse(base['required'])
                self.assertEqual((base['type'], base['default']), ('string', ''))

    def test_the_base_goes_through_the_script_and_the_environment_never_into_the_text_of_a_command(self) -> None:
        for name in NAMES:
            with self.subTest(name):
                text = (WORKFLOWS / name).read_text()
                steps = [step for job in load(name)['jobs'].values() for step in job['steps']]
                find = next(step for step in steps if step.get('id') == 'base')
                self.assertEqual(find['env'], {'REQUESTED_BASE': '${{ inputs.base }}'})
                self.assertIn('scripts/ci/mutation-base.sh "${REQUESTED_BASE}"', find['run'])
                for step in steps:
                    self.assertNotIn('inputs.', step.get('run', ''), 'an input in the text of a command is a command the dispatcher writes')
                self.assertNotRegex(text, r'github\.(base_ref|head_ref|event\.pull_request)')

    def test_the_jobs_run_on_hosted_runners_because_a_schedule_may_not_start_a_self_hosted_job(self) -> None:
        for name in NAMES:
            for job_id, job in load(name)['jobs'].items():
                with self.subTest(name=name, job=job_id):
                    self.assertEqual(job['runs-on'], 'ubuntu-latest')

    def test_a_run_is_not_cancelled_by_another_on_the_same_ref(self) -> None:
        for name in NAMES:
            with self.subTest(name):
                concurrency = load(name)['concurrency']
                self.assertFalse(concurrency['cancel-in-progress'])
                self.assertIn('github.ref', concurrency['group'])

    def test_the_web_run_reads_the_base_it_found(self) -> None:
        steps = load('mutation-web.yml')['jobs']['mutation-web']['steps']
        mutate = next(step for step in steps if 'mutate-diff.ts' in step.get('run', ''))
        self.assertEqual(mutate['env']['MUTATION_BASE'], '${{ steps.base.outputs.base }}')

    def test_the_jobs_of_the_rust_run_read_the_base_the_plan_found(self) -> None:
        jobs = load('mutation-rust.yml')['jobs']
        self.assertEqual(jobs['plan']['outputs']['base'], '${{ steps.base.outputs.base }}')
        for name in ('mutation-rust', 'client-protocol'):
            with self.subTest(name):
                self.assertEqual(jobs[name]['needs'], 'plan')
                self.assertIn('needs.plan.outputs.base', yaml.safe_dump(jobs[name]['steps']))


class NoPullRequestRunsThem(unittest.TestCase):
    def test_pr_yml_calls_no_mutation_workflow(self) -> None:
        document = load('pr.yml')
        for job_id, job in document['jobs'].items():
            with self.subTest(job_id):
                self.assertNotIn('mutation', job.get('uses', ''))
                self.assertNotIn('mutation', job_id)
        self.assertNotIn('mutation', document['jobs']['changes']['outputs'])

    def test_no_workflow_calls_one(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            with self.subTest(path.name):
                self.assertIsNone(re.search(r'uses:\s*\./\.github/workflows/mutation-', path.read_text()))


if __name__ == '__main__':
    unittest.main()
