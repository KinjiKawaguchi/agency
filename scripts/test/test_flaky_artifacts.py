"""The weekly list of flaky tests asks GitHub for the artifacts the test jobs keep, by name (scripts/ci/flaky-weekly.sh, ARTIFACTS): a job that keeps
its report under a name the list does not ask for has its flakes missed without a word. The names are made by the flaky-summary action from its
`name` and `part` inputs, so they are worked out here from every step that uses it, with the values of the job's matrix for a part.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
ACTION = ROOT / '.github' / 'actions' / 'flaky-summary' / 'action.yml'
WEEKLY = ROOT / 'scripts' / 'ci' / 'flaky-weekly.sh'
USES = './.github/actions/flaky-summary'


def uploaded() -> set[str]:
    """The name of each artifact a workflow's flaky-summary step can keep."""
    names: set[str] = set()
    for path in sorted(WORKFLOWS.glob('*.yml')):
        for job in (yaml.safe_load(path.read_text()).get('jobs') or {}).values():
            matrix = (job.get('strategy') or {}).get('matrix') or {}
            for step in job.get('steps') or []:
                if step.get('uses') != USES:
                    continue
                inputs = step.get('with') or {}
                part = str(inputs.get('part', ''))
                found = re.fullmatch(r'\$\{\{ matrix\.(\w+) \}\}', part)
                if part and not found:
                    raise AssertionError(f'{path.name}: the part of a flaky-summary step is not a value of the matrix: {part}')
                parts = matrix[found.group(1)] if found else ['']
                names.update(f"flaky-{inputs['name']}" + (f'-{one}' if one != '' else '') for one in parts)
    return names


def asked() -> set[str]:
    line = re.search(r'^ARTIFACTS="([^"]*)"$', WEEKLY.read_text(), re.MULTILINE)
    assert line, 'flaky-weekly.sh has no ARTIFACTS line'
    return set(line.group(1).split())


class FlakyArtifacts(unittest.TestCase):
    def test_the_weekly_list_asks_for_every_report_a_test_job_keeps_and_no_other(self) -> None:
        self.assertEqual(asked(), uploaded())

    def test_the_four_test_workflows_keep_their_reports(self) -> None:
        self.assertTrue({'flaky-rust-1', 'flaky-web-2', 'flaky-e2e-4', 'flaky-macos'} <= uploaded())

    def test_the_action_names_an_artifact_as_the_list_reads_it(self) -> None:
        text = ACTION.read_text()
        self.assertIn("format('flaky-{0}', inputs.name)", text)
        self.assertIn("format('flaky-{0}-{1}', inputs.name, inputs.part)", text)
        self.assertIn('retention-days: 14', text)


if __name__ == '__main__':
    unittest.main()
