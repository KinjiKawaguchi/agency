"""scripts/ci/check-clean-tree.sh (agency#1864): a test run that changes a tracked file or leaves a new one makes the job red."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'check-clean-tree.sh'


def git(repo: Path, *args: str) -> None:
    subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.test', *args], check=True, capture_output=True)


class CleanTreeTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.repo = Path(self.directory.name)
        git(self.repo, 'init', '-q')
        (self.repo / 'testdata').mkdir()
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 1}\n')
        (self.repo / '.gitignore').write_text('target/\n')
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-q', '-m', 'base')

    def tearDown(self):
        self.directory.cleanup()

    def check(self):
        return subprocess.run([str(SCRIPT), str(self.repo)], capture_output=True, text=True)

    def test_a_tree_as_it_was_checked_out_passes(self):
        self.assertEqual(self.check().returncode, 0)

    def test_a_build_product_a_gitignore_names_passes(self):
        (self.repo / 'target').mkdir()
        (self.repo / 'target' / 'x.o').write_text('x')
        self.assertEqual(self.check().returncode, 0)

    def test_a_tracked_file_that_a_test_rewrote_fails_and_is_named(self):
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 2}\n')
        result = self.check()
        self.assertEqual(result.returncode, 1)
        self.assertIn(' M testdata/vectors.json', result.stdout)

    def test_a_tracked_file_that_a_test_deleted_fails(self):
        (self.repo / 'testdata' / 'vectors.json').unlink()
        self.assertEqual(self.check().returncode, 1)

    def test_a_new_file_no_gitignore_names_fails_even_in_a_new_folder(self):
        (self.repo / 'out' / 'deep').mkdir(parents=True)
        (self.repo / 'out' / 'deep' / 'left.txt').write_text('x')
        result = self.check()
        self.assertEqual(result.returncode, 1)
        self.assertIn('out/deep/left.txt', result.stdout)

    def test_a_file_name_cannot_start_a_line_of_its_own(self):
        (self.repo / 'x\n::set-output name=a::b').write_text('x')
        result = self.check()
        self.assertEqual(result.returncode, 1)
        self.assertEqual([line for line in result.stdout.splitlines() if line.startswith('::')], [])


if __name__ == '__main__':
    unittest.main()
