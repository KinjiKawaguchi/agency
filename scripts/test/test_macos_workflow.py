"""The Rust tests on macOS (macos.yml): where they run, which crates, and that a pull request runs them only when the picker selects the area."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document['on']


class MacosWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('macos.yml')
        self.job = self.document['jobs']['test']

    def test_it_runs_when_called_by_hand_after_a_push_to_main_and_every_week_and_on_no_pull_request_of_its_own(self) -> None:
        on = triggers(self.document)
        self.assertEqual(set(on), {'workflow_call', 'workflow_dispatch', 'push', 'schedule'})
        self.assertEqual(on['push'], {'branches': ['main']})
        (entry,) = on['schedule']
        self.assertRegex(entry['cron'], r'^\d+ \d+ \* \* 1$', 'once a week')

    def test_it_runs_on_a_mac_with_a_time_limit_and_reads_the_repository_only(self) -> None:
        self.assertEqual(self.job['runs-on'], 'macos-latest')
        self.assertIn('timeout-minutes', self.job)
        self.assertEqual(self.document['permissions'], {'contents': 'read'})

    def test_it_tests_the_two_crates_that_hold_macos_code_inside_them_with_the_lockfile_and_a_retry(self) -> None:
        (run,) = [step['run'] for step in self.job['steps'] if 'cargo-test-retry' in step.get('run', '')]
        self.assertEqual(run, 'scripts/ci/cargo-test-retry.sh -p agency-node -p agency-adapters --lib --locked')
        self.assertNotIn('--workspace', run)

    def test_the_flaky_report_is_written_where_the_summary_reads_it(self) -> None:
        test = next(step for step in self.job['steps'] if 'cargo-test-retry' in step.get('run', ''))
        summary = next(step for step in self.job['steps'] if step.get('uses', '').endswith('flaky-summary'))
        self.assertEqual(test['env']['FLAKY_REPORT'], '${{ runner.temp }}/flaky-macos.txt')
        self.assertEqual(summary['with'], {'name': 'macos'})
        self.assertEqual(summary['if'], 'always()')

    def test_a_push_replaces_the_run_of_the_push_before_and_no_other_run_is_cancelled(self) -> None:
        # The group is the job's: a called workflow's own group is read in the caller's name, and one the caller holds waits for itself.
        self.assertNotIn('concurrency', self.document)
        group = self.job['concurrency']['group']
        self.assertEqual(group, "macos-${{ github.event_name == 'push' && 'main' || github.run_id }}")
        self.assertNotRegex(group, r'github\.(workflow|ref)\b')
        self.assertEqual(self.job['concurrency']['cancel-in-progress'], "${{ github.event_name == 'push' }}")

    def test_the_checkout_keeps_no_credentials_and_the_actions_are_pinned_or_the_repositorys_own(self) -> None:
        for step in self.job['steps']:
            uses = step.get('uses', '')
            if not uses or uses.startswith('./'):
                continue
            self.assertRegex(uses, r'@[0-9a-f]{40}$', uses)
        checkout = self.job['steps'][0]
        self.assertEqual(checkout['with'], {'persist-credentials': False})


class PrAdvisoryMacos(unittest.TestCase):
    def setUp(self) -> None:
        self.jobs = load('pr-advisory.yml')['jobs']

    def test_the_area_is_called_when_the_picker_says_so_and_after_the_pick(self) -> None:
        job = self.jobs['area-macos']
        self.assertEqual(job['needs'], 'pick-advisory')
        self.assertEqual(job['if'], "needs.pick-advisory.outputs.macos == 'true'")
        self.assertEqual(job['uses'], './.github/workflows/macos.yml')

    def test_the_pick_is_passed_on_as_an_output(self) -> None:
        self.assertEqual(self.jobs['pick-advisory']['outputs']['macos'], '${{ steps.pick.outputs.macos }}')

    def test_the_verdict_does_not_wait_for_it(self) -> None:
        # A macOS runner can wait long: the area reports in a run of its own (pr-advisory.yml), which pr.yml does not hold open.
        self.assertNotIn('area-macos', load('pr.yml')['jobs'])
        self.assertNotIn('area-macos', load('pr.yml')['jobs']['pr-result']['needs'])
        text = (WORKFLOWS.parent.parent / 'scripts' / 'ci' / 'pr_result.py').read_text()
        self.assertRegex(text, r"ADVISORY_AREA_JOBS = \{[^}]*'macos': \('area-macos',\)")
        self.assertNotRegex(re.search(r'AREA_JOBS = \{.*?\n\}', text, re.S).group(0), 'macos')


if __name__ == '__main__':
    unittest.main()
