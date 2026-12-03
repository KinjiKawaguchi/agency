"""scripts/ci/check-clean-tree.sh (agency#1864): what the checkout's own git settings can do from inside a test run must still make the job red."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'check-clean-tree.sh'


def git(repo: Path, *args: str) -> str:
    return subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.test', *args], check=True, capture_output=True, text=True).stdout.strip()


class WhatTheCheckoutsSettingsCanDo(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.repo = Path(self.directory.name)
        git(self.repo, 'init', '-q')
        (self.repo / 'testdata').mkdir()
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 1}\n')
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-q', '-m', 'base')
        self.checked_out = git(self.repo, 'rev-parse', 'HEAD')

    def tearDown(self):
        self.directory.cleanup()

    def check(self):
        return subprocess.run([str(SCRIPT), str(self.repo)], capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': self.checked_out})

    def rewrite(self):
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 2}\n')

    def test_a_rewrite_whose_commit_the_run_replaced_fails(self):
        self.rewrite()
        git(self.repo, 'add', '-A')
        tree = git(self.repo, 'write-tree')
        fake = git(self.repo, 'commit-tree', tree, '-m', 'x')
        git(self.repo, 'reset', '-q', '--soft', self.checked_out)
        git(self.repo, 'reset', '-q')
        git(self.repo, 'replace', self.checked_out, fake)
        self.assertEqual(self.check().returncode, 1)

    def test_a_rewrite_that_a_clean_filter_of_the_checkout_undoes_fails(self):
        (self.repo / '.git' / 'info').mkdir(exist_ok=True)
        (self.repo / '.git' / 'info' / 'attributes').write_text('testdata/* filter=same\n')
        git(self.repo, 'config', 'filter.same.clean', 'git show HEAD:testdata/vectors.json')
        self.rewrite()
        self.assertEqual(self.check().returncode, 1)

    def test_a_rewrite_a_fsmonitor_of_the_checkout_says_nothing_of_fails(self):
        hook = self.repo / '.git' / 'quiet-monitor'
        hook.write_text('#!/bin/sh\nprintf "/\\0"\n')
        hook.chmod(0o755)
        git(self.repo, 'config', 'core.fsmonitor', str(hook))
        self.rewrite()
        self.assertEqual(self.check().returncode, 1)


    def test_a_rewrite_the_checkout_points_away_from_with_core_worktree_fails(self):
        pristine = tempfile.TemporaryDirectory()
        self.addCleanup(pristine.cleanup)
        (Path(pristine.name) / 'testdata').mkdir()
        (Path(pristine.name) / 'testdata' / 'vectors.json').write_text('{"a": 1}\n')
        git(self.repo, 'config', 'core.worktree', pristine.name)
        self.rewrite()
        self.assertEqual(self.check().returncode, 1)

if __name__ == '__main__':
    unittest.main()
