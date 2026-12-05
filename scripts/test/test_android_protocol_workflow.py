"""The 16 KB Android protocol job keeps every check while it is made faster (agency#2483).

The job installs the emulator and its system image in the background while it builds: the runtime test must come after a step that
waits for that install and fails when it failed, or a broken install would read as a failed test of the protocol, or as no test at all.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'android-protocol.yml'
NATIVE = ROOT / 'android' / 'tools' / 'native_protocol.py'
ANDROID = ('android-inbox.yml', 'android-protocol.yml')

# What the job checks, each by the command that checks it: the Rust boundary, both APK variants, their size and their ELF and ZIP
# alignment with the rejection tests of that measure, the install retry, and JNA and Rust loaded and called on 16 KB Android.
CHECKS = (
    'cargo fmt --manifest-path ../../crates/agency-client-protocol/Cargo.toml -- --check',
    'cargo test --manifest-path ../../crates/agency-client-protocol/Cargo.toml --locked --workspace --all-features',
    'cargo clippy --manifest-path ../../crates/agency-client-protocol/Cargo.toml --locked --workspace --all-targets --all-features -- -D warnings',
    'python3 tools/build.py native',
    'python3 tools/build.py host',
    'python3 tools/build.py android',
    'python3 tools/measure.py',
    'python3 tools/test_measure.py',
    'shellcheck tools/runtime.sh tools/install_retry.sh tools/test_install_retry.sh',
    'tools/test_install_retry.sh',
    'tools/runtime.sh test',
)


def steps() -> list[dict]:
    return yaml.safe_load(WORKFLOW.read_text())['jobs']['native-protocol-16k']['steps']


def index_running(command: str) -> int:
    found = [at for at, step in enumerate(steps()) if command in step.get('run', '').splitlines() or command == step.get('run', '').strip()]
    if len(found) != 1:
        raise AssertionError(f'{command!r} is run by {len(found)} steps of the job, not one')
    return found[0]


class AndroidProtocolJob(unittest.TestCase):
    def test_every_check_is_still_a_command_of_the_job(self) -> None:
        lines = [line.strip() for step in steps() for line in step.get('run', '').splitlines()]
        for command in CHECKS:
            with self.subTest(command):
                self.assertIn(command, lines)

    def test_the_runtime_test_comes_after_the_wait_for_the_emulator_install_and_its_status(self) -> None:
        start = next(at for at, step in enumerate(steps()) if 'emulator-install.status' in step.get('run', '') and '&' in step['run'])
        wait = next(at for at, step in enumerate(steps()) if at != start and 'emulator-install.status' in step.get('run', ''))
        waited = steps()[wait]['run']
        self.assertLess(start, wait)
        self.assertNotIn('if', steps()[start])
        self.assertNotIn('if', steps()[wait])
        self.assertLess(wait, index_running('tools/runtime.sh boot'))
        self.assertIn('until [ -s "$RUNNER_TEMP/emulator-install.status" ]', waited)
        self.assertRegex(waited, r'test "\$\(cat "\$RUNNER_TEMP/emulator-install.status"\)" = 0\s*$')
        self.assertIn('echo $? > "$RUNNER_TEMP/emulator-install.status"', steps()[start]['run'])

    def test_the_build_has_the_packages_it_compiles_with_before_it_starts(self) -> None:
        install = next(at for at, step in enumerate(steps()) if "'ndk;28.2.13676358'" in step.get('run', ''))
        self.assertNotIn('&', steps()[install]['run'])
        self.assertLess(install, index_running('python3 tools/build.py native'))

    def test_the_emulator_boots_on_kvm_while_gradle_builds_and_is_tested_after(self) -> None:
        boot, test = index_running('tools/runtime.sh boot'), index_running('tools/runtime.sh test')
        kvm = index_running('sudo chmod 666 /dev/kvm')
        self.assertLess(kvm, boot)
        self.assertLess(index_running('python3 tools/build.py native'), boot)
        self.assertLess(boot, index_running('python3 tools/build.py android'))
        self.assertLess(index_running('python3 tools/build.py android'), test)
        self.assertLess(index_running('python3 tools/measure.py'), test)
        for at in (boot, test):
            self.assertNotIn('if', steps()[at])

    def test_the_android_cache_names_the_workspace_the_native_library_is_built_in(self) -> None:
        # The cache keeps the dependencies of the workspace it is told and deletes every other one before it saves: told another
        # workspace, it keeps nothing of UniFFI and its generator, and every run builds them again.
        manifest = re.search(r'REPOSITORY / "([^"]+/Cargo\.toml)"', NATIVE.read_text()).group(1)
        self.assertRegex((ROOT / manifest).read_text(), r'(?m)^\[workspace\]')
        for name in ANDROID:
            root = re.search(r'workspaces: (.+?) ->', (WORKFLOW.parent / name).read_text()).group(1)
            with self.subTest(name):
                self.assertEqual(f'{root}/Cargo.toml', manifest)


if __name__ == '__main__':
    unittest.main()
