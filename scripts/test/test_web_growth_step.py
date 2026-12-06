"""The web checks judge what a pull request adds to the weight of the client against its base (web/README.md, Weight)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'web.yml').read_text())['jobs']['test']
STEPS = JOB['steps']


def growth_step() -> dict:
    return next(step for step in STEPS if 'growth-against-base.sh' in step.get('run', ''))


class WebGrowthStepTest(unittest.TestCase):
    def test_the_checkout_holds_the_merge_commit_and_its_first_parent(self) -> None:
        checkout = next(step for step in STEPS if step.get('uses', '').startswith('actions/checkout@'))
        self.assertGreaterEqual(checkout['with']['fetch-depth'], 2)

    def test_the_growth_is_judged_in_a_pull_request_and_not_in_a_run_by_hand(self) -> None:
        # A run by hand is of a branch: its first parent is not a base.
        self.assertIn("github.event_name == 'pull_request'", growth_step()['if'])

    def test_the_growth_is_judged_after_the_build_and_before_the_tree_is_checked(self) -> None:
        names = [step.get('name', '') for step in STEPS]
        runs = [step.get('run', '') for step in STEPS]
        build = next(n for n, run in enumerate(runs) if 'npm run build' in run)
        growth = STEPS.index(growth_step())
        clean = next(n for n, name in enumerate(names) if name.startswith('Check that the tests left the tree'))
        self.assertLess(build, growth)
        self.assertLess(growth, clean)

    def test_the_step_runs_the_script_of_the_checkout_and_it_is_there(self) -> None:
        self.assertEqual(growth_step()['run'].strip(), 'bash web/scripts/growth-against-base.sh')
        self.assertTrue((ROOT / 'web' / 'scripts' / 'growth-against-base.sh').is_file())

    def test_the_script_weighs_the_base_with_its_own_budget_and_judges_the_growth(self) -> None:
        script = (ROOT / 'web' / 'scripts' / 'growth-against-base.sh').read_text()
        self.assertIn('--budget "$scratch/base/web/budget"', script)
        self.assertIn('--weight', script)
        self.assertIn('check-growth.ts', script)

    def test_the_script_does_not_judge_a_base_that_has_no_allowance(self) -> None:
        # The pull request that adds the allowance has a base without it.
        script = (ROOT / 'web' / 'scripts' / 'growth-against-base.sh').read_text()
        self.assertIn('growthInitialJsGzip.json', script)


if __name__ == '__main__':
    unittest.main()
