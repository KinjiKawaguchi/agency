"""The job that draws the mocks in a real WebView boots its emulator beside the build of the tests and waits for it by id.

The emulator and its image install and boot in a background step while Gradle builds the tests; the script inside it installs them when the build has
made the file that says they are built. The step that draws the mocks is the wait for it: a failed install, boot or test fails the job there, and a build
that failed makes a file of its own, which ends the script, so that the wait does not wait for tests that will not come.
"""
from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'android-inbox.yml'
EMULATOR = ROOT / 'android' / 'inbox' / 'tools' / 'mock-emulator.sh'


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

    def test_a_failed_build_tells_the_script_so_and_the_wait_does_not_wait_for_the_tests(self) -> None:
        # A `wait` runs after a failed step as well, so the script has to end by itself: it stops at the file `tests-built.failed`, in the boot and in the wait for the tests.
        build = self.one(lambda step: ':inbox:assembleDebugAndroidTest' in step.get('run', ''), 'the build of the tests')
        script = steps()[build]['run']
        self.assertRegex(script, r'assembleDebugAndroidTest[^\n]*\\\n\s*\|\| \{ mkdir -p "\$ANDROID_OUTPUT_DIR" && touch "\$ANDROID_OUTPUT_DIR/tests-built\.failed"; exit 1; \}')
        # The directory may not be made yet when the build fails at its start: the mark makes it.
        self.assertLess(script.index('tests-built.failed'), script.index('touch "$ANDROID_OUTPUT_DIR/tests-built"\n'))
        emulator = EMULATOR.read_text()
        self.assertIn('build_failed() { [[ -n "${MOCK_TESTS_BUILT_FILE:-}" && -e "$MOCK_TESTS_BUILT_FILE.failed" ]]; }', emulator)
        self.assertEqual(emulator.count('build_failed'), 3, 'defined once, asked in the boot and in the wait for the tests')
        self.assertIn("build_failed && { echo 'The tests were not built'; exit 1; }", emulator)
        self.assertIn('[[ -e "$MOCK_TESTS_BUILT_FILE" ]] && break; build_failed && break; sleep 1', emulator)
        self.assertEqual(where(lambda step: 'cancel' in step), [], 'nothing cancels the step: it ends itself, and its exit trap keeps the log and the captures')

    def test_nothing_is_started_by_hand_or_waited_for_through_files(self) -> None:
        for step in steps():
            self.assertNotIn('nohup', step.get('run', ''))
            self.assertNotIn('run.status', step.get('run', ''))

    def test_the_emulator_script_is_checked_before_anything_long_starts(self) -> None:
        check = self.one(lambda step: step.get('run', '').strip() == 'shellcheck android/inbox/tools/mock-emulator.sh', 'the check of the script')
        self.assertLess(check, self.one(lambda step: step.get('id') == 'mocks', 'the emulator step'))


if __name__ == '__main__':
    unittest.main()
