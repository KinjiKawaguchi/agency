"""mutation-client-protocol.yml judges the Rust lines a pull request changes in crates/agency-client-protocol, and pr-result waits for it (agency#1964, agency#3667).

crates/agency-client-protocol is a workspace of its own: the root run of mutation-rust.yml never builds it, so a workflow of its own judges its lines. pr.yml runs it as an
area that pr-result judges: its survivors stop the merge, as the Python mutants' do (agency#3614).
"""

from __future__ import annotations

import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
WORKFLOW = WORKFLOWS / 'mutation-client-protocol.yml'
JOB_NAME = 'mutation-client-protocol'
AREA = 'area-mutation-client-protocol'


class TheJob(unittest.TestCase):

    @classmethod
    def setUpClass(cls) -> None:
        cls.document = yaml.safe_load(WORKFLOW.read_text())
        cls.job = cls.document['jobs'][JOB_NAME]
        cls.steps = cls.job['steps']

    def mutate_step(self) -> dict:
        return next(step for step in self.steps if 'mutants-in-diff.sh' in step.get('run', ''))

    def test_it_runs_the_script_in_the_crates_workspace_and_a_survivor_makes_it_red(self) -> None:
        env = self.mutate_step()['env']
        self.assertEqual(env['MUTANTS_ROOT'], 'crates/agency-client-protocol')
        self.assertEqual((env['MUTANTS_MINUTES'], env['MUTANTS_BLOCKING']), (20, 1))
        self.assertNotIn('MUTANTS_SHARD', env, 'the crate is judged in one share')
        self.assertEqual(self.mutate_step()['run'], 'scripts/ci/mutants-in-diff.sh "origin/${BASE_REF}"')
        self.assertTrue((ROOT / 'crates' / 'agency-client-protocol' / 'Cargo.toml').is_file(), 'MUTANTS_ROOT names a directory that is there')
        self.assertIn('[workspace]', (ROOT / 'crates' / 'agency-client-protocol' / 'Cargo.toml').read_text(), 'it is a workspace of its own, which is why it needs a run')

    def test_the_other_jobs_do_not_name_a_root_so_theirs_is_the_root_workspace(self) -> None:
        for name in ('plan', 'mutation-rust'):
            with self.subTest(job=name):
                self.assertNotIn('MUTANTS_ROOT', yaml.safe_dump(yaml.safe_load((WORKFLOWS / 'mutation-rust.yml').read_text())['jobs'][name]))

    def test_a_train_runs_it_too_and_the_workflow_reads_and_writes_nothing_of_the_repository(self) -> None:
        self.assertNotIn('if', self.job, 'pr-result counts a picked area that was skipped as a failure, so a train runs it as well')
        self.assertEqual(self.document['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', self.job)

    def test_it_is_called_by_pr_yml_alone_and_names_itself_in_its_concurrency_group(self) -> None:
        self.assertEqual(set(self.document[True]), {'workflow_call'}, 'no trigger of its own: a run of its own would be a second one, outside the verdict')
        self.assertIn('github.workflow', self.document['concurrency']['group'])
        self.assertTrue(self.document['concurrency']['cancel-in-progress'])

    def test_its_name_is_not_one_the_daemon_lists_as_advisory(self) -> None:
        listed = [line.strip() for line in (ROOT / '.github' / 'advisory-checks').read_text().splitlines() if line.strip() and not line.strip().startswith('#')]
        for check in (f'{AREA} / {JOB_NAME}', AREA):
            with self.subTest(check=check):
                self.assertFalse(any(check == name or check.startswith(name + ' / ') or check.startswith(name + ' (') for name in listed), f'{check} stops the merge: it is not advisory')

    def test_everything_after_the_look_at_the_diff_waits_for_a_change_to_the_crate(self) -> None:
        look = next(step for step in self.steps if step.get('id') == 'touched')
        self.assertIn("crates/agency-client-protocol/**.rs", look['run'])
        self.assertIn('origin/${BASE_REF}...HEAD', look['run'])
        index = self.steps.index(look)
        for step in self.steps[index + 1:]:
            with self.subTest(step=step.get('name') or step.get('uses')):
                self.assertEqual(step['if'], "${{ steps.wanted.outputs.go == 'true' && (steps.touched.outputs.any == 'true') }}")

    def test_the_look_says_so_in_the_summary_when_there_is_nothing_to_judge(self) -> None:
        look = next(step for step in self.steps if step.get('id') == 'touched')
        with tempfile.TemporaryDirectory() as folder:
            repo = Path(folder) / 'repo'
            repo.mkdir()
            git = lambda *args: subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', *args], check=True, capture_output=True, text=True)  # noqa: E731
            git('init', '-q', '-b', 'main')
            (repo / 'crates' / 'agency-client-protocol' / 'src').mkdir(parents=True)
            (repo / 'crates' / 'other').mkdir(parents=True)
            (repo / 'crates' / 'agency-client-protocol' / 'src' / 'lib.rs').write_text('fn a() {}\n')
            git('add', '-A')
            git('commit', '-q', '-m', 'base')
            git('update-ref', 'refs/remotes/origin/main', 'HEAD')
            for changed, expected in (('crates/other/x.rs', 'false'), ('crates/agency-client-protocol/README.md', 'false'), ('crates/agency-client-protocol/src/lib.rs', 'true'), ('crates/agency-client-protocol/src/deep/more.rs', 'true')):
                with self.subTest(changed=changed):
                    git('checkout', '-q', '-B', 'change', 'main')
                    path = repo / changed
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(path.read_text() + '// x\n' if path.exists() else '// x\n')
                    git('add', '-A')
                    git('commit', '-q', '-m', 'change')
                    output, summary = Path(folder) / 'output', Path(folder) / 'summary'
                    output.write_text('')
                    summary.write_text('')
                    env = {**os.environ, 'GITHUB_OUTPUT': str(output), 'GITHUB_STEP_SUMMARY': str(summary), 'BASE_REF': 'main'}
                    subprocess.run(['bash', '-e', '-c', look['run']], cwd=repo, env=env, check=True, capture_output=True, text=True)
                    self.assertEqual(output.read_text(), f'any={expected}\n')
                    self.assertEqual('changes no Rust line of crates/agency-client-protocol' in summary.read_text(), expected == 'false')

    def test_a_diff_that_fails_fails_the_step_and_is_not_read_as_no_change(self) -> None:
        """An unresolvable base must not read as "no Rust line", which would skip the job and pass it (the step runs under `bash -eo pipefail`)."""
        look = next(step for step in self.steps if step.get('id') == 'touched')
        with tempfile.TemporaryDirectory() as folder:
            repo = Path(folder) / 'repo'
            repo.mkdir()
            git = lambda *args: subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', *args], check=True, capture_output=True, text=True)  # noqa: E731
            git('init', '-q', '-b', 'main')
            git('commit', '-q', '--allow-empty', '-m', 'base')
            git('update-ref', 'refs/remotes/origin/main', 'HEAD')
            (repo / 'crates' / 'agency-client-protocol' / 'src').mkdir(parents=True)
            (repo / 'crates' / 'agency-client-protocol' / 'src' / 'lib.rs').write_text('fn a() {}\n')
            git('add', '-A')
            git('commit', '-q', '-m', 'change')
            for base, wanted in (('main', 0), ('', 1), ('gone', 1)):
                with self.subTest(base=base):
                    output, summary = Path(folder) / 'output', Path(folder) / 'summary'
                    output.write_text('')
                    summary.write_text('')
                    env = {**os.environ, 'GITHUB_OUTPUT': str(output), 'GITHUB_STEP_SUMMARY': str(summary), 'BASE_REF': base}
                    done = subprocess.run(['bash', '--noprofile', '--norc', '-eo', 'pipefail', '-c', look['run']], cwd=repo, env=env, capture_output=True, text=True)
                    self.assertEqual(done.returncode == 0, wanted == 0, done.stderr)
                    self.assertEqual(output.read_text(), 'any=true\n' if wanted == 0 else '', 'a failed diff names no answer')
                    self.assertNotIn('changes no Rust line', summary.read_text())

    def test_it_builds_with_the_toolchain_and_the_mutants_the_other_jobs_use_and_not_with_the_cache_of_the_root_workspace(self) -> None:
        uses = {step['uses'].split('@')[0]: step for step in self.steps if 'uses' in step}
        other = {step['uses']: step for step in yaml.safe_load((WORKFLOWS / 'mutation-rust.yml').read_text())['jobs']['mutation-rust']['steps'] if 'uses' in step}
        install = uses['taiki-e/install-action']
        self.assertEqual(install['with'], {'tool': 'cargo-mutants@27.1.0'})
        self.assertIn(install['uses'], other, 'the same pinned action as the other jobs')
        self.assertEqual(uses['./.github/actions/setup-rust']['with'], {'cache': 'false'})

    def test_a_change_to_the_script_or_the_workflow_starts_it_as_it_starts_the_other_jobs(self) -> None:
        # pr.yml calls this workflow when the picker selects the area of the protocol crate's mutants.
        spec = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
        pick_checks = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pick_checks)
        for path in ('crates/agency-client-protocol/src/lib.rs', 'scripts/ci/mutants-in-diff.sh', 'scripts/ci/mutants_unjudged.py', '.github/workflows/mutation-client-protocol.yml'):
            with self.subTest(path=path):
                self.assertIn('mutation-client-protocol', pick_checks.areas_of(path)[0])


class ThePullRequestRun(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.pr = yaml.safe_load((WORKFLOWS / 'pr.yml').read_text())
        cls.advisory = yaml.safe_load((WORKFLOWS / 'pr-advisory.yml').read_text())

    def test_pr_yml_calls_it_when_the_picker_picks_it_and_pr_result_waits_for_it(self) -> None:
        job = self.pr['jobs'][AREA]
        self.assertEqual((job['uses'], job['if'], job['needs']), ('./.github/workflows/mutation-client-protocol.yml', "needs.changes.outputs.mutation-client-protocol == 'true'", 'changes'))
        self.assertEqual(self.pr['jobs']['changes']['outputs']['mutation-client-protocol'], '${{ steps.pick.outputs.mutation-client-protocol }}')
        self.assertIn(AREA, self.pr['jobs']['pr-result']['needs'])

    def test_the_picker_has_the_area(self) -> None:
        spec = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
        pick_checks = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pick_checks)
        self.assertIn('mutation-client-protocol', pick_checks.AREAS)

    def test_pr_advisory_does_not_call_it_and_mutation_rust_no_longer_holds_the_job(self) -> None:
        self.assertNotIn(AREA, self.advisory['jobs'])
        for name, job in self.advisory['jobs'].items():
            with self.subTest(job=name):
                self.assertNotEqual(job.get('uses'), './.github/workflows/mutation-client-protocol.yml')
        self.assertNotIn('client-protocol', yaml.safe_load((WORKFLOWS / 'mutation-rust.yml').read_text())['jobs'])


if __name__ == '__main__':
    unittest.main()
