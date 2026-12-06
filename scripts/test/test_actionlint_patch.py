"""workflows.yml builds actionlint from upstream's pinned commit with the patch of .github/actionlint/, and nothing else reaches the linter's binary.

The build itself, and the check that the built binary knows the parallel steps, are steps of the workflow-lint job (scripts/ci/build-actionlint.sh,
scripts/ci/check-actionlint-patch.sh, scripts/test/actionlint-patch.sh). This reads what a runner cannot say about them: the pins are what they claim to be, the
patch touches the Go source it is meant to and no more, and the workflow runs the steps in the order that makes the check mean something.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
PIN = ROOT / '.github' / 'actionlint' / 'pin.env'
PATCH = ROOT / '.github' / 'actionlint' / 'parallel-steps.patch'
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'workflows.yml').read_text())['jobs']['workflow-lint']
STEPS = JOB['steps']
# The files of upstream's Go source the patch may change, and no other: not a test, a setting, a script or a dependency.
PATCHED_FILES = {'ast.go', 'linter.go', 'parse.go', 'pass.go', 'rule_parallel_steps.go'}
KEYS = ('background', 'wait', 'wait-all', 'cancel', 'parallel')


def pins() -> dict[str, str]:
    found = {}
    for line in PIN.read_text().splitlines():
        if line.strip() and not line.startswith('#'):
            name, _, value = line.partition('=')
            found[name] = value
    return found


def step_index(name_part: str) -> int:
    matches = [index for index, step in enumerate(STEPS) if name_part in step.get('name', step.get('uses', ''))]
    assert len(matches) == 1, (name_part, matches)
    return matches[0]


class ThePins(unittest.TestCase):
    def test_the_source_is_upstreams_commit_by_its_full_hash(self) -> None:
        found = pins()
        self.assertEqual(found['ACTIONLINT_REPOSITORY'], 'https://github.com/rhysd/actionlint')
        self.assertRegex(found['ACTIONLINT_COMMIT'], r'^[0-9a-f]{40}$')
        self.assertRegex(found['ACTIONLINT_VERSION'], r'^v\d+\.\d+\.\d+$')
        self.assertEqual(found['ACTIONLINT_PATCH'], PATCH.name)
        self.assertRegex(found['GO_VERSION'], r'^\d+\.\d+\.\d+$', 'the toolchain is one exact version, so the same source builds the same binary')

    def test_the_patch_changes_only_the_go_source_of_the_parallel_steps(self) -> None:
        text = PATCH.read_text()
        files = set(re.findall(r'^diff --git a/(\S+) b/\S+$', text, re.MULTILINE))
        self.assertEqual(files, PATCHED_FILES)
        for key in KEYS:
            self.assertIn(f'"{key}"', text, f'the patch does not name the key {key}')
        self.assertIn('NewRuleParallelSteps()', text, 'the rule of the references is not added to the linter')
        self.assertNotRegex(text, r'(?m)^[+-]{3} .*(go\.mod|go\.sum|_test\.go|\.github/)', 'the patch changes a dependency, a test or a workflow of upstream')

    def test_the_version_line_the_check_expects_is_the_one_the_build_writes(self) -> None:
        build = (ROOT / 'scripts' / 'ci' / 'build-actionlint.sh').read_text()
        check = (ROOT / 'scripts' / 'ci' / 'check-actionlint-patch.sh').read_text()
        expected = '${ACTIONLINT_VERSION}+${ACTIONLINT_PATCH_NAME}'
        self.assertIn(f'actionlint.version={expected}', build)
        self.assertIn(f'expected_version="{expected}"', check)


class TheWorkflowLintJob(unittest.TestCase):
    def test_no_binary_of_anyone_elses_is_downloaded(self) -> None:
        text = (ROOT / '.github' / 'workflows' / 'workflows.yml').read_text()
        self.assertNotRegex(text, r'releases/download|curl |wget |ACTIONLINT_SHA256', 'the linter is built from the pinned commit, not downloaded')
        self.assertNotIn('devantler', text + PIN.read_text() + (ROOT / 'scripts' / 'ci' / 'build-actionlint.sh').read_text(), "nothing is taken from the fork's branch")

    def test_the_build_comes_before_the_check_and_the_check_before_the_lint_it_gives_a_verdict_for(self) -> None:
        pins_at, restore_at, go_at, build_at, check_at, lint_at = (
            step_index('Read the pins'), step_index('Restore the patched'), step_index('actions/setup-go'), step_index('Build actionlint'),
            step_index('Check that the built'), step_index('Check the workflows with actionlint'))
        self.assertLess(pins_at, restore_at)
        self.assertLess(restore_at, go_at)
        self.assertLess(go_at, build_at)
        self.assertLess(build_at, check_at)
        self.assertLess(check_at, lint_at)
        self.assertIn('scripts/ci/check-actionlint-patch.sh', STEPS[check_at]['run'])
        self.assertIn('scripts/test/actionlint-patch.sh', STEPS[check_at]['run'])
        self.assertEqual(STEPS[lint_at]['run'], '"$HOME/actionlint-patched/actionlint"')

    def test_the_toolchain_and_the_build_are_for_a_run_that_did_not_restore_the_binary(self) -> None:
        for name in ('actions/setup-go', 'Build actionlint'):
            step = STEPS[step_index(name)]
            self.assertEqual(step['if'], "steps.restored.outputs.found != 'true'")
        setup = STEPS[step_index('actions/setup-go')]
        self.assertRegex(setup['uses'], r'^actions/setup-go@[0-9a-f]{40}$')
        self.assertIs(setup['with']['cache'], False, 'the toolchain action would save a copy of its own from a pull request ref')
        self.assertEqual(setup['with']['go-version'], '${{ steps.pins.outputs.go-version }}')

    def test_only_main_saves_the_binary_under_a_key_of_the_pins_the_patch_and_the_script(self) -> None:
        restore = STEPS[step_index('Restore the patched')]
        self.assertEqual(restore['uses'], './.github/actions/cache-on-main')
        self.assertEqual(restore['with']['path'], '~/actionlint-patched')
        key = restore['with']['key']
        self.assertIn("hashFiles('.github/actionlint/**', 'scripts/ci/build-actionlint.sh')", key)
        self.assertIn('runner.os', key)
        self.assertIn('runner.arch', key)


if __name__ == '__main__':
    unittest.main()
