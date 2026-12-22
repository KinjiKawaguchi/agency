"""The key of the shared Gradle caches is computed in one action, and a Gradle or plugin bump does not carry the previous generation into the saved cache (agency#3557, agency#3927).

The Gradle caches of the Android jobs restore by prefix, so that a change of a Gradle file starts from the entry before it. A restored entry is saved again with everything it held, and after a
bump that is the previous Gradle version's directory (960 MB) or the previous plugin's transforms (570 MB), which nothing reads: the caches passed the repository's budget. The key starts with
the generation, which is the Gradle version and the plugin versions, and the run of main that saves restores the entry of its own generation by that prefix only.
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
WORKFLOWS = ROOT / '.github' / 'workflows'
ACTION = ROOT / '.github' / 'actions' / 'android-gradle-key' / 'action.yml'
USES = './.github/actions/android-gradle-key'
CACHE_ON_MAIN = './.github/actions/cache-on-main'
GRADLE_WORKFLOWS = ('android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'mutation-kotlin.yml')
# The files of the generation of each project: the wrapper's properties and the build file that names the plugins.
GENERATION = {
    'inbox': ('android/gradle/wrapper/gradle-wrapper.properties', 'android/build.gradle.kts'),
    'protocol': ('android/protocol-probe/gradle/wrapper/gradle-wrapper.properties', 'android/protocol-probe/build.gradle.kts'),
}


def key_step() -> dict:
    steps = yaml.safe_load(ACTION.read_text())['runs']['steps']
    return next(step for step in steps if step.get('id') == 'key')


def hash_files(expression: str) -> tuple[str, ...]:
    """The files of the hashFiles(...) calls of an expression, in order of the calls."""
    return tuple(name for call in re.findall(r'hashFiles\(([^)]*)\)', expression) for name in re.findall(r"'([^']+)'", call))


def files_of(variable: str, project: str) -> tuple[str, ...]:
    """The files that the expression of `variable` in the action's `env` hashes for `project`: the call before `||` is the protocol's, the one after it the inbox's."""
    protocol, inbox = key_step()['env'][variable].split('||')
    return hash_files(protocol if project == 'protocol' else inbox)


def jobs_that_cache() -> list[tuple[str, str, dict, dict]]:
    """(workflow, job, the step that computes the key, the cache step that reads it)."""
    found = []
    for name in GRADLE_WORKFLOWS:
        for job, body in yaml.safe_load((WORKFLOWS / name).read_text())['jobs'].items():
            steps = body.get('steps', [])
            for at, step in enumerate(steps):
                if step.get('uses') == CACHE_ON_MAIN and step['with'].get('key') == '${{ steps.gradle-key.outputs.key }}':
                    keys = [earlier for earlier in steps[:at] if earlier.get('id') == 'gradle-key']
                    assert len(keys) == 1, (name, job)
                    found.append((name, job, keys[0], step))
    return found


def hash_of(contents: dict[str, bytes], names: tuple[str, ...]) -> str:
    """What hashFiles computes, in effect: one digest of the contents of the files, in order of their names."""
    digest = hashlib.sha256()
    for name in sorted(names):
        digest.update(hashlib.sha256(contents[name]).digest())
    return digest.hexdigest()


def prefix_of(project: str, contents: dict[str, bytes]) -> str:
    return f'android-{project}-gradle-Linux-X64-' + hash_of(contents, GENERATION[project]) + '-'


def version_in(pattern: bytes, text: bytes) -> bytes:
    found = re.search(pattern, text)
    if found is None:
        raise AssertionError(f'{pattern!r} is not in the file')
    return found.group(1)


def parse_output(written: str) -> dict[str, str]:
    """The values in a GITHUB_OUTPUT file: `name=value` lines and `name<<DELIMITER` blocks that end at the delimiter."""
    values: dict[str, str] = {}
    lines = iter(written.splitlines())
    for line in lines:
        if '<<' in line.split('=')[0]:
            name, delimiter = line.split('<<', 1)
            block = []
            for inner in lines:
                if inner == delimiter:
                    break
                block.append(inner)
            values[name] = '\n'.join(block)
        elif '=' in line:
            name, value = line.split('=', 1)
            values[name] = value
    return values


def run_action(project: str, saves: str, ref: str, generation: str = 'g' * 64, files: str = 'f' * 64) -> tuple[int, dict[str, str]]:
    """Runs the script of the action as the runner does, and reads what it wrote to GITHUB_OUTPUT: the key and the restore-keys."""
    with tempfile.TemporaryDirectory() as folder:
        output = Path(folder) / 'output'
        output.write_text('')
        env = {'PATH': os.environ['PATH'], 'PROJECT': project, 'SAVES': saves, 'PLATFORM': 'Linux-X64', 'GENERATION': generation, 'FILES': files, 'GITHUB_REF': ref, 'GITHUB_OUTPUT': str(output)}
        status = subprocess.run(['bash', '-c', key_step()['run']], env=env, capture_output=True, text=True).returncode
        written = output.read_text()
    return status, parse_output(written)


class TheKeyIsComputedInOnePlace(unittest.TestCase):
    def test_no_workflow_writes_a_key_of_the_gradle_dependencies(self) -> None:
        for name in GRADLE_WORKFLOWS:
            with self.subTest(name):
                self.assertNotRegex((WORKFLOWS / name).read_text(), r'android-(inbox|protocol)-gradle-', 'the key is in the action')

    def test_every_job_that_caches_gradles_dependencies_takes_its_key_from_the_action_and_says_whether_it_saves(self) -> None:
        jobs = jobs_that_cache()
        self.assertEqual(len(jobs), 7, 'compose-inbox, compose-previews, mock-webview, notices-emulator, the client job, the mutation job, the probe')
        for name, job, key, cache in jobs:
            with self.subTest(f'{name} {job}'):
                self.assertEqual(key['uses'], USES)
                self.assertEqual(cache['with']['restore-keys'], '${{ steps.gradle-key.outputs.restore-keys }}')
                self.assertEqual(cache['with']['path'], '${{ env.GRADLE_USER_HOME }}/caches')
                # The job that saves on main is the one whose cache step does not say `save: 'false'`, and only it tells the action so.
                saves = cache['with'].get('save') != 'false'
                # compose-inbox is three shards: the cache step and the key say `${{ matrix.saves }}`, and test_android_inbox_workflow.py has one shard say 'true'.
                self.assertEqual((key.get('with') or {}).get('saves') in ('true', '${{ matrix.saves }}'), saves)
                self.assertEqual((key.get('with') or {}).get('project', 'inbox'), 'protocol' if name == 'android-protocol.yml' else 'inbox')
                self.assertEqual(key.get('if'), cache.get('if'), 'a job that skips the cache does not compute its key')

    def test_one_job_of_each_project_saves_the_entry(self) -> None:
        saving = [(name, job) for name, job, _, cache in jobs_that_cache() if cache['with'].get('save') != 'false']
        self.assertEqual(saving, [('android-inbox.yml', 'compose-inbox'), ('android-protocol.yml', 'native-protocol-16k')])

    def test_the_files_the_key_reads_exist_and_the_generation_is_the_gradle_version_and_the_plugin_versions(self) -> None:
        for project, names in GENERATION.items():
            with self.subTest(project):
                self.assertEqual(files_of('GENERATION', project), names)
                wrapper, build = (ROOT / name for name in names)
                self.assertRegex(wrapper.read_text(), r'distributionUrl=.*gradle-\d+\.\d+(\.\d+)?-bin\.zip')
                self.assertRegex(build.read_text(), r'id\("com\.android\.application"\) version "\d+\.\d+\.\d+"')
                content = files_of('FILES', project)
                self.assertIn(names[0], content, 'the rest of the key hashes the wrapper properties too')
                for pattern in content:
                    self.assertTrue(list(ROOT.glob(pattern)), f'{pattern} matches no file, so the key would not read it')

    def test_the_key_of_the_shared_entry_reads_the_workflow_whose_fetch_steps_decide_what_it_holds(self) -> None:
        # The entry is saved once per key. The fetch steps for the WebView tests came in with no change of the Gradle files, so the key stayed and the entry saved before them never held the
        # tests' dependencies: mock-webview fetched them from Maven Central on every run and a 429 reddened it (agency#2400).
        workflow = '.github/workflows/android-inbox.yml'
        self.assertIn(workflow, files_of('FILES', 'inbox'))
        steps = yaml.safe_load((ROOT / workflow).read_text())['jobs']['compose-inbox']['steps']
        self.assertTrue(any(step.get('name', '').startswith('Fetch what the previews need') for step in steps), 'the fetch steps are in the workflow the key reads')


class AGradleOrPluginBumpDoesNotCarryTheGenerationBefore(unittest.TestCase):
    def tree(self) -> dict[str, bytes]:
        return {name: (ROOT / name).read_bytes() for names in GENERATION.values() for name in names}

    def test_a_gradle_bump_or_a_plugin_bump_changes_the_prefix_so_that_the_entry_before_does_not_match(self) -> None:
        before = self.tree()
        for project, (wrapper, build) in GENERATION.items():
            version = version_in(rb'gradle-(\d+\.\d+\.\d+)-bin', before[wrapper])
            plugin = version_in(rb'"com\.android\.application"\) version "(\d+\.\d+\.\d+)"', before[build])
            gradle_bump = {**before, wrapper: before[wrapper].replace(version, b'0.0.1')}
            plugin_bump = {**before, build: before[build].replace(plugin, b'0.0.1')}
            saved_before = prefix_of(project, before) + 'f' * 64
            with self.subTest(project):
                self.assertTrue(saved_before.startswith(prefix_of(project, before)), 'the next run of the same generation restores it')
                self.assertFalse(saved_before.startswith(prefix_of(project, gradle_bump)))
                self.assertFalse(saved_before.startswith(prefix_of(project, plugin_bump)))

    def test_the_run_of_main_that_saves_restores_its_own_generation_and_no_other(self) -> None:
        for project in GENERATION:
            with self.subTest(project):
                status, written = run_action(project, 'true', 'refs/heads/main')
                self.assertEqual(status, 0)
                self.assertEqual(written['key'], f'android-{project}-gradle-Linux-X64-{"g" * 64}-{"f" * 64}')
                self.assertEqual(written['restore-keys'], f'android-{project}-gradle-Linux-X64-{"g" * 64}-')

    def test_a_run_that_saves_nothing_falls_back_to_the_entry_of_any_generation(self) -> None:
        # What it restores is not saved again, so until main has saved the new generation it starts from the entry before and not from nothing (Maven Central answers 429 to a cold build).
        for saves, ref, why in (('true', 'refs/pull/9/merge', 'a pull request'), ('true', 'refs/heads/train/x', 'a train'), ('false', 'refs/heads/main', 'a job that only restores, on main'),
                                ('false', 'refs/pull/9/merge', 'a job that only restores')):
            with self.subTest(why):
                status, written = run_action('inbox', saves, ref)
                self.assertEqual(status, 0)
                self.assertEqual(written['restore-keys'].splitlines(), [f'android-inbox-gradle-Linux-X64-{"g" * 64}-', 'android-inbox-gradle-Linux-X64-'])

    def test_a_project_that_is_neither_or_a_hash_that_is_empty_fails_the_step(self) -> None:
        self.assertNotEqual(run_action('other', 'true', 'refs/heads/main')[0], 0)
        self.assertNotEqual(run_action('inbox', 'true', 'refs/heads/main', generation='')[0], 0)
        self.assertNotEqual(run_action('inbox', 'true', 'refs/heads/main', files='')[0], 0)


if __name__ == '__main__':
    unittest.main()
