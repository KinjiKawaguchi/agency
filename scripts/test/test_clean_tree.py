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
        as_the_jobs_run_it = '/usr/bin/git --no-replace-objects show "$GITHUB_SHA:scripts/ci/check-clean-tree.sh" | /bin/bash'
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

    def test_an_attributes_file_the_run_configured_does_not_undo_a_rewrite(self):
        (self.repo.parent / 'attrs').write_text('testdata/* filter=same\n')
        git(self.repo, 'config', 'core.attributesFile', str(self.repo.parent / 'attrs'))
        git(self.repo, 'config', 'filter.same.clean', 'git show HEAD:testdata/vectors.json')
        (self.repo / 'testdata' / 'vectors.json').write_text('{"a": 2}\n')
        self.assertEqual(self.check().returncode, 1)

    def test_a_line_ending_rewrite_the_run_hid_with_autocrlf_still_fails(self):
        git(self.repo, 'config', 'core.autocrlf', 'true')
        (self.repo / 'testdata' / 'vectors.json').write_bytes(b'{"a": 1}\r\n')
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
COMMAND = '/usr/bin/git --no-replace-objects show "$GITHUB_SHA:scripts/ci/check-clean-tree.sh" | /bin/bash'
# The step as the workflows write it: without pipefail a git show that fails hands bash an empty input, and the check passes.
STEP = 'run: |\n          set -o pipefail\n          ' + COMMAND + '\n'


class WorkflowStepsTest(unittest.TestCase):
    def test_each_script_tests_job_writes_no_bytecode_into_the_tree(self):
        for name in ('linux-scripts', 'linux-release-scripts', 'linux-packaging-scripts'):
            job = (WORKFLOWS / 'repo.yml').read_text().split(f'\n  {name}:\n')[1].split('\n\n  # ')[0]
            with self.subTest(name):
                self.assertIn("PYTHONDONTWRITEBYTECODE: '1'", job)

    def test_each_job_runs_the_check_from_the_commit_with_git_and_bash_by_their_path(self):
        found = {name: (WORKFLOWS / name).read_text().count('check-clean-tree.sh" |') for name in ('rust.yml', 'web.yml', 'e2e.yml', 'repo.yml')}
        self.assertEqual(found, {'rust.yml': 1, 'web.yml': 1, 'e2e.yml': 3, 'repo.yml': 3})
        for name in found:
            with self.subTest(name):
                self.assertEqual((WORKFLOWS / name).read_text().count(STEP), found[name])

    def test_no_workflow_reads_the_check_from_the_tree(self):
        for path in sorted(WORKFLOWS.glob('*.yml')):
            for line in path.read_text().splitlines():
                if 'check-clean-tree.sh' in line and 'shellcheck' not in line and 'unittest' not in line:
                    with self.subTest(f'{path.name}: {line.strip()[:60]}'):
                        self.assertIn(COMMAND, line)

    def test_a_commit_that_cannot_be_read_fails_the_step_and_does_not_pass_it(self):
        repo = tempfile.TemporaryDirectory()
        self.addCleanup(repo.cleanup)
        git(Path(repo.name), 'init', '-q')
        step = 'set -o pipefail\n' + COMMAND
        for name, sha in (('a commit that does not exist', '0' * 40), ('a path the commit does not have', None)):
            with self.subTest(name):
                git(Path(repo.name), 'commit', '-q', '--allow-empty', '-m', 'empty')
                head = subprocess.run(['git', '-C', repo.name, 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()
                result = subprocess.run(['/bin/bash', '-e', '-c', step], cwd=repo.name, capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': sha or head})
                self.assertNotEqual(result.returncode, 0)
        # The step without pipefail is the fail-open the workflows must not have.
        without = subprocess.run(['/bin/bash', '-e', '-c', COMMAND], cwd=repo.name, capture_output=True, text=True, env={**os.environ, 'GITHUB_SHA': '0' * 40})
        self.assertEqual(without.returncode, 0)


if __name__ == '__main__':
    unittest.main()
