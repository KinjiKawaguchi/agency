"""The job that draws the mocks in a real WebView boots its emulator beside the build of the tests and waits for it by id.

The emulator and its image install and boot in a background step while Gradle builds the tests; the script inside it installs them when the build has
made the file that says they are built. The step that draws the mocks is the wait for it: a failed install, boot or test fails the job there, and a build
that failed does not leave the job waiting for a file that will not come.
"""
from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOW = Path(__file__).resolve().parents[2] / '.github' / 'workflows' / 'android-inbox.yml'


def steps() -> list[dict]:
    return yaml.safe_load(WORKFLOW.read_text())['jobs']['mock-webview']['steps']


def where(test) -> list[int]:
    return [at for at, step in enumerate(steps()) if test(step)]


class MockWebViewJob(unittest.TestCase):
    def one(self, test, what: str) -> int:
        found = where(test)
        self.assertEqual(len(found), 1, f'one step is {what}')
        return found[0]

    def test_the_emulator_starts_in_a_background_step_before_the_build_of_the_tests(self) -> None:
        start = self.one(lambda step: step.get('id') == 'mocks', 'the one with the id mocks')
        self.assertIs(steps()[start].get('background'), True)
        self.assertNotIn('if', steps()[start])
        script = steps()[start]['run']
        order = [script.index(text) for text in ('MOCK_TESTS_BUILT_FILE=', 'system-images;android-35;google_apis;x86_64', 'android/inbox/tools/mock-emulator.sh')]
        self.assertEqual(order, sorted(order))
        build = self.one(lambda step: ':inbox:assembleDebugAndroidTest' in step.get('run', ''), 'the build of the tests')
        self.assertLess(start, build)
        self.assertIn('tests-built', steps()[build]['run'], 'the build makes the file the script waits for')

    def test_the_step_that_draws_the_mocks_waits_for_it_and_fails_when_it_failed(self) -> None:
        start = self.one(lambda step: step.get('id') == 'mocks', 'the one with the id mocks')
        wait = self.one(lambda step: step.get('wait') == 'mocks', 'the wait for mocks')
        build = self.one(lambda step: ':inbox:assembleDebugAndroidTest' in step.get('run', ''), 'the build of the tests')
        self.assertLess(build, wait)
        self.assertNotIn('continue-on-error', steps()[wait])
        self.assertGreater(wait, start)

    def test_a_failed_build_ends_the_run_of_the_emulator_before_its_files_are_kept(self) -> None:
        cancel = self.one(lambda step: step.get('cancel') == 'mocks', 'the cancel of mocks')
        keep = self.one(lambda step: str(step.get('uses', '')).startswith('actions/upload-artifact'), 'the upload of the captures')
        self.assertLess(self.one(lambda step: step.get('wait') == 'mocks', 'the wait'), cancel)
        self.assertLess(cancel, keep)

    def test_nothing_is_started_by_hand_or_waited_for_through_files(self) -> None:
        for step in steps():
            self.assertNotIn('nohup', step.get('run', ''))
            self.assertNotIn('run.status', step.get('run', ''))

    def test_the_emulator_script_is_checked_before_anything_long_starts(self) -> None:
        check = self.one(lambda step: step.get('run', '').strip() == 'shellcheck android/inbox/tools/mock-emulator.sh', 'the check of the script')
        self.assertLess(check, self.one(lambda step: step.get('id') == 'mocks', 'the emulator step'))


if __name__ == '__main__':
    unittest.main()
