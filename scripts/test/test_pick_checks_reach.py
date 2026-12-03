"""What a check reads that the change's areas must reach: files no rule may leave without the check that reads them (agency#1823)."""

import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'pick-checks.py'
SPEC = importlib.util.spec_from_file_location('pick_checks_reach', SCRIPT)
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)


def selected(path: str) -> set[str]:
    return {area for area, is_on in PICK.pick([path])[0].items() if is_on}


class WhatChecksRead(unittest.TestCase):
    def test_a_file_the_conflict_marker_check_reads_selects_that_check(self):
        # scripts/check-conflict-markers.sh greps every tracked file (`git grep -- .`), and runs with the repository's checks.
        for path in ('CHANGELOG.md', 'SECURITY.md', 'LICENSE-MIT', '.gitignore', 'web/.gitignore', 'apple/CHANGELOG.md'):
            with self.subTest(path=path):
                self.assertIn('repo', selected(path), f'{path} selects {sorted(selected(path))}')

    def test_a_gitattributes_file_anywhere_selects_every_area_as_the_root_one_does(self):
        # `* -diff` or `* binary` in a folder's .gitattributes makes `git grep -I` (the conflict-marker check) skip every file below it,
        # and `eol`, `text` and `filter` change the files every check of that folder reads.
        for path in ('web/.gitattributes', 'crates/agency-core/.gitattributes', 'docs/.gitattributes'):
            with self.subTest(path=path):
                self.assertEqual(selected(path), set(PICK.AREAS))

    def test_an_attribute_below_a_folder_hides_a_conflict_marker_from_the_check(self):
        with tempfile.TemporaryDirectory() as repo:
            run = lambda *args: subprocess.run(['git', '-C', repo, *args], check=False, capture_output=True, text=True)
            run('init', '-q')
            Path(repo, 'web').mkdir()
            Path(repo, 'web', 'x.css').write_text('a\n<<<<<<< HEAD\nb\n')
            Path(repo, 'web', '.gitattributes').write_text('* -diff\n')
            run('add', '.')
            found = run('grep', '-nIE', '^(<<<<<<<|>>>>>>>)( |$)', '--', '.')
            self.assertNotEqual(found.returncode, 0, 'the attribute hides the marker: so a change to it must run what it hides from')
            self.assertIn('repo', selected('web/.gitattributes'))

    def test_the_root_cargo_settings_select_the_clients_whose_cargo_reads_them(self):
        # Cargo reads .cargo/config.toml in every folder from where it runs up to the root: the desktop workspace (desktop/, with its own
        # .cargo/config.toml) merges the root one, and android/tools/native_protocol.py runs cargo from the repository's root.
        self.assertTrue({'desktop', 'android'} <= selected('.cargo/config.toml'), sorted(selected('.cargo/config.toml')))

    def test_the_scripts_only_the_workflow_lint_job_runs_select_it(self):
        # workflows.yml's workflow-lint job runs these two (and no other job runs the test).
        for path in ('scripts/ci/check-zizmor-ignores.sh', 'scripts/test/zizmor-ignores.sh'):
            with self.subTest(path=path):
                self.assertIn('workflows', selected(path), f'{path} selects {sorted(selected(path))}')


if __name__ == '__main__':
    unittest.main()
