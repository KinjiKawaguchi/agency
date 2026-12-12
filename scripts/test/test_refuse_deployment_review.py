"""The hook that refuses an agent's call to the endpoint that reviews a pending deployment (scripts/hooks/refuse-deployment-review.py), and the settings that wire it."""

from __future__ import annotations

import fnmatch
import importlib.util
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'hooks' / 'refuse-deployment-review.py'
SPEC = importlib.util.spec_from_file_location('refuse_deployment_review', SCRIPT)
HOOK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(HOOK)

PATH = 'repos/acme/app/actions/runs/1/pending_deployments'


def bash(command: str) -> dict:
    return {'tool_name': 'Bash', 'tool_input': {'command': command}}


def run_hook(stdin: str) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, '-I', '-B', str(SCRIPT)], input=stdin, capture_output=True, text=True)


class WhatIsRefused(unittest.TestCase):
    REFUSED = (
        f'gh api -X POST {PATH} -f state=approved -f comment=ok',
        f'gh api --method POST {PATH} --input body.json',
        f'gh api {PATH}',
        f'GH_TOKEN=x gh api -X POST "{PATH}"',
        f"curl -X POST -H 'Authorization: Bearer x' https://api.github.com/{PATH}",
        f'wget --post-data=x https://api.github.com/{PATH}',
        f'python3 -c "import urllib.request as r; r.urlopen(\'https://api.github.com/{PATH}\')"',
        f'GH api repos/acme/app/actions/runs/1/PENDING_DEPLOYMENTS -X POST',
        'gh api repos/acme/app/actions/runs/1/pending_"deployments" -X POST',
        "gh api repos/acme/app/actions/runs/1/pending_'deployments' -X POST",
        'gh api repos/acme/app/actions/runs/1/pending_\\deployments -X POST',
        f'cd /tmp && echo x | gh api -X POST {PATH} --input -',
        f'node -e "fetch(\'https://api.github.com/{PATH}\')"',
    )
    ALLOWED = (
        'gh run view 1 --repo acme/app',
        'gh api repos/acme/app/actions/runs/1',
        'gh api repos/acme/app/actions/runs/1/approvals',
        'git commit -m "docs: the owner reviews a pending deployment by hand"',
        'grep -rn pending_deployments docs scripts',
        'rg pending_deployments',
        'cat docs/releasing.md',
        'ls',
        '',
    )

    def test_each_call_that_can_reach_the_endpoint_is_refused(self) -> None:
        for command in self.REFUSED:
            with self.subTest(command):
                self.assertEqual(HOOK.refusal_of(bash(command)), HOOK.REFUSAL)

    def test_each_call_that_does_not_is_let_through(self) -> None:
        for command in self.ALLOWED:
            with self.subTest(command):
                self.assertIsNone(HOOK.refusal_of(bash(command)))

    def test_a_call_of_another_tool_is_let_through_whatever_it_holds(self) -> None:
        self.assertIsNone(HOOK.refusal_of({'tool_name': 'Read', 'tool_input': {'command': f'gh api {PATH}'}}))
        self.assertIsNone(HOOK.refusal_of({'tool_name': 'Edit', 'tool_input': {'file_path': 'docs/releasing.md', 'new_string': PATH}}))

    def test_a_bash_call_with_no_readable_command_is_refused_and_says_so(self) -> None:
        for event in ({'tool_name': 'Bash'}, {'tool_name': 'Bash', 'tool_input': {}}, {'tool_name': 'Bash', 'tool_input': {'command': 3}}, {'tool_name': 'Bash', 'tool_input': 'gh'}):
            with self.subTest(event):
                message = HOOK.refusal_of(event)
                self.assertIsNotNone(message)
                self.assertNotEqual(message, HOOK.REFUSAL)
                self.assertIn('could not be read', message)

    def test_an_event_that_is_not_an_object_is_let_through(self) -> None:
        for event in ([], 'gh', None, 3):
            with self.subTest(event):
                self.assertIsNone(HOOK.refusal_of(event))

    def test_the_refusal_names_who_reviews_and_where(self) -> None:
        for words in ('never approves or rejects', "owner's", 'web screen', 'docs/releasing.md'):
            self.assertIn(words, HOOK.REFUSAL)


class AsAProcess(unittest.TestCase):
    def test_a_refused_call_exits_with_2_and_the_message_on_standard_error(self) -> None:
        done = run_hook(json.dumps(bash(f'gh api -X POST {PATH}')))
        self.assertEqual((done.returncode, done.stdout, done.stderr.strip()), (2, '', HOOK.REFUSAL))

    def test_a_call_that_goes_on_exits_with_0_and_prints_nothing(self) -> None:
        done = run_hook(json.dumps(bash('gh run view 1')))
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, '', ''))

    def test_input_that_is_not_json_is_refused_as_a_call_that_cannot_be_read(self) -> None:
        for text in ('', 'not json', '{'):
            with self.subTest(text):
                done = run_hook(text)
                self.assertEqual(done.returncode, 2)
                self.assertIn('could not be read', done.stderr)


class TheSettingsWireIt(unittest.TestCase):
    SETTINGS = json.loads((ROOT / '.claude' / 'settings.json').read_text())

    def test_every_bash_call_goes_through_the_hook_before_it_runs(self) -> None:
        entries = self.SETTINGS['hooks']['PreToolUse']
        self.assertEqual([entry['matcher'] for entry in entries], ['Bash'])
        self.assertEqual([hook['type'] for hook in entries[0]['hooks']], ['command'])

    def test_the_command_runs_the_script_of_this_repository_and_it_refuses_when_run_so(self) -> None:
        command = self.SETTINGS['hooks']['PreToolUse'][0]['hooks'][0]['command']
        self.assertIn('$CLAUDE_PROJECT_DIR/scripts/hooks/refuse-deployment-review.py', command)
        done = subprocess.run(['sh', '-c', command], input=json.dumps(bash(f'gh api -X POST {PATH}')), capture_output=True, text=True, env={**os.environ, 'CLAUDE_PROJECT_DIR': str(ROOT)})
        self.assertEqual(done.returncode, 2, done.stderr)
        self.assertEqual(subprocess.run(['sh', '-c', command], input=json.dumps(bash('ls')), capture_output=True, text=True, env={**os.environ, 'CLAUDE_PROJECT_DIR': str(ROOT)}).returncode, 0)

    def test_a_permission_rule_denies_the_endpoint_as_well_so_that_a_hook_that_does_not_run_leaves_it_refused(self) -> None:
        self.assertEqual(self.SETTINGS['permissions']['deny'], ['Bash(gh api *pending_deployments*)', 'Bash(curl *pending_deployments*)'])

    ORDINARY = (
        'gh api repos/acme/app/pulls/7',
        'gh api repos/acme/app/actions/runs/1/jobs --paginate',
        'gh api -X PATCH repos/acme/app/issues/7 -f state=closed',
        'gh api graphql -f query=\'{ viewer { login } }\'',
        'gh api repos/acme/app/environments/apple-release',
        'curl -s https://api.github.com/repos/acme/app',
        'curl -sSL -o out.zip https://example.com/file.zip',
    )

    def test_the_permission_rules_match_the_endpoint_and_no_ordinary_gh_api_or_curl_call(self) -> None:
        rules = [rule[len('Bash('):-1] for rule in self.SETTINGS['permissions']['deny']]
        for command in (f'gh api -X POST {PATH} -f state=approved', f'curl -X POST https://api.github.com/{PATH}'):
            with self.subTest(command):
                self.assertTrue(any(fnmatch.fnmatchcase(command, rule) for rule in rules))
        for command in self.ORDINARY:
            with self.subTest(command):
                self.assertFalse(any(fnmatch.fnmatchcase(command, rule) for rule in rules))
                self.assertIsNone(HOOK.refusal_of(bash(command)))


if __name__ == '__main__':
    unittest.main()
