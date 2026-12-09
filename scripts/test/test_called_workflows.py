"""The check workflows that pr.yml calls, and the workflows that listen to pull requests (agency#1833, #1837, part of #1823)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# The checks that chose their own paths before pr.yml picked them. A pull request runs them only through pr.yml now.
CALLABLE = (
    'android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'desktop-prototype.yml', 'desktop-windows-installer.yml',
    'mutation-rust.yml', 'mutation-python.yml', 'mutation-client-protocol.yml', 'proto-kani.yml', 'tla-model.yml',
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

    def test_none_runs_on_a_pull_request_by_its_own_trigger(self) -> None:
        # pr.yml picks them, and pr-result stands for them: a run of their own would be a second run of the same check, outside the verdict.
        for name in CALLABLE:
            with self.subTest(name):
                self.assertNotIn('pull_request', triggers(load(name)))

    def test_the_workflows_that_listen_to_pull_requests_are_these(self) -> None:
        # pr.yml runs the checks pr-result stands for, and pr-advisory.yml the ones that report beside it. The others check something else and keep their own event: the criteria of the issue, the
        # report of reversals and labels, the dry runs of the release builds on their own paths, and the go of Renovate's pull requests. A new listener is a decision made here.
        listeners = {path.name for path in WORKFLOWS.glob('*.yml') if 'pull_request' in triggers(load(path.name)) or 'pull_request_target' in triggers(load(path.name))}
        self.assertEqual(listeners, {
            'pr.yml', 'pr-advisory.yml', 'criteria.yml', 'pr-changes.yml', 'release.yml', 'release-sbom.yml', 'release-android.yml', 'release-desktop.yml', 'renovate-go.yml',
        })

    def test_each_names_itself_in_its_concurrency_group(self) -> None:
        # The run of its own trigger and the call from another workflow are two runs of one pull request, and `github.workflow` is the caller's
        # name in a called one: without it they share a group and the later run cancels the earlier.
        for name in CALLABLE:
            with self.subTest(name):
                self.assertIn('github.workflow', load(name)['concurrency']['group'])

    def test_a_mutation_check_cannot_be_run_by_hand(self) -> None:
        # It judges the lines a pull request changes against its base branch: a run by hand has neither.
        for name in ('mutation-rust.yml', 'mutation-python.yml', 'mutation-client-protocol.yml'):
            with self.subTest(name):
                self.assertNotIn('workflow_dispatch', triggers(load(name)))


if __name__ == '__main__':
    unittest.main()
