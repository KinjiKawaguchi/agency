"""The check workflows that a pull request runs by its own paths and that another workflow can call (agency#1833, part of #1823)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# The checks that choose their own paths. Each is called by another workflow as well as run by its own trigger, until the pull request
# workflow calls them and the own triggers go.
CALLABLE = (
    'android-client.yml', 'android-inbox.yml', 'android-protocol.yml', 'desktop-prototype.yml', 'desktop-windows-installer.yml',
    'mutation-rust.yml', 'mutation-web.yml', 'proto-kani.yml', 'tla-model.yml',
)
# The ones whose own pull request trigger has gone: pr.yml runs the desktop's Linux checks, and its Windows checks and installer run off pull
# requests (desktop-windows.yml). A trigger of their own would run them a second time on each pull request.
CALLED_ONLY_ON_PULL_REQUESTS = ('desktop-prototype.yml', 'desktop-windows-installer.yml')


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

    def test_each_still_runs_on_its_own_pull_request_paths(self) -> None:
        for name in set(CALLABLE) - set(CALLED_ONLY_ON_PULL_REQUESTS):
            with self.subTest(name):
                document = load(name)
                self.assertIn('pull_request', triggers(document))
                self.assertTrue(document[True]['pull_request']['paths'])

    def test_the_desktop_checks_run_on_a_pull_request_only_when_pr_yml_calls_them(self) -> None:
        for name in CALLED_ONLY_ON_PULL_REQUESTS:
            with self.subTest(name):
                self.assertNotIn('pull_request', triggers(load(name)))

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
