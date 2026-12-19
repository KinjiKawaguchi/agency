"""mutants_judge.py, mutants-judge.sh and mutation-judge.yml judge a given list of Rust mutants by the tests of the whole workspace (agency#4919)."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import mutants_judge  # noqa: E402

WORKFLOW = yaml.safe_load((ROOT / '.github' / 'workflows' / 'mutation-judge.yml').read_text())
JOBS = WORKFLOW['jobs']
SCRIPT = ROOT / 'scripts' / 'ci' / 'mutants-judge.sh'

A = 'crates/agency-core/src/push.rs:52:9: replace > with >= in burst'
B = 'crates/agency-core/src/team_moves.rs:38:20: replace placed_at -> Result<Option<OffsetDateTime>> with Ok(None)'


def outcome(name: str, summary: str) -> dict:
    return {'scenario': {'Mutant': {'name': name}}, 'summary': summary}


def write_shard(folder: Path, outcomes: list[dict]) -> None:
    folder.mkdir(parents=True)
    (folder / 'mutants.json').write_text(json.dumps([{'name': one['scenario']['Mutant']['name']} for one in outcomes]))
    (folder / 'outcomes.json').write_text(json.dumps({'outcomes': [{'scenario': 'Baseline', 'summary': 'Success'}] + outcomes}))


class TheList(unittest.TestCase):
    def test_names_are_read_once_each_and_blank_lines_are_left_out(self) -> None:
        self.assertEqual(mutants_judge.read_names(f'{A}\n\n  {B}  \n{A}\n'), [A, B])

    def test_a_line_that_is_not_a_name_is_an_error_and_not_left_out(self) -> None:
        with self.assertRaisesRegex(ValueError, 'line 2'):
            mutants_judge.read_names(f'{A}\n- [ ] 52: replace > with >= in burst\n')

    def test_a_name_selects_its_file_and_change_at_any_line_and_no_other(self) -> None:
        pattern = re.compile(mutants_judge.pattern_of(A))
        self.assertTrue(pattern.match(A))
        self.assertTrue(pattern.match('crates/agency-core/src/push.rs:61:13: replace > with >= in burst'))
        self.assertFalse(pattern.match('crates/agency-core/src/push.rs:52:9: replace > with == in burst'))
        self.assertFalse(pattern.match('crates/agency-core/src/push_rules.rs:52:9: replace > with >= in burst'))
        self.assertFalse(pattern.match(A + ' again'))

    def test_the_change_is_matched_as_text_not_as_a_pattern(self) -> None:
        pattern = re.compile(mutants_judge.pattern_of(B))
        self.assertTrue(pattern.match(B))
        self.assertFalse(pattern.match(B.replace('-> Result', '-x Result')))
        self.assertFalse(pattern.match(B.replace('Ok(None)', 'OkNone')))

    def test_there_are_no_more_shards_than_names_and_never_more_than_the_runners(self) -> None:
        self.assertEqual(mutants_judge.shard_matrix(2, 24), ['0/2', '1/2'])
        self.assertEqual(mutants_judge.shard_matrix(285, 3), ['0/3', '1/3', '2/3'])
        for wrong in (0, mutants_judge.MOST_SHARDS + 1):
            with self.subTest(shards=wrong), self.assertRaises(ValueError):
                mutants_judge.shard_matrix(285, wrong)

    def test_the_plan_writes_one_re_option_for_each_name_and_prints_the_matrix(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text(f'{A}\n{B}\n')
            done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts/ci/mutants_judge.py'), 'plan', '--names', str(names), '--shards', '24',
                                   '--out', f'{folder}/plan'], capture_output=True, text=True, check=True)
            self.assertIn('matrix=["0/2", "1/2"]', done.stdout)
            options = (Path(folder) / 'plan' / 'options.txt').read_text().splitlines()
            self.assertEqual(options[0::2], ['--re', '--re'])
            self.assertEqual(options[1::2], [mutants_judge.pattern_of(A), mutants_judge.pattern_of(B)])

    def test_an_empty_list_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text('\n')
            self.assertEqual(mutants_judge.main(['plan', '--names', str(names), '--shards', '2', '--out', folder]), 1)


class TheAnswers(unittest.TestCase):
    def test_the_shards_answers_become_one_run_and_the_baselines_are_left_out(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            write_shard(Path(folder) / '0', [outcome(A, 'CaughtMutant')])
            write_shard(Path(folder) / '1', [outcome(B, 'MissedMutant')])
            listed, document = mutants_judge.merged([Path(folder) / '0', Path(folder) / '1', Path(folder) / 'none'])
        self.assertEqual([one['name'] for one in listed], [A, B])
        self.assertEqual([one['summary'] for one in document['outcomes']], ['CaughtMutant', 'MissedMutant'])
        self.assertEqual((document['total_mutants'], document['caught'], document['missed'], document['timeout']), (2, 1, 1, 0))

    def test_the_summary_names_survivors_timeouts_and_names_no_shard_answered(self) -> None:
        moved = A.replace(':52:9:', ':60:9:')
        document = {'outcomes': [outcome(moved, 'Timeout')], 'total_mutants': 1, 'caught': 0, 'missed': 0, 'timeout': 1, 'unviable': 0}
        text = mutants_judge.summary([A, B], document)
        self.assertIn('2 names asked; 1 mutants judged', text)
        self.assertIn(f'**Timeouts**:\n\n- `{moved}`', text)
        self.assertIn('**Not answered**', text)
        self.assertIn(f'- `{B}`', text)
        self.assertNotIn(f'- `{A}`', text, 'a name whose mutant moved to another line is answered')


def run_script(status: int, minutes: str = '330') -> tuple[subprocess.CompletedProcess, str]:
    with tempfile.TemporaryDirectory() as folder:
        fakes = Path(folder) / 'bin'
        fakes.mkdir()
        cargo = fakes / 'cargo'
        cargo.write_text(f'#!/usr/bin/env bash\nprintf "%s\\n" "$@" > "{folder}/args"\nexit {status}\n')
        cargo.chmod(0o755)
        options = Path(folder) / 'options.txt'
        options.write_text('--re\n^a\\.rs:\\d+:\\d+: x y$\n')
        done = subprocess.run(['bash', str(SCRIPT), str(options), '3/24', f'{folder}/work'], capture_output=True, text=True,
                              env={**os.environ, 'PATH': f'{fakes}:{os.environ["PATH"]}', 'MUTANTS_MINUTES': minutes})
        return done, (Path(folder) / 'args').read_text()


class TheShard(unittest.TestCase):
    def test_it_judges_its_shard_of_the_selected_mutants_by_the_tests_of_the_whole_workspace(self) -> None:
        done, args = run_script(0)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        lines = args.splitlines()
        self.assertEqual(lines[0], 'mutants')
        self.assertIn('--test-workspace=true', lines)
        self.assertEqual(lines[lines.index('--shard') + 1], '3/24')
        self.assertEqual(lines[-2:], ['--re', '^a\\.rs:\\d+:\\d+: x y$'], 'each option is one argument, spaces and all')

    def test_a_survivor_a_timeout_and_the_time_limit_end_green_and_an_error_red(self) -> None:
        for status, expected in ((2, 0), (3, 0), (124, 0), (4, 1), (1, 1), (137, 1)):
            with self.subTest(status=status):
                self.assertEqual(run_script(status)[0].returncode, expected)


class TheWorkflow(unittest.TestCase):
    def test_it_is_started_by_hand_only_with_the_list_and_the_shards(self) -> None:
        triggers = WORKFLOW.get(True) or WORKFLOW.get('on')
        self.assertEqual(set(triggers), {'workflow_dispatch'})
        self.assertEqual(set(triggers['workflow_dispatch']['inputs']), {'mutants', 'shards'})

    def test_the_list_reaches_the_plan_through_the_environment_and_never_the_script_text(self) -> None:
        for job in JOBS.values():
            for step in job['steps']:
                self.assertNotIn('inputs.', str(step.get('run', '')))
        step = next(step for step in JOBS['plan']['steps'] if step.get('id') == 'plan')
        self.assertEqual(step['env']['MUTANTS'], '${{ github.event.inputs.mutants }}')

    def test_each_shard_fits_a_hosted_job_with_time_for_set_up_and_its_answers(self) -> None:
        job = JOBS['rust']
        self.assertEqual(job['timeout-minutes'], 360)
        step = next(step for step in job['steps'] if 'mutants-judge.sh' in str(step.get('run', '')))
        self.assertLessEqual(step['env']['MUTANTS_MINUTES'] + 20, 360)
        self.assertEqual(job['strategy']['matrix']['shard'], '${{ fromJSON(needs.plan.outputs.matrix) }}')
        self.assertFalse(job['strategy']['fail-fast'])

    def test_the_answers_are_merged_after_a_failed_shard_too_and_kept_as_one_artifact(self) -> None:
        job = JOBS['merge']
        self.assertEqual(job['needs'], ['plan', 'rust'])
        self.assertIn('!cancelled()', job['if'])
        upload = job['steps'][-1]
        self.assertEqual(upload['with']['name'], 'mutants-judge-answers')

    def test_it_asks_for_no_permission_to_write(self) -> None:
        self.assertEqual(WORKFLOW['permissions'], {'contents': 'read'})
        for job in JOBS.values():
            self.assertNotIn('permissions', job)


if __name__ == '__main__':
    unittest.main()
