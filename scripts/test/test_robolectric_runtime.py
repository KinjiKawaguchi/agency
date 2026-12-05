"""The Android runtime of the Robolectric tests (a jar of Maven Central) comes from a cache keyed by its version, not from a download in every run.

compose-inbox fetched the jar from Maven Central in each run, and Central answers a runner address that asks too often with HTTP 429, so a run failed on a
download no code of ours decides. The job now restores the jar from a cache of its own, fetches it only on a miss, checks it on every run against the sha256
pinned in android/gradle/robolectric-sdk.sha256 (with -ProbolectricSdkDir Gradle does not resolve the jar, so its own checks do not cover it), and hands the
directory to Gradle as -ProbolectricSdkDir. This test holds the parts that must stay in step: one version in both modules and in the pin, the property read by
both, and the order and the commands of the steps.
"""

from __future__ import annotations

import hashlib
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
MODULES = [ROOT / 'android' / 'app' / 'build.gradle.kts', ROOT / 'android' / 'inbox' / 'build.gradle.kts']
JOB = yaml.safe_load((ROOT / '.github' / 'workflows' / 'android-inbox.yml').read_text())['jobs']['compose-inbox']
STEPS = {step.get('id') or step.get('name'): step for step in JOB['steps']}
ORDER = [step.get('id') or step.get('name') for step in JOB['steps']]
VERSION_STEP, CACHE_STEP = 'robolectric-version', 'robolectric-cache'
FETCH_STEP = 'Fetch the Robolectric runtime that is not cached'
POINT_STEP = 'Check the Robolectric runtime against its pinned checksum and point the tests at it'
PIN = ROOT / 'android' / 'gradle' / 'robolectric-sdk.sha256'
GRADLE_STEPS = [name for name in ORDER if isinstance(name, str) and (name.startswith('Build and test') or name.startswith('Compare the Compose'))]


def run_step(name: str, directory: Path, workspace: Path = ROOT, **environment: str) -> subprocess.CompletedProcess:
    env = {**os.environ, 'GRADLE_USER_HOME': str(directory), 'GITHUB_OUTPUT': str(directory / 'output'), 'GITHUB_ENV': str(directory / 'env'),
           'GITHUB_STEP_SUMMARY': str(directory / 'summary'), **environment}
    return subprocess.run(['bash', '-c', STEPS[name]['run']], cwd=workspace, env=env, capture_output=True, text=True, check=False)


class TheVersion(unittest.TestCase):
    def test_both_modules_pin_one_version_and_the_job_reads_it_from_them(self) -> None:
        pinned = {match for module in MODULES for match in re.findall(r'robolectricSdk\("org\.robolectric:android-all-instrumented:([^"]+)"\)', module.read_text())}
        self.assertEqual(len(pinned), 1, pinned)
        with tempfile.TemporaryDirectory() as directory:
            result = run_step(VERSION_STEP, Path(directory))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((Path(directory) / 'output').read_text(), f'version={next(iter(pinned))}\n')

    def test_modules_that_pin_two_versions_stop_the_job(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            for module, version in zip(MODULES, ('1-a', '2-b')):
                target = Path(directory) / module.relative_to(ROOT)
                target.parent.mkdir(parents=True)
                target.write_text(f'    robolectricSdk("org.robolectric:android-all-instrumented:{version}")\n')
            env = {**os.environ, 'GITHUB_OUTPUT': str(Path(directory) / 'output')}
            result = subprocess.run(['bash', '-c', STEPS[VERSION_STEP]['run']], cwd=directory, env=env, capture_output=True, text=True, check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse((Path(directory) / 'output').exists())

    def test_the_cache_is_keyed_by_the_version(self) -> None:
        self.assertEqual(STEPS[CACHE_STEP]['with']['key'], 'robolectric-sdk-${{ steps.robolectric-version.outputs.version }}')


class TheSteps(unittest.TestCase):
    def test_the_cache_comes_before_the_fetch_and_both_before_the_gradle_steps(self) -> None:
        self.assertEqual(ORDER.index(VERSION_STEP) + 1, ORDER.index(CACHE_STEP))
        self.assertLess(ORDER.index(CACHE_STEP), ORDER.index(FETCH_STEP))
        self.assertLess(ORDER.index(FETCH_STEP), ORDER.index(POINT_STEP))
        self.assertTrue(GRADLE_STEPS)
        for name in GRADLE_STEPS:
            self.assertLess(ORDER.index(POINT_STEP), ORDER.index(name))

    def test_the_fetch_runs_only_on_a_miss(self) -> None:
        self.assertNotIn('if', STEPS[FETCH_STEP])
        self.assertIn('sha256sum --check --strict --quiet', STEPS[FETCH_STEP]['run'])
        self.assertIn('set -euo pipefail', STEPS[FETCH_STEP]['run'])
        self.assertIn('curl --fail ', STEPS[FETCH_STEP]['run'], 'curl retries a refusal (HTTP 429) only when it counts it as a failure')

    def test_the_cache_and_the_steps_use_one_directory_whose_path_is_the_same_on_every_runner(self) -> None:
        # A cache is found only by the key and the same paths: runner.temp is /home/runner/work/_temp on a hosted runner and elsewhere on freccia, so a cache
        # saved on one was not found on the other. GRADLE_USER_HOME is the same path on both (the Gradle cache is shared the same way).
        self.assertEqual(STEPS[CACHE_STEP]['with']['path'], '${{ env.GRADLE_USER_HOME }}/robolectric-sdk')
        for name in (FETCH_STEP, POINT_STEP):
            self.assertIn('directory="$GRADLE_USER_HOME/robolectric-sdk"', STEPS[name]['run'])
            self.assertNotIn('RUNNER_TEMP', STEPS[name]['run'])

    def test_the_check_has_no_condition_so_a_hit_and_a_miss_are_both_checked(self) -> None:
        self.assertNotIn('if', STEPS[POINT_STEP])
        self.assertIn('sha256sum --check --strict', STEPS[POINT_STEP]['run'])


def workspace_with(directory: Path, jar_content: str, pin_content: str | None) -> tuple[Path, Path]:
    """A workspace holding the pin, and the directory the cache keeps with the jar in it."""
    workspace = directory / 'workspace'
    (workspace / 'android' / 'gradle').mkdir(parents=True)
    if pin_content is not None:
        (workspace / 'android' / 'gradle' / 'robolectric-sdk.sha256').write_text(pin_content)
    jar = directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar'
    jar.parent.mkdir()
    jar.write_text(jar_content)
    return workspace, jar


def pin_of(content: str, name: str = 'android-all-instrumented-9-x.jar') -> str:
    return f'{hashlib.sha256(content.encode()).hexdigest()}  {name}\n'


class TheChecksum(unittest.TestCase):
    def check(self, jar_content: str, pin_content: str | None, **environment: str) -> tuple[subprocess.CompletedProcess, Path]:
        directory = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: subprocess.run(['rm', '-rf', str(directory)], check=False))
        workspace, jar = workspace_with(directory, jar_content, pin_content)
        result = run_step(POINT_STEP, directory, workspace, VERSION='9-x', CACHE_HIT='true', **environment)
        return result, directory

    def test_the_jar_that_matches_the_pin_passes_and_the_directory_is_handed_to_gradle(self) -> None:
        result, directory = self.check('jar', pin_of('jar'))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((directory / 'env').read_text(), f'ORG_GRADLE_PROJECT_robolectricSdkDir={directory / "robolectric-sdk"}\n')
        self.assertIn('checked against the pinned checksum: from the cache, no request to Maven Central', (directory / 'summary').read_text())

    def test_a_jar_that_is_not_the_pinned_one_stops_the_job_before_gradle_runs(self) -> None:
        result, directory = self.check('another jar', pin_of('jar'))
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((directory / 'env').exists())

    def test_a_missing_or_empty_jar_stops_the_job(self) -> None:
        for content in (None, ''):
            with self.subTest(content=content):
                directory = Path(tempfile.mkdtemp())
                self.addCleanup(lambda d=directory: subprocess.run(['rm', '-rf', str(d)], check=False))
                workspace, jar = workspace_with(directory, 'jar', pin_of('jar'))
                if content is None:
                    jar.unlink()
                else:
                    jar.write_text(content)
                result = run_step(POINT_STEP, directory, workspace, VERSION='9-x', CACHE_HIT='true')
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((directory / 'env').exists())

    def test_a_pin_that_is_missing_or_not_one_line_or_names_another_version_stops_the_job(self) -> None:
        pinned = pin_of('jar')
        for label, pin in (('missing', None), ('two lines', pinned + pinned), ('empty', ''), ('another version', pin_of('jar', 'android-all-instrumented-8-y.jar'))):
            with self.subTest(label):
                result, directory = self.check('jar', pin)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((directory / 'env').exists())

    def test_the_pin_of_the_repository_names_the_jar_of_the_version_the_modules_pin(self) -> None:
        pinned = {match for module in MODULES for match in re.findall(r'robolectricSdk\("org\.robolectric:android-all-instrumented:([^"]+)"\)', module.read_text())}
        self.assertEqual(re.fullmatch(r'[0-9a-f]{64}  android-all-instrumented-(.+)\.jar\n', PIN.read_text()).group(1), next(iter(pinned)))


FAKE_CURL = """#!/bin/bash
# Stands for curl: answers the n-th request as the plan says (fail, wrong or right), and writes the requested url to a log.
output=""; url=""
while [ $# -gt 0 ]; do case "$1" in --output) output="$2"; shift 2;; -*) shift;; *) url="$1"; shift;; esac; done
count=$(($(cat "$FAKE_DIRECTORY/count" 2>/dev/null || echo 0) + 1)); echo "$count" > "$FAKE_DIRECTORY/count"; echo "$url" >> "$FAKE_DIRECTORY/urls"
case "$(printf '%s' "$FAKE_PLAN" | cut -d, -f"$count")" in fail) exit 22;; wrong) printf 'wrong jar' > "$output";; right) printf 'jar' > "$output";; *) exit 99;; esac
"""


class TheFetch(unittest.TestCase):
    def fetch(self, plan: str, existing: str | None = None, pin: str | None = None) -> tuple[subprocess.CompletedProcess, Path]:
        directory = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: subprocess.run(['rm', '-rf', str(directory)], check=False))
        workspace = directory / 'workspace'
        (workspace / 'android' / 'gradle').mkdir(parents=True)
        (workspace / 'android' / 'gradle' / 'robolectric-sdk.sha256').write_text(pin if pin is not None else pin_of('jar'))
        if existing is not None:
            cached = directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar'
            cached.parent.mkdir()
            cached.write_text(existing)
        (directory / 'bin').mkdir()
        (directory / 'bin' / 'curl').write_text(FAKE_CURL)
        (directory / 'bin' / 'curl').chmod(0o755)
        result = run_step(FETCH_STEP, directory, workspace, VERSION='9-x', FAKE_PLAN=plan, FAKE_DIRECTORY=str(directory), PATH=f'{directory / "bin"}:{os.environ["PATH"]}')
        return result, directory

    def test_an_existing_pinned_jar_skips_curl(self) -> None:
        result, directory = self.fetch('fail', existing='jar')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((directory / 'urls').exists())
        self.assertEqual((directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').read_text(), 'jar')

    def test_central_is_asked_first_and_nothing_else_when_it_serves_the_pinned_jar(self) -> None:
        result, directory = self.fetch('right')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((directory / 'urls').read_text().splitlines(), ['https://repo.maven.apache.org/maven2/org/robolectric/android-all-instrumented/9-x/android-all-instrumented-9-x.jar'])
        self.assertEqual((directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').read_text(), 'jar')

    def test_a_refusal_of_central_goes_to_the_mirror(self) -> None:
        result, directory = self.fetch('fail,right')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len((directory / 'urls').read_text().splitlines()), 2)
        self.assertTrue((directory / 'urls').read_text().splitlines()[1].startswith('https://maven-central.storage-download.googleapis.com/maven2/org/robolectric/'))
        self.assertEqual((directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').read_text(), 'jar')

    def test_a_jar_that_is_not_the_pinned_one_is_not_taken_from_either_and_stops_the_job(self) -> None:
        for plan in ('wrong,wrong', 'fail,wrong', 'fail,fail', 'wrong,fail'):
            with self.subTest(plan):
                result, directory = self.fetch(plan)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(len((directory / 'urls').read_text().splitlines()), 2)
                self.assertFalse((directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').exists(), 'a jar that is not the pinned one is removed')

    def test_a_matching_pin_reports_that_no_repository_served_its_jar(self) -> None:
        result, _ = self.fetch('wrong,wrong')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('no repository served the jar that the pin names', result.stdout)

    def test_a_pin_for_another_version_reports_the_version_update(self) -> None:
        result, _ = self.fetch('wrong,wrong', pin=pin_of('jar', 'android-all-instrumented-8-y.jar'))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('the pin names another version', result.stdout)
        self.assertIn('set it to the sha256 that Maven Central publishes for android-all-instrumented-9-x.jar', result.stdout)

    def test_a_wrong_jar_from_central_is_replaced_by_the_pinned_one_of_the_mirror(self) -> None:
        result, directory = self.fetch('wrong,right')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((directory / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').read_text(), 'jar')


class TheModules(unittest.TestCase):
    def test_each_module_reads_the_property_and_resolves_the_jar_only_without_it(self) -> None:
        for module in MODULES:
            with self.subTest(module=module.parent.name):
                text = module.read_text()
                self.assertIn('providers.gradleProperty("robolectricSdkDir")', text)
                present = text.index('if (sdkDirectory.isPresent)')
                otherwise = text.index('} else {', present)
                self.assertLess(present, text.index('sdkDirectory.get()'))
                self.assertLess(text.index('sdkDirectory.get()'), otherwise)
                self.assertLess(otherwise, text.index('robolectricSdk.singleFile.parent'))
                self.assertLess(otherwise, text.index('test.inputs.files(robolectricSdk)'))


if __name__ == '__main__':
    unittest.main()
