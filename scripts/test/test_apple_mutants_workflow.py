"""The Apple mutants workflow: which runs skip it, and the limit it gives the script."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'apple-mutants.yml'
JOB = yaml.safe_load(WORKFLOW.read_text())['jobs']['mutants']


class WhichRunsSkipIt(unittest.TestCase):
    def test_a_merge_trains_draft_skips_it_as_the_rust_and_the_desktop_mutants_do(self) -> None:
        self.assertEqual(JOB['if'], "${{ !startsWith(github.head_ref, 'train/') }}")


class TheLimitItGives(unittest.TestCase):
    def test_the_script_is_given_the_limit_the_job_has_room_for(self) -> None:
        run = next(step['run'] for step in JOB['steps'] if 'apple_mutants.py run' in step.get('run', ''))
        limit = int(re.search(r'--limit (\d+)', run).group(1))
        self.assertEqual(limit, 1500)
        self.assertLess(limit / 60 + 15, JOB['timeout-minutes'], 'the job must outlast the limit by the time the build of Muter and the summary take')


if __name__ == '__main__':
    unittest.main()
