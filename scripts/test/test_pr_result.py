"""The verdict of pr.yml's `pr-result` job and the table of times (agency#1823), and that pr.yml holds together with the script."""

from __future__ import annotations

import importlib.util
import json
import re
import os
import subprocess
import sys
import tempfile
import time
import unittest
import unittest.mock
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
PR_YML = ROOT / '.github' / 'workflows' / 'pr.yml'


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / 'ci' / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESULT = load('pr_result')
AREAS = tuple(RESULT.AREA_JOBS)
# The workflow a job calls, where it is not `<area>.yml`.
WORKFLOW_OF = {
    'area-android-client': 'android-client.yml',
    'area-android-inbox': 'android-inbox.yml',
    'area-android-protocol': 'android-protocol.yml',
    'area-desktop-prototype': 'desktop-prototype.yml',
    'area-desktop-installer': 'desktop-words.yml',
    'area-desktop-words': 'desktop-words.yml',
    'area-mutation-rust': 'mutation-rust.yml',
    'area-proofs-kani': 'proto-kani.yml',
    'area-proofs-tla': 'tla-model.yml',
    'area-proofs-tla-rules': 'tla-model.yml',
    'area-macos': 'macos.yml',
}


# The shards of check_tla.py each job of pr.yml that calls the TLA+ workflow runs (agency#3713).
SHARDS_OF = {'area-proofs-tla': ['others'], 'area-proofs-tla-rules': ['rule-breakings', 'rule-breakings-node']}


# What a job of pr-advisory.yml gives the workflow it calls: the Rust mutants run no shards for a pull request (agency#3083).
INPUTS_OF = {'area-mutation-rust': {'with': {'shards': False}}}


def run_needs(picked: set[str], results: dict[str, str] | None = None, changes: str = 'success') -> dict:
    """The `needs` of pr-result when `picked` areas were picked: each picked area passed, the others were skipped, unless `results` says otherwise."""
    outputs = {area: ('true' if area in picked else 'false') for area in AREAS}
    needs = {'changes': {'result': changes, 'outputs': outputs}}
    for area, jobs in RESULT.AREA_JOBS.items():
        for job in jobs:
            needs[job] = {'result': 'success' if area in picked else 'skipped', 'outputs': {}}
    for job, result in (results or {}).items():
        needs[job] = {'result': result, 'outputs': {}}
    return needs


class Verdict(unittest.TestCase):
    def test_what_was_picked_passed_and_the_rest_was_left_out(self) -> None:
        ok, lines = RESULT.verdict(run_needs({'rust', 'e2e'}))
        self.assertTrue(ok, lines)

    def test_the_desktop_stand_in_is_judged_with_the_desktop(self) -> None:
        # pr.yml keeps a job named area-desktop-installer, which runs the words check, until the follow-up of agency#2342 removes it.
        self.assertTrue(RESULT.verdict(run_needs({'desktop', 'desktop-words'}))[0])
        ok, lines = RESULT.verdict(run_needs({'desktop', 'desktop-words'}, {'area-desktop-installer': 'skipped'}))
        self.assertFalse(ok)
        self.assertTrue(any('area-desktop-installer' in line for line in lines), lines)

    def test_a_retired_job_may_be_absent_from_the_run_and_any_other_may_not(self) -> None:
        picked = {'desktop', 'desktop-words'}
        gone = {job: result for job, result in run_needs(picked).items() if job != 'area-desktop-installer'}
        self.assertTrue(RESULT.verdict(gone)[0], 'the run of a pull request that removes the stand-in')
        ok, lines = RESULT.verdict({job: result for job, result in run_needs(picked).items() if job != 'area-desktop-prototype'})
        self.assertFalse(ok)
        self.assertTrue(any('area-desktop-prototype' in line and 'not there' in line for line in lines), lines)

    def test_a_retired_job_that_the_run_has_is_judged_like_any_other(self) -> None:
        for result in ('failure', 'cancelled', 'skipped'):
            ok, lines = RESULT.verdict(run_needs({'desktop', 'desktop-words'}, {'area-desktop-installer': result}))
            self.assertFalse(ok, result)
            self.assertTrue(any('area-desktop-installer' in line for line in lines), lines)

    def test_every_retired_job_is_one_pr_yml_still_runs(self) -> None:
        self.assertEqual(RESULT.RETIRED_JOBS - RESULT.JUDGED_JOBS, frozenset(), 'a name left in the list after its job was removed: remove the name')

    def test_a_change_that_picks_nothing_still_passes(self) -> None:
        ok, lines = RESULT.verdict(run_needs(set()))
        self.assertTrue(ok, lines)

    def test_a_picked_area_that_failed_or_was_cancelled_fails(self) -> None:
        for result in ('failure', 'cancelled'):
            ok, lines = RESULT.verdict(run_needs({'rust', 'web'}, {'area-web': result}))
            self.assertFalse(ok, result)
            self.assertTrue(any('area-web' in line and result in line for line in lines), lines)

    def test_a_picked_area_that_was_skipped_fails(self) -> None:
        ok, lines = RESULT.verdict(run_needs({'rust'}, {'area-rust': 'skipped'}))
        self.assertFalse(ok)
        self.assertTrue(any('area-rust should be success' in line for line in lines), lines)

    def test_an_area_that_was_not_picked_but_ran_fails(self) -> None:
        ok, _ = RESULT.verdict(run_needs({'rust'}, {'area-web': 'success'}))
        self.assertFalse(ok)

    def test_a_changes_job_that_did_not_pass_fails_though_every_area_was_skipped(self) -> None:
        for result in ('failure', 'cancelled', 'skipped'):
            needs = run_needs(set(), changes=result)
            ok, lines = RESULT.verdict(needs)
            self.assertFalse(ok, result)
            self.assertTrue(any(line.startswith('changes:') for line in lines), lines)

    def test_no_changes_job_in_the_results_fails(self) -> None:
        needs = run_needs(set())
        del needs['changes']
        self.assertFalse(RESULT.verdict(needs)[0])

    def test_an_area_the_pick_does_not_answer_fails(self) -> None:
        needs = run_needs({'rust'})
        del needs['changes']['outputs']['web']
        ok, lines = RESULT.verdict(needs)
        self.assertFalse(ok)
        self.assertTrue(any(line.startswith('web:') for line in lines), lines)
        needs['changes']['outputs']['web'] = ''
        self.assertFalse(RESULT.verdict(needs)[0])

    def test_a_job_the_script_does_not_know_that_failed_fails(self) -> None:
        self.assertFalse(RESULT.verdict(run_needs({'rust'}, {'area-new': 'failure'}))[0])
        self.assertTrue(RESULT.verdict(run_needs({'rust'}, {'area-new': 'skipped'}))[0])

    def test_every_job_of_an_area_with_several_is_held_to_the_pick(self) -> None:
        for area, jobs in RESULT.AREA_JOBS.items():
            for job in jobs:
                with self.subTest(area=area, job=job):
                    ok, lines = RESULT.verdict(run_needs({area}, {job: 'failure'}))
                    self.assertFalse(ok)
                    self.assertTrue(any(job in line and 'failure' in line for line in lines), lines)
                    self.assertFalse(RESULT.verdict(run_needs({area}, {job: 'skipped'}))[0], 'a job of a picked area that was skipped')
                    self.assertFalse(RESULT.verdict(run_needs(set(), {job: 'success'}))[0], 'a job of an area not picked that ran')

    def test_the_mutation_area_is_not_judged(self) -> None:
        for area, jobs in RESULT.ADVISORY_AREA_JOBS.items():
            with self.subTest(area=area):
                needs = run_needs({'rust'})
                needs['changes']['outputs'][area] = 'true'
                self.assertTrue(RESULT.verdict(needs)[0], 'picked and not waited for')
                for result in ('failure', 'cancelled', 'skipped', 'success'):
                    needs.update({job: {'result': result, 'outputs': {}} for job in jobs})
                    self.assertTrue(RESULT.verdict(needs)[0], f'{jobs} {result}')

    def test_a_job_that_is_not_in_the_results_is_not_a_pass(self) -> None:
        needs = run_needs({'rust'})
        del needs['area-rust']
        self.assertFalse(RESULT.verdict(needs)[0])

    def test_the_command_exits_with_the_verdict(self) -> None:
        import json
        script = str(ROOT / 'scripts' / 'ci' / 'pr_result.py')
        def exit_code(needs: str | None, base: str | None = 'main', default: str | None = 'main') -> int:
            env = {key: value for key, value in os.environ.items() if key not in ('NEEDS', 'BASE_REF', 'DEFAULT_BRANCH', 'GITHUB_EVENT_NAME', 'GITHUB_REF')}
            env.update({'BASE_REF': base, 'DEFAULT_BRANCH': default})
            if needs is not None:
                env['NEEDS'] = needs
            env = {key: value for key, value in env.items() if value is not None}
            return subprocess.run([sys.executable, '-I', '-B', script, 'verdict'], env=env, capture_output=True).returncode
        self.assertEqual(exit_code(json.dumps(run_needs({'web'}))), 0)
        self.assertEqual(exit_code(json.dumps(run_needs({'web'}, {'area-web': 'failure'}))), 1)
        self.assertEqual(exit_code('not json'), 1)
        self.assertEqual(exit_code(None), 1)
        passing = json.dumps(run_needs({'web'}))
        self.assertEqual(exit_code(passing, base='feat/other'), 1, 'a pull request to another branch is not judged')
        self.assertEqual(exit_code(passing, base=None), 1, 'a base that is not known is not main')
        self.assertEqual(exit_code(passing, default=None), 1, 'a default branch that is not known is not a match')
        self.assertEqual(exit_code(passing, base='', default=''), 1, 'two empty names are not the same branch')
        self.assertEqual(exit_code(passing, base='release', default='release'), 0, 'the default branch is whatever the repository says')

    def test_the_log_of_a_wrong_base_says_which_base_and_which_default_branch(self) -> None:
        import json
        script = str(ROOT / 'scripts' / 'ci' / 'pr_result.py')
        env = {key: value for key, value in os.environ.items() if key not in ('NEEDS', 'BASE_REF', 'DEFAULT_BRANCH', 'GITHUB_EVENT_NAME', 'GITHUB_REF')}
        env.update({'NEEDS': json.dumps(run_needs({'web'})), 'BASE_REF': 'feat/other', 'DEFAULT_BRANCH': 'main'})
        done = subprocess.run([sys.executable, '-I', '-B', script, 'verdict'], env=env, capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)
        self.assertIn('feat/other', done.stdout, 'a red pr-result must say why in the log')
        self.assertIn('main', done.stdout)
        self.assertIn('web: picked=true', done.stdout, 'the lines of the areas are still printed beside the base')
        env['BASE_REF'] = 'main'
        done = subprocess.run([sys.executable, '-I', '-B', script, 'verdict'], env=env, capture_output=True, text=True)
        self.assertEqual(done.returncode, 0)
        self.assertNotIn('goes to', done.stdout, 'a pull request to the default branch has no wrong-base line')

    def test_a_base_other_than_the_default_branch_is_named_and_a_name_cannot_start_a_log_line(self) -> None:
        self.assertEqual(RESULT.base_problems('main', 'main'), [])
        for base, default in ((None, 'main'), ('main', None), ('', '')):
            self.assertIn('not known', RESULT.base_problems(base, default)[0])
        line = RESULT.base_problems('feat/x', 'main')[0]
        self.assertIn('feat/x', line)
        self.assertIn('main', line)
        self.assertNotIn('\n', RESULT.base_problems('a\n::error::b', 'main')[0])

    def test_a_value_of_the_event_with_a_control_character_does_not_start_a_log_line(self) -> None:
        ok, lines = RESULT.verdict(run_needs({'rust'}, {'area-rust': '::error::x\nfailure'}))
        self.assertFalse(ok)
        self.assertFalse(any('\n' in line for line in lines))


class TimingsReadFailure(unittest.TestCase):
    def run_timings(self, reader) -> tuple[int, str]:
        import contextlib
        import io
        original, buffer = RESULT.read_jobs, io.StringIO()
        RESULT.read_jobs = reader
        try:
            with contextlib.redirect_stdout(buffer):
                status = RESULT.main(['pr_result.py', 'timings'])
        finally:
            RESULT.read_jobs = original
        return status, buffer.getvalue()

    def test_a_server_error_of_the_job_list_leaves_the_table_out_and_does_not_fail_the_step(self) -> None:
        def broken(repo: str, run_id: str) -> list[dict]:
            raise subprocess.CalledProcessError(1, ['gh', 'api'])
        with unittest.mock.patch.dict(os.environ, {'REPO': 'acme/app', 'RUN_ID': '1'}):
            status, output = self.run_timings(broken)
        self.assertEqual(status, 0)
        self.assertIn('could not be read', output)

    def test_jobs_that_are_read_are_printed_as_a_table(self) -> None:
        job = {'name': 'rust / test', 'conclusion': 'success', 'status': 'completed', 'created_at': '2026-12-03T10:00:00Z', 'started_at': '2026-12-03T10:00:20Z', 'completed_at': '2026-12-03T10:03:25Z'}
        with unittest.mock.patch.dict(os.environ, {'REPO': 'acme/app', 'RUN_ID': '1'}):
            status, output = self.run_timings(lambda repo, run_id: [job])
        self.assertEqual(status, 0)
        self.assertIn('rust / test', output)
        self.assertNotIn('could not be read', output)


class Timings(unittest.TestCase):
    def job(self, name: str, created: str, started: str, completed: str, conclusion: str = 'success') -> dict:
        return {'name': name, 'conclusion': conclusion, 'status': 'completed', 'created_at': created, 'started_at': started, 'completed_at': completed}

    def test_the_wait_is_created_to_started_and_the_run_started_to_completed(self) -> None:
        rows = RESULT.timings([self.job('rust / test', '2026-12-03T10:00:00Z', '2026-12-03T10:00:20Z', '2026-12-03T10:03:25Z')])
        self.assertEqual(rows[-1], '| rust / test | success | 20 s | 3 min 5 s |')

    def test_a_skipped_job_has_no_times_and_the_job_that_writes_the_table_is_not_in_it(self) -> None:
        rows = RESULT.timings([
            self.job('area-web', '2026-12-03T10:00:00Z', '2026-12-03T10:00:00Z', '2026-12-03T10:00:00Z', 'skipped'),
            self.job('pr-result', '2026-12-03T10:00:00Z', '2026-12-03T10:00:05Z', '2026-12-03T10:00:09Z'),
        ])
        self.assertEqual(rows[2:], ['| area-web | skipped | - | - |'])

    def test_a_job_that_has_not_finished_has_no_run_time(self) -> None:
        rows = RESULT.timings([{'name': 'e2e', 'status': 'in_progress', 'conclusion': None, 'created_at': '2026-12-03T10:00:00Z', 'started_at': '2026-12-03T10:00:10Z', 'completed_at': None}])
        self.assertEqual(rows[-1], '| e2e | in_progress | 10 s | - |')

    def test_a_name_cannot_break_the_table_or_a_log_line(self) -> None:
        rows = RESULT.timings([self.job('a | b\nc', '2026-12-03T10:00:00Z', '2026-12-03T10:00:00Z', '2026-12-03T10:00:01Z')])
        self.assertEqual(len(rows), 3)
        self.assertEqual(rows[-1].count('|'), 5)


class PrYml(unittest.TestCase):
    """pr.yml and pr_result.py name the same jobs, and the picker's areas are the ones the outputs carry."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.document = yaml.safe_load(PR_YML.read_text())
        cls.jobs = cls.document['jobs']

    def test_every_area_of_the_script_has_a_job_that_calls_its_workflow_when_picked(self) -> None:
        for area, jobs in RESULT.AREA_JOBS.items():
            self.assertEqual(self.jobs['changes']['outputs'][area], f'${{{{ steps.pick.outputs.{area} }}}}')
            for job in jobs:
                with self.subTest(area=area, job=job):
                    self.assertIn(job, self.jobs)
                    self.assertEqual(self.jobs[job]['needs'], 'changes')
                    self.assertEqual(self.jobs[job]['if'], f"needs.changes.outputs.{area} == 'true'")
                    self.assertEqual(self.jobs[job]['uses'], f'./.github/workflows/{WORKFLOW_OF.get(job, area + ".yml")}')
                    if job in SHARDS_OF:
                        self.assertEqual(set(self.jobs[job]), {'needs', 'if', 'uses', 'with'})
                        self.assertEqual(json.loads(self.jobs[job]['with']['shards']), SHARDS_OF[job])
                    else:
                        self.assertEqual(set(self.jobs[job]), {'needs', 'if', 'uses'}, 'nothing else is set on a job that calls a workflow')

    def test_no_area_job_is_missing_from_the_script_or_from_what_pr_result_waits_for(self) -> None:
        area_jobs = {name for name in self.jobs if name.startswith('area-')}
        self.assertEqual(area_jobs, RESULT.JUDGED_JOBS, 'the areas that report beside it are not in this run: they would hold it open')
        # cross-area-reads is no area: it runs for every change, and the verdict fails it as a job the script does not know that did not pass (agency#3685).
        self.assertEqual(set(self.jobs['pr-result']['needs']), {'changes', 'cross-area-reads'} | RESULT.JUDGED_JOBS, 'it waits for what it judges and for nothing else')

    def test_every_workflow_the_entry_calls_can_be_called(self) -> None:
        for name, job in self.jobs.items():
            if 'uses' not in job:
                continue
            with self.subTest(job=name):
                called = yaml.safe_load((ROOT / job['uses']).read_text())
                self.assertIn('workflow_call', called.get('on', called.get(True)), f"{job['uses']} cannot be called")

    def test_pr_result_runs_whatever_the_other_jobs_did(self) -> None:
        self.assertEqual(self.jobs['pr-result']['if'], 'always()')

    def test_pr_result_runs_the_script_of_the_default_branch_as_the_run_was_made_not_the_pull_requests(self) -> None:
        steps = self.jobs['pr-result']['steps']
        checkouts = [step for step in steps if str(step.get('uses', '')).startswith('actions/checkout@')]
        self.assertEqual(len(checkouts), 1)
        # The merge commit of the run for a pull request (it holds this file as the run has it, and the parent the default branch of that moment), the default
        # branch for a run by hand (its own ref is a snapshot branch, which nobody reviewed).
        self.assertEqual(checkouts[0]['with']['ref'], "${{ github.event_name == 'pull_request' && github.sha || github.event.repository.default_branch }}")
        self.assertEqual(checkouts[0]['with']['fetch-depth'], 2, 'the first parent of the merge commit is not there')
        back = next(step for step in steps if step.get('run') == 'git checkout -q --detach HEAD^1')
        self.assertEqual(back['if'], "github.event_name == 'pull_request'")
        self.assertEqual(steps.index(checkouts[0]) + 1, steps.index(back), 'a step between the checkout and the move to the parent')
        default_branch_scripts = ('scripts/ci/check-pr-title.sh', 'scripts/ci/check-pr-owner.sh', 'python3 -I -B scripts/ci/check_case_twins.py "$GITHUB_SHA"',
                                 'python3 -I -B scripts/ci/check_put_back.py "$GITHUB_SHA"')
        self.assertTrue(all('scripts/ci/pr_result.py' in step['run'] or step['run'] in default_branch_scripts for step in steps if 'run' in step and step is not back))
        for step in steps[steps.index(back) + 1:]:
            self.assertNotIn('refs/', str(step.get('run', '')))

    def test_neither_job_reads_a_script_from_a_moving_branch_for_a_pull_request(self) -> None:
        # The tip of the default branch moves after the run begins: a script of it can know jobs and outputs that this file does not declare.
        text = PR_YML.read_text()
        self.assertEqual(text.count('refs/remotes/origin/$DEFAULT_BRANCH'), 1, 'only the run by hand reads the default branch by name')
        self.assertNotIn("ref: ${{ github.event.repository.default_branch }}", text)

    def test_a_proof_that_fails_fails_the_pull_request_that_picked_it(self) -> None:
        # agency#2013: the proofs are judged, the mutants are not.
        self.assertEqual(RESULT.AREA_JOBS['kani'], ('area-proofs-kani',))
        self.assertEqual(RESULT.AREA_JOBS['proofs'], ('area-proofs-tla',))
        self.assertEqual(RESULT.AREA_JOBS['proofs-rules'], ('area-proofs-tla-rules',))
        for area in ('kani', 'proofs', 'proofs-rules'):
            self.assertNotIn(area, RESULT.ADVISORY_AREA_JOBS)
            for job in RESULT.AREA_JOBS[area]:
                with self.subTest(job=job):
                    self.assertFalse(RESULT.verdict(run_needs({area}, {job: 'failure'}))[0])

    def test_a_shard_that_is_not_picked_is_skipped_and_passes_and_one_that_is_picked_must_run(self) -> None:
        # agency#3713: the rule model's two legs are an area of their own. Not picked, they are skipped and the pull request is not red for it; picked and skipped, or
        # picked and not passed, they are red: a skip is never a pass for the models the shard holds.
        self.assertTrue(RESULT.verdict(run_needs({'proofs'}))[0], 'the other models alone')
        self.assertTrue(RESULT.verdict(run_needs({'proofs', 'proofs-rules'}))[0])
        self.assertTrue(RESULT.verdict(run_needs(set()))[0])
        ok, problems = RESULT.verdict(run_needs({'proofs', 'proofs-rules'}, {'area-proofs-tla-rules': 'skipped'}))
        self.assertFalse(ok)
        self.assertIn('proofs-rules: picked, so area-proofs-tla-rules should be success, it is skipped', problems)
        for result in ('failure', 'cancelled'):
            self.assertFalse(RESULT.verdict(run_needs({'proofs', 'proofs-rules'}, {'area-proofs-tla-rules': result}))[0], result)
        ok, problems = RESULT.verdict(run_needs({'proofs'}, {'area-proofs-tla-rules': 'success'}))
        self.assertFalse(ok, 'a shard that ran without being picked says the pick and the workflow disagree')
        self.assertIn('proofs-rules: not picked, so area-proofs-tla-rules should be skipped, it is success', problems)

    def test_no_job_that_pr_result_judges_lets_itself_fail(self) -> None:
        # A job with continue-on-error reports a failure as a success to the workflow that calls it, so pr-result would pass a proof that failed.
        for name in sorted(RESULT.JUDGED_JOBS):
            called = yaml.safe_load((ROOT / self.jobs[name]['uses']).read_text())
            for job_id, job in called['jobs'].items():
                with self.subTest(job=name, called=job_id):
                    self.assertNotIn('continue-on-error', job)

    def test_pr_result_checks_the_title_of_a_pull_request_as_the_api_has_it_now_not_as_the_event_had_it(self) -> None:
        step = next(step for step in self.jobs['pr-result']['steps'] if step.get('run') == 'scripts/ci/check-pr-title.sh')
        self.assertEqual(step['if'], "always() && github.event_name == 'pull_request' && steps.base.outcome == 'success'",
                         'checked whatever the verdict, only for a pull request, and only with the default branch checked out')
        back = next(step for step in self.jobs['pr-result']['steps'] if step.get('run') == 'git checkout -q --detach HEAD^1')
        self.assertEqual(back['id'], 'base')
        self.assertEqual(step['env'], {
            'GH_TOKEN': '${{ github.token }}',
            'PR_REPO': '${{ github.repository }}',
            'PR_NUMBER': '${{ github.event.pull_request.number }}',
            'PR_AUTHOR': '${{ github.event.pull_request.user.login }}',
        })
        self.assertNotIn('github.event.pull_request.title', (ROOT / '.github' / 'workflows' / 'pr.yml').read_text(), 'a rerun replays the event: its title is an old one')
        self.assertNotIn('github.event.pull_request.body', (ROOT / '.github' / 'workflows' / 'pr.yml').read_text())
        self.assertEqual(self.jobs['pr-result']['permissions']['pull-requests'], 'read', 'the API read of the title')
        self.assertNotIn('${{', step['run'], 'text anyone can write never goes into the script')
        self.assertIn('edited', self.document[True]['pull_request']['types'], 'an edited title is checked again')

    def test_pr_result_checks_the_owner_line_of_a_pull_request_as_the_api_has_the_body_now(self) -> None:
        steps = self.jobs['pr-result']['steps']
        step = next(step for step in steps if step.get('run') == 'scripts/ci/check-pr-owner.sh')
        title = next(step for step in steps if step.get('run') == 'scripts/ci/check-pr-title.sh')
        self.assertEqual(step['if'], title['if'], 'checked whatever the verdict, only for a pull request, and only with the default branch checked out')
        self.assertEqual(step['env'], {**title['env'], 'PR_HEAD_REF': '${{ github.event.pull_request.head.ref }}'}, 'the body comes from the API, a bot is told apart by its login and a train by its branch')
        self.assertNotIn('${{', step['run'], 'text anyone can write never goes into the script')
        self.assertGreater(steps.index(step), steps.index(next(step for step in steps if step.get('id') == 'base')), 'after the checkout of the default branch')

    def test_a_change_to_the_script_or_to_the_picker_selects_everything(self) -> None:
        picker = ROOT / 'scripts' / 'ci' / 'pick-checks.py'
        spec = importlib.util.spec_from_file_location('pick_checks', picker)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        for path in ('scripts/ci/pr_result.py', 'scripts/ci/pr_areas.py', '.github/workflows/pr.yml'):
            flags, _ = module.pick([path])
            self.assertTrue(all(flags.values()), path)

    def test_the_areas_have_the_names_the_picker_prints(self) -> None:
        picker = ROOT / 'scripts' / 'ci' / 'pick-checks.py'
        printed = subprocess.run([sys.executable, '-I', '-B', str(picker), '--all'], capture_output=True, text=True, check=True).stdout
        names = {line.split('=')[0] for line in printed.splitlines()}
        areas = set(RESULT.AREA_JOBS) | set(RESULT.ADVISORY_AREA_JOBS)
        self.assertTrue(areas <= names, areas - names)

    def pick_step(self) -> dict:
        return next(step for step in self.jobs['changes']['steps'] if step.get('id') == 'pick')

    def test_the_picker_is_the_merge_commits_default_branch_and_reads_the_change_from_base_to_head(self) -> None:
        step = self.pick_step()
        self.assertIn('git show "HEAD^1:scripts/ci/pick-checks.py"', step['run'])
        self.assertIn('git show "refs/remotes/origin/$DEFAULT_BRANCH:scripts/ci/pick-checks.py"', step['run'])
        self.assertEqual(step['env']['DEFAULT_BRANCH'], '${{ github.event.repository.default_branch }}')
        self.assertIn('--repo . "$BASE_SHA" "$HEAD_SHA"', step['run'])
        self.assertIn('set -o pipefail', step['run'])
        self.assertEqual(step['env']['BASE_SHA'], '${{ github.event.pull_request.base.sha }}')
        self.assertEqual(step['env']['HEAD_SHA'], '${{ github.event.pull_request.head.sha }}')
        self.assertEqual(step['env']['HEAD_REF'], '${{ github.event.pull_request.head.ref }}', 'the picker knows a merge train by its branch')

    def merge_commit_repo(self, folder: str) -> tuple[Path, dict[str, str]]:
        """A repository as a pull request's run finds it: the base predates the scripts, the default branch gets them (`v1`), the pull request (which
        rewrites both scripts) is merged into that moment of the default branch, and the default branch then moves on (`v2`). The checkout is the merge commit."""
        repo = Path(folder) / 'repo'
        def git(*args: str) -> str:
            return subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.com', *args], check=True, capture_output=True, text=True).stdout.strip()
        def write(path: str, text: str) -> None:
            (repo / path).parent.mkdir(parents=True, exist_ok=True)
            (repo / path).write_text(text)
        repo.mkdir()
        git('init', '-q', '-b', 'main')
        write('web/a.ts', 'a\n')
        git('add', '.')
        git('commit', '-q', '-m', 'base')
        base = git('rev-parse', 'HEAD')
        git('checkout', '-q', '-b', 'pr')
        write('web/a.ts', 'b\n')
        write('scripts/ci/pick-checks.py', 'raise SystemExit("the pull request\'s own picker")\n')
        write('scripts/ci/pr_result.py', 'print("the pull request\'s own script")\n')
        git('add', '.')
        git('commit', '-q', '-m', 'the pull request')
        head = git('rev-parse', 'HEAD')
        git('checkout', '-q', 'main')
        write('scripts/ci/pick-checks.py', (ROOT / 'scripts' / 'ci' / 'pick-checks.py').read_text())
        write('scripts/ci/pr_result.py', 'print("v1")\n')
        git('add', '.')
        git('commit', '-q', '-m', 'the scripts land on the default branch')
        default_then = git('rev-parse', 'HEAD')
        git('merge', '-q', '--no-ff', '-X', 'theirs', '-m', 'the merge commit of the run', 'pr')  # the tree of the merge holds the pull request's scripts
        merge = git('rev-parse', 'HEAD')
        git('checkout', '-q', '-b', 'moves', default_then)
        write('scripts/ci/pr_result.py', 'print("v2")\n')
        write('scripts/ci/pick-checks.py', (ROOT / 'scripts' / 'ci' / 'pick-checks.py').read_text() + '# the tip now\n')
        git('commit', '-q', '-am', 'the default branch moves on after the run began')
        git('update-ref', 'refs/remotes/origin/main', git('rev-parse', 'HEAD'))
        git('checkout', '-q', '--detach', merge)
        return repo, {'base': base, 'head': head, 'merge': merge}

    def test_the_picker_of_a_run_is_the_default_branch_of_its_merge_commit_not_the_pull_requests_nor_the_tip_now(self) -> None:
        """The step as the workflow has it, in a repository whose base commit has no picker: only the merge commit's first parent has it."""
        step = self.pick_step()
        with tempfile.TemporaryDirectory() as folder:
            repo, commits = self.merge_commit_repo(folder)
            scratch = Path(folder) / 'scratch'
            scratch.mkdir()
            self.assertNotEqual(subprocess.run(['git', '-C', str(repo), 'cat-file', '-e', f"{commits['base']}:scripts/ci/pick-checks.py"], capture_output=True).returncode, 0)
            output, summary = scratch / 'output', scratch / 'summary'
            env = {**os.environ, 'DEFAULT_BRANCH': 'main', 'EVENT_NAME': 'pull_request', 'BASE_SHA': commits['base'], 'HEAD_SHA': commits['head'], 'RUNNER_TEMP': str(scratch),
                   'GITHUB_OUTPUT': str(output), 'GITHUB_STEP_SUMMARY': str(summary)}
            done = subprocess.run(['bash', '-e', '-c', step['run']], cwd=repo, env=env, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)
            # The pull request changes the picker: the default branch's picker says that selects everything, and the pull request's own does not run.
            self.assertTrue(all(line.endswith('=true') for line in output.read_text().splitlines()), output.read_text())
            self.assertEqual((scratch / 'pick-checks.py').read_text(), (ROOT / 'scripts' / 'ci' / 'pick-checks.py').read_text())
            # A run by hand has no pull request to diff: it picks every area, with the default branch's picker by name.
            output.write_text('')
            done = subprocess.run(['bash', '-e', '-c', step['run']], cwd=repo, env={**env, 'EVENT_NAME': 'workflow_dispatch', 'BASE_SHA': '', 'HEAD_SHA': ''}, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)
            lines = output.read_text().splitlines()
            self.assertGreaterEqual(len(lines), len(AREAS))
            self.assertEqual([line for line in lines if not line.endswith('=true')], [], 'an area a run by hand does not pick')
            self.assertTrue(set(AREAS) <= {line.split('=')[0] for line in lines})

    def test_the_result_script_of_a_run_is_the_default_branch_of_its_merge_commit(self) -> None:
        steps = self.jobs['pr-result']['steps']
        back = next(step for step in steps if step.get('run') == 'git checkout -q --detach HEAD^1')
        with tempfile.TemporaryDirectory() as folder:
            repo, commits = self.merge_commit_repo(folder)
            done = subprocess.run(['bash', '-e', '-c', back['run']], cwd=repo, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stderr)
            # Not the pull request's own script (it would judge itself), and not the default branch's tip now (it can know what this run's file does not).
            self.assertEqual((repo / 'scripts' / 'ci' / 'pr_result.py').read_text(), 'print("v1")\n')
            self.assertNotEqual(subprocess.run(['git', '-C', str(repo), 'rev-parse', 'HEAD'], capture_output=True, text=True).stdout.strip(), commits['merge'])

    def test_a_base_change_runs_the_workflow_again_and_every_event_runs_everything(self) -> None:
        trigger = self.document.get('on', self.document.get(True))['pull_request']
        self.assertEqual(set(trigger['types']), {'opened', 'synchronize', 'reopened', 'edited'})
        # An edit of the title or body runs no area (test_edit_events.py holds the condition): only `changes` knows of the event, the areas follow it, and
        # pr-result is never skipped, since a skipped pr-result on a head can hide a failure.
        for name, job in self.document['jobs'].items():
            if name.startswith('area-') or name == 'pr-result':
                self.assertNotIn('github.event.action', str(job.get('if', '')), f'{name} is skipped for some events: a skipped pr-result on a head can hide a failure')
        self.assertEqual(self.document['jobs']['pr-result']['if'], 'always()')

    def test_pr_result_is_given_the_base_and_the_default_branch_of_the_repository(self) -> None:
        step = next(step for step in self.document['jobs']['pr-result']['steps'] if 'verdict' in step.get('run', ''))
        self.assertEqual(step['env']['BASE_REF'], '${{ github.event.pull_request.base.ref }}')
        self.assertEqual(step['env']['DEFAULT_BRANCH'], '${{ github.event.repository.default_branch }}')

    def test_it_listens_to_pull_requests_and_to_a_run_by_hand_and_one_run_for_each_replaces_the_one_before(self) -> None:
        self.assertEqual(set(self.document.get('on', self.document.get(True))), {'pull_request', 'workflow_dispatch'})
        # A run by hand has no pull request number: its group is its branch, so that runs by hand on two branches do not cancel each other.
        # A push cancels the run before it; an edit of the title or body has a group of its own, and its pr-result waits for the others (test_edit_events.py).
        self.assertEqual(self.document['concurrency']['group'], "pr-${{ github.event.pull_request.number || github.ref }}${{ github.event.action == 'edited' && !github.event.changes.base && '-edit' || '' }}")



class TheRunByHand(unittest.TestCase):
    """pr.yml run by hand judges only the branch it is for: a release snapshot's."""

    def verdict(self, event: str, ref: str, **extra: str) -> subprocess.CompletedProcess:
        env = {key: value for key, value in os.environ.items() if not key.startswith(('GITHUB_', 'BASE_', 'DEFAULT_'))}
        env.update({'NEEDS': json.dumps(run_needs(set(AREAS))), 'GITHUB_EVENT_NAME': event, 'GITHUB_REF': ref, **extra})
        return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'pr_result.py'), 'verdict'], env=env, capture_output=True, text=True)

    def test_a_run_by_hand_on_a_feature_branch_is_not_a_pass(self) -> None:
        done = self.verdict('workflow_dispatch', 'refs/heads/feat/anything')
        self.assertNotEqual(done.returncode, 0, 'pr-result passes a run by hand on a branch that is no snapshot branch')
        self.assertIn('feat/anything', done.stdout)

    def test_a_run_by_hand_on_the_snapshot_branch_still_passes(self) -> None:
        self.assertEqual(self.verdict('workflow_dispatch', 'refs/heads/test/keep-data-v1.2.3').returncode, 0)

    def test_a_run_by_hand_on_a_near_miss_is_not_a_pass(self) -> None:
        for ref in ('refs/heads/test/keep-data-v1.2', 'refs/heads/test/keep-data-v1.2.3-x', 'refs/heads/x/test/keep-data-v1.2.3',
                    'refs/heads/test/keep-data-v1.2.3\n', 'test/keep-data-v1.2.3', 'refs/tags/test/keep-data-v1.2.3', ''):
            self.assertNotEqual(self.verdict('workflow_dispatch', ref).returncode, 0, repr(ref))

    def test_a_pull_requests_own_run_does_not_need_a_snapshot_branch(self) -> None:
        self.assertEqual(self.verdict('pull_request', 'refs/pull/7/merge', BASE_REF='main', DEFAULT_BRANCH='main').returncode, 0)

    def test_a_run_by_hand_has_no_base_and_needs_none(self) -> None:
        self.assertEqual(self.verdict('workflow_dispatch', 'refs/heads/test/keep-data-v1.2.3').returncode, 0)

    def test_a_pull_request_with_no_base_is_not_a_pass(self) -> None:
        # The base is not defaulted in the workflow: an empty one on a pull request must fail, not take the default branch's name.
        done = self.verdict('pull_request', 'refs/pull/7/merge', DEFAULT_BRANCH='main')
        self.assertNotEqual(done.returncode, 0)
        self.assertIn('base', done.stdout)
        self.assertNotEqual(self.verdict('pull_request', 'refs/pull/7/merge', BASE_REF='main').returncode, 0)

    def test_a_run_by_hand_on_a_snapshot_branch_does_not_hide_a_failed_area(self) -> None:
        env = {key: value for key, value in os.environ.items() if not key.startswith(('GITHUB_', 'BASE_', 'DEFAULT_'))}
        env.update({'NEEDS': json.dumps(run_needs(set(AREAS), {'area-rust': 'failure'})), 'GITHUB_EVENT_NAME': 'workflow_dispatch', 'GITHUB_REF': 'refs/heads/test/keep-data-v1.2.3'})
        done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'pr_result.py'), 'verdict'], env=env, capture_output=True, text=True)
        self.assertNotEqual(done.returncode, 0)

    def test_the_snapshot_workflow_dispatches_on_the_branches_that_count(self) -> None:
        """The two patterns are one: the branch release-snapshot.yml accepts is the branch pr-result accepts."""
        text = (ROOT / '.github' / 'workflows' / 'release-snapshot.yml').read_text()
        found = re.search(r"grep -qE '\^(test/keep-data-v\S+)\$'", text)
        self.assertIsNotNone(found)
        self.assertEqual('refs/heads/' + found.group(1), RESULT.DISPATCH_REF.pattern)


class PrAdvisoryYml(unittest.TestCase):
    """pr-advisory.yml holds the areas that report beside pr-result, so that pr.yml ends at pr-result and a mutation job never keeps its group."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.document = yaml.safe_load((PR_YML.parent / 'pr-advisory.yml').read_text())
        cls.jobs = cls.document['jobs']
        cls.pr = yaml.safe_load(PR_YML.read_text())['jobs']

    def test_every_advisory_area_has_a_job_that_calls_its_workflow_when_picked(self) -> None:
        for area, jobs in RESULT.ADVISORY_AREA_JOBS.items():
            self.assertEqual(self.jobs['pick-advisory']['outputs'][area], f'${{{{ steps.pick.outputs.{area} }}}}')
            for job in jobs:
                with self.subTest(area=area, job=job):
                    self.assertEqual(self.jobs[job]['needs'], 'pick-advisory')
                    self.assertEqual(self.jobs[job]['if'], f"needs.pick-advisory.outputs.{area} == 'true'")
                    self.assertEqual(self.jobs[job]['uses'], f'./.github/workflows/{WORKFLOW_OF.get(job, area + ".yml")}')
                    self.assertEqual(set(self.jobs[job]), {'needs', 'if', 'uses'} | set(INPUTS_OF.get(job, {})))
                    self.assertEqual(self.jobs[job].get('with'), INPUTS_OF.get(job, {}).get('with'))
                    self.assertNotIn(job, self.pr, 'a job of pr.yml would hold its run open for the half hour the mutants take')

    def test_the_jobs_are_the_advisory_ones_and_the_picker(self) -> None:
        self.assertEqual(set(self.jobs), {'pick-advisory'} | RESULT.ADVISORY_JOBS)
        for area in RESULT.ADVISORY_AREA_JOBS:
            self.assertNotIn(area, self.pr['changes']['outputs'], 'pr.yml does not pick what it does not run')

    def test_the_picker_is_pr_ymls_step_for_step(self) -> None:
        mine = next(step for step in self.jobs['pick-advisory']['steps'] if step.get('id') == 'pick')
        theirs = next(step for step in self.pr['changes']['steps'] if step.get('id') == 'pick')
        self.assertIn('git show "HEAD^1:scripts/ci/pick-checks.py"', mine['run'])
        pull_request_branch = theirs['run'].split('\nelse\n', 1)[1].rsplit('\nfi', 1)[0]
        self.assertEqual(mine['run'].split('set -o pipefail\n', 1)[1].strip(), '\n'.join(line.strip() for line in pull_request_branch.splitlines()))
        self.assertEqual(mine['env'], {name: value for name, value in theirs['env'].items() if name in ('BASE_SHA', 'HEAD_SHA')})
        self.assertEqual(self.jobs['pick-advisory']['steps'][0], self.pr['changes']['steps'][0], 'the same checkout')
        self.assertEqual(self.jobs['pick-advisory']['runs-on'], self.pr['changes']['runs-on'])
        self.assertEqual(self.jobs['pick-advisory']['if'], self.pr['changes']['if'])

    def test_a_push_cancels_the_run_and_an_edit_of_the_title_or_body_neither_waits_nor_cancels(self) -> None:
        concurrency = self.document['concurrency']
        self.assertIs(concurrency['cancel-in-progress'], True)
        self.assertIn("github.event.action == 'edited' && !github.event.changes.base && '-edit'", concurrency['group'])
        self.assertTrue(concurrency['group'].startswith('pr-advisory-${{ github.event.pull_request.number }}'))

    def test_it_listens_to_pull_requests_only_and_no_job_takes_a_secret_or_a_write(self) -> None:
        self.assertEqual(set(self.document[True]), {'pull_request'})
        self.assertEqual(self.document['permissions'], {'contents': 'read'})


class FlakyGh(RESULT.Gh):
    """GitHub's API as `gh api` answers it: each path has the answers in `plan` one after another (an error text for a failed call), and the last one repeats."""

    plan: dict[str, list] = {}
    calls: list[str] = []
    filters: list[str] = []

    def _run(self, command: list[str]) -> str:
        path = next(part for part in command if part.startswith('repos/'))
        self.calls.append(path)
        self.filters.append(command[command.index('--jq') + 1] if '--jq' in command else '')
        answers = next(value for key, value in self.plan.items() if key in path)
        answer = answers.pop(0) if len(answers) > 1 else answers[0]
        if isinstance(answer, str) and answer.startswith('HTTP'):
            raise subprocess.CalledProcessError(1, command, output='', stderr=f'gh: Server Error ({answer})')
        return answer if isinstance(answer, str) else json.dumps(answer) if not command[:3] == ['gh', 'api', '--paginate'] else '\n'.join(json.dumps(item) for item in answer)


class TheReadsOfGitHub(unittest.TestCase):
    """The reads that decide the required check go through github_api.Gh: a server error is asked again, and one that stays is an error, which the callers turn into a red result."""

    def setUp(self) -> None:
        self.original, self.sleep = RESULT.Gh, time.sleep
        RESULT.Gh = FlakyGh
        FlakyGh.calls = []
        github_api = sys.modules['github_api']
        self.pause = github_api.time.sleep
        github_api.time.sleep = lambda seconds: None

    def tearDown(self) -> None:
        RESULT.Gh = self.original
        sys.modules['github_api'].time.sleep = self.pause

    READS = (
        ('read_jobs', ('acme/app', '5'), '/jobs?', {'jobs': [{'name': 'a'}]}, [{'name': 'a'}]),
        ('read_runs', ('acme/app', 'abc'), '/actions/runs?', {'workflow_runs': [{'id': 1}]}, [{'id': 1}]),
        ('read_check_runs', ('acme/app', 'abc'), '/check-runs?', {'check_runs': [{'id': 2}]}, [{'id': 2}]),
    )

    def test_each_list_read_takes_the_items_of_the_list_that_its_endpoint_names(self) -> None:
        for name, arguments, marker, body, _ in self.READS:
            with self.subTest(name):
                FlakyGh.filters = []
                FlakyGh.plan = {marker: [body[next(iter(body))]]}
                getattr(RESULT, name)(*arguments)
                self.assertEqual(FlakyGh.filters, [f'.{next(iter(body))}[]'])

    def test_each_list_read_is_asked_again_after_a_server_error_and_returns_what_the_next_answer_holds(self) -> None:
        for name, arguments, marker, body, expected in self.READS:
            with self.subTest(name):
                FlakyGh.calls = []
                FlakyGh.plan = {marker: ['HTTP 502', 'HTTP 503', body[next(iter(body))]]}
                self.assertEqual(getattr(RESULT, name)(*arguments), expected)
                self.assertEqual(len(FlakyGh.calls), 3)

    def test_the_steps_of_a_job_are_asked_again_after_a_server_error(self) -> None:
        FlakyGh.calls = []
        FlakyGh.plan = {'/actions/jobs/': ['HTTP 500', {'steps': [{'name': 'verdict', 'conclusion': 'success'}]}]}
        self.assertEqual(RESULT.read_steps('acme/app', {'id': 9}), [{'name': 'verdict', 'conclusion': 'success'}])
        self.assertEqual(len(FlakyGh.calls), 2)

    def test_a_server_error_that_stays_is_an_error_after_three_asks(self) -> None:
        for name, arguments, marker, _, _ in self.READS:
            with self.subTest(name):
                FlakyGh.calls = []
                FlakyGh.plan = {marker: ['HTTP 502']}
                with self.assertRaises(subprocess.CalledProcessError):
                    getattr(RESULT, name)(*arguments)
                self.assertEqual(len(FlakyGh.calls), 3)

    def test_an_error_that_is_not_a_server_error_is_not_asked_again(self) -> None:
        FlakyGh.plan = {'/jobs?': ['HTTP 404']}
        FlakyGh.calls = []
        with self.assertRaises(subprocess.CalledProcessError):
            RESULT.read_jobs('acme/app', '5')
        self.assertEqual(len(FlakyGh.calls), 1)

    def test_steps_that_are_not_a_list_of_objects_are_an_error(self) -> None:
        for answer in ({'steps': None}, {'steps': ['x']}, {'other': 1}, []):
            with self.subTest(answer=answer):
                FlakyGh.plan = {'/actions/jobs/': [answer]}
                with self.assertRaises(ValueError):
                    RESULT.read_steps('acme/app', {'id': 9})

    def test_a_mirror_that_cannot_read_after_the_asks_fails_closed(self) -> None:
        FlakyGh.plan = {'/actions/runs?': ['HTTP 502'], '/check-runs?': ['HTTP 502']}
        environment = {'REPO': 'acme/app', 'HEAD_SHA': 'abc', 'RUN_ID': '7', 'CHECK': 'pr-result', 'GITHUB_WORKFLOW': 'pr'}
        with unittest.mock.patch.dict(os.environ, environment):
            import contextlib
            import io
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                status = RESULT.main(['pr_result.py', 'mirror'])
        self.assertEqual(status, 1)
        self.assertIn('cannot be read', buffer.getvalue())

    def test_a_mirror_that_reads_after_one_server_error_goes_on(self) -> None:
        FlakyGh.plan = {'/actions/runs?': ['HTTP 502', [{'id': 7, 'status': 'completed', 'name': 'pr'}]],
                        '/check-runs?': [[{'id': 3, 'status': 'completed', 'conclusion': 'success', 'name': 'pr-result', 'completed_at': '2026-12-07T10:00:00Z', 'check_suite': {'id': 1}}]],
                        '/actions/jobs/': [{'steps': [{'name': 'verdict', 'conclusion': 'success'}]}]}
        environment = {'REPO': 'acme/app', 'HEAD_SHA': 'abc', 'RUN_ID': '7', 'CHECK': 'pr-changes', 'GITHUB_WORKFLOW': 'pr'}
        with unittest.mock.patch.dict(os.environ, environment):
            import contextlib
            import io
            with contextlib.redirect_stdout(io.StringIO()):
                RESULT.main(['pr_result.py', 'mirror'])
        self.assertTrue(any('/actions/runs?' in call for call in FlakyGh.calls))
        self.assertEqual(sum('/actions/runs?' in call for call in FlakyGh.calls), 2, 'the read of the runs was asked again once')


if __name__ == '__main__':
    unittest.main()
