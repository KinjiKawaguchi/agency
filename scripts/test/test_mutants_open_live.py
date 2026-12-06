"""What the real cargo-mutants judges in the second pass of scripts/ci/mutants-in-diff.sh.

The second pass judges again, by the tests of the whole workspace, the mutants that the tests of their crate let through, and it has to judge
exactly those: the ones of the shard, and no other. `--iterate` with `--shard` does not do that (cargo-mutants takes away what an earlier run caught
before it cuts the list into shards, so the slice of a shard is made again from a shorter list), so the pass selects the mutants by name
(scripts/ci/mutants_open.py). This runs both passes with the cargo-mutants on the PATH, on the two-crate workspace of
scripts/test/mutants-second-pass/ cut into two shards, and compares what the second pass judged with what the first left open. It runs where
cargo-mutants is installed (the plan of the Rust mutation run) and is skipped elsewhere.

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_open_live.py
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import mutants_open as mo  # noqa: E402

FIXTURE = pathlib.Path(__file__).resolve().parent / 'mutants-second-pass'
SHARDS = 2


def copy_workspace(destination: pathlib.Path) -> None:
    """The fixture's sources end in `.txt`, so that no Rust check takes them for code of this workspace."""
    for source in FIXTURE.rglob('*.txt'):
        target = destination / source.relative_to(FIXTURE).with_suffix('')
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)


def judged_names(outcomes_path: pathlib.Path) -> list[str]:
    outcomes = json.loads(outcomes_path.read_text(encoding='utf-8'))
    return [o['scenario']['Mutant']['name'] for o in outcomes['outcomes'] if isinstance(o['scenario'], dict)]


@unittest.skipUnless(shutil.which('cargo-mutants') and shutil.which('cargo'), 'cargo-mutants is not installed')
class TheSecondPassJudgesWhatTheFirstLeftOpen(unittest.TestCase):
    def mutants(self, workspace: pathlib.Path, output: pathlib.Path, *options: str) -> None:
        environment = {**os.environ, 'CARGO_TARGET_DIR': str(workspace / 'target')}
        # 0 and 2 are "every mutant caught" and "a mutant survived": both are an answer.
        result = subprocess.run(['cargo', 'mutants', '--no-shuffle', '--output', str(output), *options], cwd=workspace, env=environment,
                                capture_output=True, text=True)
        self.assertIn(result.returncode, (0, 2), result.stdout + result.stderr)

    def test_each_shard_judges_again_its_own_open_mutants_and_no_others(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            workspace = pathlib.Path(folder)
            copy_workspace(workspace)
            opened_by_shard = []
            for shard in range(SHARDS):
                first = workspace / f'first-{shard}'
                self.mutants(workspace, first, '--test-workspace=false', '--shard', f'{shard}/{SHARDS}')
                opened = mo.open_names(json.loads((first / 'mutants.out' / 'outcomes.json').read_text(encoding='utf-8')))
                self.assertGreater(len(opened), 0, f'the fixture leaves nothing open in shard {shard}')
                second = workspace / f'second-{shard}'
                self.mutants(workspace, second, '--test-workspace=true', *mo.option_lines(opened))
                self.assertEqual(sorted(judged_names(second / 'mutants.out' / 'outcomes.json')), sorted(opened))
                opened_by_shard.append(set(opened))
            self.assertFalse(opened_by_shard[0] & opened_by_shard[1], 'a mutant is in two shards')


if __name__ == '__main__':
    unittest.main()
