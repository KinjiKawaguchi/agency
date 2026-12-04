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

import test_workflow_concurrency as concurrency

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
    return bool(eval(text, {'__builtins__': {}}, namespace))  # noqa: S307 - a condition of this repository's own workflow, with no builtins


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

    def timeout_of_pr_result(self, action: str | None, changes: dict | None = None) -> object:
        context = {**concurrency.event('pull_request', '7'), 'github.event.action': action or ''}
        if changes and 'base' in changes:
            context['github.event.changes.base'] = 'x'
        return concurrency.render(self.jobs['pr-result']['timeout-minutes'], context)

    def test_an_edit_waits_for_the_run_it_repeats_and_has_the_time_to_while_the_other_events_keep_five_minutes(self) -> None:
        self.assertIs(self.document['concurrency']['cancel-in-progress'], True)
        for action, changes, minutes in (('synchronize', None, 5), ('opened', None, 5), (None, None, 5), ('edited', {'base': {}}, 5), ('edited', {'body': {}}, 130),
                                         ('edited', {'title': {}}, 130)):
            with self.subTest(action=action, changes=changes):
                self.assertEqual(self.timeout_of_pr_result(action, changes), minutes)
        # The wait of the script (120 minutes, pr_result.py) is shorter than the job's own limit.
        self.assertLess(RESULT.WAIT_MINUTES, 130)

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
        self.assertEqual(follow['env']['HEAD_REF'], '${{ github.event.pull_request.head.ref }}')
        self.assertEqual(follow['env']['RUN_ID'], '${{ github.run_id }}')
        self.assertNotIn('CHECK', follow['env'], 'the default check is pr-result')
        self.assertEqual(follow['env']['WORKFLOW'], 'pr.yml', 'the earlier runs it waits for are the ones of this workflow')
        self.assertEqual(self.jobs['pr-result']['permissions'], {'contents': 'read', 'actions': 'read', 'checks': 'read'})

    def test_a_base_change_is_judged_on_its_own_run_and_follows_no_earlier_result(self) -> None:
        # A pull request that went to another branch has a red result for that base (pr_result.py `base_problems`). Moved to the default branch, its
        # `edited` event runs every check and judges them; it does not repeat the red one, and finds no earlier result missing.
        steps = {step['name']: step for step in self.jobs['pr-result']['steps'] if 'name' in step}
        changes = {'base': {'ref': {'from': 'other'}}}
        self.assertTrue(evaluate(self.jobs['changes']['if'], 'edited', changes))
        self.assertTrue(evaluate(steps['Every area the change picked passed, and the others were left out']['if'], 'edited', changes))
        self.assertFalse(evaluate(steps['The title or body was edited, and nothing is run again; the result is the earlier one']['if'], 'edited', changes))
        self.assertTrue(RESULT.base_problems('other', 'main'), 'the result for the old base is red')
        self.assertFalse(RESULT.base_problems('main', 'main'), 'the result for the new base is judged on its own')

    def test_the_script_that_follows_is_the_default_branchs_and_not_the_pull_requests(self) -> None:
        checkout = self.jobs['pr-result']['steps'][0]
        # The default branch as the run was made: the first parent of the merge commit (test_pr_result checks the step that goes there).
        self.assertEqual(checkout['with']['ref'], "${{ github.event_name == 'pull_request' && github.sha || github.event.repository.default_branch }}")


PLAIN_AS_IF = '${{ %s }}' % PLAIN


class PrChangesEdits(unittest.TestCase):
    def setUp(self) -> None:
        self.document = workflow('pr-changes.yml')
        self.steps = {step['name']: step for step in self.document['jobs']['pr-changes']['steps'] if 'name' in step}
        self.reads = self.steps['Report recent reversals and unlabelled areas']
        self.follows = self.steps['Nothing this report reads changed, and it is not run again; the result is the earlier one']

    def runs_report(self, action: str, changes: dict | None = None, label: str | None = None) -> bool:
        return evaluate(self.reads['if'], action, changes, label)

    def test_the_report_runs_when_the_title_the_base_a_new_head_or_an_area_label_changes(self) -> None:
        for action, changes, label in (('opened', None, None), ('synchronize', None, None), ('reopened', None, None), ('edited', {'title': {}}, None), ('edited', {'base': {}}, None),
                                       ('labeled', None, 'area:web'), ('unlabeled', None, 'area:ci')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertTrue(self.runs_report(action, changes, label))

    def test_it_does_not_run_for_a_body_or_another_label_and_follows_the_earlier_result(self) -> None:
        for action, changes, label in (('edited', {'body': {}}, None), ('labeled', None, 'merge-ready'), ('unlabeled', None, 'hold'), ('labeled', None, 'areas')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertFalse(self.runs_report(action, changes, label))
                self.assertTrue(evaluate(self.follows['if'], action, changes, label))
        self.assertFalse(evaluate(self.follows['if'], 'labeled', None, 'area:web'))

    def test_an_event_that_runs_nothing_waits_for_the_report_and_the_others_keep_ten_minutes(self) -> None:
        self.assertIs(self.document['concurrency']['cancel-in-progress'], True)
        for action, changes, label in (('synchronize', None, None), ('labeled', None, 'area:node'), ('edited', {'title': {}}, None), ('edited', {'base': {}}, None)):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertEqual(self.timeout_of_report(action, changes, label), 10)
        for action, changes, label in (('edited', {'body': {}}, None), ('labeled', None, 'merge-ready'), ('unlabeled', None, 'hold')):
            with self.subTest(action=action, changes=changes, label=label):
                self.assertEqual(self.timeout_of_report(action, changes, label), 130)

    def timeout_of_report(self, action: str, changes: dict | None, label: str | None) -> object:
        context = {**concurrency.event('pull_request', '7'), 'github.event.action': action, 'github.event.label.name': label or ''}
        context.update({f'github.event.changes.{key}': 'x' for key in (changes or {})})
        return concurrency.render(self.document['jobs']['pr-changes']['timeout-minutes'], context)

    def test_the_test_of_the_report_is_not_run_for_an_event_it_does_not_follow_and_the_job_has_the_read_it_needs(self) -> None:
        self.assertEqual(self.steps['Test the report']['if'], '${{ !(%s) }}' % evaluate_text(self.follows['if']))
        self.assertTrue(self.reads['if'].startswith('${{ always() && '), 'the report is read after a step of the job that failed')
        self.assertEqual(self.follows['env']['CHECK'], 'pr-changes')
        self.assertEqual(self.follows['env']['WORKFLOW'], 'pr-changes.yml')
        self.assertEqual(self.document['permissions'], {'contents': 'read', 'checks': 'read', 'actions': 'read'})


def evaluate_text(expression: str) -> str:
    return re.fullmatch(r'\$\{\{ (.*) \}\}', expression, re.S).group(1)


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


A_RUN = '{"id":10,"event":"pull_request","path":".github/workflows/pr.yml","head_sha":"abc123"}'


class MirrorCommand(unittest.TestCase):
    """`pr_result.py mirror` with a stand-in for gh that answers as the API does (one check run a line, as `--jq '.check_runs[]'` prints them; a workflow
    run as one object). Only a check run of a pull_request run of the workflow, made for the commit itself, is a result to follow."""

    def run_mirror(self, answer: str, run: str = A_RUN, **env: str) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as folder:
            bin_dir = Path(folder)
            asked = bin_dir / 'asked'
            gh = bin_dir / 'gh'
            gh.write_text(
                '#!/bin/bash\n'
                f'echo "$*" >> "{asked}"\n'
                'case "$*" in\n'
                f"  *check-runs*) cat <<'JSON'\n{answer}\nJSON\n;;\n"
                f"  *) cat <<'JSON'\n{run}\nJSON\n;;\n"
                'esac\n')
            gh.chmod(gh.stat().st_mode | stat.S_IXUSR)
            base = {'REPO': 'o/r', 'HEAD_SHA': 'abc123', 'RUN_ID': '99', 'WORKFLOW': 'pr.yml', 'WAIT_MINUTES': '0', 'PATH': f'{bin_dir}:{os.environ["PATH"]}'}
            done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env={**base, **env}, capture_output=True, text=True)
            return done.returncode, done.stdout, asked.read_text() if asked.exists() else ''

    PASSED = '{"id":5,"name":"pr-result","status":"completed","conclusion":"success","details_url":"https://x/actions/runs/10/job/5"}'

    def test_a_passed_earlier_result_passes_and_a_failed_one_fails(self) -> None:
        failed = self.PASSED.replace('success', 'failure')
        self.assertEqual(self.run_mirror(self.PASSED)[0], 0)
        code, out, _ = self.run_mirror(failed)
        self.assertEqual(code, 1)
        self.assertIn('failure', out)

    def test_it_reads_all_the_check_runs_of_the_head_by_name_and_not_only_the_latest(self) -> None:
        _, _, asked = self.run_mirror('')
        self.assertIn('commits/abc123/check-runs?check_name=pr-result&filter=all', asked)
        _, _, asked = self.run_mirror('', CHECK='pr-changes', WORKFLOW='pr-changes.yml')
        self.assertIn('check_name=pr-changes&filter=all', asked)

    def test_it_asks_for_the_run_of_each_check_run_it_reads(self) -> None:
        _, _, asked = self.run_mirror(self.PASSED)
        self.assertIn('repos/o/r/actions/runs/10', asked.splitlines()[-1])

    def test_a_result_of_a_run_that_was_not_a_pull_request_run_is_no_result(self) -> None:
        for event in ('workflow_dispatch', 'push', 'merge_group', 'schedule'):
            with self.subTest(event):
                code, out, _ = self.run_mirror(self.PASSED, A_RUN.replace('pull_request', event))
                self.assertEqual(code, 1)
                self.assertIn('no earlier result', out)

    SNAPSHOT = 'test/keep-data-v1.2.3'
    BY_HAND = '{"id":10,"event":"workflow_dispatch","path":".github/workflows/pr.yml","head_sha":"abc123","head_branch":"test/keep-data-v1.2.3"}'

    def test_a_run_by_hand_on_the_branch_of_the_snapshot_pull_request_is_a_result(self) -> None:
        self.assertEqual(self.run_mirror(self.PASSED, self.BY_HAND, HEAD_REF=self.SNAPSHOT)[0], 0)
        failed = self.PASSED.replace('success', 'failure')
        self.assertEqual(self.run_mirror(failed, self.BY_HAND, HEAD_REF=self.SNAPSHOT)[0], 1, 'a red one is followed as red')

    def test_a_run_by_hand_is_no_result_unless_the_pull_request_is_the_snapshot_and_the_run_is_on_its_branch(self) -> None:
        other = json.loads(self.BY_HAND)
        cases = {
            'no head ref': (self.BY_HAND, {}),
            'a head ref that is no snapshot branch': (json.dumps({**other, 'head_branch': 'feat/x'}), {'HEAD_REF': 'feat/x'}),
            'another snapshot branch than the head': (json.dumps({**other, 'head_branch': 'test/keep-data-v9.9.9'}), {'HEAD_REF': self.SNAPSHOT}),
            'a run on a snapshot branch for a pull request of another branch': (self.BY_HAND, {'HEAD_REF': 'feat/x'}),
            'a run with no branch': (json.dumps({k: v for k, v in other.items() if k != 'head_branch'}), {'HEAD_REF': self.SNAPSHOT}),
            'a head ref that only starts like a snapshot': (json.dumps({**other, 'head_branch': 'test/keep-data-v1.2.3-x'}), {'HEAD_REF': 'test/keep-data-v1.2.3-x'}),
            'a snapshot branch at another commit': (self.BY_HAND.replace('abc123', 'def456'), {'HEAD_REF': self.SNAPSHOT}),
            'another event on the snapshot branch': (json.dumps({**other, 'event': 'push'}), {'HEAD_REF': self.SNAPSHOT}),
            'a merge group run on the snapshot branch': (json.dumps({**other, 'event': 'merge_group'}), {'HEAD_REF': self.SNAPSHOT}),
            'a snapshot branch of another workflow': (self.BY_HAND.replace('pr.yml', 'ci.yml'), {'HEAD_REF': self.SNAPSHOT}),
        }
        for label, (run, env) in cases.items():
            with self.subTest(label):
                code, out, _ = self.run_mirror(self.PASSED, run, **env)
                self.assertEqual(code, 1)
                self.assertIn('no earlier result', out)

    def test_a_pull_request_run_counts_whatever_the_head_ref_is(self) -> None:
        for head_ref in ('feat/x', self.SNAPSHOT):
            with self.subTest(head_ref):
                self.assertEqual(self.run_mirror(self.PASSED, HEAD_REF=head_ref)[0], 0)

    def test_a_result_of_another_workflow_is_no_result(self) -> None:
        for path in ('.github/workflows/ci.yml', '.github/workflows/pr-changes.yml', '.github/workflows/xpr.yml', 'pr.yml', '.github/workflows/pr.yml@refs/heads/x', ''):
            with self.subTest(path):
                code, out, _ = self.run_mirror(self.PASSED, A_RUN.replace('.github/workflows/pr.yml', path))
                self.assertEqual(code, 1)
                self.assertIn('no earlier result', out)

    def test_a_result_of_another_commit_is_no_result(self) -> None:
        code, out, _ = self.run_mirror(self.PASSED, A_RUN.replace('abc123', 'def456'))
        self.assertEqual(code, 1)
        self.assertIn('no earlier result', out)

    def test_a_run_with_no_event_path_or_commit_is_no_result(self) -> None:
        for field in ('event', 'path', 'head_sha'):
            with self.subTest(field):
                run = json.loads(A_RUN)
                del run[field]
                self.assertEqual(self.run_mirror(self.PASSED, json.dumps(run))[0], 1)

    def test_the_workflow_that_is_followed_is_the_one_named(self) -> None:
        run = A_RUN.replace('pr.yml', 'pr-changes.yml')
        check = self.PASSED.replace('pr-result', 'pr-changes')
        self.assertEqual(self.run_mirror(check, run, CHECK='pr-changes', WORKFLOW='pr-changes.yml')[0], 0)
        self.assertEqual(self.run_mirror(check, run, CHECK='pr-changes', WORKFLOW='pr.yml')[0], 1)

    def test_a_check_run_with_no_run_in_its_address_is_no_result(self) -> None:
        self.assertEqual(self.run_mirror(self.PASSED.replace('actions/runs/10/job/5', 'checks/5'))[0], 1)

    def test_the_newest_result_that_counts_decides_and_one_of_another_run_is_passed_over(self) -> None:
        newest_by_hand = '{"id":9,"name":"pr-result","status":"completed","conclusion":"failure","details_url":"https://x/actions/runs/20/job/9"}'
        with tempfile.TemporaryDirectory() as folder:
            bin_dir = Path(folder)
            gh = bin_dir / 'gh'
            gh.write_text(
                '#!/bin/bash\n'
                'case "$*" in\n'
                f"  *check-runs*) cat <<'JSON'\n{self.PASSED}\n{newest_by_hand}\nJSON\n;;\n"
                f"  *actions/runs/20*) echo '{A_RUN.replace('pull_request', 'workflow_dispatch')}' ;;\n"
                f"  *) echo '{A_RUN}' ;;\n"
                'esac\n')
            gh.chmod(gh.stat().st_mode | stat.S_IXUSR)
            env = {'REPO': 'o/r', 'HEAD_SHA': 'abc123', 'RUN_ID': '99', 'WORKFLOW': 'pr.yml', 'WAIT_MINUTES': '0', 'PATH': f'{bin_dir}:{os.environ["PATH"]}'}
            done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env=env, capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stdout)

    def test_a_check_name_that_is_not_a_plain_name_is_refused_before_anything_is_asked(self) -> None:
        code, out, asked = self.run_mirror('', CHECK='pr-result&filter=latest')
        self.assertEqual((code, asked), (1, ''))
        self.assertIn('cannot be read', out)

    def test_an_answer_that_cannot_be_read_is_a_failure(self) -> None:
        self.assertEqual(self.run_mirror('not json')[0], 1)
        self.assertEqual(self.run_mirror(self.PASSED, 'not json')[0], 1)
        self.assertEqual(self.run_mirror(self.PASSED, '[]')[0], 1)

    def test_without_a_workflow_it_fails_before_anything_is_asked(self) -> None:
        code, out, asked = self.run_mirror(self.PASSED, WORKFLOW='')
        self.assertEqual((code, asked), (1, ''))

    def test_without_the_environment_it_fails(self) -> None:
        done = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT), 'mirror'], env={'PATH': os.environ['PATH']}, capture_output=True, text=True)
        self.assertEqual(done.returncode, 1)


if __name__ == '__main__':
    unittest.main()
