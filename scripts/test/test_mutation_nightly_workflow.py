"""mutation-nightly.yml judges the lines `main` changed within the night's budget, and mutation-nightly-start.yml starts it (agency#3083)."""

from __future__ import annotations

import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
NIGHTLY = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-nightly.yml').read_text())
START = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-nightly-start.yml').read_text())
JOBS = NIGHTLY['jobs']
# A hosted job ends at six hours: the longest a shard may be allowed. A run takes at most this many minutes, the plan, the shards, the web mutants and the report one after the other.
HOSTED_MOST_MINUTES = 360
MOST_MINUTES = 8 * 60 + 30


def triggers(document: dict) -> dict:
    return document.get(True) or document.get('on')


def steps_text(job: dict) -> str:
    return '\n'.join(str(step.get('run', '')) + str(step.get('with', '')) + str(step.get('env', '')) for step in job['steps'])


def step_named(job: dict, fragment: str) -> dict:
    return next(step for step in job['steps'] if fragment in step.get('name', ''))


class TheStart(unittest.TestCase):
    def test_it_is_started_by_dispatch_only_since_a_timer_on_the_build_machine_keeps_the_time(self) -> None:
        self.assertEqual(set(triggers(START)), {'workflow_dispatch'})

    def test_it_starts_the_nightly_workflow_on_main_from_a_hosted_runner_that_may_start_workflows_only(self) -> None:
        job = START['jobs']['start']
        self.assertEqual(job['runs-on'], 'ubuntu-latest')
        self.assertEqual(job['permissions'], {'actions': 'write'})
        self.assertEqual(job['if'], "github.ref == 'refs/heads/main'")
        self.assertEqual(step_named(job, 'Start')['run'], 'gh workflow run mutation-nightly.yml --repo "${REPO}" --ref main')

    def test_the_workflow_it_starts_exists(self) -> None:
        self.assertTrue((ROOT / '.github' / 'workflows' / 'mutation-nightly.yml').is_file())

    def test_two_starts_do_not_cancel_each_other(self) -> None:
        self.assertEqual(START['concurrency'], {'group': 'mutation-nightly-start', 'cancel-in-progress': False})


class TheRun(unittest.TestCase):
    def test_it_is_started_by_hand_or_by_the_start_and_by_no_schedule_of_its_own(self) -> None:
        self.assertEqual(set(triggers(NIGHTLY)), {'workflow_dispatch'})

    def test_the_budget_defaults_to_six_hundred_mutants_and_is_the_input_of_the_run_by_hand(self) -> None:
        self.assertEqual(triggers(NIGHTLY)['workflow_dispatch']['inputs']['budget']['default'], '600')
        self.assertEqual(step_named(JOBS['plan'], 'choose')['env']['BUDGET'], "${{ github.event.inputs.budget || '600' }}")
        self.assertIn('--budget "${BUDGET}"', step_named(JOBS['plan'], 'choose')['run'])

    def test_two_nights_never_run_together_and_a_second_waits(self) -> None:
        self.assertEqual(NIGHTLY['concurrency'], {'group': 'mutation-nightly', 'cancel-in-progress': False})

    def test_the_plan_runs_only_for_the_default_branch(self) -> None:
        self.assertEqual(JOBS['plan']['if'], "${{ github.ref == format('refs/heads/{0}', github.event.repository.default_branch) }}")

    def test_the_rust_run_has_six_shards_that_fit_a_hosted_job_and_the_time_of_the_night(self) -> None:
        job = JOBS['rust']
        self.assertEqual(job['strategy']['matrix']['shard'], [f'{k}/6' for k in range(6)])
        self.assertFalse(job['strategy']['fail-fast'])
        env = step_named(job, 'Put the lines wrong')['env']
        self.assertEqual((env['MUTANTS_MINUTES'], env['MUTANTS_SECOND_PASS_MINUTES']), (320, 150))
        self.assertGreaterEqual(job['timeout-minutes'], env['MUTANTS_MINUTES'] + 10)
        self.assertLessEqual(job['timeout-minutes'], HOSTED_MOST_MINUTES, 'a hosted job is ended at six hours whatever it asks for')
        self.assertEqual(env['MUTANTS_SHARD'], '${{ matrix.shard }}')
        self.assertEqual(env['MUTANTS_DIFF'], '${{ github.workspace }}/plan/judged.diff')
        self.assertNotIn('MUTANTS_BLOCKING', env)

    def test_the_whole_night_fits_in_eight_hours_and_a_half(self) -> None:
        total = sum(JOBS[name]['timeout-minutes'] for name in ('rust', 'web')) + JOBS['plan']['timeout-minutes'] + JOBS['report']['timeout-minutes']
        self.assertLessEqual(total, MOST_MINUTES + 60)
        self.assertLessEqual(JOBS['rust']['timeout-minutes'] + JOBS['web']['timeout-minutes'], 8 * 60)

    def test_the_shard_is_judged_against_the_base_the_plan_set_and_on_the_commit_it_planned(self) -> None:
        job = JOBS['rust']
        self.assertEqual(step_named(job, 'Put the lines wrong')['env']['BASE'], '${{ needs.plan.outputs.base }}')
        self.assertEqual(step_named(job, 'Put the lines wrong')['run'], 'scripts/ci/mutants-in-diff.sh "${BASE}"')
        checkout = next(step for step in job['steps'] if step.get('uses', '').startswith('actions/checkout@'))
        self.assertEqual(checkout['with']['ref'], '${{ needs.plan.outputs.head }}')

    def test_the_web_lines_are_taken_from_the_same_base_and_capped_at_a_hundred(self) -> None:
        env = step_named(JOBS['web'], 'Put the lines wrong')['env']
        self.assertEqual(env, {'MUTATION_BASE': '${{ needs.plan.outputs.base }}', 'MUTATION_MOST_LINES': 100})
        self.assertNotIn('MUTATION_BLOCKING', env)

    def test_the_web_job_comes_after_the_rust_shards(self) -> None:
        self.assertEqual(JOBS['web']['needs'], ['plan', 'rust'])
        self.assertIn('!cancelled()', JOBS['web']['if'])

    def test_every_job_that_judges_has_a_read_only_token_and_a_hosted_runner(self) -> None:
        for name in ('plan', 'rust', 'web'):
            with self.subTest(name):
                grants = JOBS[name].get('permissions', NIGHTLY['permissions'])
                self.assertTrue(set(grants.values()) <= {'read'}, grants)
                self.assertEqual(JOBS[name]['runs-on'], 'ubuntu-latest')

    def test_the_job_that_writes_is_hosted_and_may_write_issues_only(self) -> None:
        job = JOBS['report']
        self.assertEqual(job['runs-on'], 'ubuntu-latest')
        self.assertEqual(job['permissions'], {'contents': 'read', 'issues': 'write'})

    def test_the_report_runs_after_a_failed_shard_too_since_it_files_what_the_others_found(self) -> None:
        self.assertEqual(JOBS['report']['needs'], ['plan', 'rust', 'web'])
        self.assertIn('!cancelled()', JOBS['report']['if'])

    def test_the_state_is_kept_thirty_days_and_a_night_without_it_judges_the_last_day(self) -> None:
        upload = JOBS['report']['steps'][-1]
        self.assertEqual((upload['with']['name'], upload['with']['path'], upload['with']['retention-days']), ('mutants-nightly-state', 'state.json', 30))
        self.assertIn("--before='24 hours ago'", step_named(JOBS['plan'], 'Find the Rust lines')['run'])

    def test_no_step_runs_a_script_that_is_not_in_the_repository(self) -> None:
        for name, job in JOBS.items():
            for script in re.findall(r'scripts/ci/[A-Za-z0-9_.-]+', steps_text(job)):
                with self.subTest(job=name, script=script):
                    self.assertTrue((ROOT / script).is_file(), script)

    def test_no_script_of_a_step_has_an_expression_in_its_text_and_takes_values_from_its_environment(self) -> None:
        for workflow in (NIGHTLY, START):
            for name, job in workflow['jobs'].items():
                for step in job.get('steps', []):
                    with self.subTest(job=name, step=step.get('name')):
                        self.assertNotIn('${{', step.get('run', ''), 'a value goes in through env: and is read as a shell variable')

    def test_the_report_keeps_the_head_the_plan_judged(self) -> None:
        step = next(step for step in JOBS['report']['steps'] if step.get('name') == 'The files left for the next night')
        self.assertEqual(step['env']['HEAD'], '${{ needs.plan.outputs.head }}')
        self.assertIn('--head "${HEAD}"', step['run'])

    def test_a_third_party_action_is_pinned_to_a_commit(self) -> None:
        for job in JOBS.values():
            for step in job['steps']:
                uses = step.get('uses', '')
                if uses and not uses.startswith('./'):
                    self.assertRegex(uses, r'@[0-9a-f]{40}$', uses)

    def test_the_artifact_of_each_shard_is_named_by_its_index(self) -> None:
        upload = next(step for step in JOBS['rust']['steps'] if step.get('uses', '').startswith('actions/upload-artifact@'))
        self.assertEqual(upload['with']['name'], 'mutants-nightly-rust-${{ strategy.job-index }}')
        download = next(step for step in JOBS['report']['steps'] if 'pattern' in step.get('with', {}))
        self.assertEqual(download['with']['pattern'], 'mutants-nightly-rust-*')


def run_script(name: str, *arguments: str, path: str = '') -> subprocess.CompletedProcess:
    env = {'PATH': path + ':/usr/bin:/bin' if path else '/usr/bin:/bin'}
    return subprocess.run([str(ROOT / 'scripts' / 'ci' / name), *arguments], capture_output=True, text=True, check=False, env=env)


class TheAnswers(unittest.TestCase):
    def work(self, folder: str, name: str, outcomes: str = '{}', mutants: str = '[]') -> None:
        place = Path(folder) / 'work' / name
        place.mkdir(parents=True)
        (place / 'outcomes.json').write_text(outcomes)
        (place / 'mutants.json').write_text(mutants)

    def test_the_merged_outcomes_are_kept_when_there_are_some(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            self.work(folder, 'mutants.out', '{"a": 1}')
            self.work(folder, 'mutants.out.merged', '{"b": 2}')
            result = run_script('mutants-nightly-answers.sh', f'{folder}/work', f'{folder}/answers/0')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((Path(folder) / 'answers' / '0' / 'outcomes.json').read_text(), '{"b": 2}')

    def test_the_first_pass_is_kept_when_no_second_pass_ran(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            self.work(folder, 'mutants.out', '{"a": 1}', '[1]')
            run_script('mutants-nightly-answers.sh', f'{folder}/work', f'{folder}/answers/1')
            self.assertEqual((Path(folder) / 'answers' / '1' / 'mutants.json').read_text(), '[1]')

    def test_a_shard_with_no_outcomes_keeps_nothing_and_is_not_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            result = run_script('mutants-nightly-answers.sh', f'{folder}/work', f'{folder}/answers/2')
            self.assertEqual(result.returncode, 0)
            self.assertFalse((Path(folder) / 'answers').exists())
            self.assertIn('No outcomes in', result.stdout)

    def test_a_pass_with_outcomes_and_no_list_of_mutants_is_not_kept(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            self.work(folder, 'mutants.out')
            (Path(folder) / 'work' / 'mutants.out' / 'mutants.json').unlink()
            run_script('mutants-nightly-answers.sh', f'{folder}/work', f'{folder}/answers/0')
            self.assertFalse((Path(folder) / 'answers').exists())


FAKE_GH = """#!/usr/bin/env bash
# run list -> the ids in $FAKE_RUNS; run download RUN ... --dir D -> state.json in D for the runs in $FAKE_WITH_STATE
echo "$@" >> "${FAKE_LOG}"
if [ "$2" = list ]; then for id in ${FAKE_RUNS}; do echo "${id}"; done; exit 0; fi
run="$3"
dir=""
for argument in "$@"; do if [ "${previous:-}" = --dir ]; then dir="${argument}"; fi; previous="${argument}"; done
for id in ${FAKE_WITH_STATE}; do
  if [ "${id}" = "${run}" ]; then echo '{"head": "abc", "pending": {"a.rs": "def"}}' > "${dir}/state.json"; exit 0; fi
done
exit 1
"""


class TheState(unittest.TestCase):
    def run_state(self, runs: str, with_state: str) -> tuple:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        bin_dir = Path(folder.name) / 'bin'
        bin_dir.mkdir()
        (bin_dir / 'gh').write_text(FAKE_GH)
        (bin_dir / 'gh').chmod(0o755)
        log = Path(folder.name) / 'log'
        env = {'PATH': f'{bin_dir}:/usr/bin:/bin', 'FAKE_RUNS': runs, 'FAKE_WITH_STATE': with_state, 'FAKE_LOG': str(log)}
        result = subprocess.run([str(ROOT / 'scripts' / 'ci' / 'mutants-nightly-state.sh'), 'acme/app', f'{folder.name}/in'], capture_output=True, text=True, check=False, env=env)
        return result, Path(folder.name) / 'in' / 'state.json', log.read_text()

    def test_the_newest_run_with_a_state_gives_it(self) -> None:
        result, state, log = self.run_state('30 20 10', '20 10')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(state.is_file())
        self.assertIn('State of run 20: {"head":"abc","pending":1}', result.stdout)
        self.assertNotIn('download 10', log)

    def test_the_runs_asked_for_are_the_successful_ones_of_the_nightly_workflow(self) -> None:
        _, _, log = self.run_state('30', '30')
        self.assertIn('run list --repo acme/app --workflow mutation-nightly.yml --status success --limit 5', log)
        self.assertIn('run download 30 --repo acme/app --name mutants-nightly-state', log)

    def test_no_run_with_a_state_is_not_an_error(self) -> None:
        result, state, _ = self.run_state('30 20', '')
        self.assertEqual(result.returncode, 0)
        self.assertFalse(state.is_file())
        self.assertIn('No state of an earlier run', result.stdout)

    def test_no_run_at_all_is_not_an_error(self) -> None:
        result, _, _ = self.run_state('', '')
        self.assertEqual(result.returncode, 0)
        self.assertIn('No state of an earlier run', result.stdout)


if __name__ == '__main__':
    unittest.main()
