"""A failed preview comparison of compose-previews keeps the images the runner drew and their differences (android-inbox.yml)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOW = Path(__file__).resolve().parents[2] / '.github' / 'workflows' / 'android-inbox.yml'
STEP_NAME = 'Keep the rendered and difference images of a failed comparison'
RESULTS = '${{ env.ANDROID_OUTPUT_DIR }}/gradle/inbox/outputs/screenshotTest-results/**'
OUTPUT_DIR = '${{ env.ANDROID_OUTPUT_DIR }}/gradle/inbox'


def steps() -> list[dict]:
    return yaml.safe_load(WORKFLOW.read_text())['jobs']['compose-previews']['steps']


def step_named(name: str) -> dict:
    found = [step for step in steps() if step.get('name') == name]
    assert len(found) == 1, f'{name!r} is in compose-previews {len(found)} times'
    return found[0]


class DifferenceImagesOfAFailedComparison(unittest.TestCase):
    def test_the_step_runs_only_after_a_failure(self):
        self.assertEqual(step_named(STEP_NAME)['if'], 'failure()')

    def test_it_keeps_the_screenshot_results_of_the_inbox_module(self):
        self.assertEqual(step_named(STEP_NAME)['with']['path'].strip(), RESULTS)

    def test_the_results_are_where_the_build_writes_them(self):
        # android/build.gradle.kts puts the build directory of every module at $ANDROID_OUTPUT_DIR/gradle/<module>.
        kept = [line.strip() for line in step_named('Keep Compose screenshots and preview reports')['with']['path'].splitlines()]
        self.assertIn(OUTPUT_DIR + '/reports/**', kept)
        self.assertTrue(RESULTS.startswith(OUTPUT_DIR + '/outputs/'))

    def test_it_is_its_own_artifact_and_kept_for_less_than_the_other(self):
        other = step_named('Keep Compose screenshots and preview reports')['with']
        own = step_named(STEP_NAME)['with']
        self.assertNotEqual(own['name'], other['name'])
        self.assertLess(own['retention-days'], other['retention-days'])

    def test_it_comes_after_the_comparison_it_follows(self):
        names = [step.get('name') for step in steps()]
        self.assertGreater(names.index(STEP_NAME), names.index('Compare the Compose previews'))

    def test_a_failure_before_the_comparison_does_not_fail_the_step(self):
        # No images exist then; the step warns instead of failing the job a second time.
        self.assertEqual(step_named(STEP_NAME)['with']['if-no-files-found'], 'warn')


if __name__ == '__main__':
    unittest.main()
