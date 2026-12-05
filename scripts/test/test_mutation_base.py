"""scripts/ci/mutation-base.sh: the commit a nightly or hand-started mutation run reads its change against."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'mutation-base.sh'
HOUR = 3600


def git(cwd: Path, *args: str, when: int | None = None) -> str:
    env = {**os.environ, 'GIT_AUTHOR_NAME': 'a', 'GIT_AUTHOR_EMAIL': 'a@example.com', 'GIT_COMMITTER_NAME': 'a', 'GIT_COMMITTER_EMAIL': 'a@example.com'}
    if when is not None:
        env['GIT_COMMITTER_DATE'] = env['GIT_AUTHOR_DATE'] = f'{when} +0000'
    return subprocess.run(['git', *args], cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()


def run(cwd: Path, *args: str, **env: str) -> subprocess.CompletedProcess:
    return subprocess.run([str(SCRIPT), *args], cwd=cwd, env={**os.environ, **env}, capture_output=True, text=True)


class MutationBase(unittest.TestCase):
    def setUp(self) -> None:
        self._dir = tempfile.TemporaryDirectory()
        self.addCleanup(self._dir.cleanup)
        self.repo = Path(self._dir.name)
        git(self.repo, 'init', '-q', '-b', 'main')
        self.now = int(subprocess.run(['date', '+%s'], capture_output=True, text=True, check=True).stdout)
        self.hashes = {}
        for name, hours_ago in (('old', 60), ('before', 25), ('inside', 5)):
            (self.repo / 'f').write_text(name)
            git(self.repo, 'add', 'f')
            git(self.repo, 'commit', '-q', '-m', name, when=self.now - hours_ago * HOUR)
            self.hashes[name] = git(self.repo, 'rev-parse', 'HEAD')

    def test_the_default_is_the_last_commit_made_before_the_window(self) -> None:
        result = run(self.repo, MUTATION_MAIN='main')
        self.assertEqual((result.returncode, result.stdout.strip()), (0, self.hashes['before']))

    def test_the_window_is_set_in_hours(self) -> None:
        result = run(self.repo, MUTATION_MAIN='main', MUTATION_WINDOW_HOURS='48')
        self.assertEqual(result.stdout.strip(), self.hashes['old'])

    def test_a_main_with_nothing_older_than_the_window_fails(self) -> None:
        result = run(self.repo, MUTATION_MAIN='main', MUTATION_WINDOW_HOURS='100')
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, '')

    def test_a_requested_base_is_read_as_a_commit_and_printed_in_full(self) -> None:
        git(self.repo, 'tag', 'v1', self.hashes['inside'])
        for requested in (self.hashes['inside'][:10], 'v1', 'main~1'):
            with self.subTest(requested):
                result = run(self.repo, requested, MUTATION_MAIN='main')
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(len(result.stdout.strip()), 40)
        self.assertEqual(run(self.repo, 'main~1').stdout.strip(), self.hashes['before'])

    def test_a_requested_base_that_is_no_commit_fails_and_is_not_replaced_by_the_default(self) -> None:
        for requested in ('nothing-of-that-name', '--help'):
            with self.subTest(requested):
                result = run(self.repo, requested, MUTATION_MAIN='main')
                self.assertEqual((result.returncode, result.stdout), (2, ''))

    def test_hours_that_are_not_a_number_fail(self) -> None:
        for hours in ('x', '1; touch pwned', '-5'):
            with self.subTest(hours):
                self.assertEqual(run(self.repo, MUTATION_MAIN='main', MUTATION_WINDOW_HOURS=hours).returncode, 2)
        self.assertFalse((self.repo / 'pwned').exists())


if __name__ == '__main__':
    unittest.main()
