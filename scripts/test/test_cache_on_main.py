"""The caches that only main saves (agency#2400): a pull request and a train restore them, and a copy for each of them filled the repository's 10 GB."""

from __future__ import annotations

import posixpath
import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
ACTION = yaml.safe_load((ROOT / '.github' / 'actions' / 'cache-on-main' / 'action.yml').read_text())
WORKFLOWS = ROOT / '.github' / 'workflows'
ANDROID = ('android-inbox.yml', 'android-protocol.yml')
SAVES = 'actions/cache@'
RESTORES = 'actions/cache/restore@'


class TheAction(unittest.TestCase):
    def test_a_run_of_main_saves_and_every_other_run_only_restores(self) -> None:
        saving, restoring = ACTION['runs']['steps']
        self.assertEqual((saving['if'], restoring['if']), ("github.ref == 'refs/heads/main' && inputs.save != 'false'", "github.ref != 'refs/heads/main' || inputs.save == 'false'"))
        self.assertEqual(ACTION['inputs']['save']['default'], 'true', 'a job saves on main unless it says it only restores')
        self.assertTrue(saving['uses'].startswith(SAVES))
        self.assertTrue(restoring['uses'].startswith(RESTORES))

    def test_both_steps_get_the_same_path_key_and_fallbacks(self) -> None:
        saving, restoring = ACTION['runs']['steps']
        for name in ('path', 'key', 'restore-keys'):
            with self.subTest(name):
                self.assertEqual(saving['with'][name], restoring['with'][name])
                self.assertEqual(saving['with'][name], '${{ inputs.%s }}' % name)

    def test_both_are_pinned_to_the_same_commit(self) -> None:
        saving, restoring = ACTION['runs']['steps']
        self.assertEqual(saving['uses'].split('@')[1], restoring['uses'].split('@')[1])


class TheWorkflows(unittest.TestCase):
    def test_no_workflow_or_action_saves_a_cache_of_its_own(self) -> None:
        for path in [*WORKFLOWS.glob('*.yml'), *(ROOT / '.github' / 'actions').glob('*/action.yml')]:
            if path.parent.name == 'cache-on-main':
                continue
            with self.subTest(path.name):
                self.assertNotRegex(path.read_text(), r'uses: actions/cache(/save)?@')
                # A step that only restores saves nothing; it is pinned to the commit cache-on-main restores with (test_compose_inbox_native.py reads what it restores).
                for pin in re.findall(r'uses: actions/cache/restore@(\S+)', path.read_text()):
                    self.assertEqual(pin, ACTION['runs']['steps'][1]['uses'].split('@')[1])

    def test_the_android_jobs_cache_the_directory_cargo_builds_into(self) -> None:
        checkout, runner_temp = '/work/repo/repo', '/work/_temp'
        for name in ANDROID:
            text = (WORKFLOWS / name).read_text()
            workspaces = re.search(r'workspaces: (.+)', text).group(1)
            root, target = (part.strip() for part in workspaces.split('->'))
            cached = posixpath.normpath(posixpath.join(checkout, root, target))
            built = re.search(r"CARGO_TARGET_DIR=%s(/\S+?)\\n", text).group(1)
            with self.subTest(name):
                self.assertEqual(cached, runner_temp + built)
                self.assertIn('shared-key: android-native', text)
                blocks = [part.split('\n      - ')[0] for part in text.split('setup-rust')[1:]]
                restoring = [block for block in blocks if 'shared-key: android-native' in block]
                self.assertTrue(restoring)
                for block in restoring:
                    self.assertNotIn("cache: 'false'", block, 'the block that names the cache restores it')


def steps_of(document: dict) -> list[dict]:
    """Every step of a workflow's jobs or of a composite action."""
    jobs = (document.get('jobs') or {}).values()
    return [step for job in jobs for step in job.get('steps') or []] + list((document.get('runs') or {}).get('steps') or [])


def saves_off_main(step: dict) -> str | None:
    """Why a step saves a cache from any ref, a pull request's merge ref included; None when it does not.

    The steps that are allowed are the ones that save in a run of main only: cache-on-main, Swatinem/rust-cache with a `save-if` on main, and setup-rust,
    which hands `save-cache` to its cache step, and that step saves only when the value is `main` and the run is on main.
    """
    uses, given = step.get('uses', ''), step.get('with') or {}
    if re.match(r'actions/cache(/save)?@', uses):
        return 'actions/cache saves on every ref: use ./.github/actions/cache-on-main'
    if re.match(r'actions/setup-(java|node|python|go|dotnet)@', uses) and str(given.get('cache', 'false')).lower() not in ('false', ''):
        return f"{uses.split('@')[0]} with `cache: {given['cache']}` saves in its post step on every ref: cache the files with ./.github/actions/cache-on-main"
    if uses.startswith('gradle/actions/'):
        return 'the Gradle actions save the Gradle home on every ref unless told otherwise: cache the files with ./.github/actions/cache-on-main'
    if uses.startswith('Swatinem/rust-cache@') and "github.ref == 'refs/heads/main'" not in str(given.get('save-if', '')):
        return "Swatinem/rust-cache needs `save-if` with github.ref == 'refs/heads/main'"
    return None


class NoCacheIsSavedFromAPullRequestRef(unittest.TestCase):
    """A copy of a cache for each pull request's merge ref filled the repository (agency#2400): a workflow that can save one fails here."""

    def test_no_step_of_a_workflow_or_an_action_saves_off_main(self) -> None:
        paths = [*WORKFLOWS.glob('*.yml'), *(ROOT / '.github' / 'actions').glob('*/action.yml')]
        self.assertGreater(len(paths), 40, 'the workflows and actions are read')
        found = [f'{path.parent.name if path.name == "action.yml" else path.name}: {step.get("name") or step.get("uses")}: {why}'
                 for path in paths if path.parent.name != 'cache-on-main'
                 for step in steps_of(yaml.safe_load(path.read_text()))
                 if (why := saves_off_main(step))]
        self.assertEqual(found, [])

    def test_the_rule_sees_each_way_to_save(self) -> None:
        pin = '@0000000000000000000000000000000000000000'
        for step in (
            {'uses': 'actions/cache' + pin},
            {'uses': 'actions/cache/save' + pin},
            {'uses': 'actions/setup-java' + pin, 'with': {'cache': 'gradle'}},
            {'uses': 'actions/setup-node' + pin, 'with': {'cache': 'npm'}},
            {'uses': 'gradle/actions/setup-gradle' + pin},
            {'uses': 'Swatinem/rust-cache' + pin},
            {'uses': 'Swatinem/rust-cache' + pin, 'with': {'save-if': "${{ github.ref != 'refs/heads/main' }}"}},
        ):
            with self.subTest(step):
                self.assertIsNotNone(saves_off_main(step))

    def test_the_rule_lets_through_what_saves_on_main_only_or_not_at_all(self) -> None:
        pin = '@0000000000000000000000000000000000000000'
        for step in (
            {'uses': './.github/actions/cache-on-main'},
            {'uses': 'actions/cache/restore' + pin},
            {'uses': 'actions/setup-java' + pin, 'with': {'distribution': 'temurin'}},
            {'uses': 'actions/setup-java' + pin, 'with': {'cache': 'false'}},
            {'uses': 'actions/setup-node' + pin},
            {'uses': 'Swatinem/rust-cache' + pin, 'with': {'save-if': "${{ github.ref == 'refs/heads/main' }}"}},
            {'run': 'echo cache: gradle'},
        ):
            with self.subTest(step):
                self.assertIsNone(saves_off_main(step))

    def test_the_gradle_jobs_restore_a_cache_that_main_saves(self) -> None:
        steps = steps_of(yaml.safe_load((WORKFLOWS / 'android-client.yml').read_text()))
        self.assertEqual([step['uses'] for step in steps if step.get('uses', '').startswith('./.github/actions/cache-on-main')], ['./.github/actions/cache-on-main'] * 2, 'the dependencies and the wrapper')
        self.assertEqual([step for step in steps if 'cache' in (step.get('with') or {})], [], 'setup-java keeps no cache of its own')


if __name__ == '__main__':
    unittest.main()
