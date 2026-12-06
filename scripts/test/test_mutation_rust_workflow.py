"""mutation-rust.yml sizes its shards from the mutants the change has (agency#1900)."""

from __future__ import annotations

import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = ROOT / '.github' / 'workflows' / 'mutation-rust.yml'
ADVISORY = ROOT / '.github' / 'advisory-checks'
# A pull request runs this workflow through pr.yml only, so its checks are named after pr.yml's job that calls it.
CALLER = 'area-mutation-rust / '
# A run by hand has no pull request and so no `github.base_ref`: it is judged against the default branch.
BASE_OF_A_RUN = '${{ github.base_ref || github.event.repository.default_branch }}'


def covers(listed: str, check: str) -> bool:
    """What the merge daemon's matcher takes for a listed name: the check itself, its legs `name (`, and the jobs of a called workflow `name / `."""
    return check == listed or check.startswith(listed + ' (') or check.startswith(listed + ' / ')


class MutationRustWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.jobs = yaml.safe_load(WORKFLOW.read_text())['jobs']

    def test_the_shards_are_the_ones_the_plan_sets(self) -> None:
        job = self.jobs['mutation-rust']
        self.assertEqual(job['needs'], 'plan')
        self.assertEqual(job['strategy']['matrix']['shard'], '${{ fromJSON(needs.plan.outputs.shards) }}')
        self.assertFalse(job['strategy']['fail-fast'])

    def test_the_plan_publishes_the_shards_its_script_prints(self) -> None:
        plan = self.jobs['plan']
        self.assertEqual(plan['outputs'], {'shards': '${{ steps.shards.outputs.shards }}'})
        step = next(step for step in plan['steps'] if step.get('id') == 'shards')
        self.assertIn('scripts/ci/mutants-shards.sh "origin/${BASE_REF}"', step['run'])
        self.assertIn('tee -a "$GITHUB_OUTPUT"', step['run'])
        self.assertEqual(step['env']['BASE_REF'], BASE_OF_A_RUN)

    def test_every_job_is_judged_against_a_base_a_run_by_hand_has(self) -> None:
        text = WORKFLOW.read_text()
        self.assertEqual(text.count('github.base_ref'), text.count(BASE_OF_A_RUN), 'a bare github.base_ref is empty in a run by hand')
        bases = [step['env']['BASE_REF'] for job in self.jobs.values() for step in job['steps'] if 'BASE_REF' in step.get('env', {})]
        self.assertEqual(bases, [BASE_OF_A_RUN] * 4)

    def run_plan_step(self, script: str) -> tuple[int, str]:
        """Runs the plan step as a runner does (`bash -e {0}`, no pipefail of its own) with `script` in place of mutants-shards.sh."""
        step = next(step for step in self.jobs['plan']['steps'] if step.get('id') == 'shards')
        with tempfile.TemporaryDirectory() as folder:
            tool = Path(folder) / 'scripts' / 'ci' / 'mutants-shards.sh'
            tool.parent.mkdir(parents=True)
            tool.write_text(script)
            tool.chmod(0o755)
            output = Path(folder) / 'output'
            output.touch()
            env = {**os.environ, 'GITHUB_OUTPUT': str(output), 'BASE_REF': 'main'}
            done = subprocess.run(['bash', '-e', '-c', step['run']], cwd=folder, env=env, capture_output=True, text=True)
            return done.returncode, output.read_text()

    def test_a_count_that_fails_fails_the_step_and_leaves_no_shards(self) -> None:
        status, output = self.run_plan_step('#!/bin/bash\necho "ERROR cannot read the diff" >&2\nexit 1\n')
        self.assertNotEqual(status, 0, 'the pipe into tee hid the failure of the count')
        self.assertNotIn('shards=', output)

    def test_a_count_that_works_is_written_to_the_output(self) -> None:
        status, output = self.run_plan_step('#!/bin/bash\necho \'shards=["0/1"]\'\n')
        self.assertEqual((status, output), (0, 'shards=["0/1"]\n'))

    def test_the_share_and_the_most_shards_are_set_in_one_place(self) -> None:
        env = next(step for step in self.jobs['plan']['steps'] if step.get('id') == 'shards')['env']
        self.assertEqual((env['MUTANTS_PER_SHARD'], env['MUTANTS_MAX_SHARDS']), (5, 6))
        shard_env = next(step for step in self.jobs['mutation-rust']['steps'] if 'mutants-in-diff.sh' in step.get('run', ''))['env']
        self.assertEqual(shard_env['MUTANTS_SHARD'], '${{ matrix.shard }}')
        self.assertEqual(shard_env['MUTANTS_MINUTES'], 38)

    def test_the_plan_and_the_shards_are_set_up_alike_and_both_leave_out_the_trains(self) -> None:
        self.assertEqual(self.jobs['plan']['if'], "${{ !startsWith(github.head_ref, 'train/') }}")
        self.assertEqual(self.jobs['mutation-rust']['if'], "${{ inputs.shards && !startsWith(github.head_ref, 'train/') }}")
        plan_steps = [step.get('uses', '').split('@')[0] for step in self.jobs['plan']['steps']]
        shard_steps = [step.get('uses', '').split('@')[0] for step in self.jobs['mutation-rust']['steps']]
        self.assertEqual([step for step in shard_steps if step], [step for step in plan_steps if step], 'the plan counts mutants as the shards will take them')

    def test_a_pull_request_runs_no_shards_and_the_shards_stay_for_another_caller(self) -> None:
        # Three runners cannot serve the shards of every pull request in the time of one (agency#3083): pr-advisory.yml gives `shards: false`.
        call = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr-advisory.yml').read_text())['jobs']['area-mutation-rust']
        self.assertEqual(call['with'], {'shards': False})
        declared = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-rust.yml').read_text())[True]['workflow_call']['inputs']['shards']
        self.assertEqual((declared['type'], declared['default']), ('boolean', True))
        self.assertNotIn('inputs.shards', self.jobs['client-protocol'].get('if', ''), 'the protocol crate is judged for a pull request')

    def test_the_plans_check_is_advisory_by_the_name_the_file_lists(self) -> None:
        listed = [line.strip() for line in ADVISORY.read_text().splitlines() if line.strip() and not line.strip().startswith('#')]
        for check in (CALLER + self.jobs['plan']['name'], CALLER + 'mutation-rust (0/3)'):
            with self.subTest(check=check):
                self.assertTrue(any(covers(name, check) for name in listed), f'{check} is judged by the merge daemon')


class ClientProtocolJob(unittest.TestCase):
    """crates/agency-client-protocol is a workspace of its own: the root run never builds it, so a job of its own judges its lines (agency#1964)."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.document = yaml.safe_load(WORKFLOW.read_text())
        cls.job = cls.document['jobs']['client-protocol']
        cls.steps = cls.job['steps']

    def mutate_step(self) -> dict:
        return next(step for step in self.steps if 'mutants-in-diff.sh' in step.get('run', ''))

    def test_it_runs_the_script_in_the_crates_workspace_and_is_report_only_like_the_root_run(self) -> None:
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
                self.assertNotIn('MUTANTS_ROOT', yaml.safe_dump(self.document['jobs'][name]))

    def test_the_trains_are_left_out_as_in_the_other_jobs(self) -> None:
        self.assertEqual(self.job['if'], "${{ !startsWith(github.head_ref, 'train/') }}")

    def test_the_name_is_one_the_merge_daemon_lists_as_advisory_and_unlike_the_others(self) -> None:
        listed = [line.strip() for line in ADVISORY.read_text().splitlines() if line.strip() and not line.strip().startswith('#')]
        self.assertTrue(any(covers(name, CALLER + self.job['name']) for name in listed), f"{CALLER + self.job['name']} is judged by the merge daemon")
        names = [job['name'] for job in self.document['jobs'].values() if 'name' in job]
        self.assertEqual(len(names), len(set(names)))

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
        other = {step['uses']: step for step in self.document['jobs']['mutation-rust']['steps'] if 'uses' in step}
        install = uses['taiki-e/install-action']
        self.assertEqual(install['with'], {'tool': 'cargo-mutants@27.1.0'})
        self.assertIn(install['uses'], other, 'the same pinned action as the other jobs')
        self.assertEqual(uses['./.github/actions/setup-rust']['with'], {'cache': 'false'})

    def test_a_change_to_the_script_or_the_workflow_starts_it_as_it_starts_the_other_jobs(self) -> None:
        # pr.yml calls this workflow when the picker selects the mutation area.
        spec = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
        pick_checks = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pick_checks)
        for path in ('crates/agency-client-protocol/src/lib.rs', 'scripts/ci/mutants-in-diff.sh', 'scripts/ci/mutants_unjudged.py', '.github/workflows/mutation-rust.yml'):
            with self.subTest(path=path):
                self.assertIn('mutation', pick_checks.areas_of(path)[0])


if __name__ == '__main__':
    unittest.main()
