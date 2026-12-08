"""pr.yml runs the check of the reads across areas for every pull request, and pr-result judges it (agency#3685)."""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
PR = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr.yml').read_text())
JOB = PR['jobs']['cross-area-reads']
sys.path.insert(0, str(ROOT / 'scripts' / 'test'))

import test_pick_checks  # noqa: E402


class TheJob(unittest.TestCase):
    def test_it_runs_the_check_of_the_reads_across_areas_and_that_check_exists(self) -> None:
        run = JOB['steps'][-1]['run']
        found = re.fullmatch(r'python3 -I -B -m unittest discover -s scripts/test -p (\S+) -k (\w+)', run.strip())
        self.assertIsNotNone(found, run)
        self.assertEqual(found.group(1), Path(test_pick_checks.__file__).name)
        self.assertTrue(hasattr(test_pick_checks, found.group(2)), f'{found.group(2)} is a class of {found.group(1)}')
        self.assertTrue(issubclass(getattr(test_pick_checks, found.group(2)), unittest.TestCase))

    def test_it_runs_for_every_change_and_is_left_out_only_where_the_pick_is(self) -> None:
        self.assertNotIn('needs', JOB, 'it waits for no pick: no area selects it')
        self.assertEqual(JOB['if'], PR['jobs']['changes']['if'], 'an edit of the title or body runs it no more than it runs the pick')

    def test_pr_result_judges_it(self) -> None:
        self.assertIn('cross-area-reads', PR['jobs']['pr-result']['needs'])

    def test_it_checks_out_with_no_credentials_and_runs_where_the_pick_runs(self) -> None:
        checkout = JOB['steps'][0]
        self.assertTrue(checkout['uses'].startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'persist-credentials': False})
        self.assertEqual(JOB['runs-on'], PR['jobs']['changes']['runs-on'])
        self.assertLessEqual(JOB['timeout-minutes'], 5)


if __name__ == '__main__':
    unittest.main()
