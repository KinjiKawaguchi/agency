"""A Gradle or plugin bump does not carry the previous generation into the saved Gradle caches (agency#3927).

The Gradle caches of the Android jobs restore by prefix, so that a change of a Gradle file starts from the entry before it. A restored entry is saved again with everything it held, and
after a bump that is the previous Gradle version's directory (960 MB) or the previous plugin's transforms (570 MB), which nothing reads: the caches passed the repository's budget.
The key now starts with the generation, which is the Gradle version and the plugin versions, and the prefix a run restores by is that start: the entry of another generation does not match.
"""
from __future__ import annotations

import hashlib
import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
GRADLE_WORKFLOWS = ('android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'mutation-kotlin.yml')
CACHE_ON_MAIN = './.github/actions/cache-on-main'
HASH = r"\$\{\{ hashFiles\(([^)]*)\) \}\}"
KEY = re.compile(rf"^android-(inbox|protocol)-gradle-\$\{{\{{ runner\.os \}}\}}-\$\{{\{{ runner\.arch \}}\}}-{HASH}-{HASH}$")
PREFIX = re.compile(rf"^android-(inbox|protocol)-gradle-\$\{{\{{ runner\.os \}}\}}-\$\{{\{{ runner\.arch \}}\}}-{HASH}-$")
GENERATION = {
    'inbox': ('android/gradle/wrapper/gradle-wrapper.properties', 'android/build.gradle.kts'),
    'protocol': ('android/protocol-probe/gradle/wrapper/gradle-wrapper.properties', 'android/protocol-probe/build.gradle.kts'),
}


def files(expression: str) -> tuple[str, ...]:
    return tuple(part.strip().strip("'") for part in expression.split(','))


def gradle_caches() -> list[tuple[str, str, dict]]:
    """(workflow, job, the `with` of each cache step that holds Gradle's dependencies)."""
    found = []
    for name in GRADLE_WORKFLOWS:
        for job, body in yaml.safe_load((WORKFLOWS / name).read_text())['jobs'].items():
            for step in body.get('steps', []):
                if step.get('uses') == CACHE_ON_MAIN and re.match(r'android-\w+-gradle-', step['with']['key']):
                    found.append((name, job, step['with']))
    return found


def hash_files(contents: dict[str, bytes], names: tuple[str, ...]) -> str:
    """What hashFiles computes, in effect: one digest of the contents of the files, in order of their names."""
    digest = hashlib.sha256()
    for name in sorted(names):
        digest.update(hashlib.sha256(contents[name]).digest())
    return digest.hexdigest()


def prefix_of(kind: str, contents: dict[str, bytes]) -> str:
    return f'android-{kind}-gradle-' + hash_files(contents, GENERATION[kind]) + '-'


def version_in(pattern: bytes, text: bytes) -> bytes:
    found = re.search(pattern, text)
    if found is None:
        raise AssertionError(f'{pattern!r} is not in the file')
    return found.group(1)


def tree() -> dict[str, bytes]:
    return {name: (ROOT / name).read_bytes() for names in GENERATION.values() for name in names}


class TheGenerationStartsTheKey(unittest.TestCase):
    def test_every_job_that_restores_gradles_dependencies_restores_by_the_prefix_of_its_generation_and_saves_under_it(self) -> None:
        caches = gradle_caches()
        self.assertGreaterEqual(len(caches), 5, 'compose-inbox, compose-previews, mock-webview, the client job, the mutation job and the protocol job')
        for name, job, with_ in caches:
            with self.subTest(f'{name} {job}'):
                key = KEY.match(with_['key'])
                lines = with_['restore-keys'].strip().splitlines()
                restore = PREFIX.match(lines[0])
                if key is None or restore is None:
                    self.fail(f"the key or the prefix is not led by the generation: {with_['key']} / {with_['restore-keys']}")
                self.assertEqual(restore.group(1), key.group(1))
                self.assertEqual(files(restore.group(2)), files(key.group(2)), 'the key is saved under the prefix that is restored by')
                kind = key.group(1)
                broad = f'android-{kind}-gradle-${{{{ runner.os }}}}-${{{{ runner.arch }}}}-'
                gated = f"${{{{ github.ref != 'refs/heads/main' && format('android-{kind}-gradle-{{0}}-{{1}}-', runner.os, runner.arch) || '' }}}}"
                # The run of main that saves restores the entry of its own generation and no other. A run that saves nothing falls back to any generation, since what it restores is not saved
                # again: until main has saved the new one, a pull request starts from the entry before and not from nothing (Maven Central answers 429 to a cold build).
                saves = with_.get('save') != 'false'
                self.assertEqual(lines[1:], [gated if saves else broad], f'a job that saves: {saves}')
                # Two files and no module's own build file: a change of one dependency leaves the prefix as it is, and the entry before it is restored.
                self.assertEqual(files(key.group(2)), GENERATION[key.group(1)])

    def test_the_generation_is_the_gradle_version_and_the_plugin_versions_of_the_project(self) -> None:
        for kind, names in GENERATION.items():
            wrapper, build = (ROOT / name for name in names)
            with self.subTest(kind):
                self.assertRegex(wrapper.read_text(), r'distributionUrl=.*gradle-\d+\.\d+(\.\d+)?-bin\.zip')
                self.assertRegex(build.read_text(), r'id\("com\.android\.application"\) version "\d+\.\d+\.\d+"')

    def test_a_gradle_bump_or_a_plugin_bump_does_not_restore_the_entry_before_it(self) -> None:
        before = tree()
        for kind, (wrapper, build) in GENERATION.items():
            version = version_in(rb'gradle-(\d+\.\d+\.\d+)-bin', before[wrapper])
            plugin = version_in(rb'"com\.android\.application"\) version "(\d+\.\d+\.\d+)"', before[build])
            gradle_bump = {**before, wrapper: before[wrapper].replace(version, b'0.0.1')}
            plugin_bump = {**before, build: before[build].replace(plugin, b'0.0.1')}
            saved_before = prefix_of(kind, before) + 'f' * 64
            with self.subTest(kind):
                self.assertTrue(saved_before.startswith(prefix_of(kind, before)), 'the next run of the same generation restores it')
                self.assertFalse(saved_before.startswith(prefix_of(kind, gradle_bump)))
                self.assertFalse(saved_before.startswith(prefix_of(kind, plugin_bump)))


if __name__ == '__main__':
    unittest.main()
