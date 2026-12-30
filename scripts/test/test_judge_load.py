"""scripts/ci/judge_load.py: many readings of the web client's load are judged together, the ones of fast and of slow runners weighed (agency#5782)."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import judge_load  # noqa: E402

WORKFLOWS = ROOT / '.github' / 'workflows'
COLD, WARM = 400, 678


def one(cold: float = 399, warm: float = 677, reference: float = 300) -> dict[str, float]:
    return {'coldPercent': cold, 'warmMs': warm, 'referenceMs': reference}


def many(fast_under: int, fast_over: int, slow_under: int, slow_over: int, absent: int = 0) -> dict[int, dict[str, float] | None]:
    """The readings by number: fast and slow ones under and over the cold limit, then the ones that are missing. Every warm load is under its limit."""
    rows = [one(reference=299)] * fast_under + [one(cold=400, reference=299)] * fast_over + [one()] * slow_under + [one(cold=400)] * slow_over + [None] * absent
    return dict(enumerate(rows, 1))


def cold(readings: dict[int, dict[str, float] | None], tree: int = 1) -> tuple[bool, str]:
    return judge_load.judged(readings, 'coldPercent', COLD, tree)


def told(cold_ms: float = 1000, reference: float = 320, warm_ms: float = 500) -> str:
    """What load.spec.ts writes."""
    return json.dumps({'cold': {'firstPaintMs': 1, 'firstDeskMs': cold_ms, 'referenceMs': reference}, 'warm': {'firstPaintMs': 1, 'firstDeskMs': warm_ms, 'referenceMs': 1}})


class TheRule(unittest.TestCase):
    def test_the_numbers_are_the_ones_the_rule_was_written_with(self) -> None:
        self.assertEqual((judge_load.READINGS, judge_load.NEEDED, judge_load.FAST_MS, judge_load.FAST_WEIGHT * 100, judge_load.LEAST_OF_EACH, judge_load.MOST_MISSING), (101, (60, 63, 65), 300, 39, 10, 10))

    def test_a_reading_at_the_limit_is_not_under_it_and_a_runner_at_300_ms_is_slow(self) -> None:
        self.assertIn('on 1 of 2 fast runners and on 3 of 7 slow ones', cold(many(1, 1, 3, 4))[1])

    def test_the_two_kinds_are_weighed_39_to_61_whatever_their_numbers(self) -> None:
        # Fast 0 of 50 and slow 50 of 51 is .61 * 50/51 = .598, over 60/101 = .594; 49 of 51 is .586.
        self.assertEqual(cold(many(0, 50, 50, 1)), (True, 'passes: under the limit on 0 of 50 fast runners and on 50 of 51 slow ones, weighed 0.598 where 0.594 is needed'))
        self.assertEqual(cold(many(0, 50, 49, 2)), (False, 'does not pass: under the limit on 0 of 50 fast runners and on 49 of 51 slow ones, weighed 0.586 where 0.594 is needed'))
        # Counted alike, 80 of 101 would pass; all the fast ones and none of the slow is .39.
        self.assertFalse(cold(many(80, 0, 0, 21))[0])

    def test_exactly_what_is_needed_passes(self) -> None:
        # .39 * f + .61 * s = 60/101 with both shares 60/101.
        self.assertEqual(cold(many(60, 41, 60, 41)), (True, 'passes: under the limit on 60 of 101 fast runners and on 60 of 101 slow ones, weighed 0.594 where 0.594 is needed'))
        self.assertFalse(cold(many(60, 41, 59, 42))[0])

    def test_the_bar_rises_with_the_second_tree_and_the_third_and_stays_there(self) -> None:
        for under, passing in ((60, [1]), (62, [1]), (63, [1, 2]), (64, [1, 2]), (65, [1, 2, 3, 4, 9])):
            with self.subTest(under):
                self.assertEqual([tree for tree in (1, 2, 3, 4, 9) if cold(many(under, 101 - under, under, 101 - under), tree)[0]], passing)

    def test_a_run_with_fewer_than_ten_of_a_kind_judges_nothing(self) -> None:
        for readings, is_judged in ((many(10, 0, 91, 0), True), (many(91, 0, 10, 0), True), (many(9, 0, 92, 0), False), (many(92, 0, 9, 0), False), (many(0, 0, 101, 0), False), (many(92, 0, 9, 0, absent=5), False)):
            with self.subTest(len(readings)):
                self.assertEqual(judge_load.why_nothing_is_judged(readings, 1), None if is_judged else 'Fewer than 10 readings are of fast runners, or of slow ones.')

    def test_more_than_ten_missing_judge_nothing_only_where_the_result_hangs_on_them(self) -> None:
        why = 'More than 10 readings are missing, and the result hangs on them.'
        # Fast 20 of 40 is .195; slow 30 of 61 is .300, and with the missing ones under the limit 41 of 61 is .410: .495 and .605 around .594.
        self.assertEqual(judge_load.why_nothing_is_judged(many(20, 20, 30, 20, absent=11), 1), why)
        self.assertIsNone(judge_load.why_nothing_is_judged(many(20, 20, 31, 20, absent=10), 1))
        # Passed though they were all over, and failed though they were all under.
        self.assertIsNone(judge_load.why_nothing_is_judged(many(40, 0, 50, 0, absent=11), 1))
        self.assertIsNone(judge_load.why_nothing_is_judged(many(0, 40, 0, 50, absent=11), 1))
        # A missing one may have been of a fast runner. Slow ones alone: 63 of 91 fails and 66 of 91 passes; all of them fast: 11 of 21 passes and 4 of 21 fails.
        self.assertEqual(judge_load.why_nothing_is_judged(many(0, 10, 52, 28, absent=11), 1), why)
        self.assertEqual(judge_load.why_nothing_is_judged(many(4, 6, 66, 14, absent=11), 1), why)
        # No more of them are fast than are missing: twelve would come to 12 of 22 and 51 of 80, over the bar, and no split of eleven does.
        self.assertIsNone(judge_load.why_nothing_is_judged(many(0, 10, 51, 29, absent=11), 1))
        # The bar is that of the tree: no split of the missing ones comes to 63/101.
        self.assertIsNone(judge_load.why_nothing_is_judged(many(20, 20, 30, 20, absent=11), 2))

    def test_what_hangs_on_the_missing_readings_is_worked_out_for_both_loads(self) -> None:
        cold_fails = {number: None if row is None else {**row, 'coldPercent': 400} for number, row in many(40, 0, 50, 0, absent=11).items()}
        self.assertFalse(judge_load.passes_both(cold_fails, 1, 0, True))
        warm_fails = {number: None if row is None else {**row, 'warmMs': 678} for number, row in many(40, 0, 50, 0, absent=11).items()}
        self.assertFalse(judge_load.passes_both(warm_fails, 1, 0, True))
        self.assertTrue(judge_load.passes_both(many(40, 0, 50, 0, absent=11), 1, 11, False))

    def test_a_missing_reading_counts_as_a_slow_one_over_the_limit(self) -> None:
        self.assertIn('on 40 of 40 fast runners and on 51 of 61 slow ones', cold(many(40, 0, 51, 0, absent=10))[1])

    def test_both_loads_must_pass_against_the_limits_of_the_budget(self) -> None:
        self.assertEqual((judge_load.limit_of('firstDeskColdPercentOfReference'), judge_load.limit_of('firstDeskWarmMs')), (COLD, WARM))
        rows = [one(reference=299)] * 40 + [one()] * 61
        self.assertTrue(judge_load.judge(dict(enumerate(rows, 1)), 1)[0])
        self.assertFalse(judge_load.judge(dict(enumerate([{**row, 'coldPercent': 400} for row in rows], 1)), 1)[0])
        self.assertFalse(judge_load.judge(dict(enumerate([{**row, 'warmMs': 678} for row in rows], 1)), 1)[0])

    def test_the_answer_tells_both_loads_every_reading_and_the_missing_ones(self) -> None:
        text = judge_load.judge({**many(40, 0, 60, 0), 101: None}, 1)[1].splitlines()
        self.assertEqual(text[0], '- Cold (limit 400% of the reference work) passes: under the limit on 40 of 40 fast runners and on 60 of 61 slow ones, weighed 0.990 where 0.594 is needed.')
        self.assertTrue(text[1].startswith('- Warm (limit 678 ms) passes: '))
        self.assertEqual(text[2], '- 1 of 101 readings are missing: 101.')
        self.assertEqual(text[3:7], ['', '| reading | cold, % | warm, ms | reference work, ms |', '| --- | --- | --- | --- |', '| 1 | 399 | 677 | 299 |'])
        self.assertEqual((text[-1], len(text)), ('| 101 | missing | missing | missing |', 6 + 101))


class TheReadings(unittest.TestCase):
    def test_a_reading_is_the_cold_load_as_a_percent_of_its_reference_work_and_the_warm_one_in_ms(self) -> None:
        self.assertEqual(judge_load.reading_of(told(1000, 320, 500)), {'coldPercent': 312.5, 'warmMs': 500, 'referenceMs': 320})

    def test_what_is_not_a_time_is_no_reading(self) -> None:
        self.assertIsNotNone(judge_load.reading_of(told(warm_ms=0.5)))
        for text in ('', '[]', '{}', '{"cold": 1}', told(cold_ms=0), told(reference=0), told(warm_ms=0), told(warm_ms=-1), told(cold_ms=float('nan')), told(warm_ms=float('inf')), told().replace('500', '"500"')):
            with self.subTest(text):
                self.assertIsNone(judge_load.reading_of(text))

    def test_every_number_has_its_place_and_one_without_a_file_is_missing(self) -> None:
        with tempfile.TemporaryDirectory() as place:
            write(Path(place), {1: told(), 101: told(), 102: told()})
            found = judge_load.readings_in(Path(place))
        self.assertEqual(list(found), list(range(1, 102)))
        self.assertEqual(judge_load.missing(found), list(range(2, 101)))

    def test_none_missing_is_said(self) -> None:
        self.assertEqual(judge_load.told_missing(many(101, 0, 0, 0)), '0 of 101 readings are missing.')


def write(folder: Path, texts: dict[int, str]) -> None:
    for number, text in texts.items():
        (folder / f'load-reading-{number}').mkdir()
        (folder / f'load-reading-{number}' / 'load-reading.json').write_text(text)


def run(*arguments: str) -> tuple[int, str]:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = judge_load.main(['judge_load.py', *arguments])
    return code, out.getvalue()


class TheCommand(unittest.TestCase):
    def with_readings(self, count: int, command: str, cold_ms: float = 1000, tree: str = '1') -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as place:
            write(Path(place), {number: told(cold_ms, 299 if number <= 40 else 320) for number in range(1, count + 1)})
            return run(command, place, tree)

    def test_the_count_names_the_missing_ones_says_why_nothing_is_judged_and_tells_no_reading(self) -> None:
        self.assertEqual(self.with_readings(91, 'count'), (0, '10 of 101 readings are missing: 92, 93, 94, 95, 96, 97, 98, 99, 100, 101.\n'))
        code, text = self.with_readings(40, 'count')
        self.assertEqual(code, 1)
        self.assertIn('Fewer than 10 readings are of fast runners, or of slow ones. Nothing is judged. A new run of this tree needs the lead\'s word', text)
        self.assertNotRegex(text, r'%|\bms\b')

    def test_the_verdict_is_the_exit_code(self) -> None:
        code, text = self.with_readings(101, 'judge')
        self.assertEqual((code, text.count(' passes: ')), (0, 2))
        self.assertEqual(self.with_readings(101, 'judge', cold_ms=2000)[0], 1)
        self.assertIn('where 0.624 is needed', self.with_readings(101, 'judge', tree='2')[1])

    def test_the_script_that_the_workflow_starts_ends_with_the_verdict(self) -> None:
        with tempfile.TemporaryDirectory() as place:
            write(Path(place), {number: told(2000, 299 if number <= 40 else 320) for number in range(1, 102)})
            ended = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'judge_load.py'), 'judge', place, '1'], check=False, capture_output=True, text=True)
        self.assertEqual((ended.returncode, ended.stdout.count('does not pass'), ended.stderr), (1, 1, ''))

    def test_other_arguments_tell_how_it_is_used(self) -> None:
        for arguments in ((), ('judge',), ('plan', 'x'), ('judge', 'x'), ('other', 'x', '1'), ('files',), ('files', '0'), ('files', '3'), ('files', '1', 'x'), ('judge', 'x', '0'), ('judge', 'x', 'y'), ('judge', 'x', '1', 'y')):
            with self.subTest(arguments):
                self.assertEqual(run(*arguments), (2, f'{judge_load.__doc__}\n'))

    def test_the_plan_numbers_the_readings(self) -> None:
        code, text = run('plan')
        self.assertEqual(code, 0)
        found = re.fullmatch(r'numbers=(\[.*\])\n', text)
        self.assertEqual(json.loads(found.group(1)), list(range(1, 102)))

    def test_a_reading_has_the_same_files_beside_the_load_test_every_time(self) -> None:
        self.assertEqual(run('files', '1'), (0, '/claim\\.spec\\.ts$\n/drawings\\-again\\.spec\\.ts$\n/load\\.spec\\.ts$\n'))
        beside = ['keyKept', 'org-convergence', 'page']
        self.assertEqual(run('files', '2'), (0, ''.join(f'/{re.escape(name)}\\.spec\\.ts$\n' for name in beside)))
        for files in judge_load.PROCESSES_OF_A_READING:
            # Playwright runs the files of a process in the order of their paths, whatever the order of its arguments.
            self.assertEqual(sorted(files), sorted(set(files)))
            self.assertLessEqual(set(files), set(judge_load.shards().test_files()))
        self.assertEqual(max(judge_load.PROCESSES_OF_A_READING[0]), 'load.spec.ts')

    def test_a_change_of_a_file_of_a_reading_runs_these_tests(self) -> None:
        spec = importlib.util.spec_from_file_location('pick_checks_of_a_reading', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
        picker = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(picker)
        for name in sorted({name for files in judge_load.PROCESSES_OF_A_READING for name in files}):
            with self.subTest(name):
                self.assertLessEqual({'e2e', 'repo'}, picker.areas_of(f'web/e2e/{name}')[0])

    def test_a_file_that_is_not_there_is_an_error_and_not_a_reading_with_less_beside_it(self) -> None:
        with unittest.mock.patch.object(judge_load, 'PROCESSES_OF_A_READING', (('load.spec.ts',), ('devices.spec.ts', 'gone.spec.ts'))):
            with self.assertRaisesRegex(FileNotFoundError, r'web/e2e has no gone\.spec\.ts'):
                judge_load.files_of(2)


class TheWorkflow(unittest.TestCase):
    def setUp(self) -> None:
        self.document = yaml.safe_load((WORKFLOWS / 'web-load.yml').read_text())
        self.jobs = self.document['jobs']

    def test_it_is_started_by_hand_only_on_main_and_may_only_read(self) -> None:
        self.assertEqual(self.document.get(True, self.document.get('on')), {'workflow_dispatch': {'inputs': {'tree': {'description': 'Which tree this is for the release: 1 for the first one judged, 2 for the second, 3 from the third on', 'type': 'choice', 'options': ['1', '2', '3'], 'required': True}}}})
        self.assertEqual(self.document['permissions'], {'contents': 'read'})
        self.assertEqual(self.jobs['plan']['if'], "github.ref == 'refs/heads/main'")
        self.assertNotIn('secrets.', (WORKFLOWS / 'web-load.yml').read_text())
        for name, job in self.jobs.items():
            with self.subTest(name):
                self.assertNotIn('permissions', job)
                self.assertIn('timeout-minutes', job)

    def test_no_more_than_15_readings_are_taken_at_a_time_and_none_stops_the_others(self) -> None:
        strategy = self.jobs['reading']['strategy']
        self.assertEqual((strategy['max-parallel'], strategy['fail-fast']), (15, False))
        self.assertEqual(strategy['matrix'], {'number': '${{ fromJSON(needs.plan.outputs.numbers) }}'})

    def test_a_reading_is_taken_by_its_own_script_on_the_runner_of_e2e_yml(self) -> None:
        browser = yaml.safe_load((WORKFLOWS / 'e2e.yml').read_text())['jobs']['browser']
        theirs = next(step for step in browser['steps'] if step.get('name') == 'Run the end-to-end tests')
        mine = next(step for step in self.jobs['reading']['steps'] if step.get('name') == 'Take the reading')
        self.assertEqual((mine['run'].strip(), mine['working-directory']), ('../scripts/ci/run-load-reading.sh', 'web'))
        self.assertEqual(self.jobs['reading']['runs-on'], browser['runs-on'])
        self.assertEqual(mine['env'], {'LOAD_READING': '${{ runner.temp }}/load-reading.json', 'FLAKY_REPORT': theirs['env']['FLAKY_REPORT'], 'E2E_SCREENSHOTS': '0'})

    def test_the_run_is_listed_with_its_tree(self) -> None:
        self.assertEqual(self.document['run-name'], 'web-load, tree ${{ inputs.tree }}')

    def test_the_readings_are_judged_only_when_enough_of_them_came_and_a_run_that_was_cancelled_is_judged_too(self) -> None:
        self.assertEqual((self.jobs['count']['needs'], self.jobs['judge']['needs']), (['plan', 'reading'], 'count'))
        self.assertEqual(self.jobs['count']['if'], "${{ always() && needs.plan.result == 'success' }}")
        self.assertEqual(self.jobs['judge'].get('if'), "${{ always() && needs.count.result == 'success' }}")
        for name in ('count', 'judge'):
            with self.subTest(name):
                step = next(step for step in self.jobs[name]['steps'] if 'judge_load.py' in step.get('run', ''))
                self.assertIn(f'scripts/ci/judge_load.py {name} "$RUNNER_TEMP/readings" "$TREE"', step['run'])
                self.assertEqual(step['env'], {'TREE': '${{ inputs.tree }}'})

    def test_the_load_test_writes_the_reading_and_never_judges_it(self) -> None:
        text = (ROOT / 'web' / 'e2e' / 'load.spec.ts').read_text()
        self.assertIn('process.env.LOAD_READING', text)
        self.assertNotIn('toBeLessThan', text)


if __name__ == '__main__':
    unittest.main()
