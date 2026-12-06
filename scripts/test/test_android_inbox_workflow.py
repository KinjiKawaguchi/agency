"""The Compose inbox checks run in two jobs side by side and keep every check (agency#2562).

compose-inbox builds and unit-tests the inbox and the app, which needs the protocol's generated Kotlin and its library for this machine;
compose-previews compares the previews, which needs neither. The protocol's Android libraries (the NDK's part, and the longest) are built
only for a build that packs them, and the library for this machine is not shipped, so it is built with the manifest's `host` profile,
without whole-program optimization.
"""
from __future__ import annotations

import importlib.util
import os
import tomllib
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'android-inbox.yml'
NATIVE = ROOT / 'android' / 'tools' / 'native_protocol.py'
MANIFEST = ROOT / 'crates' / 'agency-client-protocol' / 'Cargo.toml'
JOBS = ('compose-inbox', 'compose-previews')
NDK = 'ndk;'

# What the two jobs check, each by the Gradle task or command that checks it, with the job it runs in.
CHECKS = {
    'node android/tools/inbox-words.mjs': 'compose-inbox',
    ':inbox:assembleDebug': 'compose-inbox',
    ':inbox:testDebugUnitTest': 'compose-inbox',
    ':app:testDebugUnitTest': 'compose-inbox',
    ':app:testReleaseUnitTest --tests agency.android.app.admission.ReleaseAdmissionTest': 'compose-inbox',
    ':inbox:validateDebugScreenshotTest': 'compose-previews',
}


def jobs() -> dict:
    return yaml.safe_load(WORKFLOW.read_text())['jobs']


def commands(job: str) -> list[str]:
    return [' '.join(step['run'].split()) for step in jobs()[job]['steps'] if 'run' in step and 'if' not in step]


def load_native():
    spec = importlib.util.spec_from_file_location('native_protocol_under_test', NATIVE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class TwoJobs(unittest.TestCase):
    def test_every_check_runs_once_in_its_job(self) -> None:
        for check, job in CHECKS.items():
            with self.subTest(check):
                found = {name: sum(command.count(check) for command in commands(name)) for name in JOBS}
                self.assertEqual(found, {name: int(name == job) for name in JOBS})

    def test_checks_of_one_call_all_run_when_one_fails(self) -> None:
        gradle = [command for command in commands('compose-inbox') if 'gradle_retry.py' in command]
        self.assertEqual(len(gradle), 1)
        self.assertIn('--continue', gradle[0])
        self.assertIn('--parallel', gradle[0])

    def test_neither_job_installs_the_ndk(self) -> None:
        for name in JOBS:
            with self.subTest(name):
                self.assertFalse([command for command in commands(name) if NDK in command])

    def test_the_preview_job_builds_no_rust(self) -> None:
        steps = jobs()['compose-previews']['steps']
        self.assertFalse([step for step in steps if 'setup-rust' in step.get('uses', '')])

    def test_the_test_job_restores_the_shared_rust_cache_and_never_saves_it(self) -> None:
        # Saved under the shared key, a cache without the Android targets would take the place of the one native-protocol-16k saves.
        rust = [step for step in jobs()['compose-inbox']['steps'] if 'setup-rust' in step.get('uses', '')]
        self.assertEqual(len(rust), 1)
        self.assertEqual(rust[0]['with']['shared-key'], 'android-native')
        self.assertEqual(rust[0]['with']['save-cache'], 'never')

    def test_the_jobs_share_one_gradle_cache_entry(self) -> None:
        # The repository's cache is over its 10 GB: an entry of its own for the previews (over a gigabyte) would evict others.
        caches = [{key: step['with'][key] for key in ('path', 'key', 'restore-keys')}
                  for name in JOBS for step in jobs()[name]['steps'] if step.get('name') == 'Cache Compose dependencies']
        self.assertEqual(len(caches), 2)
        self.assertEqual(caches[0], caches[1])

    def test_the_jobs_keep_their_reports_under_their_own_names(self) -> None:
        names = [step['with']['name'] for name in JOBS for step in jobs()[name]['steps'] if 'upload-artifact' in step.get('uses', '')]
        self.assertEqual(len(names), len(set(names)))
        self.assertIn('android-inbox-previews', names)


class TheLibraryForThisMachine(unittest.TestCase):
    """The host library is built with the manifest's `host` profile, which turns whole-program optimization off. The profile is in the manifest
    and not in the environment, because the CI build cache's key reads the manifest: a setting outside it changes what is built but not the key,
    so the cache restored whole is never saved again, and every run builds the dependencies again."""

    def builds(self, function: str) -> list[dict]:
        native, calls = load_native(), []

        def run(command, env, log):
            calls.append({'command': command, 'env': env})
            return 1.0

        with tempfile.TemporaryDirectory() as directory, mock.patch.object(native, 'run', run), mock.patch.object(native.shutil, 'copy2'), \
                mock.patch.object(native.Path, 'stat', return_value=os.stat_result((0,) * 10)):
            env = {'CARGO_TARGET_DIR': directory, 'ANDROID_HOME': directory}
            getattr(native, function)(Path(directory), env)
        return [call for call in calls if call['command'][:2] == ['cargo', 'build'] and '--lib' in call['command']]

    @staticmethod
    def profile(name: str) -> dict:
        return tomllib.loads(MANIFEST.read_text())['profile'][name]

    def test_it_is_built_with_the_host_profile_of_the_manifest(self) -> None:
        (host,) = self.builds('build_host')
        self.assertEqual(host['command'][host['command'].index('--profile') + 1], 'host')
        self.assertNotIn('--target', host['command'])
        self.assertFalse([name for name in host['env'] if name.startswith('CARGO_PROFILE_')])

    def test_the_host_profile_turns_whole_program_optimization_off(self) -> None:
        self.assertEqual(self.profile('host'), {'inherits': 'release', 'lto': False, 'codegen-units': 16})

    def test_the_android_libraries_keep_the_release_profile(self) -> None:
        (android,) = self.builds('build_android_libraries')
        self.assertIn('--release', android['command'])
        self.assertIn('--target', android['command'])
        self.assertFalse([name for name in android['env'] if name.startswith('CARGO_PROFILE_') and name != 'CARGO_PROFILE_RELEASE_STRIP'])
        self.assertEqual((self.profile('release')['lto'], self.profile('release')['codegen-units']), (True, 1))


if __name__ == '__main__':
    unittest.main()
