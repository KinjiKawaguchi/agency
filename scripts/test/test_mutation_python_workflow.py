"""The job of mutation-python.yml judges the Python lines a pull request changes, with the tool of scripts/ci/, and only reports (agency#2405)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOW = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-python.yml').read_text())
JOB = WORKFLOW['jobs']['mutation-python']
# The run of the tool stops taking mutants at --limit seconds; the job's timeout leaves this long for the checkout and the summary after it.
MINUTES_AFTER_THE_LIMIT = 3


def step_named(fragment: str) -> dict:
    return next(step for step in JOB['steps'] if fragment in step.get('name', ''))


class TheJob(unittest.TestCase):
    def test_the_python_files_are_diffed_with_rename_detection_and_the_diff_is_handed_to_the_tool(self) -> None:
        run = step_named('Put the changed Python lines wrong')['run']
        self.assertIn('git -c core.quotePath=false diff --no-color -U0 -M "${BASE_REF}...HEAD" -- \'*.py\'', run)
        self.assertIn('scripts/ci/mutants_python.py run "$RUNNER_TEMP/change.diff"', run)
        self.assertIn('set -o pipefail', run)

    def test_a_survivor_makes_the_job_red(self) -> None:
        self.assertEqual(step_named('Put the changed Python lines wrong')['env']['MUTANTS_BLOCKING'], '1')

    def test_the_base_is_the_branch_the_pull_request_goes_to_and_the_default_branch_for_a_run_by_hand(self) -> None:
        env = step_named('Put the changed Python lines wrong')['env']
        self.assertEqual(env['BASE_REF'], 'origin/${{ github.base_ref || github.event.repository.default_branch }}')

    def test_the_whole_history_is_fetched_so_that_the_merge_base_is_found(self) -> None:
        checkout = next(step for step in JOB['steps'] if step.get('uses', '').startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'fetch-depth': 0, 'persist-credentials': False})

    def test_the_run_stops_taking_mutants_before_the_job_is_stopped(self) -> None:
        run = step_named('Put the changed Python lines wrong')['run']
        limit = int(run.split('--limit ')[1].split()[0])
        self.assertGreaterEqual(JOB['timeout-minutes'] * 60, limit + MINUTES_AFTER_THE_LIMIT * 60)

    def test_a_train_draft_runs_it_too_and_the_job_reads_and_writes_nothing_of_the_repository(self) -> None:
        self.assertNotIn('if', JOB, 'pr-result counts a picked area that was skipped as a failure, so a train runs it as well')
        self.assertEqual(WORKFLOW['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', JOB)

    def test_the_tests_write_no_bytecode_into_the_tree_and_the_last_step_finds_nothing_left(self) -> None:
        self.assertEqual(JOB['env']['PYTHONDONTWRITEBYTECODE'], '1')
        last = JOB['steps'][-1]
        self.assertIn('scripts/ci/check-clean-tree.sh', last['run'])

    def test_the_job_is_not_started_by_a_pull_request_of_its_own(self) -> None:
        self.assertEqual(set(WORKFLOW.get(True) or WORKFLOW['on']), {'workflow_call'})


class ThePullRequestRun(unittest.TestCase):
    def test_pr_yml_calls_it_when_the_picker_picks_the_python_mutants_and_pr_result_waits_for_it(self) -> None:
        pr = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr.yml').read_text())
        job = pr['jobs']['area-mutation-python']
        self.assertEqual((job['uses'], job['if'], job['needs']), ('./.github/workflows/mutation-python.yml', "needs.changes.outputs.mutation-python == 'true'", 'changes'))
        self.assertEqual(pr['jobs']['changes']['outputs']['mutation-python'], '${{ steps.pick.outputs.mutation-python }}')
        self.assertIn('area-mutation-python', pr['jobs']['pr-result']['needs'])

    def test_pr_advisory_no_longer_calls_it(self) -> None:
        advisory = yaml.safe_load((ROOT / '.github' / 'workflows' / 'pr-advisory.yml').read_text())
        self.assertNotIn('area-mutation-python', advisory['jobs'])


if __name__ == '__main__':
    unittest.main()
