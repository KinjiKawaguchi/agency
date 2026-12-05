"""The groups the Kani proofs run in, and that they name exactly the harnesses of the protocol crate (agency#2484)."""

from __future__ import annotations

import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'proto-kani.yml'


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / 'ci' / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


GROUPS = load('kani_groups')

SOURCE = '''
use super::*;

// #[kani::proof] in a comment names nothing
fn helper() {}

#[kani::proof]
#[kani::unwind(10)]
#[kani::stub(a::b, c)]
fn first_harness() {
    let _ = 1;
}

#[kani::proof_for_contract(thing)]
pub fn second_harness() {}

#[cfg(test)]
fn not_a_harness() {}
'''

SUMMARY = 'Manual Harness Summary:\nComplete - {passed} successfully verified harnesses, {failed} failures, {total} total.\n'


def run(*arguments: str, stdin: str = '') -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'kani_groups.py'), *arguments], input=stdin, capture_output=True, text=True, check=False)


class TheCrateAndTheGroupsTest(unittest.TestCase):
    def test_the_groups_name_exactly_the_harnesses_the_crate_writes(self) -> None:
        self.assertEqual(GROUPS.problems(GROUPS.groups_of(), GROUPS.harnesses_of()), [])

    def test_the_crate_has_harnesses_for_the_groups_to_name(self) -> None:
        # A reading that found none would make the check above agree with an empty file.
        self.assertGreaterEqual(len(GROUPS.harnesses_of()), 5)

    def test_the_check_of_the_job_passes_on_this_tree(self) -> None:
        self.assertEqual(run('check').returncode, 0)

    def test_the_workflow_has_a_job_for_each_group_and_each_job_checks_the_groups(self) -> None:
        job = yaml.safe_load(WORKFLOW.read_text())['jobs']['proto-kani']
        self.assertEqual(sorted(job['strategy']['matrix']['group']), sorted(GROUPS.groups_of()))
        self.assertIn('python3 -I -B scripts/ci/kani_groups.py check', [step.get('run') for step in job['steps']])
        self.assertIs(job['strategy']['fail-fast'], False)

    def test_each_group_is_run_through_its_arguments_and_judged_by_its_output(self) -> None:
        job = yaml.safe_load(WORKFLOW.read_text())['jobs']['proto-kani']
        proof = next(step for step in job['steps'] if step.get('env', {}).get('GROUP') == '${{ matrix.group }}')['run']
        for line in ('set -o pipefail', 'kani_groups.py harness-args "$GROUP"', 'kani_groups.py verified "$GROUP"', '"${harnesses[@]}"'):
            self.assertIn(line, proof)
        self.assertNotIn('--harness proofs::', proof)

    def test_the_arguments_of_a_group_are_a_harness_flag_before_each_name(self) -> None:
        for group, members in GROUPS.groups_of().items():
            with self.subTest(group):
                result = run('harness-args', group)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.split('\n')[:-1], [word for member in members for word in ('--harness', member)])


class ReadingTheSourcesTest(unittest.TestCase):
    def test_a_harness_is_the_function_after_its_proof_attribute_whatever_attributes_sit_between(self) -> None:
        self.assertEqual(GROUPS.harnesses_in(SOURCE), ['first_harness', 'second_harness'])

    def test_a_file_is_the_module_it_stands_for(self) -> None:
        sources = Path('/crate/src')
        self.assertEqual(GROUPS.module_of(sources / 'proofs' / 'succession.rs', sources), 'proofs::succession')
        self.assertEqual(GROUPS.module_of(sources / 'proofs' / 'mod.rs', sources), 'proofs')
        self.assertEqual(GROUPS.module_of(sources / 'lib.rs', sources), 'lib')

    def test_the_harnesses_of_a_tree_are_qualified_by_their_files_and_sorted(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            sources = Path(directory)
            (sources / 'proofs').mkdir()
            (sources / 'proofs' / 'b.rs').write_text(SOURCE)
            (sources / 'proofs' / 'mod.rs').write_text('#[kani::proof]\nfn root_one() {}\n')
            (sources / 'plain.rs').write_text('fn nothing() {}\n')
            self.assertEqual(GROUPS.harnesses_of(sources), ['proofs::b::first_harness', 'proofs::b::second_harness', 'proofs::root_one'])


class WhatIsWrongWithTheGroupsTest(unittest.TestCase):
    WRITTEN = ['proofs::a::one', 'proofs::a::two', 'proofs::b::three']

    def problems(self, groups: dict[str, list[str]]) -> list[str]:
        return GROUPS.problems(groups, self.WRITTEN)

    def test_groups_that_name_each_harness_once_are_fine(self) -> None:
        self.assertEqual(self.problems({'x': ['proofs::a::one', 'proofs::a::two'], 'y': ['proofs::b::three']}), [])

    def test_a_harness_no_group_names_would_not_run(self) -> None:
        self.assertEqual(self.problems({'x': ['proofs::a::one', 'proofs::a::two']}), ['a harness no group names, so it would not run: proofs::b::three'])

    def test_a_name_that_is_no_harness_is_found(self) -> None:
        found = self.problems({'x': ['proofs::a::one', 'proofs::a::two', 'proofs::b::three', 'proofs::b::gone']})
        self.assertEqual(found, ['named by no harness of the crate: proofs::b::gone'])

    def test_a_harness_named_twice_is_found_once(self) -> None:
        found = self.problems({'x': ['proofs::a::one', 'proofs::a::two'], 'y': ['proofs::a::two', 'proofs::b::three']})
        self.assertEqual(found, ['named more than once: proofs::a::two'])

    def test_an_empty_group_is_found(self) -> None:
        found = self.problems({'x': ['proofs::a::one', 'proofs::a::two', 'proofs::b::three'], 'empty': []})
        self.assertEqual(found, ['group empty has no harness'])

    def test_a_name_that_is_part_of_another_harnesss_path_would_select_both(self) -> None:
        written = ['proofs::a::unit_is_root', 'proofs::a::agent_unit_is_root']
        groups = {'x': ['proofs::a::unit_is_root', 'proofs::a::agent_unit_is_root']}
        self.assertEqual(GROUPS.problems(groups, written), [])
        written = ['proofs::a::is_root', 'proofs::a::is_root_twice']
        self.assertEqual(GROUPS.problems({'x': written}, written), ['proofs::a::is_root also selects proofs::a::is_root_twice'])


class WhatIsWrongWithARunTest(unittest.TestCase):
    def test_a_run_that_verified_the_groups_harnesses_is_fine(self) -> None:
        self.assertEqual(GROUPS.verified_problems(SUMMARY.format(passed=2, failed=0, total=2), 2), [])

    def test_a_run_with_no_summary_is_found(self) -> None:
        self.assertEqual(len(GROUPS.verified_problems('error: no harness matched\n', 2)), 1)

    def test_a_failed_harness_is_found(self) -> None:
        self.assertEqual(GROUPS.verified_problems(SUMMARY.format(passed=1, failed=1, total=2), 2), ['1 of 2 harnesses failed'])

    def test_a_run_of_more_or_fewer_harnesses_than_the_group_names_is_found(self) -> None:
        self.assertEqual(GROUPS.verified_problems(SUMMARY.format(passed=5, failed=0, total=5), 1), ['verified 5 harnesses, the group names 1'])
        self.assertEqual(GROUPS.verified_problems(SUMMARY.format(passed=1, failed=0, total=1), 2), ['verified 1 harnesses, the group names 2'])

    def test_the_command_judges_the_output_it_is_given_for_the_group_it_is_given(self) -> None:
        group, members = next(iter(GROUPS.groups_of().items()))
        good = SUMMARY.format(passed=len(members), failed=0, total=len(members))
        self.assertEqual(run('verified', group, stdin=good).returncode, 0)
        self.assertEqual(run('verified', group, stdin=SUMMARY.format(passed=0, failed=1, total=1)).returncode, 1)

    def test_an_unknown_group_or_command_is_a_usage_error(self) -> None:
        self.assertEqual(run('harness-args', 'nothing').returncode, 2)
        self.assertEqual(run('verified').returncode, 2)
        self.assertEqual(run().returncode, 2)


if __name__ == '__main__':
    unittest.main()
