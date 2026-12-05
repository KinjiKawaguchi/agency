"""The check workflows that choose their own paths and that another workflow can call (agency#1833, part of #1823)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# The checks that choose their own paths and are called by pr.yml (the paths they judge are pinned in test_areas_run_once.py).
CALLABLE = (
    'android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'desktop-prototype.yml', 'desktop-windows-installer.yml',
    'mutation-rust.yml', 'mutation-web.yml', 'proto-kani.yml', 'tla-model.yml',
)


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> set[str]:
    # YAML 1.1 reads the key `on` as the boolean True.
    return set(document.get(True) or document.get('on'))


class CalledWorkflowsTest(unittest.TestCase):
    def test_each_path_chosen_check_can_be_called(self) -> None:
        for name in CALLABLE:
            with self.subTest(name):
                self.assertIn('workflow_call', triggers(load(name)))

    def test_each_names_itself_in_its_concurrency_group(self) -> None:
        # The run of its own trigger and the call from another workflow are two runs of one pull request, and `github.workflow` is the caller's
        # name in a called one: without it they share a group and the later run cancels the earlier.
        for name in CALLABLE:
            with self.subTest(name):
                self.assertIn('github.workflow', load(name)['concurrency']['group'])

    def test_a_mutation_check_cannot_be_run_by_hand(self) -> None:
        # It judges the lines a pull request changes against its base branch: a run by hand has neither.
        for name in ('mutation-rust.yml', 'mutation-web.yml'):
            with self.subTest(name):
                self.assertNotIn('workflow_dispatch', triggers(load(name)))


if __name__ == '__main__':
    unittest.main()
