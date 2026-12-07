"""The step of .github/actions/apt-setup that puts a fast Ubuntu mirror first in the runner's own list, run against a list of the same form."""
from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
ACTION = ROOT / '.github' / 'actions' / 'apt-setup' / 'action.yml'
RUNNER_LIST = 'http://azure.archive.ubuntu.com/ubuntu/\tpriority:1\nhttps://archive.ubuntu.com/ubuntu/\tpriority:2\nhttps://security.ubuntu.com/ubuntu/\tpriority:3\n'


def step() -> dict:
    return next(candidate for candidate in yaml.safe_load(ACTION.read_text())['runs']['steps'] if candidate.get('name') == 'Put a fast Ubuntu mirror first')


def run(content: str | None) -> tuple[int, str, str | None]:
    """The exit status, the output and the list after the step runs, with a `sudo` that runs its command (a shell function) and the list in a folder of its own."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        mirrors = root / 'apt-mirrors.txt'
        if content is not None:
            mirrors.write_text(content)
        done = subprocess.run(['bash', '-e', '-c', 'sudo() { "$@"; }\n' + step()['run']], capture_output=True, text=True,
                              env={'PATH': os.environ['PATH'], 'MIRRORS': str(mirrors)})
        return done.returncode, done.stdout, mirrors.read_text() if mirrors.exists() else None


class FastMirror(unittest.TestCase):
    def test_the_country_mirror_goes_first_with_the_highest_priority_and_the_runners_stay_behind_it_in_order(self) -> None:
        status, _, after = run(RUNNER_LIST)
        self.assertEqual(status, 0)
        self.assertEqual(after, 'http://us.archive.ubuntu.com/ubuntu/\tpriority:0\n' + RUNNER_LIST)

    def test_the_list_is_printed_so_that_a_run_says_which_mirror_it_used(self) -> None:
        self.assertIn('us.archive.ubuntu.com', run(RUNNER_LIST)[1])

    def test_an_image_without_the_list_is_left_as_it_is_and_the_step_does_not_fail(self) -> None:
        status, output, after = run(None)
        self.assertEqual((status, after), (0, None))
        self.assertIn('apt keeps its own mirror', output)

    def test_the_step_comes_after_the_retries_the_action_writes_and_the_install_of_the_browsers_takes_the_action_first(self) -> None:
        names = [candidate.get('name') or 'retries' for candidate in yaml.safe_load(ACTION.read_text())['runs']['steps']]
        self.assertLess(names.index('retries'), names.index('Put a fast Ubuntu mirror first'))
        playwright = [candidate.get('name') or candidate.get('uses') for candidate in yaml.safe_load((ROOT / '.github' / 'actions' / 'playwright' / 'action.yml').read_text())['runs']['steps']]
        self.assertLess(playwright.index('./.github/actions/apt-setup'), playwright.index('Install the browsers'))

    def test_the_mirror_is_one_that_serves_the_same_archive_over_http_like_the_runners_own(self) -> None:
        self.assertIn("http://us.archive.ubuntu.com/ubuntu/\\tpriority:0", step()['run'])


if __name__ == '__main__':
    unittest.main()
