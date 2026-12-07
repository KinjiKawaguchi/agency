"""The build of the Mac app and the iPhone app (apple-build.yml and its action): which runner, what is built and how, and that a pull request runs it only when the picker selects the area."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
ACTION = ROOT / '.github' / 'actions' / 'build-apple-app' / 'action.yml'
SELECT = ROOT / '.github' / 'actions' / 'select-xcode' / 'action.yml'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document['on']


def evaluate(condition: str, event: str, runner: str | None) -> bool:
    """The `if` of a job of apple-build.yml for an event and the runner input (None: a night has no inputs)."""
    inputs_runner = runner if runner is not None else ''
    python = condition.replace('github.event_name', repr(event)).replace('inputs.runner', repr(inputs_runner)).replace('&&', ' and ').replace('||', ' or ')
    return bool(eval(python, {'__builtins__': {}}))  # noqa: S307 - the expression is the file's own, made of comparisons and `and`/`or` only


class AppleBuildWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('apple-build.yml')
        self.jobs = self.document['jobs']

    def test_it_runs_when_called_each_night_and_by_hand_and_on_no_pull_request_or_push_of_its_own(self) -> None:
        on = triggers(self.document)
        self.assertEqual(set(on), {'workflow_call', 'workflow_dispatch', 'schedule'})
        (entry,) = on['schedule']
        self.assertRegex(entry['cron'], r'^\d+ \d+ \* \* \*$', 'once a day')

    def test_a_call_from_pr_yml_builds_on_macos_15_and_a_night_or_a_run_by_hand_on_the_newest_image_and_the_image_of_xcode_27(self) -> None:
        on = triggers(self.document)
        self.assertEqual(on['workflow_call']['inputs']['runner']['default'], 'macos-15')
        self.assertEqual(on['workflow_dispatch']['inputs']['runner']['default'], 'macos-latest')
        self.assertEqual(self.jobs['build']['runs-on'], 'macos-15')
        self.assertEqual(self.jobs['build-latest']['runs-on'], 'macos-latest')
        self.assertEqual(self.jobs['build-xcode-27']['runs-on'], 'xcode-27')
        self.assertEqual(on['workflow_dispatch']['inputs']['runner']['options'], ['macos-latest', 'macos-15', 'xcode-27'])
        cases = {('pull_request', 'macos-15'): (True, False, False), ('workflow_dispatch', 'macos-15'): (True, False, False),
                 ('workflow_dispatch', 'macos-latest'): (False, True, False), ('workflow_dispatch', 'xcode-27'): (False, False, True),
                 ('schedule', None): (False, True, True)}
        for (event, runner), (on_15, on_latest, on_27) in cases.items():
            with self.subTest(event=event, runner=runner):
                self.assertEqual(evaluate(self.jobs['build']['if'], event, runner), on_15)
                self.assertEqual(evaluate(self.jobs['build-latest']['if'], event, runner), on_latest)
                self.assertEqual(evaluate(self.jobs['build-xcode-27']['if'], event, runner), on_27)

    def test_runners_are_literal_labels_so_that_no_job_counts_as_one_that_may_run_self_hosted(self) -> None:
        for job in self.jobs.values():
            self.assertRegex(job['runs-on'], r'^(macos|xcode)-[a-z0-9.-]+$')

    def test_both_apps_are_built_on_their_own_legs_and_one_leg_does_not_stop_the_other(self) -> None:
        self.assertEqual(sorted(self.jobs), ['build', 'build-latest', 'build-xcode-27'])
        for name, job in self.jobs.items():
            self.assertEqual(job['strategy']['matrix'], {'app': ['ios', 'mac']})
            self.assertIs(job['strategy']['fail-fast'], False)
            action = job['steps'][1]
            self.assertEqual(action['uses'], './.github/actions/build-apple-app')
            expected = {'app': '${{ matrix.app }}', **({'xcode': '27'} if name == 'build-xcode-27' else {})}
            self.assertEqual(action['with'], expected, 'the image of Xcode 27 builds with Xcode 27 and the others with the default series')

    def test_each_job_has_a_time_limit_reads_the_repository_only_and_keeps_no_credentials(self) -> None:
        self.assertEqual(self.document['permissions'], {'contents': 'read'})
        for job in self.jobs.values():
            self.assertIn('timeout-minutes', job)
            checkout = job['steps'][0]
            self.assertRegex(checkout['uses'], r'^actions/checkout@[0-9a-f]{40}')
            self.assertEqual(checkout['with'], {'persist-credentials': False})

    def test_no_secret_is_read_and_nothing_is_cached(self) -> None:
        for text in ((WORKFLOWS / 'apple-build.yml').read_text(), ACTION.read_text()):
            self.assertNotIn('secrets.', text)
            self.assertNotRegex(text, r'actions/cache|cache-on-main')


class BuildAppleAppAction(unittest.TestCase):
    def setUp(self) -> None:
        document = yaml.safe_load(ACTION.read_text())
        self.steps = {step['name']: step for step in document['runs']['steps']}
        self.names = list(self.steps)

    def test_the_iphone_app_is_built_for_the_simulator_and_the_mac_app_for_the_mac(self) -> None:
        build = self.steps['Build']
        self.assertEqual(build['env'], {'APP': '${{ inputs.app }}'})
        self.assertRegex(build['run'], r"ios\) scheme=Agency; destination='generic/platform=iOS Simulator' ;;")
        self.assertRegex(build['run'], r"mac\) scheme=AgencyMac; destination='generic/platform=macOS' ;;")
        self.assertRegex(build['run'], r'\*\) echo "unknown app: \$APP" >&2; exit 1 ;;')

    def test_the_build_is_debug_with_no_signing_and_the_project_is_made_from_project_yml_first(self) -> None:
        build = self.steps['Build']['run']
        self.assertIn('-configuration Debug', build)
        self.assertIn('CODE_SIGNING_ALLOWED=NO', build)
        self.assertNotIn('-allowProvisioningUpdates', build)
        self.assertEqual(self.steps['Generate the project']['run'], 'xcodegen generate --quiet')
        self.assertEqual(self.steps['Generate the project']['working-directory'], 'apple')
        self.assertLess(self.names.index('Select the Xcode'), self.names.index('Generate the project'))
        self.assertLess(self.names.index('Generate the project'), self.names.index('Build'))

    def test_a_failed_build_prints_its_errors_between_stop_commands_and_fails_the_job(self) -> None:
        build = self.steps['Build']['run']
        build = build[build.index('else'):]
        self.assertLess(build.index('echo "::stop-commands::$token"'), build.index("grep -E 'error:'"))
        self.assertLess(build.index("grep -E 'error:'"), build.index('echo "::$token::"'))
        self.assertLess(build.index('echo "::$token::"'), build.rindex('exit 1'))

    def test_the_series_is_handed_to_the_selection_and_defaults_to_26(self) -> None:
        document = yaml.safe_load(ACTION.read_text())
        self.assertEqual(document['inputs']['xcode']['default'], '26')
        step = self.steps['Select the Xcode']
        self.assertEqual(step['uses'], './.github/actions/select-xcode')
        self.assertEqual(step['with'], {'series': '${{ inputs.xcode }}'})

    def test_a_good_build_writes_its_warnings_to_the_summary_and_the_log_between_stop_commands(self) -> None:
        build = self.steps['Build']['run']
        self.assertLess(build.index('tail -n 3 "$log"'), build.index('>> "$GITHUB_STEP_SUMMARY"'))
        self.assertLess(build.index('>> "$GITHUB_STEP_SUMMARY"'), build.index('else'))
        self.assertIn("grep -E ' warning: ' \"$log\"", build)
        good = build[:build.index('else')]
        self.assertLess(good.index('echo "::stop-commands::$token"'), good.rindex('echo "$warnings"'))
        self.assertLess(good.rindex('echo "$warnings"'), good.index('echo "::$token::"'))

    def test_every_step_names_its_shell(self) -> None:
        for name, step in self.steps.items():
            if 'uses' not in step:
                self.assertEqual(step['shell'], 'bash', name)


class SelectXcodeAction(unittest.TestCase):
    def setUp(self) -> None:
        document = yaml.safe_load(SELECT.read_text())
        self.step = document['runs']['steps'][0]
        self.document = document

    def test_an_image_with_no_xcode_of_the_series_fails_and_does_not_build_with_what_is_selected(self) -> None:
        self.assertEqual(self.step['env'], {'SERIES': '${{ inputs.series }}'})
        self.assertIn('/Applications/Xcode_${SERIES}"*.app', self.step['run'])
        self.assertRegex(self.step['run'], r'\[ -n "\$xcode" \] \|\| \{[^}]*exit 1')
        self.assertRegex(self.step['run'], r'case "\$SERIES" in 26\|27\) ;; \*\) .*exit 1 ;; esac', 'a series that is not named stops the job')
        self.assertEqual(self.step['shell'], 'bash')


class PackageOnXcode27(unittest.TestCase):
    """The package's optimized tests on a Mac with Xcode 27 are a job of apple-optimized.yml, which no pull request runs."""

    def setUp(self) -> None:
        self.job = load('apple-optimized.yml')['jobs']['optimized-xcode-27']

    def test_it_runs_each_night_and_by_hand_but_not_after_a_push_on_the_image_of_xcode_27_with_xcode_27_selected_first(self) -> None:
        self.assertEqual(self.job['runs-on'], 'xcode-27')
        for event in ('schedule', 'workflow_dispatch'):
            self.assertEqual(evaluate(self.job['if'], event, None), True, event)
        self.assertEqual(evaluate(self.job['if'], 'push', None), False, 'a Mac minute costs more than a Linux one, and a push to main has the Linux job')
        self.assertEqual(self.job['steps'][1], {'uses': './.github/actions/select-xcode', 'with': {'series': '27'}})

    def test_it_runs_the_optimized_command_and_prints_the_log_between_stop_commands(self) -> None:
        step = self.job['steps'][2]
        self.assertEqual(step['working-directory'], 'apple/AgencyKit')
        run = step['run']
        self.assertIn('swift test -c release -Xswiftc -enable-testing', run)
        self.assertLess(run.index('echo "::stop-commands::$token"'), run.index('tail -n 30 "$log"'))
        self.assertLess(run.index('tail -n 30 "$log"'), run.index('echo "::$token::"'))
        self.assertLess(run.index('echo "::$token::"'), run.index('exit "$status"'), 'the job fails with the status of the tests')

    def test_the_label_is_known_to_actionlint(self) -> None:
        text = (ROOT / '.github' / 'actionlint.yaml').read_text()
        self.assertIn('- xcode-27', text)


class PrYmlAppleBuild(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('pr.yml')
        self.jobs = self.document['jobs']

    def test_the_area_is_called_when_the_picker_says_so_and_after_the_pick(self) -> None:
        job = self.jobs['area-apple-build']
        self.assertEqual(job['needs'], 'changes')
        self.assertEqual(job['if'], "needs.changes.outputs.apple-build == 'true'")
        self.assertEqual(job['uses'], './.github/workflows/apple-build.yml')
        self.assertNotIn('with', job, 'a pull request uses the default runner of the workflow')

    def test_the_pick_is_passed_on_as_an_output(self) -> None:
        self.assertEqual(self.jobs['changes']['outputs']['apple-build'], '${{ steps.pick.outputs.apple-build }}')

    def test_the_verdict_waits_for_it_and_judges_it(self) -> None:
        self.assertIn('area-apple-build', self.jobs['pr-result']['needs'])
        text = (ROOT / 'scripts' / 'ci' / 'pr_result.py').read_text()
        self.assertRegex(re.search(r'\nAREA_JOBS = \{.*?\n\}', text, re.S).group(0), r"'apple-build': \('area-apple-build',\)")
        self.assertNotIn('apple-build', re.search(r'\nADVISORY_AREA_JOBS = \{.*?\n\}', text, re.S).group(0))

    def test_the_merge_daemon_stops_for_its_checks(self) -> None:
        listed = (ROOT / '.github' / 'advisory-checks').read_text().splitlines()
        self.assertEqual([entry for entry in listed if 'apple-build' in entry], [])


if __name__ == '__main__':
    unittest.main()
