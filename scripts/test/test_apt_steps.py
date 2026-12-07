"""Every step that runs apt has the hosted runner's apt set up and a time limit (agency#2400).

The archive the runner reads first answered at about 1 MB/s while the country mirror answered at 20 MB/s or more, and a job that installed system packages waited
minutes for them or was cancelled at its time limit (e2e, then desktop-prototype / inbox for 22 minutes). `.github/actions/apt-setup` puts the fast mirror first, retries a
failed fetch and cuts off a stalled one; the step that runs apt has a limit of its own. A job in a container has no such list and no checkout when its first step runs, so it
passes the same options to apt itself.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
SETUP = './.github/actions/apt-setup'
APT = re.compile(r'(?:^|[\s;&|(])(?:sudo\s+)?(?:timeout\s+\S+\s+)?(?:sudo\s+)?apt(?:-get)?\s+(?:-\S+\s+(?:\S+\s+)?)*?(?:install|update)\b', re.MULTILINE)
OPTIONS = ('Acquire::Retries', 'Acquire::http::Timeout')


def runs_apt(step: dict) -> bool:
    return bool(APT.search(step.get('run', '')))


def has_limit(step: dict, in_action: bool) -> bool:
    """`timeout-minutes` on a workflow step; a composite action's step takes no such key, so each apt command there runs under `timeout`."""
    if not in_action:
        return isinstance(step.get('timeout-minutes'), int) and step['timeout-minutes'] <= 10
    commands = [line for line in step['run'].splitlines() if APT.search(line)]
    return all(re.search(r'\btimeout\s+\d+', line) for line in commands)


def is_linux_only(step: dict) -> bool:
    return "runner.os == 'Linux'" in str(step.get('if', '')) or "runner.environment == 'github-hosted'" in str(step.get('if', ''))


def problems_of_steps(where: str, steps: list[dict], *, in_action: bool, container: bool, runs_on: str) -> list[str]:
    found = []
    for at, step in enumerate(steps):
        if step.get('uses') == SETUP and '${{' in runs_on and not is_linux_only(step):
            found.append(f'{where}: apt-setup on a runner that may not be Linux needs `if: runner.os == \'Linux\'`')
        if not runs_apt(step):
            continue
        label = f"{where}: step {step.get('name') or at + 1}"
        if not has_limit(step, in_action):
            found.append(f'{label} runs apt with no time limit' + (' (`timeout N` on each apt command)' if in_action else ' (`timeout-minutes` of at most 10)'))
        if container:
            if not all(option in step['run'] for option in OPTIONS):
                found.append(f'{label} runs apt in a container without {" and ".join(OPTIONS)}')
        elif not any(earlier.get('uses') == SETUP for earlier in steps[:at]):
            found.append(f'{label} runs apt before {SETUP}')
    return found


def problems() -> list[str]:
    found = []
    for path in sorted((ROOT / '.github' / 'workflows').glob('*.yml')):
        for name, job in (yaml.safe_load(path.read_text()).get('jobs') or {}).items():
            found += problems_of_steps(f'{path.name} {name}', job.get('steps') or [], in_action=False, container='container' in job, runs_on=str(job.get('runs-on', '')))
    for path in sorted((ROOT / '.github' / 'actions').glob('*/action.yml')):
        if path.parent.name != 'apt-setup':
            found += problems_of_steps(f'{path.parent.name} action', yaml.safe_load(path.read_text())['runs']['steps'], in_action=True, container=False, runs_on='')
    return found


class EveryAptStep(unittest.TestCase):
    def test_no_step_of_a_workflow_or_an_action_runs_apt_without_the_setup_and_a_time_limit(self) -> None:
        self.assertEqual(problems(), [])

    def test_the_rule_finds_the_steps_that_run_apt_in_the_files_so_that_it_does_not_pass_by_finding_none(self) -> None:
        count = sum(runs_apt(step) for path in (ROOT / '.github' / 'workflows').glob('*.yml') for job in (yaml.safe_load(path.read_text()).get('jobs') or {}).values()
                    for step in job.get('steps') or [])
        self.assertGreaterEqual(count, 7, 'desktop-prototype (2), desktop-mutants, release-desktop, desktop-captures, release (2)')


class TheRule(unittest.TestCase):
    ok = {'name': 'i', 'timeout-minutes': 5, 'run': 'sudo apt-get update\nsudo apt-get install -y x'}

    def check(self, steps: list[dict], **kwargs) -> list[str]:
        return problems_of_steps('w', steps, in_action=kwargs.pop('in_action', False), container=kwargs.pop('container', False), runs_on=kwargs.pop('runs_on', 'ubuntu-latest'))

    def test_a_step_after_the_setup_with_a_limit_is_fine(self) -> None:
        self.assertEqual(self.check([{'uses': SETUP}, self.ok]), [])

    def test_a_step_before_the_setup_or_with_none_is_found(self) -> None:
        self.assertEqual(len(self.check([self.ok, {'uses': SETUP}])), 1)
        self.assertEqual(len(self.check([self.ok])), 1)

    def test_a_step_with_no_limit_or_a_long_one_is_found(self) -> None:
        for limit in ({}, {'timeout-minutes': 30}):
            with self.subTest(limit=limit):
                step = {key: value for key, value in self.ok.items() if key != 'timeout-minutes'} | limit
                self.assertEqual(len(self.check([{'uses': SETUP}, step])), 1)

    def test_a_container_step_needs_the_options_and_the_limit_in_place_of_the_setup(self) -> None:
        step = {'timeout-minutes': 5, 'run': 'apt-get -o Acquire::Retries=5 -o Acquire::http::Timeout=30 install --yes x'}
        self.assertEqual(self.check([step], container=True), [])
        self.assertEqual(len(self.check([{**step, 'run': 'apt-get install --yes x'}], container=True)), 1)

    def test_an_apt_command_with_options_before_the_verb_is_found(self) -> None:
        self.assertTrue(runs_apt({'run': 'apt-get -o Acquire::Retries=5 install --yes lintian'}))
        self.assertTrue(runs_apt({'run': 'sudo apt install -y x'}))
        self.assertFalse(runs_apt({'run': 'echo "apt-get is not run here"; apt-cache policy x'}))

    def test_in_an_action_each_apt_command_runs_under_timeout(self) -> None:
        self.assertEqual(self.check([{'uses': SETUP}, {'run': 'timeout 300 sudo apt-get install -y x'}], in_action=True), [])
        self.assertEqual(len(self.check([{'uses': SETUP}, {'run': 'sudo apt-get install -y x'}], in_action=True)), 1)

    def test_the_setup_on_a_matrix_of_runners_is_for_linux_only(self) -> None:
        self.assertEqual(len(self.check([{'uses': SETUP}], runs_on='${{ matrix.os }}')), 1)
        self.assertEqual(self.check([{'uses': SETUP, 'if': "runner.os == 'Linux'"}], runs_on='${{ matrix.os }}'), [])


if __name__ == '__main__':
    unittest.main()
