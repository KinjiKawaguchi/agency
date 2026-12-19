"""The Windows checks of the desktop run before a change merges when it changes what only they build or run, and so does a merge train that holds such a change; no other change waits for them."""

from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SPEC = importlib.util.spec_from_file_location('pick_checks_windows', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PICK)

AREA = 'desktop-on-windows'

# Each is changed by a pull request that the Windows checks must run for: the key provider, the sources with a Windows branch, the installer with its stand-in app and its
# icon, the import check, the lock the Windows build resolves, and the workflows that run them.
RUNS_THEM = (
    'desktop/crates/desktop-cng/src/key.rs',
    'desktop/crates/desktop-cng/tests/facts_are_read.rs',
    'desktop/crates/desktop-cng/Cargo.toml',
    'desktop/crates/desktop-client/src/identity.rs',
    'desktop/crates/desktop-client/tests/compatibility.rs',
    'desktop/crates/agency-desktop/src/startup_tests.rs',
    'desktop/release/windows/test/standin-app.rs',
    'desktop/release/windows/smoke-windows.sh',
    'desktop/release/windows/agency-desktop.iss',
    'desktop/release/smoke-linux.sh',
    'desktop/packaging/agency-desktop.ico',
    'desktop/ci/check_windows_imports.py',
    'desktop/Cargo.toml',
    'desktop/Cargo.lock',
    '.github/workflows/desktop-windows.yml',
    '.github/workflows/desktop-windows-installer.yml',
    '.github/workflows/desktop-prototype.yml',
    '.github/workflows/pr.yml',
    '.github/actions/setup-rust/action.yml',
)

# A change to any of these waits for Linux only: the rest of the desktop, the other clients, the protocol and the documents.
DOES_NOT_RUN_THEM = (
    'desktop/crates/desktop-client/src/lib.rs',
    'desktop/crates/desktop-client/src/devices.rs',
    'desktop/crates/desktop-decide/src/keys.rs',
    'desktop/crates/desktop-inbox/src/lib.rs',
    'desktop/crates/agency-desktop/src/main.rs',
    'desktop/ci/smoke.py',
    'desktop/ci/mutants.py',
    'desktop/tools/inbox-words.mjs',
    'desktop/README.md',
    'desktop/CHANGELOG.md',
    'crates/agency-proto/src/lib.rs',
    'testdata/client/me.json',
    'web/src/app/shell.ts',
    'apple/App/Main.swift',
    'android/app/build.gradle.kts',
    'docs/desktop-signing.md',
    '.github/workflows/desktop-words.yml',
    '.github/workflows/desktop-mutants.yml',
    '.github/workflows/release.yml',
)


def picks(*paths: str, train: bool = False) -> bool:
    flags, _ = PICK.pick(list(paths), train=train)
    return flags[AREA]


def windows_files() -> list[str]:
    """The files under desktop/ that hold code only Windows compiles or runs (a platform switch or a dependency of the Windows target)."""
    found = []
    for path in sorted((ROOT / 'desktop').rglob('*')):
        parts = path.relative_to(ROOT).parts
        if path.suffix not in ('.rs', '.toml') or 'target' in parts or 'artifacts' in parts or not path.is_file():
            continue
        if PICK.WINDOWS_MARKER.search(path.read_text(errors='replace')):
            found.append(str(path.relative_to(ROOT)))
    return found


class WhichChangesRunThem(unittest.TestCase):
    def test_a_change_to_what_only_the_windows_checks_build_or_run_picks_them(self) -> None:
        for path in RUNS_THEM:
            with self.subTest(path):
                self.assertTrue(picks(path))

    def test_a_change_to_nothing_of_that_does_not_pick_them(self) -> None:
        for path in DOES_NOT_RUN_THEM:
            with self.subTest(path):
                self.assertFalse(picks(path))

    def test_one_path_of_the_two_lists_is_enough_and_the_rest_do_not_cancel_it(self) -> None:
        self.assertTrue(picks('docs/desktop-signing.md', 'desktop/release/windows/smoke-windows.sh', 'web/src/app/shell.ts'))
        self.assertFalse(picks('docs/desktop-signing.md', 'desktop/crates/desktop-client/src/lib.rs', 'web/src/app/shell.ts'))

    def test_a_change_that_picks_them_also_picks_the_linux_checks_of_the_desktop(self) -> None:
        flags, _ = PICK.pick(['desktop/release/windows/smoke-windows.sh'])
        self.assertTrue(flags['desktop'] and flags[AREA])

    def test_a_merge_train_picks_them_by_its_files_as_a_pull_request_does(self) -> None:
        self.assertTrue(picks('docs/install.md', 'desktop/release/windows/smoke-windows.sh', train=True))
        self.assertFalse(picks('docs/install.md', 'desktop/crates/desktop-client/src/lib.rs', train=True), 'a train with no Windows input does not wait for Windows')
        self.assertFalse(picks('docs/install.md', train=True))
        self.assertTrue(PICK.is_train('train/2026-12-10-0500'))
        self.assertFalse(PICK.is_train('ci/train/windows'))

    def test_a_run_of_everything_picks_them(self) -> None:
        self.assertIn(AREA, PICK.EVERYTHING)
        self.assertTrue(PICK.areas_of('tools/new-thing/run.sh')[0] >= {AREA}, 'a path no rule names selects everything')

    def test_the_reason_names_the_path_that_picked_them(self) -> None:
        _, chosen = PICK.pick(['desktop/release/windows/test/standin-app.rs'])
        self.assertTrue(chosen[AREA][0].startswith('desktop/release/windows/test/standin-app.rs ('), chosen[AREA])


class TheListFollowsTheCode(unittest.TestCase):
    def test_every_file_of_the_desktop_with_a_windows_branch_picks_them(self) -> None:
        holding = windows_files()
        self.assertTrue(holding, 'no file holds Windows code: this check reads nothing')
        self.assertEqual([path for path in holding if not picks(path)], [], 'it holds Windows code, and a change to it does not run the Windows checks: name it in DESKTOP_WINDOWS')

    def test_the_marker_reads_a_platform_switch_and_a_dependency_of_the_windows_target_and_no_other_system(self) -> None:
        for line in ('#![cfg(windows)]', "[target.'cfg(windows)'.dependencies]", 'let p = if cfg!(target_os = "windows") { 1 } else { 2 };', 'target_os="windows"',
                     '#[cfg(all(windows, feature = "windows-device-key"))]'):
            with self.subTest(line):
                self.assertTrue(PICK.WINDOWS_MARKER.search(line))
        for line in ('#![cfg(unix)]', 'cfg!(target_os = "linux")', 'target_os = "macos"', 'windows-sys = "0.59"', '// a note on windows',
                     '#[cfg(not(all(windows, feature = "windows-device-key")))]', '#[cfg(any(windows, unix))]', '#[cfg(feature = "windows-device-key")]'):
            with self.subTest(line):
                self.assertFalse(PICK.WINDOWS_MARKER.search(line))

    def test_the_whole_key_provider_is_in_the_list_so_a_new_file_of_it_needs_no_edit(self) -> None:
        crate = ROOT / 'desktop' / 'crates' / 'desktop-cng'
        files = [str(path.relative_to(ROOT)) for path in crate.rglob('*') if path.is_file() and 'target' not in path.parts]
        self.assertTrue(files)
        self.assertEqual([path for path in files if not picks(path)], [])
        self.assertTrue(picks('desktop/crates/desktop-cng/src/a/new/file.rs'))

    def test_every_path_of_the_list_names_something_that_is_there(self) -> None:
        for pattern in PICK.DESKTOP_WINDOWS:
            with self.subTest(pattern):
                base = pattern.split('**')[0].rstrip('/')
                self.assertTrue((ROOT / base).exists(), f'{pattern} names nothing of this repository')


class TheEntryRunsWhatTheMainRunRuns(unittest.TestCase):
    PR = yaml.safe_load((WORKFLOWS / 'pr.yml').read_text())['jobs']
    WINDOWS = yaml.safe_load((WORKFLOWS / 'desktop-windows.yml').read_text())['jobs']

    def test_the_entry_runs_the_app_on_windows_and_the_installer_when_the_area_is_picked(self) -> None:
        app, installer = self.PR['area-desktop-on-windows'], self.PR['area-desktop-on-windows-installer']
        self.assertEqual(app['if'], f"needs.changes.outputs.{AREA} == 'true'")
        self.assertEqual(installer['if'], app['if'])
        self.assertEqual((app['uses'], app['with']), ('./.github/workflows/desktop-prototype.yml', {'os': 'windows-2025'}))
        self.assertEqual(installer['uses'], './.github/workflows/desktop-windows-installer.yml')

    def test_they_are_the_same_calls_as_the_run_after_a_push_to_main(self) -> None:
        self.assertEqual((self.WINDOWS['app']['uses'], self.WINDOWS['app']['with']), (self.PR['area-desktop-on-windows']['uses'], self.PR['area-desktop-on-windows']['with']))
        self.assertEqual(self.WINDOWS['installer']['uses'], self.PR['area-desktop-on-windows-installer']['uses'])

    def test_pr_result_waits_for_both(self) -> None:
        needs = self.PR['pr-result']['needs']
        self.assertLessEqual({'area-desktop-on-windows', 'area-desktop-on-windows-installer'}, set(needs))

    def test_no_other_job_waits_for_them(self) -> None:
        for name, job in self.PR.items():
            needs = job.get('needs', [])
            needs = [needs] if isinstance(needs, str) else needs
            if name != 'pr-result':
                with self.subTest(name):
                    self.assertFalse({'area-desktop-on-windows', 'area-desktop-on-windows-installer'} & set(needs))


if __name__ == '__main__':
    unittest.main()
