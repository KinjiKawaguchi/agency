"""The Gradle wrapper is one cache for every Gradle job, not a copy inside the cache of each (agency#2400).

The wrapper (the Gradle distribution, 149 MB) was in four entries of the repository's 10 GB; it is one entry now, restored by each job beside its dependencies. A cache is found only
by the same path, so every job that restores it names the same directory (`$HOME/.gradle/wrapper`), and its key names the properties file of the job's project: the files of the
projects are the same, so their keys are too.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
GRADLE_WORKFLOWS = ('android-client.yml', 'android-inbox.yml', 'android-protocol.yml')
CACHE_ON_MAIN = './.github/actions/cache-on-main'
# What cache-on-main is given as the key of the dependencies: the output of android-gradle-key, which holds the key (test_gradle_cache_generation.py).
GRADLE_KEY = '${{ steps.gradle-key.outputs.key }}'
WRAPPER_KEY = re.compile(r"^gradle-wrapper-\$\{\{ runner\.os \}\}-\$\{\{ runner\.arch \}\}-\$\{\{ hashFiles\('([^']+)'\) \}\}$")


def jobs_with_gradle_cache() -> list[tuple[str, str, list[dict]]]:
    """(workflow, job, its cache-on-main steps) for each job that caches Gradle's dependencies."""
    found = []
    for name in GRADLE_WORKFLOWS:
        for job, body in yaml.safe_load((WORKFLOWS / name).read_text())['jobs'].items():
            caches = [step for step in body.get('steps', []) if step.get('uses') == CACHE_ON_MAIN]
            if any(step['with']['key'] == GRADLE_KEY for step in caches):
                found.append((name, job, caches))
    return found


class TheWrapperCache(unittest.TestCase):
    def test_every_job_that_caches_gradle_restores_the_shared_wrapper_and_no_dependency_cache_holds_a_copy(self) -> None:
        jobs = jobs_with_gradle_cache()
        self.assertGreaterEqual(len(jobs), 5, 'client, two inbox jobs, mock, protocol')
        for name, job, caches in jobs:
            with self.subTest(f'{name} {job}'):
                wrappers = [step for step in caches if step['with']['key'].startswith('gradle-wrapper-')]
                self.assertEqual(len(wrappers), 1)
                # The path as written decides the entry that is found: `~/.gradle/wrapper` and `/home/runner/.gradle/wrapper` are two entries of one key.
                self.assertEqual(wrappers[0]['with']['path'], '${{ env.GRADLE_USER_HOME }}/wrapper')
                for step in caches:
                    if step['with']['key'] == GRADLE_KEY:
                        self.assertNotIn('wrapper', step['with']['path'], 'the dependencies are one entry, the wrapper another')

    def test_the_key_hashes_the_properties_file_of_the_jobs_project_and_the_files_are_the_same(self) -> None:
        files = set()
        for name, job, caches in jobs_with_gradle_cache():
            key = next(step['with']['key'] for step in caches if step['with']['key'].startswith('gradle-wrapper-'))
            found = WRAPPER_KEY.match(key)
            self.assertIsNotNone(found, f'{name} {job}: {key}')
            self.assertTrue((ROOT / found.group(1)).is_file())
            files.add(found.group(1))
        self.assertEqual({(ROOT / path).read_bytes() for path in files}.__len__(), 1, f'{sorted(files)} must have the same content, or the jobs would not share the entry')

    def test_the_jobs_that_share_the_entry_have_the_same_gradle_home_because_a_cache_is_found_by_its_path(self) -> None:
        for name in GRADLE_WORKFLOWS:
            text = (WORKFLOWS / name).read_text()
            found = re.findall(r"GRADLE_USER_HOME=%s/([^\\]+)\\n' \"([^\"]+)\"", text)
            with self.subTest(name):
                self.assertTrue(found, 'the workflow names the home of Gradle')
                self.assertTrue(all(line == ('.gradle', '$HOME') for line in found))


if __name__ == '__main__':
    unittest.main()
