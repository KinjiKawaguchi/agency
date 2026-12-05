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
        self.assertEqual((saving['if'], restoring['if']), ("github.ref == 'refs/heads/main'", "github.ref != 'refs/heads/main'"))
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
                self.assertNotRegex(path.read_text(), r'uses: actions/cache(/restore|/save)?@')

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
                self.assertNotIn("cache: 'false'", text.split('setup-rust')[1].split('\n      - ')[0])


if __name__ == '__main__':
    unittest.main()
