"""The job of mutation-kotlin.yml judges the Kotlin lines a pull request changes in the JVM modules of the Android build, with PIT, and only reports (agency#3673)."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
WORKFLOW = yaml.safe_load((WORKFLOWS / 'mutation-kotlin.yml').read_text())
JOB = WORKFLOW['jobs']['mutation-kotlin']
CLIENT_BUILD = (ROOT / 'android' / 'client' / 'build.gradle.kts').read_text()


def step_named(fragment: str) -> dict:
    return next(step for step in JOB['steps'] if fragment in step.get('name', ''))


class TheJob(unittest.TestCase):
    def test_the_kotlin_files_are_diffed_with_rename_detection_against_the_base_and_the_diff_names_the_classes(self) -> None:
        step = step_named('Find the classes')
        self.assertIn('git -c core.quotePath=false diff --no-color -U0 -M "${BASE_REF}...HEAD" -- \'android/*.kt\' > "$RUNNER_TEMP/change.diff"', step['run'])
        self.assertIn('scripts/ci/mutants_kotlin.py classes "$RUNNER_TEMP/change.diff"', step['run'])
        self.assertIn('set -o pipefail', step['run'])
        self.assertEqual(step['env']['BASE_REF'], 'origin/${{ github.base_ref || github.event.repository.default_branch }}')

    def test_pit_is_given_the_classes_through_the_environment_and_the_report_reads_its_output(self) -> None:
        run = step_named('Put the changed Kotlin lines wrong')
        self.assertEqual(run['env']['CLASSES'], '${{ steps.classes.outputs.classes }}')
        self.assertIn(':client:pitest "-PpitestClasses=${CLASSES}"', run['run'])
        self.assertNotIn('${{', run['run'], 'a value of the pull request reaches the shell through the environment only')
        report = step_named('Report the mutants')['run']
        self.assertIn('mutants_kotlin.py report "$RUNNER_TEMP/change.diff" "$ANDROID_OUTPUT_DIR/gradle/client/reports/pitest/mutations.xml"', report)
        self.assertIn('set -o pipefail', report)
        self.assertNotIn('MUTANTS_BLOCKING', yaml.safe_dump(JOB), 'it reports only')

    def test_every_step_after_the_diff_runs_only_when_a_class_is_named_and_a_run_with_none_says_so(self) -> None:
        after = JOB['steps'][JOB['steps'].index(step_named('Find the classes')) + 1:]
        for step in after:
            with self.subTest(step.get('name', step.get('uses'))):
                self.assertIn(step['if'], ("steps.classes.outputs.classes != ''", "steps.classes.outputs.classes == ''"))
        self.assertEqual(step_named('Say that no Kotlin line')['if'], "steps.classes.outputs.classes == ''")

    def test_the_whole_history_is_fetched_so_that_the_merge_base_is_found(self) -> None:
        checkout = next(step for step in JOB['steps'] if step.get('uses', '').startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'fetch-depth': 0, 'persist-credentials': False})

    def test_it_runs_on_a_hosted_runner_within_ten_minutes(self) -> None:
        self.assertEqual(JOB['runs-on'], 'ubuntu-latest')
        self.assertEqual(JOB['timeout-minutes'], 10)

    def test_it_reads_the_gradle_cache_and_never_saves_one(self) -> None:
        cache = step_named('Cache the Gradle dependencies')
        self.assertEqual(cache['with']['save'], 'false')
        client = yaml.safe_load((WORKFLOWS / 'android-client.yml').read_text())['jobs']['kotlin-client']
        theirs = next(step for step in client['steps'] if step.get('name') == 'Cache the Gradle dependencies')
        self.assertEqual(cache['with']['key'], theirs['with']['key'], 'the entry compose-inbox saves, as the client job reads it')

    def test_it_is_advisory_and_runs_only_for_a_pull_request(self) -> None:
        self.assertEqual(set(WORKFLOW[True]), {'workflow_call'})
        advisory = yaml.safe_load((WORKFLOWS / 'pr-advisory.yml').read_text())['jobs']['area-mutation-kotlin']
        self.assertEqual(advisory['uses'], './.github/workflows/mutation-kotlin.yml')
        listed = (ROOT / '.github' / 'advisory-checks').read_text().split('\n')
        self.assertIn('area-mutation-kotlin / mutation-kotlin', listed)


class TheBuild(unittest.TestCase):
    def test_pit_mutates_the_classes_the_workflow_names_and_runs_the_modules_tests(self) -> None:
        self.assertIn('providers.gradleProperty("pitestClasses").map { it.split(\',\') }', CLIENT_BUILD)
        self.assertIn('targetTests.set(listOf("agency.android.client.*"))', CLIENT_BUILD)
        self.assertIn('outputFormats.set(listOf("XML"))', CLIENT_BUILD)
        self.assertIn('timestampedReports.set(false)', CLIENT_BUILD)

    def test_the_tests_under_pit_read_the_same_test_data_as_the_tests_of_the_module(self) -> None:
        for name in ('agency.fixtures', 'agency.releases'):
            with self.subTest(name):
                given = re.search(rf'systemProperty\("{re.escape(name)}", (.+)\)', CLIENT_BUILD).group(1)
                self.assertIn(f'"-D{name}=" + {given}', CLIENT_BUILD)

    def test_the_compilers_null_checks_are_not_mutated_and_a_file_with_nothing_to_mutate_is_no_failure(self) -> None:
        self.assertIn('avoidCallsTo.set(setOf("kotlin.jvm.internal"))', CLIENT_BUILD)
        self.assertIn('failWhenNoMutations.set(false)', CLIENT_BUILD)

    def test_the_artifacts_of_pit_are_verified(self) -> None:
        metadata = (ROOT / 'android' / 'gradle' / 'verification-metadata.xml').read_text()
        plugin = re.search(r'id\("info\.solidsoft\.pitest"\) version "([^"]+)"', CLIENT_BUILD).group(1)
        pit = re.search(r'pitestVersion\.set\("([^"]+)"\)', CLIENT_BUILD).group(1)
        self.assertIn(f'<component group="info.solidsoft.gradle.pitest" name="gradle-pitest-plugin" version="{plugin}">', metadata)
        for name in ('pitest', 'pitest-entry', 'pitest-command-line'):
            with self.subTest(name):
                self.assertIn(f'<component group="org.pitest" name="{name}" version="{pit}">', metadata)


if __name__ == '__main__':
    unittest.main()
