"""scripts/ci/check-clean-tree.sh (agency#1864): what a test run can do to the checkout from inside it must still make the job red."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'check-clean-tree.sh'


def git(repo: Path, *args: str) -> None:
    subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.test', *args], check=True, capture_output=True)


class WhatATestCanDoToTheCheckout(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.repo = Path(self.directory.name)
        git(self.repo, 'init', '-q')
        (self.repo / 'testdata').mkdir()
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 1}\n')
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-q', '-m', 'base')
        # The job gives the commit it checked out, as it does with GITHUB_SHA.
        self.checked_out = subprocess.run(['git', '-C', str(self.repo), 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()

    def tearDown(self):
        self.directory.cleanup()

    def check(self):
        return subprocess.run([str(SCRIPT), str(self.repo)], capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': self.checked_out})

    def rewrite(self):
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 2}\n')

    def test_a_file_left_beside_a_gitignore_the_run_made_fails(self):
        (self.repo / 'out').mkdir()
        (self.repo / 'out' / '.gitignore').write_text('*\n')
        (self.repo / 'out' / 'left.txt').write_text('x')
        self.assertEqual(self.check().returncode, 1)

    def test_a_file_left_that_the_run_excluded_in_git_info_exclude_fails(self):
        (self.repo / '.git' / 'info').mkdir(exist_ok=True)
        (self.repo / '.git' / 'info' / 'exclude').write_text('*\n')
        (self.repo / 'left.txt').write_text('x')
        self.assertEqual(self.check().returncode, 1)

    def test_a_rewritten_file_the_run_marked_skip_worktree_fails(self):
        git(self.repo, 'update-index', '--skip-worktree', 'testdata/vectors.json')
        self.rewrite()
        self.assertEqual(self.check().returncode, 1)

    def test_a_rewritten_file_the_run_marked_assume_unchanged_fails(self):
        git(self.repo, 'update-index', '--assume-unchanged', 'testdata/vectors.json')
        self.rewrite()
        self.assertEqual(self.check().returncode, 1)

    def test_a_rewrite_the_run_committed_fails(self):
        self.rewrite()
        git(self.repo, 'commit', '-q', '-am', 'x')
        self.assertEqual(self.check().returncode, 1)


    def test_a_git_the_run_put_first_on_the_path_does_not_answer_for_the_check(self):
        # A step can add to the PATH of the steps after it ($GITHUB_PATH); a fake git there says the tree is clean.
        bin_directory = tempfile.TemporaryDirectory()
        self.addCleanup(bin_directory.cleanup)
        fake = Path(bin_directory.name)
        (fake / 'git').write_text('#!/bin/sh\nexit 0\n')
        (fake / 'git').chmod(0o755)
        self.rewrite()
        result = subprocess.run([str(SCRIPT), str(self.repo)], capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': self.checked_out, 'PATH': f"{fake}:{os.environ['PATH']}"})
        self.assertEqual(result.returncode, 1)

if __name__ == '__main__':
    unittest.main()
