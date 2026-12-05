"""The mutation-web job outlasts the first run of the web tests and the mutants after it (web/stryker.config.json, .github/workflows/mutation-web.yml)."""

from __future__ import annotations

import json
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
# After the first run of all the tests, at least this long is left for the mutants.
MINUTES_FOR_MUTANTS = 30


class TheJobOutlastsTheFirstRun(unittest.TestCase):
    def test_the_job_leaves_time_for_the_mutants_after_the_longest_first_run(self):
        stryker = json.loads((ROOT / 'web' / 'stryker.config.json').read_text())
        job = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-web.yml').read_text())['jobs']['mutation-web']
        self.assertGreaterEqual(job['timeout-minutes'], stryker['dryRunTimeoutMinutes'] + MINUTES_FOR_MUTANTS)


if __name__ == '__main__':
    unittest.main()
