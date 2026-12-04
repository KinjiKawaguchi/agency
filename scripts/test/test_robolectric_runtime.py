"""The Android runtime of the Robolectric tests (a jar of Maven Central) comes from a cache keyed by its version, not from a download in every run.

compose-inbox fetched the jar from Maven Central in each run, and Central answers a runner address that asks too often with HTTP 429, so a run failed on a
download no code of ours decides. The job now restores the jar from a cache of its own, fetches it (and checks it against Central's checksum) only on a miss, and
hands the directory to Gradle as -ProbolectricSdkDir. This test holds the parts that must stay in step: one version in both modules, the property read by both,
and the order and the commands of the steps.
"""

from __future__ import annotations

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
FETCH_STEP, POINT_STEP = 'Fetch the Robolectric runtime that is not cached', 'Point the tests at the Robolectric runtime'
GRADLE_STEPS = [name for name in ORDER if isinstance(name, str) and (name.startswith('Build and test') or name.startswith('Compare the Compose'))]


def run_step(name: str, directory: Path, **environment: str) -> subprocess.CompletedProcess:
    env = {**os.environ, 'RUNNER_TEMP': str(directory), 'GITHUB_OUTPUT': str(directory / 'output'), 'GITHUB_ENV': str(directory / 'env'),
           'GITHUB_STEP_SUMMARY': str(directory / 'summary'), **environment}
    return subprocess.run(['bash', '-c', STEPS[name]['run']], cwd=ROOT, env=env, capture_output=True, text=True, check=False)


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

    def test_the_fetch_runs_only_on_a_miss_and_checks_the_checksum_central_publishes(self) -> None:
        self.assertEqual(STEPS[FETCH_STEP]['if'], "steps.robolectric-cache.outputs.cache-hit != 'true'")
        script = STEPS[FETCH_STEP]['run']
        self.assertIn('set -euo pipefail', script)
        self.assertIn('"$url.sha256"', script)
        self.assertIn('sha256sum --check', script)

    def test_the_tests_are_pointed_at_the_directory_that_the_cache_keeps(self) -> None:
        self.assertEqual(STEPS[CACHE_STEP]['with']['path'], '${{ runner.temp }}/robolectric-sdk')
        with tempfile.TemporaryDirectory() as directory:
            jar = Path(directory) / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar'
            jar.parent.mkdir()
            jar.write_text('jar')
            result = run_step(POINT_STEP, Path(directory), VERSION='9-x', CACHE_HIT='true')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((Path(directory) / 'env').read_text(), f'ORG_GRADLE_PROJECT_robolectricSdkDir={jar.parent}\n')
            self.assertIn('from the cache, no request to Maven Central', (Path(directory) / 'summary').read_text())

    def test_a_missing_or_empty_jar_stops_the_job_before_gradle_runs(self) -> None:
        for content in (None, ''):
            with self.subTest(content=content), tempfile.TemporaryDirectory() as directory:
                (Path(directory) / 'robolectric-sdk').mkdir()
                if content is not None:
                    (Path(directory) / 'robolectric-sdk' / 'android-all-instrumented-9-x.jar').write_text(content)
                result = run_step(POINT_STEP, Path(directory), VERSION='9-x', CACHE_HIT='true')
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((Path(directory) / 'env').exists())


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
