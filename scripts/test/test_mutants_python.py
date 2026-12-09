"""scripts/ci/mutants_python.py: the mutants of the Python lines a change adds, judged by the tests that name the file (agency#2405).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_python.py

The mutator runs in a small repository made for each case (`scripts/ci/`, `scripts/test/`, `.github/test-files.json`), as it runs in the checkout of a pull request.
"""
from __future__ import annotations

import ast
import contextlib
import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'ci'))

import mutants_python as mp  # noqa: E402

CONFIG = {'testFiles': ['scripts/test/**'], 'notTestFiles': []}
LIB = '''def ok(n):
    return n > 3
'''
LIB_TEST = '''import sys
import unittest
sys.path.insert(0, 'scripts/ci')
import lib


class T(unittest.TestCase):
    def test_four(self):
        self.assertTrue(lib.ok(4))

    def test_two(self):
        self.assertFalse(lib.ok(2))
'''


def diff_for(path: str, first: int, count: int = 1) -> str:
    return f'diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -{first},0 +{first},{count} @@\n' + ''.join('+x\n' for _ in range(count))


class Repository:
    """A temporary repository the mutator is pointed at."""

    def __init__(self, files: dict[str, str]) -> None:
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        for name, text in {'.github/test-files.json': json.dumps(CONFIG), **files}.items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text, encoding='utf-8')

    def __enter__(self) -> 'Repository':
        self.patch = mock.patch.object(mp, 'ROOT', self.root)
        self.patch.start()
        return self

    def __exit__(self, *error: object) -> None:
        self.patch.stop()
        self.folder.cleanup()


def whats(source: str, lines: set[int]) -> list[str]:
    with Repository({'scripts/ci/m.py': source}):
        return [mutant.what for mutant in mp.sites(ast.parse(source), 'scripts/ci/m.py', lines)]


class TheAddedLines(unittest.TestCase):
    def test_the_lines_of_each_python_file_by_their_numbers_in_the_new_file(self) -> None:
        diff = diff_for('scripts/ci/a.py', 10, 3) + diff_for('scripts/ci/b.py', 4)
        self.assertEqual(mp.added_lines(diff), {'scripts/ci/a.py': {10, 11, 12}, 'scripts/ci/b.py': {4}})

    def test_a_pure_deletion_a_file_that_is_not_python_and_a_deleted_file_add_none(self) -> None:
        deletion = 'diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -5,2 +4,0 @@\n-x\n-y\n'
        gone = 'diff --git a/c.py b/c.py\n--- a/c.py\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-x\n-y\n'
        self.assertEqual(mp.added_lines(deletion + diff_for('docs/a.md', 1) + diff_for('scripts/ci/x.sh', 1) + gone), {})

    def test_a_hunk_with_no_count_is_one_line(self) -> None:
        self.assertEqual(mp.added_lines('+++ b/a.py\n@@ -3 +7 @@\n+x\n'), {'a.py': {7}})

    def test_a_file_name_that_git_ends_with_a_tab_is_read_without_it(self) -> None:
        self.assertEqual(mp.added_lines('+++ b/a b.py\t\n@@ -3 +7 @@\n+x\n'), {'a b.py': {7}})


class TheMutantsOfALine(unittest.TestCase):
    def test_a_comparison_is_turned_over_and_each_operator_of_a_chain_in_its_turn(self) -> None:
        self.assertEqual(whats('x = a < b <= c\n', {1}), ['`Lt` for `LtE`', '`LtE` for `Lt`'])
        for operator, other in (('==', 'NotEq'), ('!=', 'Eq'), ('>', 'GtE'), ('>=', 'Gt'), ('in', 'NotIn'), ('not in', 'In'), ('is', 'IsNot'), ('is not', 'Is')):
            with self.subTest(operator):
                self.assertEqual(whats(f'x = a {operator} b\n', {1})[0].split('for ')[1], f'`{other}`')

    def test_and_for_or_or_for_and_and_arithmetic(self) -> None:
        self.assertEqual(whats('x = a and b\n', {1}), ['`And` for `Or`'])
        self.assertEqual(whats('x = a or b\n', {1}), ['`Or` for `And`'])
        self.assertEqual(whats('x = a + b\n', {1}), ['`Add` for `Sub`'])
        self.assertEqual(whats('x = a - b\n', {1}), ['`Sub` for `Add`'])
        self.assertEqual(whats('x = a * b\n', {1}), [])

    def test_a_bool_is_flipped_and_a_number_is_one_more_and_a_string_or_none_is_left(self) -> None:
        self.assertEqual(whats('x = True\n', {1}), ['`True` for `False`'])
        self.assertEqual(whats('x = False\n', {1}), ['`False` for `True`'])
        self.assertEqual(whats('x = 5\n', {1}), ['`5` for `6`'])
        self.assertEqual(whats('x = "text"\ny = None\nz = 1.5\n', {1, 2, 3}), [])

    def test_a_not_is_taken_out_and_a_condition_is_negated(self) -> None:
        self.assertIn('`not` taken out', whats('x = not a\n', {1}))
        self.assertEqual(whats('if a:\n    pass\n', {1}), ['condition negated'])

    def test_a_returned_value_is_put_to_none_unless_it_is_a_constant_or_nothing(self) -> None:
        self.assertEqual(whats('def f(a):\n    return a\n', {2}), ['returned value put to `None`'])
        self.assertEqual(whats('def f():\n    return True\n', {2}), ['`True` for `False`'])
        self.assertEqual(whats('def f():\n    return\n', {2}), [])
        self.assertEqual(whats('def f():\n    return None\n', {2}), [])

    def test_a_call_that_is_a_statement_is_taken_out_and_one_that_is_used_is_not(self) -> None:
        self.assertEqual(whats('print(1)\n', {1}), ['call taken out', '`1` for `2`'])
        self.assertEqual(whats('x = f()\n', {1}), [])
        self.assertEqual(whats('"""a text"""\nname\n', {1, 2}), [])

    def test_only_the_nodes_on_added_lines_are_mutated(self) -> None:
        self.assertEqual(whats('a = 1\nb = 2\nc = 3\n', {2}), ['`2` for `3`'])
        self.assertEqual(whats('a = 1\n', {5}), [])


class TheLinesLeftOut(unittest.TestCase):
    SOURCE = 'def f(log):\n    # mutants: skip next line: only a log line\n    log(1)\n    log(2)\n'

    def whats_of_diff(self, source: str, first: int, count: int) -> list[str]:
        with Repository({'scripts/ci/m.py': source}):
            return sorted(f'{mutant.line}: {mutant.what}' for mutant in mp.mutants_of_diff(diff_for('scripts/ci/m.py', first, count), CONFIG))

    def test_the_line_right_below_a_skip_comment_with_a_reason_has_no_mutant_and_the_next_one_has(self) -> None:
        self.assertEqual(self.whats_of_diff(self.SOURCE, 1, 4), ['4: `2` for `3`', '4: call taken out'])

    def test_a_skip_comment_with_no_reason_leaves_nothing_out(self) -> None:
        source = self.SOURCE.replace('skip next line: only a log line', 'skip next line:')
        self.assertEqual(self.whats_of_diff(source, 1, 4), ['3: `1` for `2`', '3: call taken out', '4: `2` for `3`', '4: call taken out'])

    def test_a_skip_comment_after_code_on_its_line_leaves_nothing_out(self) -> None:
        source = 'def f(log):\n    log(0)  # mutants: skip next line: no\n    log(1)\n'
        self.assertEqual(self.whats_of_diff(source, 1, 3), ['2: `0` for `1`', '2: call taken out', '3: `1` for `2`', '3: call taken out'])

    def test_the_numbers_are_those_of_the_line_below_each_comment(self) -> None:
        self.assertEqual(mp.skipped_lines('a\n# mutants: skip next line: x\nb\n  #mutants:skip next line:y\nc\n'), {3, 5})


class TheLinesOfASourceThatHoldsOtherLineBreaks(unittest.TestCase):
    """A script may hold U+2028 or a form feed in a string or a regular expression (scripts/ci/pr_result.py does); Python's parser does not end a line at them."""

    BREAKS = ('\u2028', '\u2029', '\x0c', '\x0b', '\x1c', '\x85')

    def test_the_number_of_a_skipped_line_is_the_one_the_parser_gives_it_after_any_of_them(self) -> None:
        for character in self.BREAKS:
            with self.subTest(character=repr(character)):
                source = f"PATTERN = '[{character}{character}]'\n# mutants: skip next line: a reason\nvalue = 1\n"
                self.assertEqual(mp.skipped_lines(source), {3})
                self.assertEqual(ast.parse(source).body[-1].lineno, 3)

    def test_the_line_ends_are_those_of_python_a_newline_a_carriage_return_and_both(self) -> None:
        self.assertEqual(mp.skipped_lines('a\r\n# mutants: skip next line: x\r\nb\r# mutants: skip next line: y\rc\n'), {3, 5})

    def test_a_skip_comment_below_such_a_character_leaves_out_the_line_it_names_and_not_a_line_two_below(self) -> None:
        source = f"PATTERN = '[\u2028\u2029]'\n\ndef f(log):\n    # mutants: skip next line: only a log line\n    log(1)\n    log(2)\n"
        with Repository({'scripts/ci/m.py': source}):
            found = sorted(f'{mutant.line}: {mutant.what}' for mutant in mp.mutants_of_diff(diff_for('scripts/ci/m.py', 1, 6), CONFIG))
        self.assertEqual(found, ['6: `2` for `3`', '6: call taken out'])


class TheEdits(unittest.TestCase):
    def mutated(self, source: str, what: str) -> str:
        with Repository({}):
            mutant = next(m for m in mp.sites(ast.parse(source), 'scripts/ci/m.py', {1, 2, 3}) if m.what == what)
            tree = ast.parse(source)
            mutant.apply(tree)
            ast.fix_missing_locations(tree)
            return ast.unparse(tree)

    def test_the_edit_changes_the_node_it_was_found_at_and_no_other(self) -> None:
        self.assertEqual(self.mutated('a = x > 1\nb = y > 2\n', '`Gt` for `GtE`'), 'a = x >= 1\nb = y > 2')

    def test_not_taken_out_leaves_the_operand_where_it_was(self) -> None:
        self.assertEqual(self.mutated('x = not a\n', '`not` taken out'), 'x = a')
        self.assertEqual(self.mutated('f(not a, 1)\n', '`not` taken out'), 'f(a, 1)')
        self.assertEqual(self.mutated('x = [not a, b]\n', '`not` taken out'), 'x = [a, b]')

    def test_a_number_is_one_more_and_a_bool_is_the_other(self) -> None:
        self.assertEqual(self.mutated('x = 5\n', '`5` for `6`'), 'x = 6')
        self.assertEqual(self.mutated('x = True\n', '`True` for `False`'), 'x = False')
        self.assertEqual(self.mutated('x = False\n', '`False` for `True`'), 'x = True')

    def test_a_call_taken_out_leaves_a_statement_that_does_nothing(self) -> None:
        self.assertEqual(self.mutated('f(a)\n', 'call taken out'), 'None')


class TheTestsOfAFile(unittest.TestCase):
    def test_a_test_names_a_file_by_its_module_name_as_a_word(self) -> None:
        files = {'scripts/test/test_a.py': 'import lib\n', 'scripts/test/test_b.py': 'import library\n', 'scripts/test/test_c.py': '# mylib\n', 'scripts/test/other.py': 'lib\n'}
        with Repository(files):
            self.assertEqual(mp.tests_naming('scripts/ci/lib.py'), ['test_a.py'])

    def test_a_name_that_only_starts_or_ends_like_the_module_is_another_module(self) -> None:
        files = {'scripts/test/test_x.py': 'import xlib\n', 'scripts/test/test_y.py': 'import lib2\n', 'scripts/test/test_z.py': 'from lib import f\n', 'scripts/test/test_w.py': 'import _lib\n', 'scripts/test/test_v.py': 'import 2lib\n'}
        with Repository(files):
            self.assertEqual(mp.tests_naming('scripts/ci/lib.py'), ['test_z.py'])

    def test_they_come_in_the_order_of_their_names(self) -> None:
        with Repository({'scripts/test/test_b.py': 'lib\n', 'scripts/test/test_a.py': 'lib\n', 'scripts/test/test_c.py': 'lib\n'}) as repository:
            folder = repository.root / 'scripts' / 'test'
            backwards = [folder / 'test_c.py', folder / 'test_a.py', folder / 'test_b.py']
            with mock.patch.object(Path, 'glob', lambda self, pattern: iter(backwards)):
                self.assertEqual(mp.tests_naming('scripts/ci/lib.py'), ['test_a.py', 'test_b.py', 'test_c.py'])

    def test_a_test_that_does_not_end_in_time_counts_as_failed(self) -> None:
        sleeper = 'import time\nimport unittest\n\n\nclass T(unittest.TestCase):\n    def test_it(self):\n        time.sleep(30)\n'
        with Repository({'scripts/test/test_s.py': sleeper}), mock.patch.object(mp, 'TEST_SECONDS', 1):
            self.assertFalse(mp.run_tests(['test_s.py']))


def run_over(files: dict[str, str], diff: str, **limits: float) -> tuple[str, bool]:
    with Repository(files), mock.patch.object(mp, 'TEST_SECONDS', limits.get('test', 30)), mock.patch.object(mp, 'SLOW_SECONDS', limits.get('slow', 20)):
        return mp.run(diff, limits.get('limit', 600))


class TheRun(unittest.TestCase):
    FILES = {'scripts/ci/lib.py': LIB, 'scripts/test/test_lib.py': LIB_TEST}

    def test_a_mutant_a_test_catches_is_caught_and_one_no_test_catches_survives_and_is_named(self) -> None:
        text, survived = run_over(self.FILES, diff_for('scripts/ci/lib.py', 2))
        self.assertTrue(survived)
        self.assertIn('3 mutants (2 caught, 1 survived, 0 not judged', text)
        self.assertIn('- `scripts/ci/lib.py:2`: `Gt` for `GtE`', text)

    def test_the_file_is_put_back_after_a_run(self) -> None:
        with Repository(self.FILES) as repository:
            mp.run(diff_for('scripts/ci/lib.py', 2), 600)
            self.assertEqual((repository.root / 'scripts/ci/lib.py').read_text(), LIB)

    def test_the_file_is_put_back_when_the_run_of_the_tests_raises(self) -> None:
        with Repository(self.FILES) as repository, mock.patch.object(mp, 'run_tests', side_effect=[True, RuntimeError('boom')]):
            with self.assertRaises(RuntimeError):
                mp.run(diff_for('scripts/ci/lib.py', 2), 600)
            self.assertEqual((repository.root / 'scripts/ci/lib.py').read_text(), LIB)

    def test_a_file_no_test_names_has_its_mutants_not_judged_and_never_a_survivor(self) -> None:
        text, survived = run_over({'scripts/ci/lib.py': LIB}, diff_for('scripts/ci/lib.py', 2))
        self.assertFalse(survived)
        self.assertIn('3 mutants (0 caught, 0 survived, 3 not judged', text)
        self.assertIn('No kept test names these files: `scripts/ci/lib.py`', text)

    def test_a_test_that_fails_before_any_mutant_is_not_used_and_is_named(self) -> None:
        files = {**self.FILES, 'scripts/test/test_lib.py': LIB_TEST.replace('lib.ok(4)', 'lib.ok(1)')}
        text, survived = run_over(files, diff_for('scripts/ci/lib.py', 2))
        self.assertFalse(survived)
        self.assertIn('**Fail before any mutant, so not used for `scripts/ci/lib.py`:** `test_lib.py`', text)

    def test_a_test_that_takes_longer_than_the_slow_limit_is_left_out_and_named(self) -> None:
        text, survived = run_over(self.FILES, diff_for('scripts/ci/lib.py', 2), slow=0)
        self.assertFalse(survived)
        self.assertIn('**Left out as too slow (over 0 s) for `scripts/ci/lib.py`:** `test_lib.py`', text)

    def test_a_mutant_that_hangs_a_test_is_caught_at_the_time_limit(self) -> None:
        hang = LIB.replace('return n > 3', 'while n > 3:\n        pass\n    return False')
        files = {'scripts/ci/lib.py': hang, 'scripts/test/test_lib.py': LIB_TEST.replace('assertTrue(lib.ok(4))', 'assertFalse(lib.ok(2))')}
        text, _ = run_over(files, diff_for('scripts/ci/lib.py', 2, 3), test=3)
        self.assertNotIn('0 caught', text)

    def test_a_run_out_of_time_says_how_many_mutants_it_did_not_judge(self) -> None:
        text, _ = run_over(self.FILES, diff_for('scripts/ci/lib.py', 2), limit=-1)
        self.assertIn('**Not judged in time:** 3 mutants.', text)

    def test_the_number_left_is_the_mutants_after_the_ones_judged(self) -> None:
        clock = iter([0.0, 0.0, 0.0, 99.0, 99.0, 99.0])
        with Repository(self.FILES), mock.patch.object(mp.time, 'monotonic', lambda: next(clock, 99.0)):
            text, _ = mp.run(diff_for('scripts/ci/lib.py', 2), 10)
        self.assertIn('**Not judged in time:** 2 mutants.', text)

    def test_a_test_file_is_not_mutated(self) -> None:
        text, _ = run_over(self.FILES, diff_for('scripts/test/test_lib.py', 9))
        self.assertIn('0 mutants (0 caught, 0 survived, 0 not judged', text)

    def test_a_file_the_change_deleted_or_that_is_not_there_has_no_mutant(self) -> None:
        text, _ = run_over(self.FILES, diff_for('scripts/ci/gone.py', 2))
        self.assertIn('0 mutants', text)


class TheCommand(unittest.TestCase):
    def run_main(self, diff: str, **env: str) -> tuple[int, str]:
        with Repository({'scripts/ci/lib.py': LIB, 'scripts/test/test_lib.py': LIB_TEST}) as repository:
            (repository.root / 'change.diff').write_text(diff)
            out = io.StringIO()
            with mock.patch.dict(os.environ, env), contextlib.redirect_stdout(out):
                return mp.main(['mutants_python.py', 'run', str(repository.root / 'change.diff')]), out.getvalue()

    def test_it_reports_only_and_exits_0_with_a_survivor(self) -> None:
        code, said = self.run_main(diff_for('scripts/ci/lib.py', 2), MUTANTS_BLOCKING='0')
        self.assertEqual(code, 0)
        self.assertIn('1 survived', said)

    def test_blocking_it_exits_1_with_a_survivor_and_0_without(self) -> None:
        self.assertEqual(self.run_main(diff_for('scripts/ci/lib.py', 2), MUTANTS_BLOCKING='1')[0], 1)
        self.assertEqual(self.run_main(diff_for('docs/a.md', 2), MUTANTS_BLOCKING='1')[0], 0)

    def test_the_limit_is_read_from_the_command_line(self) -> None:
        with Repository({'scripts/ci/lib.py': LIB, 'scripts/test/test_lib.py': LIB_TEST}) as repository:
            (repository.root / 'change.diff').write_text(diff_for('scripts/ci/lib.py', 2))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                mp.main(['mutants_python.py', 'run', str(repository.root / 'change.diff'), '--limit', '-1'])
        self.assertIn('**Not judged in time:** 3 mutants.', out.getvalue())

    def test_list_prints_the_mutants_one_to_a_line_and_runs_nothing(self) -> None:
        with Repository({'scripts/ci/lib.py': LIB}) as repository:
            (repository.root / 'change.diff').write_text(diff_for('scripts/ci/lib.py', 2))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(mp.main(['mutants_python.py', 'list', str(repository.root / 'change.diff')]), 0)
        self.assertEqual(out.getvalue().splitlines(), ['scripts/ci/lib.py:2: returned value put to `None`', 'scripts/ci/lib.py:2: `Gt` for `GtE`', 'scripts/ci/lib.py:2: `3` for `4`'])

    def test_a_wrong_command_line_prints_the_usage_and_exits_2(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mp.main(['mutants_python.py']), 2)
            self.assertEqual(mp.main(['mutants_python.py', 'other', 'x']), 2)


if __name__ == '__main__':
    unittest.main()
