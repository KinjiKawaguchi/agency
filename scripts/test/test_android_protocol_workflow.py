"""The 16 KB Android protocol job keeps every check while it is made faster (agency#2483).

The job installs the Android packages, then the emulator and its system image, and boots the emulator, in one shell in the background while it
builds: the build must come after a step that waits for the packages, and the runtime test after a step that waits for the emulator and fails when an
install or the boot failed, or a broken install would read as a failed test of the protocol, or as no test at all.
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

    def background_shell(self) -> tuple[int, str]:
        """The step that starts the installs and the boot in the background, and its script."""
        start = next(at for at, step in enumerate(steps()) if 'sdk-install.status' in step.get('run', '') and '&' in step['run'])
        self.assertNotIn('if', steps()[start])
        return start, steps()[start]['run']

    def waits_for(self, name: str, start: int) -> int:
        """The step that waits for the status file `name`, fails when it holds anything but 0, and comes after the start."""
        wait = next(at for at, step in enumerate(steps()) if at != start and f'{name}.status' in step.get('run', ''))
        waited = steps()[wait]['run']
        self.assertLess(start, wait)
        self.assertNotIn('if', steps()[wait])
        self.assertIn(f'until [ -s "$RUNNER_TEMP/{name}.status" ]', waited)
        self.assertRegex(waited, rf'test "\$\(cat "\$RUNNER_TEMP/{name}.status"\)" = 0\s*$')
        return wait

    def test_the_build_packages_install_from_the_start_of_the_job_and_the_build_waits_for_them(self) -> None:
        start, script = self.background_shell()
        self.assertEqual(start, 2, 'after the checkout and the output directories, before anything is restored or set up')
        for package in ('platforms;android-36', 'build-tools;36.0.0', 'ndk;28.2.13676358'):
            self.assertIn(package, script.split('echo $? > "$RUNNER_TEMP/sdk-install.status"')[0], 'the build packages install first, in one call')
        self.assertIn('echo $? > "$RUNNER_TEMP/sdk-install.status"', script)
        wait = self.waits_for('sdk-install', start)
        for command in ('python3 tools/build.py native', 'python3 tools/build.py host', 'python3 tools/build.py android'):
            self.assertLess(wait, index_running(command))

    def test_the_emulator_installs_after_the_build_packages_boots_on_kvm_in_the_background_and_is_waited_for_before_the_runtime_test(self) -> None:
        start, script = self.background_shell()
        # Two sdkmanager processes on one SDK root at once can step on each other's files: its calls are in one shell, one after the other.
        self.assertEqual([at for at, step in enumerate(steps()) if 'sdkmanager' in step.get('run', '')], [start], 'no other step runs sdkmanager')
        self.assertEqual(script.count('"$manager" '), 2)
        order = [script.index(text) for text in ('ndk;28.2.13676358', 'system-images;android-35;google_apis_ps16k;x86_64', 'test -c /dev/kvm', 'sudo chmod 666 /dev/kvm', 'tools/runtime.sh boot')]
        self.assertEqual(order, sorted(order))
        self.assertIn('echo $? > "$RUNNER_TEMP/emulator-boot.status"', script)
        wait = self.waits_for('emulator-boot', start)
        self.assertLess(index_running('python3 tools/build.py android'), wait)
        self.assertLess(index_running('python3 tools/measure.py'), wait)
        self.assertLess(wait, index_running('tools/runtime.sh test'))
        self.assertNotIn('if', steps()[index_running('tools/runtime.sh test')])

    def test_gradle_does_not_wait_for_the_emulator(self) -> None:
        # The host tests and both APK builds run while the image downloads and the emulator boots.
        wait = self.waits_for('emulator-boot', self.background_shell()[0])
        self.assertLess(index_running('python3 tools/build.py host'), wait)
        self.assertLess(index_running('python3 tools/build.py android'), wait)
        self.assertEqual([at for at, step in enumerate(steps()) if 'runtime.sh boot' in step.get('run', '') and '&' not in step['run']], [], 'the boot is not a step of its own that Gradle waits for')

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
