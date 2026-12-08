"""The groups the Kani proofs run in, and that they name exactly the harnesses of the protocol crate (agency#2484)."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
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
    def test_the_groups_name_exactly_the_harnesses_each_crate_writes(self) -> None:
        self.assertEqual(GROUPS.crate_problems(GROUPS.crates_of(), GROUPS.groups_of()), [])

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
        for line in ('set -o pipefail', 'kani_groups.py harness-args "$GROUP"', 'kani_groups.py verified "$GROUP"', 'cargo kani "${arguments[@]}"'):
            self.assertIn(line, proof)
        self.assertNotIn('--harness proofs::', proof)
        self.assertNotIn(' -p ', proof, "the crate comes from the group's arguments, not from the step")

    def test_the_harnesses_of_a_group_run_on_parallel_threads_in_the_terse_output_that_allows_it(self) -> None:
        # `-j` is Kani's parallel verification of harnesses and needs `--output-format terse`; without it the harnesses run one after another and the job lasts as long as all of them.
        job = yaml.safe_load(WORKFLOW.read_text())['jobs']['proto-kani']
        proof = next(step for step in job['steps'] if step.get('env', {}).get('GROUP') == '${{ matrix.group }}')['run']
        self.assertRegex(proof, r'--output-format terse -j \d+ \|')
        self.assertGreaterEqual(int(re.search(r'-j (\d+)', proof).group(1)), max(len(members) for members in GROUPS.groups_of().values()))

    def test_the_arguments_of_a_group_are_its_crates_then_a_harness_flag_before_each_name(self) -> None:
        crates = GROUPS.crates_of()
        for group, members in GROUPS.groups_of().items():
            with self.subTest(group):
                crate = next(crate for crate in crates.values() if group in crate['groups'])
                result = run('harness-args', group)
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.split('\n')[:-1], [*crate['arguments'], *(word for member in members for word in ('--harness', member))])

    def test_each_crate_is_built_by_its_own_package_and_the_desktops_through_its_own_workspace(self) -> None:
        crates = GROUPS.crates_of()
        self.assertEqual(crates['crates/agency-proto']['arguments'], ['-p', 'agency-proto', '--lib', '-Z', 'stubbing'])
        self.assertEqual(crates['desktop/crates/desktop-decide']['arguments'], ['--manifest-path', 'desktop/Cargo.toml', '-p', 'desktop-decide', '--lib'])
        for folder, crate in crates.items():
            with self.subTest(folder):
                package = crate['arguments'][crate['arguments'].index('-p') + 1]
                self.assertIn(f'name = "{package}"', (ROOT / folder / 'Cargo.toml').read_text())

    def test_every_crate_with_a_harness_on_this_tree_is_run_and_each_has_some(self) -> None:
        self.assertEqual(GROUPS.uncovered(GROUPS.tracked_sources(), GROUPS.crates_of()), [])
        for folder in GROUPS.crates_of():
            with self.subTest(folder):
                self.assertTrue(GROUPS.harnesses_of(ROOT / folder / 'src'), f'{folder} has no harness: take it out of the file')

    def test_the_desktop_crate_with_harnesses_picks_the_proofs(self) -> None:
        pick = (ROOT / 'scripts' / 'ci' / 'pick-checks.py').read_text()
        for folder in GROUPS.crates_of():
            if folder.startswith('desktop/'):
                with self.subTest(folder):
                    self.assertIn(f"'{folder}/**'", pick)


def workflow() -> dict:
    return yaml.safe_load(WORKFLOW.read_text())


def steps() -> list[dict]:
    return workflow()['jobs']['proto-kani']['steps']


def step_named(start: str) -> dict:
    return next(step for step in steps() if step.get('name', '').startswith(start))


def position(start: str) -> int:
    return steps().index(step_named(start))


class TheCachesTest(unittest.TestCase):
    """The build of the crate's dependencies under Kani is restored in every run and saved by a run of main; the verifier is installed in every job (agency#2484)."""

    def test_main_runs_the_proofs_after_every_push_by_a_call_and_the_workflow_has_no_push_of_its_own(self) -> None:
        self.assertEqual(set(workflow()[True]), {'workflow_dispatch', 'workflow_call'})
        main = yaml.safe_load((WORKFLOW.parent / 'main.yml').read_text())
        calls = [job for job in main['jobs'].values() if job.get('uses') == './.github/workflows/proto-kani.yml']
        self.assertEqual(len(calls), 1)
        # The only condition is the one that leaves the proofs out when a merge train passed them on the same tree and the cache of the week is in (scripts/ci/main_reuse.py).
        self.assertEqual(calls[0]['needs'], 'reuse')
        self.assertIn("'proofs-kani'", calls[0]['if'])

    def test_a_pull_request_cancels_the_older_run_and_no_other_run_is_cancelled(self) -> None:
        # The groups are evaluated for each event by test_workflow_concurrency.py.
        concurrency = workflow()['concurrency']
        self.assertEqual(concurrency['cancel-in-progress'], "${{ github.event_name == 'pull_request' }}")
        self.assertEqual(concurrency['group'], "proto-kani-${{ github.workflow }}-${{ github.event.pull_request.number || github.sha }}")

    def test_the_build_goes_through_the_action_that_only_main_saves(self) -> None:
        self.assertEqual(step_named('Restore the build of main')['uses'], './.github/actions/cache-on-main')

    def test_the_verifier_is_not_cached_because_restoring_it_was_no_faster_than_installing_it(self) -> None:
        # 17 to 51 s to restore its 378 MB entry on thalys against 30 to 34 s to install it (docs/proto-proofs.md).
        for step in workflow()['jobs']['proto-kani']['steps']:
            self.assertFalse(step.get('uses', '').endswith('cache-on-main') and '.kani' in str(step.get('with', {})), step.get('name'))

    def test_the_version_is_written_once_and_the_install_takes_it_from_there(self) -> None:
        job = workflow()['jobs']['proto-kani']
        self.assertRegex(job['env']['KANI_VERSION'], r'^\d+\.\d+\.\d+$')
        self.assertRegex(job['env']['KANI_TOOLCHAIN'], r'^nightly-\d{4}-\d{2}-\d{2}-')
        install = step_named('Install the pinned verifier')['run']
        self.assertIn('cargo install --locked --force kani-verifier --version "$KANI_VERSION"', install)
        self.assertIn('cargo kani setup', install)
        self.assertNotIn(job['env']['KANI_VERSION'], WORKFLOW.read_text().replace(f"KANI_VERSION: '{job['env']['KANI_VERSION']}'", ''))

    def test_the_build_is_cached_for_a_week_without_the_incremental_state_and_falls_back_to_the_newest(self) -> None:
        restore = step_named('Restore the build of main')['with']
        prefix = 'kani-build-${{ runner.os }}-${{ runner.arch }}-${{ env.KANI_VERSION }}-'
        self.assertEqual(restore['key'], prefix + '${{ steps.week.outputs.week }}')
        self.assertEqual(restore['restore-keys'].splitlines(), [prefix])
        self.assertEqual(restore['path'].splitlines(), ['target/kani', '!target/kani/**/incremental'])
        self.assertEqual(workflow()['jobs']['proto-kani']['env']['CARGO_INCREMENTAL'], '0')
        self.assertIn('date -u +%G-W%V', step_named('Name the week')['run'])

    def test_the_caches_are_restored_before_the_toolchain_is_installed_and_the_proofs_run(self) -> None:
        order = [position(start) for start in ('Install the pinned verifier', 'Name the week', 'Restore the build of main')]
        self.assertEqual(order, sorted(order))
        self.assertLess(order[-1], position('Prove the bounded acceptance gates'))
        self.assertLess(position('Check that the groups'), order[0])


class TheInstallStepTest(unittest.TestCase):
    """The install step installs and sets up exactly what the restored cache lacks: with no cache (a runner that turns it off) it does what it did before the caches."""

    FAKE_CARGO = (
        '#!/bin/bash\n'
        'if [ "$*" = "kani --version" ]; then\n'
        '  [ -n "$HAS_KANI" ] || { echo "error: no such command: kani" >&2; exit 101; }\n'
        '  echo "Kani Rust Verifier $HAS_KANI (cargo plugin)"; sleep 0.3; echo "CBMC 6.11.0"; exit 0\n'
        'fi\n'
        'echo "cargo $*"\n'
    )

    def calls(self, has_kani: str, bundle: bool, toolchain: bool) -> list[str]:
        job = workflow()['jobs']['proto-kani']
        script = step_named('Install the pinned verifier')['run']
        with tempfile.TemporaryDirectory() as directory:
            home, fake = Path(directory) / 'home', Path(directory) / 'bin'
            fake.mkdir(parents=True)
            (fake / 'cargo').write_text(self.FAKE_CARGO)
            (fake / 'cargo').chmod(0o755)
            if bundle:
                (home / '.kani' / f"kani-{job['env']['KANI_VERSION']}").mkdir(parents=True)
            if toolchain:
                (home / '.rustup' / 'toolchains' / job['env']['KANI_TOOLCHAIN']).mkdir(parents=True)
            home.mkdir(exist_ok=True)
            env = {'PATH': f'{fake}:/usr/bin:/bin', 'HOME': str(home), 'HAS_KANI': has_kani, **{key: str(value) for key, value in job['env'].items()}}
            result = subprocess.run(['bash', '-e', '-o', 'pipefail', '-c', script], env=env, capture_output=True, text=True, check=True)
            return result.stdout.splitlines()

    def test_with_nothing_cached_it_installs_and_sets_up(self) -> None:
        self.assertEqual(self.calls('', bundle=False, toolchain=False), ['cargo install --locked --force kani-verifier --version 0.68.0', 'cargo kani setup'])

    def test_with_everything_cached_it_does_nothing(self) -> None:
        self.assertEqual(self.calls('0.68.0', bundle=True, toolchain=True), [])

    def test_another_version_of_the_program_is_installed_again(self) -> None:
        self.assertEqual(self.calls('0.67.0', bundle=True, toolchain=True), ['cargo install --locked --force kani-verifier --version 0.68.0'])

    def test_an_install_goes_over_a_program_that_is_already_there(self) -> None:
        # cargo refuses to install over a program of the same name without --force ("binary `cargo-kani` already exists in destination").
        for installed in ('', '0.67.0'):
            self.assertIn('--force', self.calls(installed, bundle=True, toolchain=True)[0].split())

    def test_a_restored_program_that_answers_in_two_lines_is_not_installed_again(self) -> None:
        # The program's second line is written after `grep -q` has left; with `pipefail` that ended the pipeline and read as "not installed".
        self.assertEqual(self.calls('0.68.0', bundle=True, toolchain=True), [])

    def test_a_missing_bundle_or_toolchain_is_set_up_again(self) -> None:
        self.assertEqual(self.calls('0.68.0', bundle=False, toolchain=True), ['cargo kani setup'])
        self.assertEqual(self.calls('0.68.0', bundle=True, toolchain=False), ['cargo kani setup'])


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


class ModulesWrittenInAFileTest(unittest.TestCase):
    def test_a_harness_in_a_module_of_its_file_carries_that_module_and_one_after_it_does_not(self) -> None:
        text = (
            'fn before() {}\n'
            '#[cfg(kani)]\n'
            'mod proofs {\n'
            '    use super::*;\n'
            '    #[kani::proof]\n'
            '    fn inside() {\n'
            '        let s = "}}}";  // a } in a comment\n'
            "        let c = '}';\n"
            '    }\n'
            '    pub(crate) mod deeper {\n'
            '        #[kani::proof]\n'
            '        fn nested() { if true { } }\n'
            '    }\n'
            '    #[kani::proof]\n'
            '    fn back() {}\n'
            '}\n'
            '#[kani::proof]\n'
            'fn outside() {}\n'
        )
        self.assertEqual(GROUPS.harnesses_in(text), ['proofs::inside', 'proofs::deeper::nested', 'proofs::back', 'outside'])

    def test_a_module_with_no_body_in_the_file_is_no_module_of_what_follows(self) -> None:
        self.assertEqual(GROUPS.harnesses_in('mod other;\n#[kani::proof]\nfn one() {}\n'), ['one'])


class TheCratesTest(unittest.TestCase):
    def tree(self, files: dict[str, str]) -> Path:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text)
        return root

    def test_a_file_is_in_the_nearest_folder_above_it_with_a_manifest(self) -> None:
        root = self.tree({'a/Cargo.toml': '', 'a/crates/b/Cargo.toml': '', 'a/crates/b/src/deep/x.rs': '', 'a/src/y.rs': '', 'loose/z.rs': ''})
        self.assertEqual(GROUPS.crate_of('a/crates/b/src/deep/x.rs', root), 'a/crates/b')
        self.assertEqual(GROUPS.crate_of('a/src/y.rs', root), 'a')
        self.assertEqual(GROUPS.crate_of('loose/z.rs', root), '.')

    def test_a_harness_in_a_crate_no_job_runs_is_named_and_one_in_a_run_crate_or_none_at_all_is_not(self) -> None:
        root = self.tree({'run/Cargo.toml': '', 'run/src/a.rs': '#[kani::proof]\nfn a() {}\n', 'new/Cargo.toml': '', 'new/src/b.rs': '#[kani::proof]\nfn b() {}\n',
                          'new/src/plain.rs': 'fn c() {}\n'})
        files = ['new/src/b.rs', 'new/src/plain.rs', 'run/src/a.rs']
        self.assertEqual(GROUPS.uncovered(files, {'run': {}}, root), ['a harness in a crate no Kani job runs (new): new/src/b.rs'])
        self.assertEqual(GROUPS.uncovered(files, {'run': {}, 'new': {}}, root), [])

    def test_a_folder_git_cannot_read_stops_the_check_instead_of_finding_no_harness(self) -> None:
        root = self.tree({'a/Cargo.toml': '', 'a/src/a.rs': '#[kani::proof]\nfn a() {}\n'})
        with self.assertRaises(subprocess.CalledProcessError):
            GROUPS.tracked_sources(root)

    def test_the_tracked_sources_are_the_rust_files_git_knows(self) -> None:
        sources = GROUPS.tracked_sources()
        self.assertIn('desktop/crates/desktop-decide/src/qualify.rs', sources)
        self.assertTrue(all(name.endswith('.rs') for name in sources))
        self.assertFalse(any(name.startswith('target/') for name in sources))

    def test_each_crate_is_held_to_its_own_harnesses_and_each_group_to_one_crate(self) -> None:
        root = self.tree({'p/src/proofs/a.rs': '#[kani::proof]\nfn one() {}\n', 'q/src/lib.rs': 'mod proofs {\n#[kani::proof]\nfn two() {}\n}\n'})
        groups = {'g': ['proofs::a::one'], 'h': ['lib::proofs::two']}
        crates = {'p': {'groups': ['g']}, 'q': {'groups': ['h']}}
        self.assertEqual(GROUPS.crate_problems(crates, groups, root), [])
        self.assertEqual(GROUPS.crate_problems({'p': {'groups': ['g']}, 'q': {'groups': []}}, groups, root),
                         ['group h is in no crate', 'q: a harness no group names, so it would not run: lib::proofs::two'])
        self.assertEqual(GROUPS.crate_problems({'p': {'groups': ['g', 'h']}, 'q': {'groups': ['h']}}, groups, root)[0], 'group h is in more than one crate, or named by none')
        self.assertEqual(GROUPS.crate_problems({'p': {'groups': ['g', 'x']}, 'q': {'groups': ['h']}}, groups, root)[0], 'group x is in more than one crate, or named by none')
        self.assertIn('p: a harness no group names, so it would not run: proofs::a::one', GROUPS.crate_problems({'p': {'groups': ['h']}, 'q': {'groups': ['g']}}, groups, root))

    def test_the_check_fails_on_a_harness_in_a_crate_the_file_does_not_name(self) -> None:
        with unittest.mock.patch.object(GROUPS, 'tracked_sources', return_value=['desktop/crates/desktop-decide/src/qualify.rs']), \
             unittest.mock.patch.object(GROUPS, 'crates_of', return_value={'crates/agency-proto': GROUPS.crates_of()['crates/agency-proto']}), \
             unittest.mock.patch.object(GROUPS, 'groups_of', return_value={name: members for name, members in GROUPS.groups_of().items() if name != 'desktop-decide'}), \
             contextlib.redirect_stderr(io.StringIO()) as error:
            self.assertEqual(GROUPS.main(['check']), 1)
        self.assertIn('a harness in a crate no Kani job runs (desktop/crates/desktop-decide)', error.getvalue())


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


def output_of(harnesses: list[str], passed: int | None = None, failed: int = 0, threads: bool = True) -> str:
    """What `cargo kani --output-format terse` prints for these harnesses: one `Checking harness` line each, prefixed with its thread under `-j`, and the summary."""
    lines = [f"{f'Thread {number}: ' if threads else ''}Checking harness keys::{harness}..." for number, harness in enumerate(harnesses)]
    count = len(harnesses) if passed is None else passed
    return '\n'.join(lines) + '\n' + SUMMARY.format(passed=count, failed=failed, total=count + failed)


class WhatIsWrongWithARunTest(unittest.TestCase):
    NAMED = ['proofs::a::one', 'proofs::a::two', 'proofs::b::three']

    def test_a_run_that_verified_the_groups_harnesses_is_fine_on_one_thread_or_several(self) -> None:
        for threads in (True, False):
            with self.subTest(threads=threads):
                self.assertEqual(GROUPS.verified_problems(output_of(self.NAMED, threads=threads), self.NAMED), [])

    def test_a_harness_kani_names_by_its_path_alone_is_checked(self) -> None:
        # The desktop's crate prints `qualify::proofs::name`, with nothing before the path the group names.
        output = 'Checking harness qualify::proofs::one...\n' + SUMMARY.format(passed=1, failed=0, total=1)
        self.assertEqual(GROUPS.verified_problems(output, ['qualify::proofs::one']), [])
        self.assertEqual(GROUPS.verified_problems(output, ['proofs::one']), [])
        self.assertEqual(GROUPS.verified_problems(output, ['fs::one'])[0], 'not checked: fs::one')

    def test_the_order_of_the_threads_does_not_matter(self) -> None:
        self.assertEqual(GROUPS.verified_problems(output_of(list(reversed(self.NAMED))), self.NAMED), [])

    def test_a_run_with_no_summary_is_found(self) -> None:
        self.assertEqual(len(GROUPS.verified_problems('error: no harness matched\n', self.NAMED)), 1)

    def test_a_failed_harness_is_found(self) -> None:
        self.assertEqual(GROUPS.verified_problems(output_of(self.NAMED[:2], failed=1), self.NAMED), ['1 of 3 harnesses failed'])

    def test_a_harness_missing_from_the_run_is_named(self) -> None:
        # The summary counts what ran: two of two, and the third was never checked.
        self.assertEqual(GROUPS.verified_problems(output_of(self.NAMED[:2]), self.NAMED), ['not checked: proofs::b::three', 'verified 2 harnesses, the group names 3'])

    def test_a_harness_checked_twice_instead_of_another_is_found(self) -> None:
        run = output_of([self.NAMED[0], self.NAMED[0], self.NAMED[1]])
        self.assertEqual(GROUPS.verified_problems(run, self.NAMED), ['not checked: proofs::a::one', 'not checked: proofs::b::three'])

    def test_a_harness_the_group_does_not_name_is_found(self) -> None:
        run = output_of([*self.NAMED, 'proofs::c::four'])
        self.assertEqual(GROUPS.verified_problems(run, self.NAMED), ['checked, and the group does not name it: keys::proofs::c::four', 'verified 4 harnesses, the group names 3'])

    def test_a_line_that_only_mentions_a_harness_is_not_a_check_of_it(self) -> None:
        run = 'note: Checking harness keys::proofs::a::one... is next\n' + SUMMARY.format(passed=1, failed=0, total=1)
        self.assertEqual(GROUPS.verified_problems(run, ['proofs::a::one']), ['not checked: proofs::a::one'])

    def test_the_command_judges_the_output_it_is_given_for_the_group_it_is_given(self) -> None:
        group, members = next(iter(GROUPS.groups_of().items()))
        self.assertEqual(run('verified', group, stdin=output_of(members)).returncode, 0)
        self.assertEqual(run('verified', group, stdin=output_of(members[:-1])).returncode, 1)
        self.assertEqual(run('verified', group, stdin=SUMMARY.format(passed=0, failed=1, total=1)).returncode, 1)

    def test_an_unknown_group_or_command_is_a_usage_error(self) -> None:
        self.assertEqual(run('harness-args', 'nothing').returncode, 2)
        self.assertEqual(run('verified').returncode, 2)
        self.assertEqual(run().returncode, 2)


if __name__ == '__main__':
    unittest.main()
