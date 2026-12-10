"""The 16 KB Android protocol job keeps every check while it is made faster (agency#2483).

The job installs the Android build packages in a background step and the emulator, its system image and its boot in a second one, while it
builds: the build must come after a step that waits for the packages, and the runtime test after a step that waits for the emulator, which fails
when an install or the boot failed, or a broken install would read as a failed test of the protocol, or as no test at all.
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
        # A command of a chain (`a \\` newline `&& b`) is one line of its own once the continuation is taken off.
        lines = [line.strip().removeprefix('&& ').removesuffix(' \\') for step in steps() for line in step.get('run', '').splitlines()]
        for command in CHECKS:
            with self.subTest(command):
                self.assertIn(command, lines)

    def background_step(self, step_id: str) -> tuple[int, str]:
        """The background step with this id, and its script: it is no conditional step, or the wait for it would wait for nothing."""
        found = [at for at, step in enumerate(steps()) if step.get('id') == step_id]
        self.assertEqual(len(found), 1, f'one step has the id {step_id}')
        step = steps()[found[0]]
        self.assertIs(step.get('background'), True)
        self.assertNotIn('if', step)
        return found[0], step['run']

    def wait_for(self, step_id: str, start: int) -> int:
        """The step that waits for the background step `step_id`, which comes after its start (a `wait` step cannot be conditional)."""
        found = [at for at, step in enumerate(steps()) if step.get('wait') == step_id]
        self.assertEqual(len(found), 1, f'one step waits for {step_id}')
        self.assertLess(start, found[0])
        self.assertNotIn('continue-on-error', steps()[found[0]], 'a failed install or boot fails the job')
        return found[0]

    def test_no_install_or_boot_is_started_by_hand_in_a_shell(self) -> None:
        for step in steps():
            script = step.get('run', '')
            self.assertNotIn('nohup', script)
            self.assertNotIn('.status', script, 'the steps wait for each other by their ids, not through files')

    def test_the_build_packages_install_from_the_start_of_the_job_and_the_build_waits_for_them(self) -> None:
        start, script = self.background_step('sdk')
        self.assertEqual(start, 2, 'after the checkout and the output directories, before anything is restored or set up')
        for package in ('platforms;android-37.1', 'build-tools;36.0.0', 'ndk;28.2.13676358'):
            self.assertIn(package, script, 'the build packages install in one call')
        self.assertEqual(script.count('sdkmanager'), 1)
        wait = self.wait_for('sdk', start)
        for command in ('python3 tools/build.py native', 'python3 tools/build.py host', 'python3 tools/build.py android'):
            self.assertLess(wait, index_running(command))

    def test_the_emulator_installs_after_the_build_packages_boots_on_kvm_in_the_background_and_is_waited_for_before_the_runtime_test(self) -> None:
        sdk, _ = self.background_step('sdk')
        start, script = self.background_step('emulator')
        # Two sdkmanager processes on one SDK root at once can step on each other's files: the emulator's install starts after the wait for the packages.
        self.assertEqual([at for at, step in enumerate(steps()) if 'sdkmanager' in step.get('run', '')], [sdk, start], 'no other step runs sdkmanager')
        self.assertLess(self.wait_for('sdk', sdk), start)
        order = [script.index(text) for text in ('system-images;android-35;google_apis_ps16k;x86_64', 'test -c /dev/kvm', 'sudo chmod 666 /dev/kvm', 'tools/runtime.sh boot')]
        self.assertEqual(order, sorted(order))
        wait = self.wait_for('emulator', start)
        self.assertLess(index_running('python3 tools/build.py android'), wait)
        self.assertLess(index_running('python3 tools/measure.py'), wait)
        self.assertLess(wait, index_running('tools/runtime.sh test'))
        self.assertNotIn('if', steps()[index_running('tools/runtime.sh test')])

    def test_gradle_does_not_wait_for_the_emulator(self) -> None:
        # The host tests and both APK builds run while the image downloads and the emulator boots.
        start, _ = self.background_step('emulator')
        wait = self.wait_for('emulator', start)
        self.assertLess(index_running('python3 tools/build.py host'), wait)
        self.assertLess(index_running('python3 tools/build.py android'), wait)
        self.assertEqual([at for at, step in enumerate(steps()) if 'runtime.sh boot' in step.get('run', '')], [start], 'the boot is the background step, not one that Gradle waits for')

    def step_named(self, name: str) -> tuple[int, dict]:
        at = next(at for at, step in enumerate(steps()) if step.get('name') == name)
        return at, steps()[at]

    def test_the_rust_checks_run_beside_the_native_build_and_the_cache_is_kept_only_after_they_passed(self) -> None:
        start, script = self.background_step('rust-checks')
        build, _ = self.step_named('Build the native libraries')
        wait = self.wait_for('rust-checks', start)
        keep, _ = self.step_named('Keep the native outputs for the cache')
        self.assertLess(start, build)
        self.assertEqual(build, index_running('python3 tools/build.py native'))
        self.assertLess(build, wait)
        self.assertLess(wait, keep, 'a failed check keeps nothing')
        self.assertLess(wait, index_running('python3 tools/build.py host'))
        self.assertEqual([at for at, step in enumerate(steps()) if 'cargo clippy' in step.get('run', '')], [start], 'the checks are the background step and nothing else')

    def test_a_run_with_the_native_outputs_cached_leaves_the_checks_at_once(self) -> None:
        # A background step cannot be conditional (and the step that waits for it cannot): the script itself says there is nothing to check.
        step = steps()[self.background_step('rust-checks')[0]]
        self.assertEqual(step['env'], {'CACHED': '${{ steps.cached.outputs.hit }}'})
        lines = step['run'].splitlines()
        self.assertEqual(lines[0], '[ "$CACHED" != true ] || exit 0')
        self.assertEqual([line.split()[1] for line in lines[1:]], ['fmt', 'test', 'clippy'], 'in this order, each a command of its own: the first that fails ends the step')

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
