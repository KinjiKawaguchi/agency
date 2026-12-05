"""The runner's switch for the Rust cache (setup-rust): AGENCY_RUST_CACHE=off in a runner's environment skips the cache step, so that it is
neither restored nor saved there; unset, or any other value, keeps it."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
STEPS = yaml.safe_load((ROOT / '.github' / 'actions' / 'setup-rust' / 'action.yml').read_text())['runs']['steps']


def step(uses: str | None = None, step_id: str | None = None) -> dict:
    return next(s for s in STEPS if (uses and s.get('uses', '').startswith(uses)) or (step_id and s.get('id') == step_id))


def runner_says(value: str | None) -> str:
    """What the switch step writes to its outputs on a runner whose AGENCY_RUST_CACHE is `value` (None: not set)."""
    env = {key: val for key, val in os.environ.items() if key != 'AGENCY_RUST_CACHE'}
    if value is not None:
        env['AGENCY_RUST_CACHE'] = value
    with tempfile.NamedTemporaryFile('r') as output:
        env['GITHUB_OUTPUT'] = output.name
        subprocess.run(['bash', '-c', step(step_id='runner')['run']], env=env, check=True, capture_output=True)
        return output.read().strip()


class TheSwitch(unittest.TestCase):
    def test_off_turns_the_cache_off(self) -> None:
        self.assertEqual(runner_says('off'), 'cache=false')

    def test_unset_or_any_other_value_keeps_it(self) -> None:
        for value in (None, '', 'on', 'OFF', 'false'):
            with self.subTest(value=value):
                self.assertEqual(runner_says(value), 'cache=true')

    def test_the_cache_step_runs_only_when_the_input_and_the_runner_both_keep_it(self) -> None:
        condition = step(uses='Swatinem/rust-cache@')['if']
        self.assertEqual(condition, "inputs.cache == 'true' && steps.runner.outputs.cache == 'true'")

    def test_the_switch_comes_before_the_cache_step(self) -> None:
        ids = [s.get('id') or s.get('uses', '').split('@')[0] for s in STEPS]
        self.assertLess(ids.index('runner'), ids.index('Swatinem/rust-cache'))


if __name__ == '__main__':
    unittest.main()
