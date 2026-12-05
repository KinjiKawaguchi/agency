"""desktop-prototype.yml: what its longest step skips on the merge train, and the build cache of its own workspace."""

from __future__ import annotations

import posixpath
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'desktop-prototype.yml').read_text())['jobs']['inbox']
SETUP_RUST = yaml.safe_load((ROOT / '.github' / 'actions' / 'setup-rust' / 'action.yml').read_text())


def step(name: str) -> dict:
    return next(candidate for candidate in JOB['steps'] if candidate.get('name') == name)


class TheMutantsStepSkipsTheTrain(unittest.TestCase):
    CONDITION = "${{ success() && !startsWith(github.head_ref, 'train/') }}"

    def test_it_is_skipped_on_a_train_branch_and_still_needs_the_steps_before_it_to_pass(self) -> None:
        self.assertEqual(step('Run deciding-line mutants')['if'], self.CONDITION)

    def test_the_capture_of_the_rendering_is_left_out_of_the_train_and_keeps_its_other_conditions(self) -> None:
        condition = step('Capture Linux rendering')['if']
        self.assertIn("!startsWith(github.head_ref, 'train/')", condition)
        for kept in ("!cancelled()", "runner.os == 'Linux'", "steps.build.outcome == 'success'"):
            self.assertIn(kept, condition)

    def test_only_those_two_steps_are_left_out_of_the_train(self) -> None:
        for candidate in JOB['steps']:
            with self.subTest(candidate.get('name') or candidate.get('uses')):
                if candidate.get('name') not in ('Run deciding-line mutants', 'Capture Linux rendering'):
                    self.assertNotIn("'train/'", str(candidate.get('if', '')))

    def test_the_other_mutants_and_checks_still_run_on_a_train(self) -> None:
        for name in ('Test dependency guard and mutants', 'Break the start test and the packaging checks'):
            with self.subTest(name):
                self.assertNotIn('train/', str(step(name).get('if', '')))


class TheBuildCacheOfTheDesktopWorkspace(unittest.TestCase):
    def setup_step(self) -> dict:
        return next(candidate for candidate in JOB['steps'] if candidate.get('uses') == './.github/actions/setup-rust')

    def test_the_cache_is_on_and_names_the_directory_the_workspace_builds_into(self) -> None:
        options = self.setup_step()['with']
        self.assertNotEqual(options.get('cache'), 'false')
        self.assertEqual(JOB['env']['CARGO_TARGET_DIR'], '${{ github.workspace }}/../desktop-target')

    def test_the_target_the_cache_is_given_is_the_one_cargo_builds_into(self) -> None:
        # Swatinem/rust-cache joins the target it is given to the directory of the workspace (`path.join(root, target)`), not to the checkout.
        workspace_directory, target = (part.strip() for part in self.setup_step()['with']['workspaces'].split('->'))
        checkout = '/work/repo/repo'
        cached = posixpath.normpath(posixpath.join(checkout, workspace_directory, target))
        built = posixpath.normpath(JOB['env']['CARGO_TARGET_DIR'].replace('${{ github.workspace }}', checkout))
        self.assertEqual(cached, built)

    def test_the_cache_is_saved_by_a_run_on_main_only(self) -> None:
        self.assertNotIn('save-cache', self.setup_step()['with'])
        self.assertEqual(SETUP_RUST['inputs']['save-cache']['default'], 'main')

    def test_the_action_hands_the_workspaces_to_the_cache_and_defaults_to_the_root_workspace(self) -> None:
        self.assertEqual(SETUP_RUST['inputs']['workspaces']['default'], '')
        cache = next(candidate for candidate in SETUP_RUST['runs']['steps'] if candidate.get('uses', '').startswith('Swatinem/rust-cache@'))
        self.assertEqual(cache['with']['workspaces'], '${{ inputs.workspaces }}')


if __name__ == '__main__':
    unittest.main()
