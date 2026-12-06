"""The tests of the Rust workspace run in parts (scripts/ci/rust_test_parts.py, rust.yml's `test` job), and together the parts run every test
target once (agency#2506)."""

from __future__ import annotations

import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'rust.yml'


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / 'ci' / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


PARTS = load('rust_test_parts')


def chosen(arguments: list[str]) -> list[str]:
    """The test target names one part's arguments choose."""
    return [arguments[index + 1] for index, word in enumerate(arguments) if word == '--test']


def job_of_the_tests() -> dict:
    return yaml.safe_load(WORKFLOW.read_text())['jobs']['test']


class TheParts(unittest.TestCase):
    def setUp(self) -> None:
        self.found = PARTS.targets()
        self.parts = PARTS.parts(self.found)

    def test_the_workspace_has_test_targets_to_share_out(self) -> None:
        # A reading that found none would make the checks below agree with an empty workspace.
        self.assertGreaterEqual(len(self.found), 50)
        self.assertIn(PARTS.SPLIT, {crate for crates in self.found.values() for crate in crates})

    def test_every_test_target_is_in_exactly_one_part(self) -> None:
        names = [name for arguments in self.parts for name in chosen(arguments)]
        self.assertEqual(sorted(names), sorted(self.found), 'a name left out is a test that never runs, a name twice a test that runs twice')

    def test_the_unit_tests_are_in_exactly_one_part_and_every_part_reads_the_whole_workspace(self) -> None:
        self.assertEqual([arguments.count('--lib') for arguments in self.parts], [1] + [0] * (PARTS.PARTS - 1))
        self.assertEqual([arguments.count('--bins') for arguments in self.parts], [1] + [0] * (PARTS.PARTS - 1))
        self.assertTrue(all(arguments[0] == '--workspace' for arguments in self.parts))
        self.assertEqual(len(self.parts), PARTS.PARTS)

    def test_the_parts_after_the_first_split_the_one_crate_and_the_first_has_none_of_it(self) -> None:
        split = sorted(name for name, crates in self.found.items() if PARTS.SPLIT in crates)
        self.assertFalse(set(chosen(self.parts[0])) & set(split))
        sizes = [len(chosen(arguments)) for arguments in self.parts[1:]]
        self.assertEqual(sum(sizes), len(split))
        self.assertLessEqual(max(sizes) - min(sizes), 1, 'the binaries of the crate are shared out evenly')

    def test_each_part_after_the_first_builds_one_of_the_node_test_binaries(self) -> None:
        # agency-node's integration tests are a few large binaries (crates/agency-node/tests/node/part_*.rs, as many as
        # PARTS in crates/agency-node-test-list/build.rs): one in each part keeps the parts' builds even. A small binary
        # of its own (a test that changes the process) may go with it.
        large = [[name for name in chosen(arguments) if name.startswith('node_')] for arguments in self.parts[1:]]
        self.assertEqual([len(names) for names in large], [1] * (PARTS.PARTS - 1), large)

    def test_the_check_fails_when_cargo_reads_another_target_and_passes_when_it_reads_the_same(self) -> None:
        real = PARTS.from_cargo
        self.addCleanup(setattr, PARTS, 'from_cargo', real)
        PARTS.from_cargo = lambda: {**self.found, 'only_cargo_sees_this': {PARTS.SPLIT}}
        self.assertEqual(PARTS.main(['check']), 1)
        PARTS.from_cargo = lambda: dict(self.found)
        self.assertEqual(PARTS.main(['check']), 0)

    def test_the_script_prints_a_part_and_refuses_a_part_that_is_not_one(self) -> None:
        self.assertEqual(PARTS.main(['0']), 2)
        self.assertEqual(PARTS.main([str(PARTS.PARTS + 1)]), 2)
        self.assertEqual(PARTS.main([]), 2)


class TheReading(unittest.TestCase):
    """The test targets are read by cargo's rules (the job compares the reading with `cargo metadata`)."""

    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / 'Cargo.toml').write_text('[workspace]\nmembers = ["crates/*"]\n')

    def crate(self, name: str, manifest: str = '', files: tuple[str, ...] = ()) -> None:
        folder = self.root / 'crates' / name
        (folder / 'tests').mkdir(parents=True)
        (folder / 'Cargo.toml').write_text(f'[package]\nname = "{name}"\n{manifest}')
        for file in files:
            (folder / 'tests' / file).parent.mkdir(parents=True, exist_ok=True)
            (folder / 'tests' / file).write_text('')

    def test_a_file_a_folder_with_main_and_an_explicit_target_are_tests_and_a_module_folder_is_not(self) -> None:
        self.crate('one', '[[test]]\nname = "named"\npath = "checks/named.rs"\n', ('plain.rs', 'grouped/main.rs', 'common/mod.rs'))
        self.assertEqual(PARTS.targets(self.root), {'plain': {'one'}, 'grouped': {'one'}, 'named': {'one'}})

    def test_a_crate_that_turns_the_discovery_off_has_only_its_explicit_targets(self) -> None:
        self.crate('one', 'autotests = false\n[[test]]\nname = "named"\n', ('plain.rs',))
        self.assertEqual(PARTS.targets(self.root), {'named': {'one'}})

    def test_a_name_two_crates_share_is_in_one_part(self) -> None:
        self.crate(PARTS.SPLIT, '', ('shared.rs', 'alone.rs', 'more.rs'))
        self.crate('other', '', ('shared.rs', 'own.rs'))
        found = PARTS.targets(self.root)
        self.assertEqual(found['shared'], {PARTS.SPLIT, 'other'})
        names = [name for arguments in PARTS.parts(found) for name in chosen(arguments)]
        self.assertEqual(sorted(names), ['alone', 'more', 'own', 'shared'])


class TheWorkflow(unittest.TestCase):
    def test_the_matrix_is_every_part_from_one(self) -> None:
        self.assertEqual(job_of_the_tests()['strategy']['matrix']['part'], list(range(1, PARTS.PARTS + 1)))
        self.assertIs(job_of_the_tests()['strategy']['fail-fast'], False)

    def test_each_part_runs_the_tests_the_script_gives_it(self) -> None:
        step = next(step for step in job_of_the_tests()['steps'] if str(step.get('name', '')).startswith('Run the tests of part'))
        self.assertEqual(step['env']['PART'], '${{ matrix.part }}')
        self.assertIn('scripts/ci/rust_test_parts.py "$PART"', step['run'])
        self.assertIn('scripts/ci/nextest-retry.sh --locked "${arguments[@]}"', step['run'])

    def test_the_checks_of_the_whole_workspace_run_once_in_the_first_part(self) -> None:
        once = {step['run']: step.get('if') for step in job_of_the_tests()['steps'] if 'run' in step and step.get('if')}
        self.assertEqual(once, {
            'python3 -I -B scripts/ci/rust_test_parts.py check': 'matrix.part == 1',
            'cargo test --doc --workspace --locked': 'matrix.part == 1',
            'scripts/check-bindings.sh --workspace --lib': 'matrix.part == 1',
        })

    def test_formatting_and_clippy_run_in_a_job_of_their_own(self) -> None:
        runs = [step.get('run') for step in yaml.safe_load(WORKFLOW.read_text())['jobs']['lint']['steps']]
        self.assertIn('cargo fmt --all -- --check', runs)
        self.assertIn('cargo clippy --workspace --all-targets --locked -- -D warnings', runs)


if __name__ == '__main__':
    unittest.main()
