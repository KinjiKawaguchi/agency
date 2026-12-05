"""The `--re` options of the second pass of scripts/ci/mutants-in-diff.sh (scripts/ci/mutants_open.py)."""
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import mutants_open as mo  # noqa: E402


def outcome(name: str, summary: str) -> dict:
    return {'scenario': {'Mutant': {'name': name}}, 'summary': summary, 'phase_results': []}


BASELINE = {'scenario': 'Baseline', 'summary': 'Success'}
HARD_NAME = "crates/agency-core/src/secrets/lookalikes.rs:14:9: delete match arm 'Е' | 'Ε' in latin (a+b) [x] {1} $^ \\"


class WhichMutantsAreOpen(unittest.TestCase):
    def test_a_survivor_and_a_timeout_are_open_and_nothing_else_is(self) -> None:
        outcomes = {'outcomes': [BASELINE, outcome('a.rs:1:1: caught', 'CaughtMutant'), outcome('a.rs:2:1: missed', 'MissedMutant'),
                                 outcome('a.rs:3:1: unviable', 'Unviable'), outcome('a.rs:4:1: timed out', 'Timeout')]}
        self.assertEqual(mo.open_names(outcomes), ['a.rs:2:1: missed', 'a.rs:4:1: timed out'])

    def test_a_name_is_taken_once_and_in_the_order_it_was_judged(self) -> None:
        outcomes = {'outcomes': [outcome('b', 'MissedMutant'), outcome('a', 'MissedMutant'), outcome('b', 'Timeout')]}
        self.assertEqual(mo.open_names(outcomes), ['b', 'a'])

    def test_a_run_that_judged_nothing_leaves_nothing_open(self) -> None:
        self.assertEqual(mo.open_names({}), [])
        self.assertEqual(mo.open_names({'outcomes': [BASELINE]}), [])


class TheOptionsSelectOneName(unittest.TestCase):
    def test_each_name_is_an_option_of_its_own(self) -> None:
        self.assertEqual(mo.option_lines(['a', 'b'])[::2], ['--re', '--re'])
        self.assertEqual(len(mo.option_lines(['a', 'b'])), 4)

    def test_the_expression_matches_the_name_whatever_characters_it_has(self) -> None:
        expression = mo.option_lines([HARD_NAME])[1]
        self.assertTrue(re.fullmatch(expression, HARD_NAME))

    def test_it_matches_that_name_from_its_first_character_to_its_last(self) -> None:
        expression = mo.option_lines(['a/src/lib.rs:1:35: replace > with >= in is_big'])[1]
        for other in ('a/src/lib.rs:1:35: replace > with >= in is_big_too', 'x a/src/lib.rs:1:35: replace > with >= in is_big',
                      'a/src/lib.rs:1:35: replace > with > in is_big', 'a/src/lib․rs:1:35: replace > with >= in is_big'):
            self.assertIsNone(re.search(expression, other), other)

    def test_a_line_number_is_not_the_prefix_of_another(self) -> None:
        expression = mo.option_lines(['a.rs:1:3: replace f with 0'])[1]
        self.assertIsNone(re.search(expression, 'a.rs:1:35: replace f with 0'))
        self.assertIsNone(re.search(expression, 'a.rs:11:3: replace f with 0'))


class TheCommandLine(unittest.TestCase):
    def run_script(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'mutants_open.py'), *args], capture_output=True, text=True)

    def test_it_prints_the_option_and_the_expression_on_lines_of_their_own(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / 'outcomes.json'
            path.write_text(json.dumps({'outcomes': [BASELINE, outcome('a.rs:2:1: missed', 'MissedMutant')]}), encoding='utf-8')
            result = self.run_script(str(path))
        self.assertEqual((result.returncode, result.stdout), (0, '--re\n^a\\.rs:2:1:\\ missed$\n'))

    def test_it_prints_nothing_when_nothing_is_open(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / 'outcomes.json'
            path.write_text(json.dumps({'outcomes': [BASELINE]}), encoding='utf-8')
            result = self.run_script(str(path))
        self.assertEqual((result.returncode, result.stdout), (0, ''))

    def test_a_file_that_cannot_be_read_fails(self) -> None:
        self.assertNotEqual(self.run_script('/nonexistent/outcomes.json').returncode, 0)
        self.assertEqual(self.run_script().returncode, 2)


if __name__ == '__main__':
    unittest.main()
