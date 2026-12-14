"""The Mac run of the page folder's tests (apple-page-tests.yml): which runner, which tests, that it checks the suites it ran, and that a pull request is judged by it when the picker selects it."""

from __future__ import annotations

import importlib.util
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import pr_areas  # noqa: E402

FILTER = "swift test --filter '[./]Page[A-Z]' --skip '[./]PageSpike'"
LOG = '"$RUNNER_TEMP/page-tests.log"'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document['on']


def load_pr_result():
    spec = importlib.util.spec_from_file_location('pr_result', ROOT / 'scripts' / 'ci' / 'pr_result.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESULT = load_pr_result()
JOB = 'area-apple-page-tests'


def needs_of(picked: bool, result: str) -> dict:
    """The `needs` of pr-result for a run in which the area was or was not picked and its job ended as `result`; every other area is left out."""
    outputs = {area: 'false' for area in RESULT.AREA_JOBS}
    outputs['apple-page-tests'] = 'true' if picked else 'false'
    needs = {'changes': {'result': 'success', 'outputs': outputs}}
    for jobs in RESULT.AREA_JOBS.values():
        needs.update({job: {'result': 'skipped', 'outputs': {}} for job in jobs})
    needs[JOB] = {'result': result, 'outputs': {}}
    return needs


class TheWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('apple-page-tests.yml')
        self.job = self.document['jobs']['page-tests']
        self.steps = self.job['steps']

    def test_it_is_called_by_the_pull_request_and_the_push_and_started_by_hand_and_by_nothing_else(self) -> None:
        self.assertEqual(set(triggers(self.document)), {'workflow_call', 'workflow_dispatch'})

    def test_it_runs_on_a_named_hosted_mac_image_with_a_time_limit(self) -> None:
        self.assertEqual(self.job['runs-on'], 'macos-26')
        self.assertLessEqual(self.job['timeout-minutes'], 30)
        self.assertEqual(self.document['permissions'], {'contents': 'read'})

    def test_it_selects_xcode_26_before_it_runs_a_test(self) -> None:
        uses = [step.get('uses', '') for step in self.steps]
        index = next(i for i, name in enumerate(uses) if name == './.github/actions/select-xcode')
        self.assertEqual(self.steps[index]['with'], {'series': '26'})
        self.assertLess(index, next(i for i, step in enumerate(self.steps) if 'swift test' in step.get('run', '')))

    def test_the_tests_are_the_page_suites_without_the_spike_and_the_log_is_kept_for_the_check(self) -> None:
        step = next(step for step in self.steps if 'swift test' in step.get('run', ''))
        self.assertEqual(step['working-directory'], 'apple/AgencyKit')
        self.assertEqual(step['run'], f'{FILTER} 2>&1 | tee {LOG}')

    def test_the_check_of_the_suites_reads_that_log_and_the_list_and_comes_last(self) -> None:
        step = self.steps[-1]
        self.assertEqual(step['run'], f'python3 scripts/ci/page_tests.py {LOG} scripts/ci/page-test-suites.txt')
        self.assertNotIn('if', step, 'it runs after the tests passed, and only then: a failed test fails the job by itself')
        self.assertTrue((ROOT / 'scripts' / 'ci' / 'page-test-suites.txt').is_file())

    def test_nothing_the_run_prints_is_kept_or_sent(self) -> None:
        text = (WORKFLOWS / 'apple-page-tests.yml').read_text()
        for word in ('upload-artifact', 'secrets.', 'GITHUB_STEP_SUMMARY'):
            self.assertNotIn(word, text)
        for step in load('apple-page-tests.yml')['jobs']['page-tests']['steps']:
            self.assertNotRegex(step.get('run', ''), r'\bgh\b|\bcurl\b')

    def test_the_spikes_tests_are_not_what_it_runs(self) -> None:
        self.assertIn("--skip '[./]PageSpike'", (WORKFLOWS / 'apple-page-tests.yml').read_text())


class PrYml(unittest.TestCase):
    def setUp(self) -> None:
        self.jobs = load('pr.yml')['jobs']

    def test_the_area_is_called_when_the_picker_says_so_and_after_the_pick(self) -> None:
        job = self.jobs[JOB]
        self.assertEqual(job['needs'], 'changes')
        self.assertEqual(job['if'], "needs.changes.outputs.apple-page-tests == 'true'")
        self.assertEqual(job['uses'], './.github/workflows/apple-page-tests.yml')
        self.assertNotIn('with', job)

    def test_the_pick_is_passed_on_as_an_output(self) -> None:
        self.assertEqual(self.jobs['changes']['outputs']['apple-page-tests'], '${{ steps.pick.outputs.apple-page-tests }}')

    def test_the_verdict_waits_for_it_and_judges_it(self) -> None:
        self.assertIn(JOB, self.jobs['pr-result']['needs'])
        areas = pr_areas.read_areas(WORKFLOWS)
        self.assertEqual(areas.judged['apple-page-tests'], (JOB,))
        self.assertNotIn('apple-page-tests', areas.advisory)

    def test_the_merge_daemon_stops_for_its_checks(self) -> None:
        listed = (ROOT / '.github' / 'advisory-checks').read_text().splitlines()
        self.assertEqual([entry for entry in listed if 'apple-page-tests' in entry], [])


class TheVerdict(unittest.TestCase):
    """pr-result fails when the area was picked and its job did not succeed, whatever the way it did not."""

    def test_a_picked_area_that_passed_is_a_pass(self) -> None:
        self.assertTrue(RESULT.verdict(needs_of(True, 'success'))[0])

    def test_a_picked_area_that_failed_was_cancelled_or_was_skipped_is_a_failure_that_names_the_job(self) -> None:
        for result in ('failure', 'cancelled', 'skipped'):
            with self.subTest(result=result):
                ok, lines = RESULT.verdict(needs_of(True, result))
                self.assertFalse(ok)
                self.assertTrue(any(JOB in line and result in line for line in lines), lines)

    def test_an_area_that_was_not_picked_and_ran_is_a_failure(self) -> None:
        self.assertFalse(RESULT.verdict(needs_of(False, 'success'))[0])
        self.assertTrue(RESULT.verdict(needs_of(False, 'skipped'))[0])


class MainYml(unittest.TestCase):
    def test_a_push_runs_it_and_the_night_waits_for_it(self) -> None:
        main = load('main.yml')['jobs']
        self.assertEqual(main['apple-page-tests'], {'uses': './.github/workflows/apple-page-tests.yml'})
        self.assertIn('apple-page-tests', main['night-red']['needs'])


if __name__ == '__main__':
    unittest.main()
