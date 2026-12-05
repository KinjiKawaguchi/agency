"""A pull request runs each area once: through `pr.yml`, never also by the area workflow's own `pull_request` trigger.

The area workflows below are called by `pr.yml` when the picker selects their area, so a trigger of their own on a pull request ran the same
check a second time for the same head. What the own trigger decided (which paths start the check) is the picker's now, so each path a check reads
must select its area: that is pinned here, where the paths are written down.
"""

from __future__ import annotations

import importlib.util
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SPEC = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)

# Each workflow, the area of the picker that calls it, and the paths whose change the check judges.
AREA_WORKFLOWS = {
    'android-client.yml': ('android', (
        '.github/workflows/android-client.yml', 'android/*.gradle.kts', 'android/gradle.properties', 'android/gradle/**', 'android/gradlew*',
        'android/tools/*gradle*', 'android/client/**', 'testdata/client/**', 'testdata/request-explanation.sample.json', 'testdata/label-hidden-chars.json')),
    'android-inbox.yml': ('android', (
        '.github/workflows/android-inbox.yml', 'android/**', 'crates/agency-proto/**', 'crates/agency-client-protocol/**', 'Cargo.toml', 'Cargo.lock',
        'testdata/vectors.json', 'testdata/client/**', 'testdata/request-explanation.sample.json', 'testdata/request-mock.sample.json',
        'testdata/label-hidden-chars.json', 'web/src/i18n/en/inbox.ts', 'web/src/i18n/ja/inbox.ts', 'web/src/i18n/en/shell.ts', 'web/src/i18n/ja/shell.ts',
        'web/src/i18n/en/desk.ts', 'web/src/i18n/ja/desk.ts', '.github/actions/**')),
    'android-protocol.yml': ('android', (
        '.github/workflows/android-protocol.yml', 'android/protocol-probe/**', 'android/protocol/consumer-rules.pro', 'android/tools/native_protocol.py',
        'android/tools/gradle_retry.py', 'crates/agency-proto/**', 'crates/agency-client-protocol/**', 'Cargo.toml', 'testdata/vectors.json',
        '.github/actions/**')),
    'desktop-prototype.yml': ('desktop', (
        'desktop/**', 'testdata/client/**', 'testdata/about.sample.json', 'web/src/i18n/en/*.ts', 'web/src/i18n/ja/*.ts', 'web/public/icons/seal.svg',
        '.github/workflows/desktop-prototype.yml', '.github/actions/**')),
    'desktop-windows-installer.yml': ('desktop', ('.github/workflows/desktop-windows-installer.yml', 'desktop/release/windows/**', 'desktop/release/common.sh')),
    'proto-kani.yml': ('proofs', (
        'crates/agency-proto/**', 'Cargo.toml', 'Cargo.lock', '.github/workflows/proto-kani.yml', 'docs/proto-proofs.md', '.github/actions/**')),
    'tla-model.yml': ('proofs', (
        '.github/workflows/tla-model.yml', 'scripts/ci/check_tla.py', 'scripts/test/test_check_tla.py', 'spec/owner-changes/**',
        'crates/agency-core/src/owner_changes.rs', 'crates/agency-core/src/pending_root.rs')),
}


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> set[str]:
    # YAML 1.1 reads the key `on` as the boolean True.
    return set(document.get(True) or document.get('on'))


def a_path_of(pattern: str) -> str:
    return pattern.replace('**', 'a/b').replace('*', 'x')


class EachAreaRunsOnce(unittest.TestCase):
    def test_no_area_workflow_starts_by_a_pull_request_of_its_own(self) -> None:
        for name in AREA_WORKFLOWS:
            with self.subTest(name):
                self.assertNotIn('pull_request', triggers(load(name)))

    def test_each_is_called_by_pr_yml_for_its_area(self) -> None:
        jobs = load('pr.yml')['jobs'].values()
        for name, (area, _) in AREA_WORKFLOWS.items():
            with self.subTest(name):
                calls = [job for job in jobs if job.get('uses') == f'./.github/workflows/{name}']
                self.assertEqual([job['if'] for job in calls], [f"needs.changes.outputs.{area} == 'true'"])

    def test_each_path_a_check_reads_selects_the_area_that_runs_it(self) -> None:
        for name, (area, paths) in AREA_WORKFLOWS.items():
            for pattern in paths:
                with self.subTest(name=name, path=pattern):
                    selected, _ = PICK.pick([a_path_of(pattern)])
                    self.assertTrue(selected[area], f'a change to {pattern} does not run {name}')

    def test_the_android_and_desktop_checks_still_run_on_a_push_to_main_by_their_paths(self) -> None:
        for name in ('android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'desktop-prototype.yml'):
            with self.subTest(name):
                document = load(name)
                self.assertTrue((document.get(True) or document.get('on'))['push']['paths'])


if __name__ == '__main__':
    unittest.main()
