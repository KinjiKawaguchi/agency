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
ACTION = yaml.safe_load((ROOT / '.github' / 'actions' / 'setup-rust' / 'action.yml').read_text())
STEPS = ACTION['runs']['steps']
PROOFS = yaml.safe_load((ROOT / '.github' / 'workflows' / 'proto-kani.yml').read_text())['jobs']['proto-kani']['steps']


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


class TheProofsCachesObeyIt(unittest.TestCase):
    """The verifier and the build of the Kani proofs (proto-kani.yml) are caches of their own, and a runner that turns the Rust cache off turns them off too: on a
    freccia runner a restore ran at about 3 MB/s, so that the 1.1 GB of the verifier would take longer than installing it (agency#2494)."""

    CACHES = ('Restore the verifier', 'Restore the build of main')

    def cache_step(self, name: str) -> dict:
        return next(s for s in PROOFS if s.get('name', '').startswith(name))

    def test_the_action_hands_the_switch_on_as_its_output(self) -> None:
        self.assertEqual(ACTION['outputs']['cache']['value'], '${{ steps.runner.outputs.cache }}')

    def test_each_cache_runs_only_where_the_runner_keeps_the_cache(self) -> None:
        setup = next(s for s in PROOFS if s.get('uses', '').startswith('./.github/actions/setup-rust'))
        for name in self.CACHES:
            with self.subTest(name):
                self.assertEqual(self.cache_step(name)['if'], f"steps.{setup['id']}.outputs.cache == 'true'")
                self.assertEqual(self.cache_step(name)['uses'], './.github/actions/cache-on-main')

    def test_the_switch_is_set_before_either_cache(self) -> None:
        names = [s.get('name') or s.get('uses') for s in PROOFS]
        switch = next(i for i, s in enumerate(PROOFS) if s.get('uses', '').startswith('./.github/actions/setup-rust'))
        for name in self.CACHES:
            self.assertLess(switch, PROOFS.index(self.cache_step(name)), names)

    def test_the_proof_step_does_not_depend_on_a_cache(self) -> None:
        # With both caches off the job installs the verifier and builds, as it did before them: nothing after them reads their outputs.
        for name in self.CACHES:
            self.assertNotIn('id', self.cache_step(name))
        text = yaml.safe_dump([s for s in PROOFS if s.get('name', '').startswith(('Install', 'Prove'))])
        self.assertNotIn('cache-hit', text)


if __name__ == '__main__':
    unittest.main()
