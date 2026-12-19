"""mutants_judge.py, mutants-judge.sh and mutation-judge.yml judge a given list of Rust mutants by the tests of the whole workspace (agency#4919)."""

from __future__ import annotations

import contextlib
import io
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
        self.assertEqual(mutants_judge.shard_matrix(1, 24), ['0/1'])
        self.assertEqual(mutants_judge.shard_matrix(285, 3), ['0/3', '1/3', '2/3'])
        self.assertEqual(mutants_judge.shard_matrix(285, 1), ['0/1'])
        self.assertEqual(len(mutants_judge.shard_matrix(285, 40)), 40)
        for wrong in (0, 41):
            with self.subTest(shards=wrong), self.assertRaisesRegex(ValueError, f'shards must be from 1 to 40, not {wrong}'):
                mutants_judge.shard_matrix(285, wrong)


def call(*argv: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = mutants_judge.main(list(argv))
    return status, out.getvalue(), err.getvalue()


class ThePlan(unittest.TestCase):
    def test_it_writes_one_file_option_for_each_file_one_re_option_for_each_name_and_the_names_and_prints_the_matrix(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text(f'{A}\n{B}\n{A}\n')
            plan = Path(folder) / 'deep' / 'plan'
            status, out, _ = call('plan', '--names', str(names), '--shards', '24', '--out', str(plan))
            self.assertEqual(status, 0)
            self.assertEqual(out, 'matrix=["0/2", "1/2"]\ncount=2\n')
            options = (plan / 'options.txt').read_text().splitlines()
            self.assertEqual(options, [
                '--file', 'crates/agency-core/src/push.rs', '--file', 'crates/agency-core/src/team_moves.rs',
                '--re', mutants_judge.pattern_of(A), '--re', mutants_judge.pattern_of(B),
            ])
            self.assertEqual((plan / 'names.txt').read_text(), f'{A}\n{B}\n')
            again = call('plan', '--names', str(names), '--shards', '1', '--out', str(plan))
            self.assertEqual(again[:2], (0, 'matrix=["0/1"]\ncount=2\n'), 'a folder that is there already is written again')

    def test_an_empty_list_is_an_error_that_says_so(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text('\n')
            self.assertEqual(call('plan', '--names', str(names), '--shards', '2', '--out', folder), (1, '', 'The list names no mutant.\n'))

    def test_a_wrong_list_or_shard_count_is_an_error_that_says_why(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text('not a name\n')
            status, out, err = call('plan', '--names', str(names), '--shards', '2', '--out', folder)
            self.assertEqual((status, out), (1, ''))
            self.assertIn('line 1 is not a mutant name', err)
            names.write_text(f'{A}\n')
            self.assertEqual(call('plan', '--names', str(names), '--shards', '41', '--out', folder), (1, '', 'shards must be from 1 to 40, not 41\n'))

    def test_run_as_a_program_it_exits_with_the_status_of_its_answer(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'asked.txt'
            names.write_text('\n')
            done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts/ci/mutants_judge.py'), 'plan', '--names', str(names), '--shards', '2',
                                   '--out', folder], capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stderr), (1, 'The list names no mutant.\n'))

    def test_every_option_is_required_and_the_shards_are_a_number(self) -> None:
        full = {'plan': ['--names', 'n', '--shards', '2', '--out', 'o'], 'merge': ['--names', 'n', '--out', 'o']}
        for command, options in full.items():
            for at in range(0, len(options), 2):
                with self.subTest(command=command, left_out=options[at]), self.assertRaises(SystemExit) as stopped:
                    call(command, *(options[:at] + options[at + 2:]))
                self.assertEqual(stopped.exception.code, 2)
        for wrong in ([], ['plan', '--names', 'n', '--shards', 'two', '--out', 'o'], ['other']):
            with self.subTest(argv=wrong), self.assertRaises(SystemExit) as stopped:
                call(*wrong)
            self.assertEqual(stopped.exception.code, 2)


class TheAnswers(unittest.TestCase):
    def test_the_shards_answers_become_one_run_and_the_baselines_and_half_written_shards_are_left_out(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            write_shard(Path(folder) / '0', [outcome(A, 'CaughtMutant')])
            write_shard(Path(folder) / '1', [outcome(B, 'MissedMutant')])
            for half in ('mutants.json', 'outcomes.json'):
                write_shard(Path(folder) / half, [outcome(A, 'Timeout')])
                (Path(folder) / half / half).unlink()
            listed, document = mutants_judge.merged([Path(folder) / name for name in ('0', '1', 'none', 'mutants.json', 'outcomes.json')])
        self.assertEqual([one['name'] for one in listed], [A, B])
        self.assertEqual([one['summary'] for one in document['outcomes']], ['CaughtMutant', 'MissedMutant'])
        self.assertEqual({key: value for key, value in document.items() if key != 'outcomes'},
                         {'total_mutants': 2, 'caught': 1, 'missed': 1, 'timeout': 0, 'unviable': 0})

    def test_each_outcome_is_counted_and_none_is_counted_that_is_not_there(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            write_shard(Path(folder) / '0', [outcome(A, 'Timeout'), outcome(B, 'Unviable'), outcome(A + ' x', 'Unviable')])
            _, document = mutants_judge.merged([Path(folder) / '0'])
        self.assertEqual({key: value for key, value in document.items() if key != 'outcomes'},
                         {'total_mutants': 3, 'caught': 0, 'missed': 0, 'timeout': 1, 'unviable': 2})

    def test_the_merge_writes_both_files_and_prints_the_summary(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            names = Path(folder) / 'names.txt'
            names.write_text(f'{A}\n{B}\n')
            write_shard(Path(folder) / 'answers' / '0', [outcome(A, 'CaughtMutant')])
            judged = Path(folder) / 'deep' / 'judged'
            status, out, _ = call('merge', '--names', str(names), '--shards', str(Path(folder) / 'answers' / '0'), '--out', str(judged))
            self.assertEqual(status, 0)
            self.assertEqual([one['name'] for one in json.loads((judged / 'mutants.json').read_text())], [A])
            self.assertEqual(json.loads((judged / 'outcomes.json').read_text())['caught'], 1)
            self.assertTrue(out.startswith('### Mutants judged by the tests of the whole workspace\n'))
            self.assertIn(f'- `{B}`', out)
            again = call('merge', '--names', str(names), '--out', str(judged))
            self.assertEqual(again[0], 0, 'no shard answered, and a folder that is there already is written again')
            self.assertEqual(json.loads((judged / 'mutants.json').read_text()), [])

    def test_the_summary_names_survivors_timeouts_and_names_no_shard_answered(self) -> None:
        moved = A.replace(':52:9:', ':60:9:')
        document = {'outcomes': [outcome(moved, 'Timeout'), outcome(B, 'MissedMutant')], 'total_mutants': 2, 'caught': 0, 'missed': 1, 'timeout': 1, 'unviable': 0}
        text = mutants_judge.summary([A, B, 'crates/x.rs:1:1: gone'], document)
        self.assertIn('3 names asked; 2 mutants judged: 0 caught, 1 survived, 1 timed out, 0 did not compile.', text)
        self.assertIn(f'**Survivors**:\n\n- `{B}`\n', text)
        self.assertIn(f'**Timeouts**:\n\n- `{moved}`\n', text)
        self.assertTrue(text.endswith('ran out of time):\n\n- `crates/x.rs:1:1: gone`\n'), 'a name whose mutant moved to another line is answered')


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
