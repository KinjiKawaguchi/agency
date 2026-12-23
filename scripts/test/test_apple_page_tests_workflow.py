"""The Mac run of the page folder's tests (apple-page-tests.yml): which runner, which tests, that it checks the suites it ran, and that a pull request is judged by it when the picker selects it."""

from __future__ import annotations

import importlib.util
import re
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
        self.assertEqual(step['run'].splitlines(), [
            f"{FILTER} --skip '[./]PageHangSessionTests' 2>&1 | tee {LOG}",
            f"swift test --filter '[./]PageHangSessionTests' 2>&1 | tee -a {LOG}",
        ], 'the suite that makes pages hang runs in its own process, after the others, and its output is kept in the same log')

    def test_the_check_of_the_suites_reads_that_log_and_the_list_and_comes_last(self) -> None:
        step = self.steps[-1]
        self.assertEqual(step['run'], f'python3 scripts/ci/page_tests.py {LOG} scripts/ci/page-test-suites.txt')
        self.assertNotIn('if', step, 'it runs after the tests passed, and only then: a failed test fails the job by itself')
        self.assertTrue((ROOT / 'scripts' / 'ci' / 'page-test-suites.txt').is_file())

    def test_nothing_the_run_prints_is_kept_or_sent(self) -> None:
        text = (WORKFLOWS / 'apple-page-tests.yml').read_text()
        for word in ('secrets.', 'GITHUB_STEP_SUMMARY'):
            self.assertNotIn(word, text)
        self.assertEqual(text.count('upload-artifact@'), 1, 'only the simulator process job keeps anything, and what it keeps is judged in TheProcessJobs')
        self.assertNotIn('upload-artifact', yaml.dump(load('apple-page-tests.yml')['jobs']['page-tests']))
        for step in load('apple-page-tests.yml')['jobs']['page-tests']['steps']:
            self.assertNotRegex(step.get('run', ''), r'\bgh\b|\bcurl\b')

    def test_the_spikes_tests_are_not_what_it_runs(self) -> None:
        self.assertIn("--skip '[./]PageSpike'", (WORKFLOWS / 'apple-page-tests.yml').read_text())


class TheProcessJobs(unittest.TestCase):
    """The probe app that reads the web process of a hung page from outside (scripts/ci/page_process.py): built from the page folder's own sources, run three times."""

    def setUp(self) -> None:
        self.jobs = {name: load('apple-page-tests.yml')['jobs'][name] for name in ('page-process-mac', 'page-process-ios')}

    def steps_of(self, name: str) -> list:
        return self.jobs[name]['steps']

    def text_of(self, name: str) -> str:
        return '\n'.join(step.get('run', '') for step in self.steps_of(name))

    def test_each_runs_on_a_named_hosted_mac_image_with_a_time_limit_and_selects_xcode_26_before_it_builds(self) -> None:
        for name, job in self.jobs.items():
            with self.subTest(job=name):
                self.assertEqual(job['runs-on'], '${{ matrix.runner }}' if name == 'page-process-mac' else 'macos-26')
                self.assertLessEqual(job['timeout-minutes'], 30)
                uses = [step.get('uses', '') for step in job['steps']]
                self.assertLess(uses.index('./.github/actions/select-xcode'), next(i for i, step in enumerate(job['steps']) if 'swiftc' in step.get('run', '')))

    def test_each_builds_the_probe_from_the_sources_of_the_page_folder_and_not_a_copy(self) -> None:
        for name in self.jobs:
            with self.subTest(job=name):
                text = self.text_of(name)
                self.assertIn('apple/AgencyKit/Sources/AgencyUI/Page/*.swift', text)
                self.assertIn("sed 's/in bundle: Bundle = .module/in bundle: Bundle = .main/'", text)
                self.assertIn("grep -q 'in bundle: Bundle = .main'", text, 'the one replacement is checked to have been made')
                self.assertIn('apple/AgencyKit/Tests/PageProcess/PageProbeCore.swift', text)

    def test_the_mac_probe_has_the_mac_host_and_the_simulator_probe_the_iphone_host_and_its_plist(self) -> None:
        self.assertIn('PageProbeMac.swift', self.text_of('page-process-mac'))
        self.assertIn('-target arm64-apple-macosx14.0', self.text_of('page-process-mac'))
        ios = self.text_of('page-process-ios')
        self.assertIn('PageProbeIOS.swift', ios)
        self.assertIn('-target arm64-apple-ios17.4-simulator', ios)
        self.assertIn('PageProbe-Info.plist', ios)
        self.assertIn('xcrun simctl install "$UDID"', ios)

    def test_the_simulator_is_booted_before_the_app_is_installed_and_run(self) -> None:
        steps = self.steps_of('page-process-ios')
        boot = next(i for i, step in enumerate(steps) if 'simctl bootstatus' in step.get('run', ''))
        install = next(i for i, step in enumerate(steps) if 'simctl install' in step.get('run', ''))
        run = next(i for i, step in enumerate(steps) if 'page_process.py' in step.get('run', ''))
        self.assertLess(boot, install)
        self.assertLess(install, run)

    def test_each_runs_the_check_three_times_against_the_relay_of_the_web_client(self) -> None:
        self.assertIn('python3 scripts/ci/page_process.py mac 3 "$RUNNER_TEMP/pageprobe" "$PWD/web/public/frame"', self.text_of('page-process-mac'))
        self.assertIn('python3 scripts/ci/page_process.py ios 3 "$UDID" "$PWD/web/public/frame"', self.text_of('page-process-ios'))

    def test_the_mac_job_reads_and_says_so_in_its_name_and_the_simulator_job_gates(self):
        self.assertIn('does not gate', self.jobs['page-process-mac']['name'])
        self.assertIn('"$PWD/web/public/frame" report', self.text_of('page-process-mac'))
        self.assertNotIn('report', self.text_of('page-process-ios').replace('Report', ''))
        self.assertNotIn('does not gate', str(self.jobs['page-process-ios'].get('name', '')))

    def test_the_mac_job_reads_on_both_the_newest_image_and_the_one_before_it_and_one_failing_does_not_stop_the_other(self):
        strategy = self.jobs['page-process-mac']['strategy']
        self.assertEqual(strategy['matrix']['runner'], ['macos-26', 'macos-15'])
        self.assertIs(strategy['fail-fast'], False)

    def test_the_mac_job_runs_only_on_demand_so_that_it_adds_no_red_to_a_pull_request_or_a_queue(self):
        self.assertEqual(self.jobs['page-process-mac']['if'], "github.event_name == 'workflow_dispatch'")
        self.assertNotIn('if', self.jobs['page-process-ios'])

    def test_the_simulator_job_prints_the_ios_runtime_it_ran_on(self):
        text = self.text_of('page-process-ios')
        self.assertIn('simctl list devices available | awk', text)
        self.assertIn('print runtime', text)

    def test_the_mac_job_prints_the_system_and_the_kind_of_session_it_ran_in(self):
        text = self.text_of('page-process-mac')
        self.assertIn('sw_vers', text)
        self.assertIn('launchctl managername', text)

    def test_a_failed_simulator_run_keeps_what_the_machine_knows_and_keeping_it_never_changes_the_verdict(self):
        steps = self.steps_of('page-process-ios')
        run = next(i for i, step in enumerate(steps) if 'page_process.py' in step.get('run', ''))
        keep, upload = steps[run + 1:]
        self.assertEqual(len(steps) - 1, run + 2, 'the two steps come last, so that they see every step before')
        for step in (keep, upload):
            self.assertEqual(step['if'], 'failure()')
            self.assertIs(step['continue-on-error'], True)
        self.assertEqual(keep['run'], 'python3 scripts/ci/page_process_evidence.py "$UDID" "$RUNNER_TEMP/page-process-evidence"')
        self.assertEqual(keep['env'], {'UDID': '${{ steps.simulator.outputs.udid }}'}, 'nothing of the environment but the simulator is given to it')
        self.assertEqual(upload['uses'], 'actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9')
        self.assertEqual(upload['with'], {'name': 'page-process-ios-evidence', 'path': '${{ runner.temp }}/page-process-evidence', 'retention-days': 14, 'if-no-files-found': 'ignore'})
        self.assertNotIn('page_process_evidence', self.text_of('page-process-mac'))

    def test_the_files_it_names_exist(self) -> None:
        for name in ('PageProbeCore.swift', 'PageProbeMac.swift', 'PageProbeIOS.swift', 'PageProbe-Info.plist'):
            self.assertTrue((ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / name).is_file(), name)
        for name in ('page.html', 'page.js'):
            self.assertTrue((ROOT / 'web' / 'public' / 'frame' / name).is_file(), name)
        self.assertTrue((ROOT / 'scripts' / 'ci' / 'page_process.py').is_file())
        self.assertTrue((ROOT / 'scripts' / 'ci' / 'page_process_evidence.py').is_file())


class TheSimulatorJob(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('apple-page-tests.yml')
        self.job = self.document['jobs']['page-tests-ios']
        self.steps = self.job['steps']
        self.run_step = next(step for step in self.steps if 'xcodebuild test-without-building' in step.get('run', ''))

    def test_it_is_a_job_of_the_same_workflow_so_that_the_pull_request_and_the_verdict_see_it(self) -> None:
        self.assertEqual(set(self.document['jobs']), {'page-tests', 'page-tests-ios', 'page-process-mac', 'page-process-ios'})

    def test_it_runs_on_a_named_hosted_mac_image_with_a_time_limit_and_selects_xcode_26_first(self) -> None:
        self.assertEqual(self.job['runs-on'], 'macos-26')
        self.assertLessEqual(self.job['timeout-minutes'], 40)
        uses = [step.get('uses', '') for step in self.steps]
        index = next(i for i, name in enumerate(uses) if name == './.github/actions/select-xcode')
        self.assertEqual(self.steps[index]['with'], {'series': '26'})
        self.assertLess(index, self.steps.index(self.run_step))

    def test_the_simulator_is_chosen_by_its_id_before_the_tests_and_the_tests_run_in_it(self) -> None:
        chosen = next(step for step in self.steps if step.get('id') == 'simulator')
        self.assertLess(self.steps.index(chosen), self.steps.index(self.run_step))
        self.assertIn('steps.simulator.outputs.udid', self.run_step['env']['UDID'])
        self.assertIn('-destination "id=$UDID"', self.run_step['run'])
        self.assertIn('build-for-testing', self.run_step['run'], 'the package is built once, and the tests run from that build')

    def test_the_tests_are_the_page_types_of_the_ui_tests_and_the_log_is_kept_for_the_check(self) -> None:
        self.assertEqual(self.run_step['working-directory'], 'apple/AgencyKit')
        self.assertIn('-scheme AgencyKit-Package', self.run_step['run'])
        self.assertIn('CODE_SIGNING_ALLOWED=NO', self.run_step['run'])
        self.assertIn('log="$RUNNER_TEMP/page-tests-ios.log"', self.run_step['run'])
        self.assertIn('| tee -a "$log"', self.run_step['run'])
        self.assertNotIn('PageSpike', self.run_step['run'])

    def test_the_simulator_is_booted_and_ready_before_the_package_is_built_and_the_tests_run(self) -> None:
        boot = next(step for step in self.steps if 'simctl bootstatus' in step.get('run', ''))
        self.assertIn('-b', boot['run'].split(), 'bootstatus -b boots it when it is not booted, and returns when its services are up')
        self.assertLess(self.steps.index(boot), self.steps.index(self.run_step))
        chosen = next(step for step in self.steps if step.get('id') == 'simulator')
        self.assertLess(self.steps.index(chosen), self.steps.index(boot))
        self.assertIn('steps.simulator.outputs.udid', boot['env']['UDID'])

    def test_the_tests_run_one_type_at_a_time_and_a_failing_one_fails_the_step_after_the_others_ran(self) -> None:
        run = self.run_step['run']
        self.assertEqual(len(re.findall(r'xcodebuild test-without-building', run)), 1, 'one command, run in a loop: no two types at once')
        self.assertRegex(run, r'for suite in [\w ]+; do\n')
        self.assertIn('-only-testing:"AgencyUITests/$suite"', run)
        self.assertIn('|| status=1', run)
        self.assertTrue(run.rstrip().endswith('exit "$status"'))

    def test_a_failing_test_fails_its_step_even_though_the_log_is_piped_through_tee(self) -> None:
        self.assertEqual(self.run_step.get('shell'), 'bash', 'GitHub runs `bash` with pipefail, and the default shell without it')
        mac = next(step for step in load('apple-page-tests.yml')['jobs']['page-tests']['steps'] if 'swift test' in step.get('run', ''))
        self.assertEqual(mac.get('shell'), 'bash')

    def test_the_check_of_the_suites_reads_its_own_log_and_list_and_comes_last(self) -> None:
        step = self.steps[-1]
        self.assertEqual(step['run'], 'python3 scripts/ci/page_tests.py "$RUNNER_TEMP/page-tests-ios.log" scripts/ci/page-test-suites-ios.txt')
        self.assertNotIn('if', step)
        self.assertTrue((ROOT / 'scripts' / 'ci' / 'page-test-suites-ios.txt').is_file())

    def test_nothing_it_prints_is_kept_or_sent(self) -> None:
        for step in self.steps:
            self.assertNotRegex(step.get('run', ''), r'\bgh\b|\bcurl\b')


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
