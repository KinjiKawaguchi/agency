"""An edit of a pull request's title or body, or a label that no check reads, runs no check again (agency#1823, pr.yml and pr-changes.yml).

The workflows are read as they are: each condition is evaluated against the shapes GitHub's events have, so that a condition that is wrong is found, and
not only one that is written differently. `scripts/ci/pr_result.py mirror` says what the newest earlier result of the head said, because a job that is
skipped would be a later check of the same name that reads as a pass and hides an earlier failure.
"""

from __future__ import annotations

import importlib.util
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

from test_workflow_concurrency import evaluate as evaluate_in_context

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SCRIPT = ROOT / 'scripts' / 'ci' / 'pr_result.py'


def result_module():
    spec = importlib.util.spec_from_file_location('pr_result', SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


RESULT = result_module()


def workflow(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def evaluate(expression: str, action: str | None, changes: dict | None = None, label: str | None = None) -> bool:
    """The `${{ }}` expression of a condition, for the part of the language these workflows use, against an event with this action, `changes` and label."""
    return bool(value_of(expression, action, changes, label))


def value_of(expression: str, action: str | None, changes: dict | None = None, label: str | None = None) -> object:
    """What the expression says, not only whether it is true (`a && '-edit' || ''` is a string)."""
    text = expression.strip()
    match = re.fullmatch(r'\$\{\{(.*)\}\}', text, re.S)
    text = (match.group(1) if match else text).strip()
    text = text.replace('github.event.changes.base', "changed('base')").replace('github.event.changes.title', "changed('title')")
    text = text.replace('github.event.label.name', 'label_name').replace('github.event.action', 'action')
    text = text.replace('startsWith(', 'starts_with(').replace('&&', ' and ').replace('||', ' or ')
    text = re.sub(r'!(?!=)', ' not ', text)
    text = text.replace('always()', 'True')
    # `changed` is true for a property that is there, even an empty object, and false for one that is absent (null).
    namespace = {'action': action, 'label_name': label, 'changed': lambda key: key in (changes or {}), 'starts_with': lambda value, prefix: (value or '').startswith(prefix)}
    return eval(text, {'__builtins__': {}}, namespace)  # noqa: S307 - a condition of this repository's own workflow, with no builtins


PLAIN = "github.event.action == 'edited' && !github.event.changes.base"


class PrYmlEdits(unittest.TestCase):
    def setUp(self) -> None:
        self.document = workflow('pr.yml')
        self.jobs = self.document['jobs']

    def runs_checks(self, action: str | None, changes: dict | None = None) -> bool:
        return evaluate(self.jobs['changes']['if'], action, changes)

    def test_a_push_a_new_pull_request_a_reopening_a_base_change_and_a_run_by_hand_run_the_checks(self) -> None:
        for action, changes in (('opened', None), ('synchronize', None), ('reopened', None), ('edited', {'base': {'ref': {'from': 'other'}}}), (None, None)):
            with self.subTest(action=action):
                self.assertTrue(self.runs_checks(action, changes))

    def test_an_edit_of_the_title_or_the_body_runs_none(self) -> None:
        for changes in ({'body': {'from': 'old'}}, {'title': {'from': 'old'}}, {'body': {'from': 'a'}, 'title': {'from': 'b'}}, {}):
            with self.subTest(changes=changes):
                self.assertFalse(self.runs_checks('edited', changes))

    def test_only_a_plain_edit_has_a_group_of_its_own_so_that_it_never_takes_the_place_of_a_push_that_waits(self) -> None:
        group = self.document['concurrency']['group']
        suffix = re.findall(r'\$\{\{(.*?)\}\}', group)[-1]
        self.assertTrue(group.startswith('pr-${{ github.event.pull_request.number || github.ref }}'))
        for action, changes, own in (('synchronize', None, False), ('opened', None, False), ('reopened', None, False), (None, None, False), ('edited', {'base': {}}, False),
                                     ('edited', {'body': {}}, True), ('edited', {'title': {}}, True)):
            with self.subTest(action=action, changes=changes):
                self.assertEqual(value_of(suffix, action, changes), '-edit' if own else '')

    def test_every_event_cancels_the_run_before_it_in_its_group(self) -> None:
        self.assertIs(self.document['concurrency']['cancel-in-progress'], True)

    def test_a_plain_edit_may_wait_for_the_run_it_follows_as_long_as_the_wait_is_and_a_judging_run_takes_seconds(self) -> None:
        self.assertEqual(self.jobs['pr-result']['timeout-minutes'] * 60 > RESULT.WAIT_SECONDS, True)

    def test_the_areas_follow_changes_and_pr_result_is_never_skipped(self) -> None:
        for name, job in self.jobs.items():
            if name.startswith('area-'):
                self.assertEqual(job['needs'], 'changes', f'{name} would run without the pick, or before it')
                self.assertNotIn('github.event', job.get('if', ''), name)
        self.assertEqual(self.jobs['pr-result']['if'], 'always()')

    def test_pr_result_judges_a_run_that_picked_and_follows_the_earlier_result_for_an_edit(self) -> None:
        steps = {step['name']: step for step in self.jobs['pr-result']['steps'] if 'name' in step}
        judge = steps['Every area the change picked passed, and the others were left out']
        follow = steps['The title or body was edited, and nothing is run again; the result is the earlier one']
        timings = steps['Write the wait and run time of each job to the summary']
        for action, changes in (('synchronize', None), ('edited', {'base': {}}), (None, None), ('edited', {'body': {}})):
            plain = evaluate(PLAIN_AS_IF, action, changes)
            with self.subTest(action=action, changes=changes):
                self.assertEqual(evaluate(judge['if'], action, changes), not plain)
                self.assertEqual(evaluate(follow['if'], action, changes), plain)
                self.assertEqual(evaluate(timings['if'], action, changes), not plain)
        self.assertEqual(follow['run'], 'python3 -I -B scripts/ci/pr_result.py mirror')
        self.assertEqual(follow['env']['HEAD_SHA'], '${{ github.event.pull_request.head.sha }}')
        self.assertEqual(follow['env']['RUN_ID'], '${{ github.run_id }}')
        self.assertNotIn('CHECK', follow['env'], 'the default check is pr-result')
        self.assertEqual(self.jobs['pr-result']['permissions'], {'contents': 'read', 'actions': 'read', 'checks': 'read', 'pull-requests': 'read'})

    def test_the_script_that_follows_is_the_default_branchs_and_not_the_pull_requests(self) -> None:
        checkout = self.jobs['pr-result']['steps'][0]
        # The default branch as the run was made: the first parent of the merge commit (test_pr_result checks the step that goes there).
        self.assertEqual(checkout['with']['ref'], "${{ github.event_name == 'pull_request' && github.sha || github.event.repository.default_branch }}")


PLAIN_AS_IF = '${{ %s }}' % PLAIN


def runner_of(job: dict, variable: str | None = 'freccia-linux', head: str = 'acme/app', **event: str) -> object:
    """The runner a job of a pull request's run takes: `event` gives the action and, for a property that `changes` has, its name set to anything (absent is '')."""
    context = {'github.event_name': 'pull_request', 'github.repository': 'acme/app', 'github.event.pull_request.head.repo.full_name': head, **event}
    if variable is not None:
        context['vars.LINUX_RUNNER'] = variable
    return evaluate_in_context(job['runs-on'].strip()[3:-2], context)


class TheRunnerOfAnEditRun(unittest.TestCase):
    """A run that only waits for the run it follows, as long as that run lasts, must not hold one of the few small slots (agency#2222, docs/ci-runners.md)."""

    def test_the_run_of_a_plain_edit_of_the_title_or_body_never_picks_the_small_slots_whatever_the_variable_says(self) -> None:
        job = workflow('pr.yml')['jobs']['pr-result']
        for changes in ({}, {'github.event.changes.title': 'x'}, {'github.event.changes.body': 'x'}):
            for variable in ('freccia-linux', 'freccia-small', '', None):
                with self.subTest(changes=changes, variable=variable):
                    self.assertEqual(runner_of(job, variable, **{'github.event.action': 'edited'}, **changes), 'ubuntu-latest')

    def test_every_other_run_of_pr_result_goes_to_the_small_slots_as_before(self) -> None:
        job = workflow('pr.yml')['jobs']['pr-result']
        for action, changes in (('opened', {}), ('synchronize', {}), ('reopened', {}), ('edited', {'github.event.changes.base': 'x'})):
            with self.subTest(action=action, changes=changes):
                self.assertEqual(runner_of(job, **{'github.event.action': action}, **changes), 'freccia-small')
        for variable in ('ubuntu-latest', '', None):
            with self.subTest(variable=variable):
                self.assertEqual(runner_of(job, variable, **{'github.event.action': 'opened'}), 'ubuntu-latest')
        self.assertEqual(runner_of(job, head='mallory/app', **{'github.event.action': 'opened'}), 'ubuntu-latest', 'a fork stays hosted')

    def test_the_run_of_pr_changes_for_an_event_its_report_does_not_read_is_hosted_and_for_one_it_reads_it_is_small(self) -> None:
        job = workflow('pr-changes.yml')['jobs']['pr-changes']
        waits = (('edited', {'github.event.changes.body': 'x'}, ''), ('labeled', {}, 'merge-ready'), ('unlabeled', {}, 'hold'), ('labeled', {}, 'reversal:intended-not'))
        for action, changes, label in waits:
            with self.subTest(action=action, label=label):
                self.assertEqual(runner_of(job, **{'github.event.action': action, 'github.event.label.name': label}, **changes), 'ubuntu-latest')
        reads = (('opened', {}, ''), ('synchronize', {}, ''), ('reopened', {}, ''), ('edited', {'github.event.changes.title': 'x'}, ''), ('edited', {'github.event.changes.base': 'x'}, ''),
                 ('labeled', {}, 'area:web'), ('unlabeled', {}, 'area:ci'), ('labeled', {}, 'reversal:intended'))
        for action, changes, label in reads:
            with self.subTest(action=action, label=label, changes=changes):
                self.assertEqual(runner_of(job, **{'github.event.action': action, 'github.event.label.name': label}, **changes), 'freccia-small')

    def test_the_two_jobs_that_wait_are_the_ones_that_name_the_edit_condition_in_their_runner(self) -> None:
        for name, job in (('pr.yml', 'pr-result'), ('pr-changes.yml', 'pr-changes')):
            with self.subTest(workflow=name):
                self.assertIn("github.event.action == 'edited'", workflow(name)['jobs'][job]['runs-on'])


class PrChangesEdits(unittest.TestCase):
    def setUp(self) -> None:
        self.document = workflow('pr-changes.yml')
        self.steps = {step['name']: step for step in self.document['jobs']['pr-changes']['steps'] if 'name' in step}
        self.reads = self.steps['Report recent reversals and unlabelled areas']
        self.follows = self.steps['Nothing this report reads changed, and it is not run again; the result is the earlier one']

    def runs_report(self, action: str, changes: dict | None = None, label: str | None = None) -> bool:
        return evaluate(self.document['jobs']['pr-changes']['env']['REPORT_READS_IT'], action, changes, label)

    def test_each_step_follows_the_one_statement_of_what_the_report_reads(self) -> None:
        self.assertEqual(self.steps['Test the report']['if'], "${{ env.REPORT_READS_IT == 'true' }}")
        self.assertEqual(self.follows['if'], "${{ env.REPORT_READS_IT != 'true' }}")
        self.assertEqual(self.reads['if'], "${{ always() && env.REPORT_READS_IT == 'true' }}", 'the report is read after a step of the job that failed')

    def test_the_concurrency_group_has_the_same_condition_as_the_job_turned_over(self) -> None:
        reads_it = re.fullmatch(r'\$\{\{ !\((.*)\) \}\}', self.document['jobs']['pr-changes']['env']['REPORT_READS_IT'], re.S).group(1)
        group = self.document['concurrency']['group']
        self.assertEqual(re.findall(r'\$\{\{ \((.*)\) && \'-edit\' \|\| \'\' \}\}$', group, re.S), [reads_it])
        text = (WORKFLOWS / 'pr-changes.yml').read_text()
        self.assertEqual(text.count(reads_it), 3, 'the condition is written in the group, in the job and in its runner, and nowhere else')

    def test_the_report_runs_when_the_title_the_base_a_new_head_or_an_area_label_changes(self) -> None:
        for action, changes, label in (('opened', None, None), ('synchronize', None, None), ('reopened', None, None), ('edited', {'title': {}}, None), ('edited', {'base': {}}, None),
                                       ('labeled', None, 'area:web'), ('unlabeled', None, 'area:ci'), ('labeled', None, 'reversal:intended'), ('unlabeled', None, 'reversal:intended')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertTrue(self.runs_report(action, changes, label))

    def test_it_does_not_run_for_a_body_or_another_label_and_follows_the_earlier_result(self) -> None:
        for action, changes, label in (('edited', {'body': {}}, None), ('labeled', None, 'merge-ready'), ('unlabeled', None, 'hold'), ('labeled', None, 'areas'), ('labeled', None, 'reversal:intended-not')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertFalse(self.runs_report(action, changes, label))

    def test_only_an_event_the_report_does_not_read_has_a_group_of_its_own_so_that_it_never_takes_the_place_of_a_push_that_waits(self) -> None:
        group = self.document['concurrency']['group']
        suffix = re.findall(r'\$\{\{(.*?)\}\}', group)[-1]
        self.assertTrue(group.startswith('pr-changes-${{ github.event.pull_request.number }}'))
        for action, changes, label in (('synchronize', None, None), ('opened', None, None), ('reopened', None, None), ('edited', {'title': {}}, None), ('edited', {'base': {}}, None),
                                       ('labeled', None, 'area:node'), ('unlabeled', None, 'area:web'), ('labeled', None, 'reversal:intended')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertEqual(value_of(suffix, action, changes, label), '')
        for action, changes, label in (('edited', {'body': {}}, None), ('labeled', None, 'merge-ready'), ('unlabeled', None, 'hold'), ('labeled', None, 'areas')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertEqual(value_of(suffix, action, changes, label), '-edit')
                self.assertFalse(self.runs_report(action, changes, label), 'the events with a group of their own are the ones that follow the earlier result')

    def test_every_event_cancels_the_run_before_it_in_its_group(self) -> None:
        self.assertIs(self.document['concurrency']['cancel-in-progress'], True)

    def test_a_mirror_may_wait_for_the_run_it_follows_as_long_as_the_wait_is(self) -> None:
        self.assertGreater(self.document['jobs']['pr-changes']['timeout-minutes'] * 60, RESULT.WAIT_SECONDS)

    def test_the_mirror_follows_pr_changes_and_the_job_has_the_read_it_needs(self) -> None:
        self.assertEqual(self.follows['env']['CHECK'], 'pr-changes')
        self.assertEqual(self.document['permissions'], {'contents': 'read', 'checks': 'read', 'pull-requests': 'read'}, 'pull-requests: who added the label reversal:intended')


def check_run(identifier: int, run: int, status: str = 'completed', conclusion: str | None = 'success', name: str = 'pr-result') -> dict:
    return {'id': identifier, 'name': name, 'status': status, 'conclusion': conclusion, 'details_url': f'https://github.com/o/r/actions/runs/{run}/job/{identifier}'}


class Mirror(unittest.TestCase):
    def test_the_newest_earlier_result_decides(self) -> None:
        self.assertTrue(RESULT.mirror([check_run(5, 10)], '99')[0])
        self.assertFalse(RESULT.mirror([check_run(5, 10, conclusion='failure')], '99')[0])
        self.assertFalse(RESULT.mirror([check_run(5, 10, conclusion='cancelled')], '99')[0])
        self.assertFalse(RESULT.mirror([check_run(5, 10, conclusion='skipped')], '99')[0], 'a skipped result is no pass')
        self.assertFalse(RESULT.mirror([check_run(5, 10, status='in_progress', conclusion=None)], '99')[0], 'a result that has not finished is no pass')

    def test_the_newest_by_id_and_not_the_first_in_the_list(self) -> None:
        self.assertFalse(RESULT.mirror([check_run(9, 10, conclusion='failure'), check_run(4, 8)], '99')[0])
        self.assertTrue(RESULT.mirror([check_run(4, 8, conclusion='failure'), check_run(9, 10)], '99')[0])

    def test_the_check_run_of_its_own_run_is_not_an_earlier_result(self) -> None:
        self.assertFalse(RESULT.mirror([check_run(30, 99), check_run(3, 7, conclusion='failure')], '99')[0])
        self.assertFalse(RESULT.mirror([check_run(30, 99)], '99')[0], 'no earlier result is a failure')
        self.assertFalse(RESULT.mirror([], '99')[0])

    def test_a_run_number_that_only_starts_with_its_own_is_another_run(self) -> None:
        self.assertTrue(RESULT.mirror([check_run(30, 991)], '99')[0])

    def test_only_checks_of_that_name_count(self) -> None:
        runs = [check_run(8, 10, conclusion='failure', name='area-rust / test'), check_run(4, 7)]
        self.assertTrue(RESULT.mirror(runs, '99')[0])
        self.assertFalse(RESULT.mirror([check_run(8, 10, conclusion='failure', name='pr-changes')], '99', 'pr-changes')[0])
        self.assertFalse(RESULT.mirror([check_run(8, 10, name='pr-changes')], '99')[0])


def step(name: str, conclusion: str | None) -> dict:
    return {'name': name, 'status': 'completed', 'conclusion': conclusion}


TITLE_STEP = 'Check the title and the breaking-change footer'


class AreasOfAnEarlierPrResult(unittest.TestCase):
    """An edit follows what the areas of the earlier pr-result came to, never its title check: an edit can be what fixes the title."""

    def test_a_run_that_failed_only_on_its_title_is_followed_as_a_pass(self) -> None:
        steps = [step(RESULT.VERDICT_STEP, 'success'), step(RESULT.MIRROR_STEP, 'skipped'), step(TITLE_STEP, 'failure')]
        self.assertEqual(RESULT.areas_outcome(steps), 'success')
        self.assertTrue(RESULT.mirror([check_run(5, 10, conclusion='failure')], '99', 'pr-result', lambda run: RESULT.areas_outcome(steps))[0])

    def test_a_failed_verdict_is_followed_as_a_failure_whatever_the_title(self) -> None:
        steps = [step(RESULT.VERDICT_STEP, 'failure'), step(RESULT.MIRROR_STEP, 'skipped'), step(TITLE_STEP, 'success')]
        self.assertEqual(RESULT.areas_outcome(steps), 'failure')
        self.assertFalse(RESULT.mirror([check_run(5, 10, conclusion='failure')], '99', 'pr-result', lambda run: RESULT.areas_outcome(steps))[0])

    def test_an_earlier_run_for_an_edit_is_followed_by_what_it_followed(self) -> None:
        self.assertEqual(RESULT.areas_outcome([step(RESULT.VERDICT_STEP, 'skipped'), step(RESULT.MIRROR_STEP, 'success'), step(TITLE_STEP, 'failure')]), 'success')
        self.assertEqual(RESULT.areas_outcome([step(RESULT.VERDICT_STEP, 'skipped'), step(RESULT.MIRROR_STEP, 'failure'), step(TITLE_STEP, 'success')]), 'failure')

    def test_a_run_whose_areas_were_not_judged_is_no_pass(self) -> None:
        for steps in ([], [step(TITLE_STEP, 'success')], [step(RESULT.VERDICT_STEP, 'skipped'), step(RESULT.MIRROR_STEP, 'skipped')],
                      [step(RESULT.VERDICT_STEP, None)], [step(RESULT.VERDICT_STEP, 'success'), step(RESULT.MIRROR_STEP, 'success')]):
            with self.subTest(steps=steps):
                self.assertIsNone(RESULT.areas_outcome(steps))
                self.assertFalse(RESULT.mirror([check_run(5, 10)], '99', 'pr-result', lambda run, steps=steps: RESULT.areas_outcome(steps))[0])

    def test_the_names_are_the_steps_of_pr_yml(self) -> None:
        names = [step['name'] for step in workflow('pr.yml')['jobs']['pr-result']['steps'] if 'name' in step]
        self.assertIn(RESULT.VERDICT_STEP, names)
        self.assertIn(RESULT.MIRROR_STEP, names)
        self.assertIn(TITLE_STEP, names)

    def test_the_title_is_checked_in_a_run_for_an_edit_too(self) -> None:
        title = next(step for step in workflow('pr.yml')['jobs']['pr-result']['steps'] if step.get('name') == TITLE_STEP)
        self.assertNotIn('edited', title['if'], 'an edit of the title is what the title check is for')


PASSED_STEPS = json.dumps([step(RESULT.VERDICT_STEP, 'success'), step(RESULT.MIRROR_STEP, 'skipped'), step(TITLE_STEP, 'failure')])


class MirrorCommand(unittest.TestCase):
    """`pr_result.py mirror` with a stand-in for gh that answers as the API does (one check run a line, as `--jq '.check_runs[]'` prints them; a job as the API gives it, with its `steps`)."""

    def run_mirror(self, answer: str, steps: str = PASSED_STEPS, **env: str) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as folder:
            bin_dir = Path(folder)
            asked = bin_dir / 'asked'
            gh = bin_dir / 'gh'
            gh.write_text(f'#!/bin/bash\necho "$*" >> "{asked}"\ncase "$*" in\n  *actions/jobs/*) cat <<\'JSON\'\n{{"steps": {steps}}}\nJSON\n  ;;\n  *) cat <<\'JSON\'\n{answer}\nJSON\n  ;;\nesac\n')
            gh.chmod(gh.stat().st_mode | stat.S_IXUSR)
            base = {'REPO': 'o/r', 'HEAD_SHA': 'abc123', 'RUN_ID': '99', 'PATH': f'{bin_dir}:{os.environ["PATH"]}'}
            done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env={**base, **env}, capture_output=True, text=True)
            return done.returncode, done.stdout, asked.read_text() if asked.exists() else ''

    def test_a_passed_earlier_result_passes_and_a_failed_one_fails(self) -> None:
        passed = '{"id":5,"name":"pr-result","status":"completed","conclusion":"success","details_url":"https://x/actions/runs/10/job/5"}'
        failed = passed.replace('success', 'failure')
        failed_areas = json.dumps([step(RESULT.VERDICT_STEP, 'failure'), step(TITLE_STEP, 'success')])
        self.assertEqual(self.run_mirror(passed)[0], 0)
        code, out, _ = self.run_mirror(failed, failed_areas)
        self.assertEqual(code, 1)
        self.assertIn('failure', out)

    def test_it_reads_all_the_check_runs_of_the_head_by_name_and_not_only_the_latest(self) -> None:
        _, _, asked = self.run_mirror('')
        self.assertIn('commits/abc123/check-runs?check_name=pr-result&filter=all', asked)
        _, _, asked = self.run_mirror('', CHECK='pr-changes')
        self.assertIn('check_name=pr-changes&filter=all', asked)

    def test_a_check_name_that_is_not_a_plain_name_is_refused_before_anything_is_asked(self) -> None:
        code, out, asked = self.run_mirror('', CHECK='pr-result&filter=latest')
        self.assertEqual((code, asked), (1, ''))
        self.assertIn('cannot be read', out)

    def test_an_answer_that_cannot_be_read_is_a_failure(self) -> None:
        self.assertEqual(self.run_mirror('not json')[0], 1)
        passed = '{"id":5,"name":"pr-result","status":"completed","conclusion":"success","details_url":"https://x/actions/runs/10/job/5"}'
        for steps in ('not json', '{"name": "a step"}', '["a step"]'):
            with self.subTest(steps=steps):
                code, out, _ = self.run_mirror(passed, steps)
                self.assertEqual(code, 1)
                self.assertIn('cannot be read', out, 'said, and not a stack trace')

    def test_pr_result_follows_the_areas_of_the_earlier_job_and_pr_changes_its_conclusion(self) -> None:
        titled = '{"id":5,"name":"pr-result","status":"completed","conclusion":"failure","details_url":"https://x/actions/runs/10/job/5"}'
        code, _, asked = self.run_mirror(titled)
        self.assertEqual(code, 0, 'an earlier run that failed only on its title')
        self.assertIn('actions/jobs/5', asked)
        failed = titled.replace('pr-result', 'pr-changes')
        code, _, asked = self.run_mirror(failed, CHECK='pr-changes')
        self.assertEqual(code, 1)
        self.assertNotIn('actions/jobs/', asked)

    def test_without_the_environment_it_fails(self) -> None:
        done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env={'PATH': os.environ['PATH']}, capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)


if __name__ == '__main__':
    unittest.main()
