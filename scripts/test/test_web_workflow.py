"""web.yml: the tests are cut into parts that together hold the suite once, and the build and the weight check run once (agency#2400)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'web.yml').read_text())['jobs']['test']
PARTS = JOB['strategy']['matrix']['part']


def step(name: str) -> dict:
    return next(candidate for candidate in JOB['steps'] if candidate.get('name', '').startswith(name))


class TheTestsInParts(unittest.TestCase):
    def test_the_parts_are_numbered_from_one_and_a_part_that_fails_does_not_stop_the_other(self) -> None:
        self.assertEqual(PARTS, list(range(1, len(PARTS) + 1)))
        self.assertGreater(len(PARTS), 1)
        self.assertIs(JOB['strategy']['fail-fast'], False)

    def test_each_part_runs_its_share_of_as_many_parts_as_there_are_and_the_number_comes_through_the_environment(self) -> None:
        run = step('Run the tests of part')
        self.assertEqual(run['env']['PART'], '${{ matrix.part }}')
        self.assertEqual(run['run'], 'npm test -- --shard="${PART}/%d"' % len(PARTS))
        self.assertNotIn('${{', run['run'], 'an expression in a command is a script injection: pass it with env')

    def test_no_step_runs_the_whole_suite_and_the_build_is_a_step_of_its_own(self) -> None:
        for candidate in JOB['steps']:
            if 'npm test' in candidate.get('run', ''):
                self.assertIn('--shard=', candidate['run'], candidate.get('name'))
        self.assertEqual(step('Build the client')['run'], 'npm run build')

    def test_the_build_and_the_weight_check_run_in_the_first_part_only_and_the_clean_tree_check_in_each(self) -> None:
        for name in ('Build the client', 'Check what the pull request adds'):
            self.assertIn('matrix.part == 1', step(name)['if'], name)
        check = next(candidate for candidate in JOB['steps'] if 'check-clean-tree.sh' in candidate.get('run', ''))
        self.assertNotIn('matrix.part', check['if'])

    def test_the_borders_of_the_folders_and_the_unused_files_are_checked_once(self) -> None:
        for name, command in (('Check the borders between the folders', 'npm run folders'), ('Find the files that the client does not reach', 'npm run unused')):
            self.assertEqual(step(name)['run'], command)
            self.assertEqual(step(name)['working-directory'], 'web')
            self.assertIn('matrix.part == 1', step(name)['if'], name)

    def test_the_flaky_summary_is_shown_by_every_part(self) -> None:
        summary = next(candidate for candidate in JOB['steps'] if candidate.get('uses') == './.github/actions/flaky-summary')
        self.assertNotIn('matrix.part', summary['if'])


if __name__ == '__main__':
    unittest.main()
