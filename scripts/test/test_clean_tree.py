"""scripts/ci/check-clean-tree.sh (agency#1864): a test run that changes a tracked file or leaves a new one makes the job red."""

from __future__ import annotations

import os
import re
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
        (self.repo / 'scripts' / 'ci').mkdir(parents=True)
        (self.repo / 'scripts' / 'ci' / 'check-clean-tree.sh').write_text(SCRIPT.read_text())
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-q', '-m', 'base')
        self.checked_out = subprocess.run(['git', '-C', str(self.repo), 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()

    def tearDown(self):
        self.directory.cleanup()

    def check(self):
        return subprocess.run([str(SCRIPT), str(self.repo)], capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': self.checked_out})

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


    def test_a_test_that_rewrites_the_script_cannot_turn_the_check_off_when_it_runs_from_the_commit(self):
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 2}\n')
        (self.repo / 'scripts' / 'ci' / 'check-clean-tree.sh').write_text('#!/bin/bash\nexit 0\n')
        as_the_jobs_run_it = f'/usr/bin/git show "$GITHUB_SHA:scripts/ci/check-clean-tree.sh" | /bin/bash'
        result = subprocess.run(['/bin/bash', '-c', as_the_jobs_run_it], cwd=self.repo, capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': self.checked_out})
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertEqual(self.check().returncode, 1)
        # the same rewrite, run from the tree: the check a test could turn off
        from_the_tree = subprocess.run(['/bin/bash', str(self.repo / 'scripts' / 'ci' / 'check-clean-tree.sh'), str(self.repo)], capture_output=True, text=True)
        self.assertEqual(from_the_tree.returncode, 0)

    def test_an_excludes_file_the_run_configured_does_not_hide_a_new_file(self):
        (self.repo.parent / 'hide-all').write_text('*\n')
        git(self.repo, 'config', 'core.excludesFile', str(self.repo.parent / 'hide-all'))
        (self.repo / 'left.txt').write_text('x')
        self.assertEqual(self.check().returncode, 1)

    def test_a_mode_change_the_run_hid_with_filemode_false_still_fails(self):
        git(self.repo, 'config', 'core.fileMode', 'false')
        (self.repo / 'testdata' / 'vectors.json').chmod(0o755)
        self.assertEqual(self.check().returncode, 1)

    def test_a_file_the_commit_does_not_have_under_node_modules_is_a_build_product(self):
        (self.repo / 'web' / 'node_modules' / 'pkg').mkdir(parents=True)
        (self.repo / 'web' / 'node_modules' / 'pkg' / '.gitignore').write_text('x\n')
        (self.repo / '.gitignore').write_text('target/\nnode_modules\n')
        git(self.repo, 'add', '.')
        git(self.repo, 'commit', '-q', '-m', 'ignore node_modules')
        self.checked_out = subprocess.run(['git', '-C', str(self.repo), 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()
        self.assertEqual(self.check().returncode, 0)


WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
STEP = '/usr/bin/git show "$GITHUB_SHA:scripts/ci/check-clean-tree.sh" | /bin/bash'


class WorkflowStepsTest(unittest.TestCase):
    def test_each_job_runs_the_check_from_the_commit_with_git_and_bash_by_their_path(self):
        found = {name: (WORKFLOWS / name).read_text().count('check-clean-tree.sh" |') for name in ('rust.yml', 'web.yml', 'e2e.yml', 'ci.yml')}
        self.assertEqual(found, {'rust.yml': 1, 'web.yml': 1, 'e2e.yml': 2, 'ci.yml': 1})
        for name in found:
            text = (WORKFLOWS / name).read_text()
            with self.subTest(name):
                self.assertEqual(len(re.findall(r'run: ' + re.escape(STEP) + r'\n', text)), found[name])

    def test_no_workflow_reads_the_check_from_the_tree(self):
        for path in sorted(WORKFLOWS.glob('*.yml')):
            for line in path.read_text().splitlines():
                if 'check-clean-tree.sh' in line and 'shellcheck' not in line:
                    with self.subTest(f'{path.name}: {line.strip()[:60]}'):
                        self.assertIn(STEP, line)


if __name__ == '__main__':
    unittest.main()
