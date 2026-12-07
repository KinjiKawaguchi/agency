"""The check that refuses two script files of one folder whose names differ only by case (scripts/ci/check_case_twins.py, agency#1793)."""

from __future__ import annotations

import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import check_case_twins  # noqa: E402


class TheTwins(unittest.TestCase):
    def test_two_names_that_differ_only_by_case_collide_whatever_their_script_extension(self):
        self.assertEqual(check_case_twins.twins(['web/src/a/allocation.ts', 'web/src/a/Allocation.tsx']),
                         [('web/src/a', ['Allocation.tsx', 'allocation.ts'])])

    def test_two_tests_collide_too(self):
        self.assertEqual(check_case_twins.twins(['w/TargetChanges.test.tsx', 'w/targetChanges.test.ts']),
                         [('w', ['TargetChanges.test.tsx', 'targetChanges.test.ts'])])

    def test_every_script_extension_counts(self):
        for extension in check_case_twins.SCRIPT_EXTENSIONS:
            with self.subTest(extension=extension):
                self.assertEqual(len(check_case_twins.twins([f'f/name{extension}', 'f/Name.ts'])), 1)

    def test_names_that_differ_otherwise_do_not(self):
        self.assertEqual(check_case_twins.twins(['f/allocation.ts', 'f/allocations.tsx', 'f/budget.ts', 'f/budget.test.ts']), [])

    def test_the_same_name_with_two_extensions_is_one_name(self):
        self.assertEqual(check_case_twins.twins(['f/budget.ts', 'f/budget.tsx', 'f/budget.js']), [])

    def test_a_file_that_is_not_a_script_is_never_a_twin(self):
        self.assertEqual(check_case_twins.twins(['f/Face.tsx', 'f/face.css', 'f/README.md', 'f/readme.ts']), [])

    def test_files_in_two_folders_do_not_collide(self):
        self.assertEqual(check_case_twins.twins(['a/allocation.ts', 'b/Allocation.tsx', 'A/allocation.ts']), [])

    def test_files_at_the_top_are_one_folder(self):
        self.assertEqual(check_case_twins.twins(['setup.ts', 'Setup.ts']), [('.', ['Setup.ts', 'setup.ts'])])


class TheReport(unittest.TestCase):
    def test_names_each_folder_and_its_files_quoted(self):
        text = check_case_twins.report([('web/src/a', ['Allocation.tsx', 'allocation.ts'])])
        self.assertIn('"web/src/a" has "Allocation.tsx", "allocation.ts"', text)

    def test_a_name_cannot_start_a_line_or_a_workflow_command(self):
        text = check_case_twins.report([('f', ['::error::x\n::warning::y.ts', 'X.ts'])])
        for line in text.splitlines():
            self.assertFalse(line.startswith('::'), line)
        self.assertIn('\\n', text)


def git(repo: Path, *args: str) -> str:
    return subprocess.run(['git', '-C', str(repo), *args], check=True, capture_output=True, text=True).stdout.strip()


class TheCommit(unittest.TestCase):
    """The names come from the commit given, not from the working tree."""

    def commit_with(self, repo: Path, names: list[str]) -> str:
        git(repo, 'init', '-q')
        for name in names:
            (repo / name).parent.mkdir(parents=True, exist_ok=True)
            (repo / name).write_text('x\n')
        git(repo, 'add', '-A')
        git(repo, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'files')
        return git(repo, 'rev-parse', 'HEAD')

    def run_check(self, repo: Path, commit: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.chdir(repo), contextlib.redirect_stdout(out):
            code = check_case_twins.main([commit])
        return code, out.getvalue()

    def test_fails_with_the_pair_of_the_commit(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            commit = self.commit_with(repo, ['src/allocation.ts', 'src/Allocation.tsx'])
            code, text = self.run_check(repo, commit)
            self.assertEqual(code, 1)
            self.assertIn('"src" has "Allocation.tsx", "allocation.ts"', text)

    def test_passes_a_commit_with_none(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            commit = self.commit_with(repo, ['src/allocation.ts', 'src/allocation.test.ts', 'src/Face.tsx', 'src/face.css'])
            # A file added to the working tree after the commit is not read.
            (repo / 'src' / 'Allocation.tsx').write_text('x\n')
            self.assertEqual(self.run_check(repo, commit), (0, 'No two script files of one folder differ only by case.\n'))

    def test_asks_for_exactly_one_commit(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(check_case_twins.main([]), 2)


if __name__ == '__main__':
    unittest.main()
