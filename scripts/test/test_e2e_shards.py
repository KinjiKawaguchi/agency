"""scripts/ci/e2e-shards.py cuts the browser tests into legs of about equal time, and every test file runs once (agency#2569)."""
from __future__ import annotations

import importlib.util
import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location('e2e_shards', ROOT / 'scripts' / 'ci' / 'e2e-shards.py')
SHARDS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SHARDS)
LEGS = 4  # the matrix of e2e.yml (held by test_e2e_workflow.py)
TIMINGS = json.loads(SHARDS.TIMINGS.read_text())


def spread(cut: list[list[str]], files: list[str], timings: dict[str, float]) -> list[float]:
    weight = SHARDS.weights(files, timings)
    return [sum(weight[name] for name in leg) for leg in cut]


class TheCut(unittest.TestCase):
    def test_every_test_file_is_in_one_leg_and_in_no_other(self) -> None:
        files = SHARDS.test_files()
        cut = SHARDS.plan(files, TIMINGS, LEGS)
        self.assertEqual(sorted(name for leg in cut for name in leg), files)

    def test_the_files_are_the_ones_playwright_finds_in_the_directory(self) -> None:
        files = SHARDS.test_files()
        self.assertEqual(files, sorted(path.name for path in SHARDS.TESTS.glob('*.spec.ts')))
        self.assertFalse([path for path in SHARDS.TESTS.rglob('*') if path.is_file() and '.test.' in path.name], 'a .test. file is a test file too, and the cut finds it')
        self.assertGreater(len(files), 20)

    def test_the_legs_end_within_a_tenth_of_each_other_by_the_measured_times(self) -> None:
        files = SHARDS.test_files()
        loads = spread(SHARDS.plan(files, TIMINGS, LEGS), files, TIMINGS)
        self.assertLess(max(loads) - min(loads), max(loads) * 0.1, loads)

    def test_the_longest_files_are_placed_first_on_the_leg_with_the_least_time(self) -> None:
        files = ['a.spec.ts', 'b.spec.ts', 'c.spec.ts', 'd.spec.ts']
        cut = SHARDS.plan(files, {'a.spec.ts': 10, 'b.spec.ts': 9, 'c.spec.ts': 5, 'd.spec.ts': 4}, 2)
        self.assertEqual(cut, [['a.spec.ts', 'd.spec.ts'], ['b.spec.ts', 'c.spec.ts']])

    def test_the_cut_is_the_same_each_time_it_is_asked(self) -> None:
        files = SHARDS.test_files()
        self.assertEqual(SHARDS.plan(files, TIMINGS, LEGS), SHARDS.plan(list(reversed(files)), TIMINGS, LEGS))

    def test_a_file_the_table_does_not_know_takes_the_mean_and_runs_once(self) -> None:
        files = ['a.spec.ts', 'b.spec.ts', 'new.spec.ts']
        self.assertEqual(SHARDS.weights(files, {'a.spec.ts': 10, 'b.spec.ts': 20}), {'a.spec.ts': 10.0, 'b.spec.ts': 20.0, 'new.spec.ts': 15.0})
        cut = SHARDS.plan(files, {'a.spec.ts': 10, 'b.spec.ts': 20}, 2)
        self.assertEqual(sorted(name for leg in cut for name in leg), files)
        self.assertEqual(SHARDS.weights(['x.spec.ts'], {}), {'x.spec.ts': 1.0}, 'no table at all')

    def test_a_file_the_table_still_names_after_it_went_is_left_out(self) -> None:
        cut = SHARDS.plan(['a.spec.ts'], {'a.spec.ts': 10, 'gone.spec.ts': 99}, 2)
        self.assertEqual(sorted(name for leg in cut for name in leg), ['a.spec.ts'])


class TheFilters(unittest.TestCase):
    def test_a_filter_selects_its_file_and_no_other(self) -> None:
        files = SHARDS.test_files() + ['inbox-desk.spec.ts', 'x.spec.tsx', 'desk.spec.ts.bak']
        for name in SHARDS.test_files():
            with self.subTest(name=name):
                pattern = re.compile(SHARDS.filter_of(name))
                selected = [other for other in files if pattern.search(f'/work/agency/web/e2e/{other}')]
                self.assertEqual(selected, [name])

    def test_a_dot_in_a_name_is_not_any_character(self) -> None:
        self.assertIsNone(re.search(SHARDS.filter_of('a.spec.ts'), '/web/e2e/aXspecXts'))


class TheCommand(unittest.TestCase):
    def run_script(self, *arguments: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'e2e-shards.py'), *arguments], capture_output=True, text=True)

    def test_the_legs_together_print_one_filter_for_each_file(self) -> None:
        printed = []
        for leg in range(1, LEGS + 1):
            result = self.run_script(f'{leg}/{LEGS}')
            self.assertEqual(result.returncode, 0, result.stderr)
            printed += result.stdout.splitlines()
        self.assertEqual(sorted(printed), sorted(SHARDS.filter_of(name) for name in SHARDS.test_files()))

    def test_a_leg_that_is_not_one_of_the_legs_is_refused(self) -> None:
        for argument in ('0/4', '5/4', '1', 'a/b', '1/0'):
            with self.subTest(argument=argument):
                self.assertEqual(self.run_script(argument).returncode, 2)

    def test_more_legs_than_files_is_an_error_not_an_empty_run(self) -> None:
        self.assertEqual(self.run_script(f'{len(SHARDS.test_files()) + 1}/{len(SHARDS.test_files()) + 1}').returncode, 1)


class TheTable(unittest.TestCase):
    def test_the_times_of_a_report_are_summed_by_file_with_the_retries(self) -> None:
        report = {'suites': [
            {'file': 'a.spec.ts', 'suites': [{'specs': [
                {'file': 'a.spec.ts', 'tests': [{'results': [{'duration': 1500}, {'duration': 2000}]}, {'results': [{'duration': 4000}]}]},
            ]}], 'specs': [{'file': 'a.spec.ts', 'tests': [{'results': [{'duration': 500}]}]}]},
            {'file': 'b.spec.ts', 'specs': [{'file': 'b.spec.ts', 'tests': [{'results': [{'duration': 400}]}]}]},
        ]}
        self.assertEqual(SHARDS.measure(report), {'a.spec.ts': 8, 'b.spec.ts': 0.4})

    def test_a_test_a_helper_made_counts_for_the_spec_file_that_called_the_helper(self) -> None:
        report = {'suites': [{'file': 'page-loads.spec.ts', 'suites': [{'specs': [
            {'file': 'pageRun.ts', 'tests': [{'results': [{'duration': 2000}]}, {'results': [{'duration': 500}]}]},
        ]}], 'specs': [{'file': 'page-loads.spec.ts', 'tests': [{'results': [{'duration': 1000}]}]}]}]}
        # 3.5 s rounds to 4 whole seconds; a millisecond read as anything but a thousandth of a second would round it to 3.
        self.assertEqual(SHARDS.measure(report), {'page-loads.spec.ts': 4})

    def test_the_table_names_only_files_that_exist_with_a_time(self) -> None:
        for name, seconds in TIMINGS.items():
            with self.subTest(name=name):
                self.assertTrue((SHARDS.TESTS / name).is_file(), 'a file that went or was renamed: renew the table with --measure')
                self.assertGreater(seconds, 0)


if __name__ == '__main__':
    unittest.main()
