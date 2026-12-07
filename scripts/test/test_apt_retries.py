"""The apt configuration that .github/actions/apt-retries writes: failed fetches are tried again, and a fetch that stalls is cut off so that it can be."""
from __future__ import annotations

import re
import subprocess
import unittest
from pathlib import Path

import yaml

ACTION = Path(__file__).resolve().parents[2] / '.github' / 'actions' / 'apt-retries' / 'action.yml'


def configuration() -> dict[str, str]:
    """The lines the step writes into apt.conf.d, run through `printf` as the step runs them, as option and value."""
    step = yaml.safe_load(ACTION.read_text())['runs']['steps'][0]
    command = step['run'].split(' | ')[0]
    written = subprocess.run(['bash', '-c', command], capture_output=True, text=True, check=True).stdout
    return dict(re.findall(r'^(\S+) "([^"]*)";$', written, re.MULTILINE))


class AptRetries(unittest.TestCase):
    def test_a_failed_fetch_is_tried_five_times(self) -> None:
        self.assertEqual(configuration()['Acquire::Retries'], '5')

    def test_a_stalled_fetch_is_cut_off_after_30_seconds_on_http_and_https(self) -> None:
        # Without a timeout a stalled download holds the job until its time limit (a 10 minute e2e job was lost to one on the mirror).
        self.assertEqual({key: value for key, value in configuration().items() if key.endswith('Timeout')}, {'Acquire::http::Timeout': '30', 'Acquire::https::Timeout': '30'})

    def test_the_file_keeps_its_name_for_the_rule_that_workflows_take_it_from_the_action(self) -> None:
        self.assertIn('tee /etc/apt/apt.conf.d/80-retries', ACTION.read_text())


if __name__ == '__main__':
    unittest.main()
