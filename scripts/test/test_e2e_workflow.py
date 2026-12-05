"""e2e.yml: the browser job is cut into parts that together hold the whole suite once (agency#2400)."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'e2e.yml').read_text())['jobs']['browser']
SHARDS = JOB['strategy']['matrix']['shard']


def step(name: str) -> dict:
    return next(candidate for candidate in JOB['steps'] if candidate.get('name') == name)


class TheSuiteInParts(unittest.TestCase):
    def test_the_parts_are_numbered_from_one_and_a_part_that_fails_does_not_stop_the_others(self) -> None:
        self.assertEqual(SHARDS, list(range(1, len(SHARDS) + 1)))
        self.assertGreater(len(SHARDS), 1)
        self.assertIs(JOB['strategy']['fail-fast'], False)

    def test_each_part_runs_its_number_of_as_many_parts_as_there_are(self) -> None:
        run = step('Run the end-to-end tests')
        self.assertEqual(run['env']['SHARD'], '${{ matrix.shard }}/%d' % len(SHARDS))
        self.assertEqual(run['run'], 'npm run e2e -- --shard="$SHARD"')
        self.assertNotIn('${{', run['run'], 'an expression in a command is a script injection: pass it with env')

    def test_the_browser_tests_of_the_other_engines_run_once_in_the_first_part(self) -> None:
        for name in ('Install Firefox and WebKit', 'Type-check the browser tests', 'Run the browser tests'):
            with self.subTest(name):
                self.assertIn('matrix.shard == 1', step(name)['if'])

    def test_the_parts_keep_their_artifacts_apart(self) -> None:
        names = [candidate['with']['name'] for candidate in JOB['steps'] if str(candidate.get('uses', '')).startswith('actions/upload-artifact@')]
        self.assertEqual(len(names), 2)
        for name in names:
            with self.subTest(name):
                self.assertRegex(name, r'-\$\{\{ matrix\.shard \}\}$')

    def test_the_readme_names_the_artifacts_of_the_parts(self) -> None:
        text = (ROOT / 'web' / 'README.md').read_text()
        self.assertIn('`web-screenshots-1` to `web-screenshots-%d`' % len(SHARDS), text)
        self.assertIsNone(re.search(r'`web-screenshots` artifact', text))


if __name__ == '__main__':
    unittest.main()
