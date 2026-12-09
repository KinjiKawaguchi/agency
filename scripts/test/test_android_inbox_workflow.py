"""The Compose inbox checks run in three jobs side by side and keep every check (agency#2562).

compose-inbox builds and unit-tests the inbox and the app, which needs the protocol's generated Kotlin and its library for this machine;
release-admission checks the release variant of the app, which needs the same and compiles the release variant of three modules that compose-inbox does not;
compose-previews compares the previews, which needs neither. The protocol's Android libraries (the NDK's part, and the longest) are built
only for a build that packs them, and the library for this machine is not shipped, so it is built with the manifest's `host` profile,
without whole-program optimization.
"""
from __future__ import annotations

import importlib.util
import os
import subprocess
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
JOBS = ('compose-inbox', 'release-admission', 'compose-previews')
NDK = 'ndk;'

# What the jobs check, each by the Gradle task or command that checks it, with the job it runs in.
CHECKS = {
    'node android/tools/inbox-words.mjs': 'compose-previews',
    ':inbox:assembleDebug': 'compose-inbox',
    ':inbox:testDebugUnitTest': 'compose-inbox',
    ':app:testDebugUnitTest': 'compose-inbox',
    ':app:testReleaseUnitTest --tests agency.android.app.admission.ReleaseAdmissionTest': 'release-admission',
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

    def test_the_test_jobs_restore_the_shared_rust_cache_and_never_save_it(self) -> None:
        # Saved under the shared key, a cache without the Android targets would take the place of the one native-protocol-16k saves.
        # The first setup-rust is the toolchain alone, for the key of the native outputs (test_compose_inbox_native.py).
        for name in ('compose-inbox', 'release-admission'):
            with self.subTest(name):
                rust = [step for step in jobs()[name]['steps'] if 'setup-rust' in step.get('uses', '') and step['with'].get('cache') != 'false']
                self.assertEqual(len(rust), 1)
                self.assertEqual(rust[0]['with']['shared-key'], 'android-native')
                self.assertEqual(rust[0]['with']['save-cache'], 'never')

    def test_the_jobs_share_one_gradle_cache_entry(self) -> None:
        # The repository's cache is over its 10 GB: an entry of its own for the previews (over a gigabyte) would evict others.
        caches = [{key: step['with'][key] for key in ('path', 'key', 'restore-keys')}
                  for name in JOBS for step in jobs()[name]['steps'] if step.get('name') == 'Cache Compose dependencies']
        self.assertEqual(len(caches), 3)
        self.assertEqual(caches[0], caches[1])
        self.assertEqual(caches[0], caches[2])

    def test_the_key_of_the_shared_entry_reads_this_workflow_so_that_a_change_of_what_the_fetch_steps_fetch_saves_it_again(self) -> None:
        # The entry is saved once per key. The fetch steps for the WebView tests came in with no change of the Gradle files, so the key stayed and the entry
        # saved before them never held the tests' dependencies: mock-webview fetched them from Maven Central on every run and a 429 reddened it (agency#2400).
        client = yaml.safe_load((ROOT / '.github' / 'workflows' / 'android-client.yml').read_text())['jobs']['kotlin-client']['steps']
        keys = [self.cache_step(name)['with']['key'] for name in JOBS]
        keys += [step['with']['key'] for name in ('mock-webview',) for step in jobs()[name]['steps'] if step.get('name') == 'Cache WebView test dependencies']
        keys += [step['with']['key'] for step in client if step.get('name') == 'Cache the Gradle dependencies']
        self.assertEqual(len(keys), 5)
        for key in keys:
            self.assertIn("'.github/workflows/android-inbox.yml'", key)

    def cache_step(self, name: str) -> dict:
        return next(step for step in jobs()[name]['steps'] if step.get('name') == 'Cache Compose dependencies')

    def test_one_job_saves_the_shared_entry_and_it_holds_what_both_jobs_need(self) -> None:
        # A key is saved once, by the job of main that ends first. compose-previews does not resolve the unit tests' classpaths, so when it saved the entry
        # every pull request's unit tests fetched Robolectric from Maven Central and a 429 reddened them (agency#2826).
        self.assertNotIn('save', self.cache_step('compose-inbox')['with'], 'compose-inbox saves')
        self.assertEqual(self.cache_step('compose-previews')['with']['save'], 'false')
        steps = jobs()['compose-inbox']['steps']
        names = [step.get('name') for step in steps]
        tests = next(at for at, step in enumerate(steps) if ':inbox:testDebugUnitTest' in step.get('run', ''))
        fetch = names.index('Fetch what the previews need, for the cache that main saves')
        self.assertLess(tests, fetch)
        self.assertEqual(steps[fetch]['if'], "github.event_name != 'pull_request'", 'a pull request saves nothing and does not spend the time')
        self.assertIs(steps[fetch]['continue-on-error'], True)
        previews = next(step for step in jobs()['compose-previews']['steps'] if step.get('name') == 'Compare the Compose previews')
        self.assertEqual(steps[fetch]['run'], previews['run'], 'the same Gradle call as the previews job: what it fetches is what that job reads')

    def test_release_admission_restores_the_shared_entry_and_compose_inbox_fetches_what_it_needs(self) -> None:
        # compose-inbox no longer resolves the release variant's classpaths in a pull request, so a run of main has to, for the entry that release-admission restores:
        # without them the job fetched its dependencies from Maven Central in each run and a 429 reddened it (agency#2826 was this, for the unit tests).
        shared = self.cache_step('compose-inbox')['with']
        self.assertEqual(self.cache_step('release-admission')['with'], {**shared, 'save': 'false'})
        robolectric = next(step for step in jobs()['release-admission']['steps'] if step.get('id') == 'robolectric-cache')
        self.assertEqual(robolectric['with']['save'], 'false', 'compose-inbox saves the runtime')
        steps = jobs()['compose-inbox']['steps']
        fetch = next(step for step in steps if step.get('name') == 'Fetch what the release admission check needs, for the cache that main saves')
        check = next(step for step in jobs()['release-admission']['steps'] if ':app:testReleaseUnitTest' in step.get('run', ''))
        self.assertEqual(fetch['run'], check['run'], 'the same Gradle call as release-admission makes')
        self.assertEqual(fetch['if'], "github.event_name != 'pull_request'")
        self.assertIs(fetch['continue-on-error'], True)

    def test_release_admission_sets_up_as_compose_inbox_does(self) -> None:
        # The native outputs, the Robolectric runtime and the caches are restored the same way (test_compose_inbox_native.py and test_robolectric_runtime.py hold compose-inbox's):
        # a step that one job changed and the other did not is a job that builds with other inputs, and so cannot be told to pass for the same reason.
        different = {'Use disposable build outputs', 'Cache Compose dependencies', 'Cache the Robolectric runtime'}
        mine, theirs = jobs()['release-admission']['steps'], jobs()['compose-inbox']['steps']
        shared = [step for step in mine if step.get('name') not in different and step.get('name') != 'Check release admission and merged network security settings'
                  and step.get('name') != 'Keep test reports']
        self.assertGreater(len(shared), 10)
        self.assertEqual(shared, [step for step in theirs[:len(theirs)] if step in shared])
        self.assertEqual(jobs()['release-admission']['env'], jobs()['compose-inbox']['env'])
        self.assertEqual(jobs()['release-admission']['timeout-minutes'], jobs()['compose-inbox']['timeout-minutes'])

    def test_the_webview_job_restores_the_shared_entry_and_never_saves_one_and_compose_inbox_fetches_what_it_builds(self) -> None:
        # One entry of the Gradle dependencies for the three jobs of this workflow, saved by compose-inbox alone: the separate entry of the WebView job was 407 MB of the same files
        # in the repository's 10 GB (agency#3471).
        shared = self.cache_step('compose-inbox')['with']
        step = next(step for step in jobs()['mock-webview']['steps'] if step.get('name') == 'Cache WebView test dependencies')
        self.assertEqual(step['with'], {**shared, 'save': 'false', 'restore-keys': shared['restore-keys']})
        self.assertNotIn('mock-gradle', WORKFLOW.read_text())
        steps = jobs()['compose-inbox']['steps']
        names = [step.get('name') for step in steps]
        fetch = steps[names.index('Fetch what the WebView tests need, for the cache that main saves')]
        build = next(step for step in jobs()['mock-webview']['steps'] if ':inbox:assembleDebugAndroidTest' in step.get('run', ''))
        self.assertIn(' '.join(fetch['run'].split()), ' '.join(build['run'].split()).replace(' \\ ', ' '), 'the same Gradle call as the WebView job builds its tests with')
        self.assertEqual(fetch['if'], "github.event_name != 'pull_request'")
        self.assertIs(fetch['continue-on-error'], True)
        self.assertLess(names.index('Fetch what the previews need, for the cache that main saves'), names.index('Fetch what the WebView tests need, for the cache that main saves'))

    def test_compose_inbox_fetches_what_the_mutation_testing_needs_so_that_it_asks_maven_central_for_nothing(self) -> None:
        # PIT's command line is a configuration no other job resolves, so the entry lacked it and mutation-kotlin fetched it on every run: Central answered 429 four times
        # in a row, over six minutes, on three pull requests in one day (agency#3840). The call is the job's own, with a class that names nothing.
        steps = jobs()['compose-inbox']['steps']
        names = [step.get('name') for step in steps]
        fetch = steps[names.index('Fetch what the mutation testing needs, for the cache that main saves')]
        self.assertEqual(fetch['if'], "github.event_name != 'pull_request'")
        self.assertIs(fetch['continue-on-error'], True)
        self.assertLess(names.index('Fetch what the WebView tests need, for the cache that main saves'), names.index('Fetch what the mutation testing needs, for the cache that main saves'))
        workflow = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-kotlin.yml').read_text())['jobs']['mutation-kotlin']['steps']
        theirs = next(step for step in workflow if step.get('name') == 'Put the changed Kotlin lines wrong, one at a time')['run']
        ours = ' '.join(fetch['run'].split())
        self.assertEqual(ours.replace('agency.android.client.NoClassOfThisName', '${CLASSES}'), ' '.join(theirs.split()), 'the same Gradle call as the mutation job makes, with other classes')
        self.assertNotIn('agency.android.client.NoClassOfThisName', yaml.safe_dump(steps[:names.index(fetch.get('name'))]), 'no other step uses the class that names nothing')

    def test_the_client_job_restores_the_shared_entry_and_never_saves_one(self) -> None:
        # The Kotlin client job reads the entry of compose-inbox as the WebView job does: a build of the client with it restored downloads nothing (agency#3471).
        shared = self.cache_step('compose-inbox')['with']
        client = yaml.safe_load((ROOT / '.github' / 'workflows' / 'android-client.yml').read_text())['jobs']['kotlin-client']['steps']
        step = next(step for step in client if step.get('name') == 'Cache the Gradle dependencies')
        self.assertEqual(step['with'], {**shared, 'save': 'false'}, 'the same key and the same path as written: a cache is found by both')
        self.assertNotIn('client-gradle', (ROOT / '.github' / 'workflows' / 'android-client.yml').read_text())

    def test_the_test_job_sets_up_no_node(self) -> None:
        # Node is there for the words check alone, which runs in compose-previews.
        self.assertFalse([step for step in jobs()['compose-inbox']['steps'] if 'setup-web' in step.get('uses', '')])
        self.assertTrue([step for step in jobs()['compose-previews']['steps'] if 'setup-web' in step.get('uses', '')])

    def test_the_jobs_keep_their_reports_under_their_own_names(self) -> None:
        names = [step['with']['name'] for name in JOBS for step in jobs()[name]['steps'] if 'upload-artifact' in step.get('uses', '')]
        self.assertEqual(len(names), len(set(names)))
        self.assertIn('android-inbox-previews', names)


class TheCompilePackages(unittest.TestCase):
    """The runner image has the compile packages: sdkmanager, which takes ten seconds to find nothing to do, runs only when one is missing."""

    PACKAGES = ('platforms/android-36', 'build-tools/36.0.0')

    def run_install(self, name: str, present: tuple[str, ...]) -> list[str]:
        step = next(step for step in jobs()[name]['steps'] if step.get('name') == 'Install the Android compile packages the image lacks')
        with tempfile.TemporaryDirectory() as home:
            tools = Path(home) / 'cmdline-tools' / 'latest' / 'bin'
            tools.mkdir(parents=True)
            calls = Path(home) / 'calls'
            (tools / 'sdkmanager').write_text(f'#!/bin/sh\necho "$@" >> {calls}\n')
            (tools / 'sdkmanager').chmod(0o755)
            for package in present:
                (Path(home) / package).mkdir(parents=True)
                (Path(home) / package / 'source.properties').write_text('Pkg.Revision=1\n')
            subprocess.run(['bash', '-e', '-c', step['run']], env={**os.environ, 'ANDROID_HOME': home}, check=True, capture_output=True)
            return calls.read_text().splitlines() if calls.exists() else []

    def test_with_both_packages_nothing_is_installed(self) -> None:
        for name in JOBS:
            with self.subTest(name):
                self.assertEqual(self.run_install(name, self.PACKAGES), [])

    def test_a_missing_package_installs_both(self) -> None:
        for name in JOBS:
            for present in ((), self.PACKAGES[:1], self.PACKAGES[1:]):
                with self.subTest(name, present=present):
                    self.assertEqual(self.run_install(name, present), ['platforms;android-36 build-tools;36.0.0'])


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
