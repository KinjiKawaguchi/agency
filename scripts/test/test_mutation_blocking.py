"""The mutation checks fail on a survivor (agency#1736): the step that runs the tool sets the variable the tool reads.

A survivor is red only when the run is set to block, and the tools report it in the summary either way, so a step that loses the variable
goes green with survivors in its own summary. Each mutation step must set it, in the job that runs the tool.
"""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# (workflow, job, the variable the tool of its steps reads)
STEPS = [
    ('mutation-rust.yml', 'mutation-rust', 'MUTANTS_BLOCKING'),
    ('mutation-rust.yml', 'client-protocol', 'MUTANTS_BLOCKING'),
    ('mutation-web.yml', 'mutation-web', 'MUTATION_BLOCKING'),
]


def runs_of(workflow: str, job: str) -> list[dict]:
    """The steps of `job` that run a mutation tool: the ones that have the base branch in their environment."""
    steps = yaml.safe_load((WORKFLOWS / workflow).read_text())['jobs'][job]['steps']
    return [step for step in steps if 'BASE_REF' in step.get('env', {}) or 'MUTATION_BASE' in step.get('env', {})]


class MutationChecksBlockTest(unittest.TestCase):
    def test_every_step_that_runs_a_mutation_tool_sets_it_to_block(self) -> None:
        for workflow, job, variable in STEPS:
            judging = [step for step in runs_of(workflow, job) if 'mutants-in-diff' in step.get('run', '') or 'mutate-diff' in step.get('run', '')]
            self.assertEqual(len(judging), 1, f'{workflow} {job}: the step that runs the tool is found')
            self.assertEqual(str(judging[0]['env'].get(variable)), '1', f'{workflow} {job} does not set {variable}: a survivor goes green')


if __name__ == '__main__':
    unittest.main()
