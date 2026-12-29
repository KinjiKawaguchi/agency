"""The format check looks at every Rust file, also one that no `mod` declaration reaches (scripts/check-format.sh, agency#5656)."""

from __future__ import annotations

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'check-format.sh'

FORMATTED = 'fn one() {}\n'
UNFORMATTED = 'fn   one( ) {}\n'
ENV = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1')

SPEC = importlib.util.spec_from_file_location('pick_checks_for_format', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)


class TheFormatCheck(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / 'scripts').mkdir()
        shutil.copy(SCRIPT, self.root / 'scripts')
        self.write('Cargo.toml', '[workspace.package]\nedition = "2021"\n')
        self.write('crates/node/src/lib.rs', FORMATTED)
        subprocess.run(['git', 'init', '-q'], cwd=self.root, env=ENV, check=True)
        self.add()

    def write(self, name: str, text: str) -> None:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def add(self) -> None:
        subprocess.run(['git', 'add', '.'], cwd=self.root, env=ENV, check=True)

    def check(self, *arguments: str) -> subprocess.CompletedProcess[str]:
        command = ['bash', str(self.root / 'scripts' / 'check-format.sh'), *arguments]
        return subprocess.run(command, env=ENV, capture_output=True, text=True)

    def test_formatted_files_pass(self):
        self.assertEqual(self.check().returncode, 0)

    def test_a_file_that_nothing_declares_fails_the_check_and_is_named(self):
        self.write('crates/node/tests/taken_in_by_a_macro.rs', UNFORMATTED)
        self.add()
        done = self.check()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn('taken_in_by_a_macro.rs', done.stdout + done.stderr)

    def test_a_file_not_yet_added_is_looked_at(self):
        self.write('tools/new.rs', UNFORMATTED)
        self.assertNotEqual(self.check().returncode, 0)

    def test_fix_formats_the_files_and_the_check_then_passes(self):
        self.write('crates/node/tests/later.rs', UNFORMATTED)
        self.assertEqual(self.check('--fix').returncode, 0)
        self.assertEqual((self.root / 'crates/node/tests/later.rs').read_text(), FORMATTED)
        self.assertEqual(self.check().returncode, 0)

    def test_the_workspaces_with_checks_of_their_own_are_left_alone(self):
        self.write('desktop/crates/app/src/lib.rs', UNFORMATTED)
        self.write('crates/agency-client-protocol/src/lib.rs', UNFORMATTED)
        self.add()
        self.assertEqual(self.check().returncode, 0)

    def test_a_file_deleted_and_not_staged_is_no_failure(self):
        self.write('crates/node/tests/gone.rs', FORMATTED)
        self.add()
        (self.root / 'crates/node/tests/gone.rs').unlink()
        self.assertEqual(self.check().returncode, 0)

    def test_a_list_git_cannot_give_fails_the_check(self):
        shutil.rmtree(self.root / '.git')
        for arguments in ((), ('--fix',)):
            with self.subTest(arguments):
                done = self.check(*arguments)
                self.assertEqual(done.returncode, 1)
                self.assertIn('git lists no Rust file', done.stderr)

    def test_a_checkout_with_no_rust_file_fails_the_check(self):
        (self.root / 'crates/node/src/lib.rs').unlink()
        self.assertEqual(self.check().returncode, 1)

    def test_the_list_names_the_files_the_check_reads(self):
        self.write('desktop/crates/app/src/lib.rs', FORMATTED)
        self.write('tools/new.rs', UNFORMATTED)
        done = self.check('--list')
        self.assertEqual((done.returncode, sorted(done.stdout.split())), (0, ['crates/node/src/lib.rs', 'tools/new.rs']))

    def test_an_unknown_argument_is_refused(self):
        self.assertEqual(self.check('--fixx').returncode, 2)


class TheFilesOfThisRepository(unittest.TestCase):
    def test_a_change_to_any_file_the_check_reads_starts_the_check(self):
        listed = subprocess.run(['bash', str(SCRIPT), '--list'], env=ENV, capture_output=True, text=True, check=True).stdout.splitlines()
        self.assertGreater(len(listed), 100)
        self.assertEqual([path for path in listed if 'rust' not in PICK.areas_of(path)[0]], [])


if __name__ == '__main__':
    unittest.main()
