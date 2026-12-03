"""mutation-rust.yml sizes its shards from the mutants the change has (agency#1900)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'mutation-rust.yml'
ADVISORY = ROOT / '.github' / 'advisory-checks'


def covers(listed: str, check: str) -> bool:
    """What the merge daemon's matcher takes for a listed name: the check itself, its legs `name (`, and the jobs of a called workflow `name / `."""
    return check == listed or check.startswith(listed + ' (') or check.startswith(listed + ' / ')


class MutationRustWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.jobs = yaml.safe_load(WORKFLOW.read_text())['jobs']

    def test_the_shards_are_the_ones_the_plan_sets(self) -> None:
        job = self.jobs['mutation-rust']
        self.assertEqual(job['needs'], 'plan')
        self.assertEqual(job['strategy']['matrix']['shard'], '${{ fromJSON(needs.plan.outputs.shards) }}')
        self.assertFalse(job['strategy']['fail-fast'])

    def test_the_plan_publishes_the_shards_its_script_prints(self) -> None:
        plan = self.jobs['plan']
        self.assertEqual(plan['outputs'], {'shards': '${{ steps.shards.outputs.shards }}'})
        step = next(step for step in plan['steps'] if step.get('id') == 'shards')
        self.assertIn('scripts/ci/mutants-shards.sh "origin/${BASE_REF}"', step['run'])
        self.assertIn('tee -a "$GITHUB_OUTPUT"', step['run'])
        self.assertEqual(step['env']['BASE_REF'], '${{ github.base_ref }}')

    def test_the_share_and_the_most_shards_are_set_in_one_place(self) -> None:
        env = next(step for step in self.jobs['plan']['steps'] if step.get('id') == 'shards')['env']
        self.assertEqual((env['MUTANTS_PER_SHARD'], env['MUTANTS_MAX_SHARDS']), (2, 12))
        shard_env = next(step for step in self.jobs['mutation-rust']['steps'] if 'mutants-in-diff.sh' in step.get('run', ''))['env']
        self.assertEqual(shard_env['MUTANTS_SHARD'], '${{ matrix.shard }}')
        self.assertEqual(shard_env['MUTANTS_MINUTES'], 20)

    def test_the_plan_and_the_shards_are_set_up_alike_and_both_leave_out_the_trains(self) -> None:
        for name in ('plan', 'mutation-rust'):
            with self.subTest(job=name):
                self.assertEqual(self.jobs[name]['if'], "${{ !startsWith(github.head_ref, 'train/') }}")
        plan_steps = [step.get('uses', '').split('@')[0] for step in self.jobs['plan']['steps']]
        shard_steps = [step.get('uses', '').split('@')[0] for step in self.jobs['mutation-rust']['steps']]
        self.assertEqual([step for step in shard_steps if step], [step for step in plan_steps if step], 'the plan counts mutants as the shards will take them')

    def test_the_plans_check_is_advisory_by_the_name_the_file_lists(self) -> None:
        listed = [line.strip() for line in ADVISORY.read_text().splitlines() if line.strip() and not line.strip().startswith('#')]
        for check in (self.jobs['plan']['name'], 'mutation-rust (0/3)'):
            with self.subTest(check=check):
                self.assertTrue(any(covers(name, check) for name in listed), f'{check} is judged by the merge daemon')


if __name__ == '__main__':
    unittest.main()
