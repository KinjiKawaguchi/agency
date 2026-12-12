"""The workflow that builds the qualification program for Windows: by hand only, on main only, one program, its checksum, nothing else."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = yaml.safe_load((ROOT / '.github' / 'workflows' / 'desktop-qualify.yml').read_text())
JOB = WORKFLOW['jobs']['qualify']
STEPS = JOB['steps']


def triggers(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document.get('on')


def uploaded() -> dict:
    found = [step for step in STEPS if str(step.get('uses', '')).startswith('actions/upload-artifact@')]
    assert len(found) == 1, found
    return found[0]['with']


class TheQualifyBuildIsRunByHandOnMainOnly(unittest.TestCase):
    def test_only_a_run_by_hand_starts_it(self) -> None:
        self.assertEqual(set(triggers(WORKFLOW)), {'workflow_dispatch'})

    def test_a_branch_other_than_main_builds_nothing(self) -> None:
        self.assertEqual(JOB['if'], "github.ref == 'refs/heads/main'")
        self.assertEqual(set(WORKFLOW['jobs']), {'qualify'})

    def test_it_reads_the_repository_and_uses_no_secret_or_write(self) -> None:
        self.assertEqual(WORKFLOW['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', JOB)
        self.assertNotIn('secrets', (ROOT / '.github' / 'workflows' / 'desktop-qualify.yml').read_text())
        self.assertNotIn('GH_TOKEN', (ROOT / '.github' / 'workflows' / 'desktop-qualify.yml').read_text())
        for step in STEPS:
            self.assertNotIn('github.token', str(step))
        checkout = next(step for step in STEPS if str(step.get('uses', '')).startswith('actions/checkout@'))
        self.assertIs(checkout['with']['persist-credentials'], False)

    def test_it_builds_windows_on_a_windows_runner_in_release_from_the_lock_file(self) -> None:
        self.assertEqual(JOB['runs-on'], 'windows-2025')
        builds = [step['run'] for step in STEPS if 'cargo build' in step.get('run', '')]
        self.assertEqual(builds, ['cargo build --release --locked -p desktop-cng --bin qualify'])

    def test_the_artifact_is_the_one_program_and_its_checksum_and_a_missing_file_fails_the_run(self) -> None:
        with_ = uploaded()
        self.assertEqual(with_['path'].split(), ['desktop/qualify-out/qualify.exe', 'desktop/qualify-out/qualify.exe.sha256'])
        self.assertEqual(with_['if-no-files-found'], 'error')
        collected = next(step['run'] for step in STEPS if step.get('name') == 'Collect the program with its checksum')
        self.assertIn('sha256sum qualify.exe > qualify.exe.sha256', collected)
        self.assertEqual(collected.count('cp '), 1)
        self.assertIn('release/qualify.exe', collected)

    def test_the_program_is_built_from_the_lock_file_alone_with_no_build_cache_restored(self) -> None:
        rust = [step for step in STEPS if step.get('uses') == './.github/actions/setup-rust']
        self.assertEqual(len(rust), 1)
        self.assertEqual(rust[0].get('with', {}).get('cache'), 'false')

    def test_it_checks_the_program_imports_no_visual_cpp_runtime(self) -> None:
        checks = [step['run'] for step in STEPS if 'check_windows_imports.py' in step.get('run', '')]
        self.assertEqual(checks, ['python ci/check_windows_imports.py "$CARGO_TARGET_DIR/release/qualify.exe"'])


if __name__ == '__main__':
    unittest.main()
