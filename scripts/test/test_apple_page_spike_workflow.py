"""The workflow of the Apple page spike (agency#4111) runs by hand, reads the repository only, and keeps the suite's name out of its commands."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOW = Path(__file__).resolve().parents[2] / '.github' / 'workflows' / 'apple-page-spike.yml'


def document() -> dict:
    return yaml.safe_load(WORKFLOW.read_text())


def runs(job: str) -> str:
    return '\n'.join(step['run'] for step in document()['jobs'][job]['steps'] if 'run' in step)


class ApplePageSpikeWorkflowTest(unittest.TestCase):
    def test_it_runs_by_hand_only(self) -> None:
        triggers = document().get(True, document().get('on'))
        self.assertEqual(set(triggers), {'workflow_dispatch'})

    def test_it_reads_the_repository_and_writes_nothing(self) -> None:
        self.assertEqual(document()['permissions'], {'contents': 'read'})
        for job in document()['jobs'].values():
            self.assertNotIn('permissions', job)
        self.assertNotIn('secrets', WORKFLOW.read_text())

    def test_the_suite_reaches_the_shell_through_the_environment(self) -> None:
        for job in document()['jobs']:
            self.assertNotIn('${{', runs(job), 'an expression in a command is a script injection: pass it with env')

    def test_each_job_runs_the_suite_with_the_spike_switched_on(self) -> None:
        jobs = document()['jobs']
        macos = next(step for step in jobs['macos']['steps'] if step.get('name') == 'Run the suite on macOS')
        self.assertEqual(macos['env']['AGENCY_PAGE_SPIKE'], '1')
        self.assertIn('swift test --filter "$SUITE"', macos['run'])
        ios = next(step for step in jobs['ios']['steps'] if step.get('name') == 'Run the suite in the simulator')
        self.assertEqual(ios['env']['TEST_RUNNER_AGENCY_PAGE_SPIKE'], '1')
        self.assertIn('-only-testing:"AgencyUITests/$SUITE"', ios['run'])

    def test_each_job_points_the_suites_names_at_its_resolver_before_the_suite_runs(self) -> None:
        for job in document()['jobs'].values():
            names = [step.get('name') for step in job['steps']]
            send = job['steps'][names.index("Send the suite's names to its own resolver")]
            self.assertIn('/etc/resolver/probe.example', send['run'])
            self.assertIn('nameserver 127.0.0.1', send['run'])
            self.assertIn('port 5301', send['run'])
            self.assertLess(names.index("Send the suite's names to its own resolver"), min(i for i, name in enumerate(names) if name and name.startswith('Run the suite')))

    def test_each_job_keeps_its_table_even_when_the_suite_fails(self) -> None:
        for job, name in (('macos', 'page-spike-macos'), ('ios', 'page-spike-ios')):
            steps = document()['jobs'][job]['steps']
            keep = next(step for step in steps if step.get('name') == 'Keep the table and the log')
            self.assertEqual(keep['if'], 'always()')
            self.assertEqual(keep['with']['name'], name)
            shown = next(step for step in steps if step.get('name') == 'Show the table')
            self.assertEqual(shown['if'], 'always()')
            self.assertIn('PAGE-SPIKE-BEGIN', runs(job))
            self.assertIn('PAGE-SPIKE-END', runs(job))

    def test_the_log_is_printed_between_stop_commands(self) -> None:
        for job in document()['jobs']:
            self.assertIn('::stop-commands::', runs(job))


if __name__ == '__main__':
    unittest.main()
