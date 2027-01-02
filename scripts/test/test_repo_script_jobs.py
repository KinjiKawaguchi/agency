"""repo.yml runs the shell tests of the scripts in three jobs, and each test in exactly one of them (agency#2400)."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
JOBS = yaml.safe_load((ROOT / '.github' / 'workflows' / 'repo.yml').read_text())['jobs']
SCRIPT_JOBS = ('linux-scripts', 'linux-release-scripts', 'linux-packaging-scripts')
# Shell tests that another workflow runs: the workflows' linting, the end-to-end run that has the node built (as root), and the guide's steps on a Mac.
ELSEWHERE = {'scripts/test/zizmor-ignores.sh', 'scripts/test/actionlint-patch.sh', 'scripts/test/systemd-holds-plugins.sh', 'scripts/test/launchd-daemon.sh'}
LOCATIONS = ('scripts/test/*.sh', 'android/release/test/*.sh', 'desktop/release/test/*.sh', 'desktop/release/windows/test/*.sh')


def commands() -> list[str]:
    """Every line of every `run:` of the three jobs that is not a shellcheck, as the workflow runs it."""
    found: list[str] = []
    for name in SCRIPT_JOBS:
        for step in JOBS[name]['steps']:
            found += [line.strip() for line in step.get('run', '').splitlines() if line.strip()]
    return found


def shell_tests() -> set[str]:
    return {str(path.relative_to(ROOT)) for pattern in LOCATIONS for path in ROOT.glob(pattern)}


class TheShellTests(unittest.TestCase):
    def test_every_shell_test_runs_once_in_a_script_job(self) -> None:
        ran = commands()
        for script in sorted(shell_tests() - ELSEWHERE):
            with self.subTest(script):
                self.assertEqual(ran.count(script), 1, f'{script} must be a line of exactly one step of {SCRIPT_JOBS}')

    def test_every_script_job_checks_the_tree_it_leaves(self) -> None:
        for name in SCRIPT_JOBS:
            with self.subTest(name):
                self.assertTrue(any('check-clean-tree.sh' in step.get('run', '') for step in JOBS[name]['steps']))

    def test_no_run_names_a_script_that_does_not_exist(self) -> None:
        for line in commands():
            if re.fullmatch(r'[\w./-]+\.sh', line):
                with self.subTest(line):
                    self.assertTrue((ROOT / line).exists())


if __name__ == '__main__':
    unittest.main()
