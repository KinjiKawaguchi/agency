"""The guide's steps for the macOS daemon on a real Mac (macos-daemon.yml, launchd-daemon.sh): where they run, what they may do, and that they are the guide's own."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SCRIPT = ROOT / 'scripts' / 'test' / 'launchd-daemon.sh'
GUIDES = {'docs/install.md': '### Run it as a daemon (macOS)', 'docs/install.ja.md': '### デーモンとして動かす（macOS）'}
# What the reader fills in, as the script fills it in.
FILLED = {'<your id>': 'try', '<your name>': 'Try', '<あなたの id>': 'try', '<あなたの名前>': 'Try'}
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import pr_areas  # noqa: E402


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def one_line_each(text: str) -> list[str]:
    """The lines of a shell text, a continued line joined and every run of spaces made one."""
    return [' '.join(line.split()) for line in text.replace('\\\n', ' ').splitlines() if line.strip()]


def daemon_section(guide: str) -> str:
    return (ROOT / guide).read_text().split(GUIDES[guide] + '\n', 1)[1].split('\n### ', 1)[0]


def guide_commands(guide: str) -> list[str]:
    """The commands of the daemon's section: those of its `sh` blocks, and those of its table."""
    section = daemon_section(guide)
    blocks = re.findall(r'^ *```sh\n(.*?)^ *```$', section, re.M | re.S)
    table = [cell.replace('\\|', '|') for row in section.splitlines() if row.startswith('| ') for cell in re.findall(r'`(sudo launchctl [^`]+)`', row)]
    commands = [line for block in blocks for line in one_line_each(block)] + table
    for blank, value in FILLED.items():
        commands = [command.replace(blank, value) for command in commands]
    return commands


class TheStepsOfTheGuide(unittest.TestCase):
    def test_the_script_runs_every_command_of_the_guide_as_it_is(self) -> None:
        ran = one_line_each(SCRIPT.read_text())
        commands = guide_commands('docs/install.md')
        self.assertGreater(len(commands), 15, 'the section was not read')
        for command in commands:
            with self.subTest(command):
                self.assertIn(command, ran)

    def test_both_guides_give_the_same_commands(self) -> None:
        self.assertEqual(guide_commands('docs/install.md'), guide_commands('docs/install.ja.md'))

    def test_the_script_looks_the_number_up_as_the_guide_says_and_the_account_gets_that_number(self) -> None:
        for guide in GUIDES:
            with self.subTest(guide):
                lookups = re.findall(r'`(dscl \. -search [^`]+ (\d+))`', daemon_section(guide))
                self.assertEqual(len(lookups), 2)
                (number,) = {number for _, number in lookups}
                self.assertTrue(450 <= int(number) <= 499, number)
                for lookup, _ in lookups:
                    self.assertIn(f'{{ {lookup}; }}', SCRIPT.read_text())
                commands = '\n'.join(guide_commands(guide))
                self.assertIn(f'dseditgroup -o create -i {number} ', commands)
                self.assertIn(f' -UID {number} -GID {number} ', commands)

    def test_the_guide_names_the_binary_by_its_whole_path_wherever_the_account_runs_it(self) -> None:
        # `sudo` looks for a bare name on the reader's PATH, and finds the binary in a home that the account may not look into.
        for guide in GUIDES:
            with self.subTest(guide):
                ran = re.findall(r'sudo -u _agency -H (?:env \S+ )?(\S*agency)\b', daemon_section(guide))
                self.assertGreaterEqual(len(ran), 3)
                self.assertEqual(set(ran), {'/usr/local/agency/bin/agency'})

    def test_the_script_changes_nothing_on_a_machine_that_is_not_githubs(self) -> None:
        for environment in ({}, {'RUNNER_ENVIRONMENT': 'self-hosted'}):
            with self.subTest(environment):
                ran = subprocess.run(['bash', str(SCRIPT)], capture_output=True, text=True, env={'PATH': os.environ['PATH'], **environment})
                self.assertEqual(ran.returncode, 1)
                self.assertIn('runs only on a Mac that GitHub hosts', ran.stderr)
                self.assertEqual(ran.stdout, '')

    def test_the_script_asks_where_it_runs_before_it_does_anything(self) -> None:
        text = SCRIPT.read_text()
        code = [line for line in text.splitlines() if line.strip() and not line.startswith('#')]
        self.assertEqual(code[0], 'set -euo pipefail')
        self.assertTrue(code[1].startswith('cd '))
        self.assertIn('RUNNER_ENVIRONMENT', code[2])


class TheWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.document = load('macos-daemon.yml')
        self.job = self.document['jobs']['daemon']

    def test_it_runs_when_called_and_by_hand_only(self) -> None:
        # YAML 1.1 reads the key `on` as the boolean True.
        self.assertEqual(set(self.document.get(True) or self.document['on']), {'workflow_call', 'workflow_dispatch'})

    def test_it_runs_on_a_mac_of_github_with_a_time_limit_and_reads_the_repository_only(self) -> None:
        self.assertEqual(set(self.document['jobs']), {'daemon'})
        self.assertEqual(self.job['runs-on'], 'macos-26')
        self.assertLessEqual(self.job['timeout-minutes'], 15)
        self.assertEqual(self.document['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', self.job)

    def test_it_has_no_secret_no_token_no_cache_and_no_action_but_the_checkout(self) -> None:
        text = (WORKFLOWS / 'macos-daemon.yml').read_text()
        for word in ('secrets', 'github.token', 'GITHUB_TOKEN', 'cache', '${{'):
            self.assertNotIn(word, text)
        (checkout,) = [step for step in self.job['steps'] if 'uses' in step]
        self.assertRegex(checkout['uses'], r'^actions/checkout@[0-9a-f]{40}$')
        self.assertEqual(checkout['with'], {'persist-credentials': False})

    def test_the_release_is_held_to_its_sum_before_it_is_unpacked(self) -> None:
        (step,) = [step for step in self.job['steps'] if 'VERSION' in step.get('env', {})]
        self.assertRegex(step['env']['SHA256'], r'^[0-9a-f]{64}$')
        run = step['run']
        self.assertTrue(run.startswith('set -euo pipefail\n'))
        self.assertLess(run.index('curl '), run.index('shasum -a 256 -c'))
        self.assertLess(run.index('shasum -a 256 -c'), run.index('tar xzf'))

    def test_it_runs_both_tests_of_the_launchd_script(self) -> None:
        lines = [line for step in self.job['steps'] for line in step.get('run', '').splitlines()]
        self.assertIn('scripts/test/launchd-plist.sh', lines)
        self.assertEqual(lines[-1], 'scripts/test/launchd-daemon.sh')


class TheArea(unittest.TestCase):
    def test_a_pull_request_runs_it_when_the_picker_says_so_and_its_verdict_does_not_wait_for_it(self) -> None:
        jobs = load('pr-advisory.yml')['jobs']
        self.assertEqual(jobs['area-macos-daemon'], {
            'needs': 'pick-advisory',
            'if': "needs.pick-advisory.outputs.macos-daemon == 'true'",
            'uses': './.github/workflows/macos-daemon.yml',
        })
        self.assertEqual(jobs['pick-advisory']['outputs']['macos-daemon'], '${{ steps.pick.outputs.macos-daemon }}')
        areas = pr_areas.read_areas(WORKFLOWS)
        self.assertEqual(areas.advisory['macos-daemon'], ('area-macos-daemon',))
        self.assertNotIn('macos-daemon', areas.judged)


if __name__ == '__main__':
    unittest.main()
