"""A desktop capture step never starts an app on a display that is between server generations (agency#3342).

Each capture step runs one `xvfb-run` display and starts many apps on it, one after another. By default the X server starts a new
generation each time its last client leaves, and a client that connects meanwhile is dropped: the app panics with "Failed to initialize
X11 client" before drawing. With `-noreset` the display, once it answers (xvfb-run starts the step only after the server says it is
ready), keeps answering for the whole step. Measured on one busy CPU: 341 of 1,500 connections in a row refused without it, none with it.
"""
from __future__ import annotations

import shlex
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'desktop-captures.yml'


def xvfb_commands() -> list[list[str]]:
    """Every `xvfb-run` command line of the workflow's steps, split as the shell would."""
    steps = [step for job in yaml.safe_load(WORKFLOW.read_text())['jobs'].values() for step in job['steps']]
    lines = [line for step in steps for line in str(step.get('run', '')).splitlines()]
    return [shlex.split(line) for line in lines if 'xvfb-run' in line]


def server_args(words: list[str]) -> list[str]:
    after = words[words.index('xvfb-run') + 1:]
    return shlex.split(after[after.index('-s') + 1]) if '-s' in after else []


class CaptureDisplay(unittest.TestCase):
    def test_every_capture_display_keeps_its_server_generation(self):
        commands = xvfb_commands()
        self.assertEqual(len(commands), 3, 'the rendering, the sign-in and the talk steps')
        for words in commands:
            self.assertIn('-noreset', server_args(words), shlex.join(words))

    def test_the_servers_own_log_goes_with_the_captures(self):
        for words in xvfb_commands():
            after = words[words.index('xvfb-run') + 1:]
            self.assertIn('-e', after, shlex.join(words))
            self.assertTrue(after[after.index('-e') + 1].startswith('artifacts/'), shlex.join(words))


if __name__ == '__main__':
    unittest.main()
