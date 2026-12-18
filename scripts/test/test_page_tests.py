"""The check that the Mac run of the page folder's tests ran each suite it must (scripts/ci/page_tests.py, apple-page-tests.yml), and that its list of suites is the sources' suites."""

from __future__ import annotations

import importlib.util
import io
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUITES = ROOT / 'scripts' / 'ci' / 'page-test-suites.txt'
SIMULATOR_SUITES = ROOT / 'scripts' / 'ci' / 'page-test-suites-ios.txt'
TESTS = ROOT / 'apple' / 'AgencyKit' / 'Tests'


def load():
    spec = importlib.util.spec_from_file_location('page_tests', ROOT / 'scripts' / 'ci' / 'page_tests.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CHECK = load()
LOG = '''Test run started.
􁁛  Suite "The page relay's scheme answers two files and nothing else" started.
􁁛  Suite "The page relay is the web's, byte for byte" passed after 0.004 seconds.
􁁛  Suite "The page relay's scheme answers two files and nothing else" passed after 0.011 seconds.
Test run with 31 tests in 2 suites passed after 0.02 seconds.
'''
LISTING = '''# a comment
The page relay is the web's, byte for byte

   The page relay's scheme answers two files and nothing else
'''


class ReadsTheLog(unittest.TestCase):
    def test_the_suites_that_passed_are_the_ones_the_log_says_passed(self) -> None:
        self.assertEqual(CHECK.passed_suites(LOG), {"The page relay is the web's, byte for byte", "The page relay's scheme answers two files and nothing else"})

    def test_a_suite_that_only_started_or_failed_did_not_pass(self) -> None:
        log = 'Suite "A" started.\nSuite "B" failed after 0.1 seconds.\nSuite "C" passed after 0.1 seconds.\n'
        self.assertEqual(CHECK.passed_suites(log), {'C'})

    def test_a_name_that_holds_a_quote_mark_is_read_to_the_mark_before_passed(self) -> None:
        self.assertEqual(CHECK.passed_suites('Suite "a "quoted" word" passed after 1 s\n'), {'a "quoted" word'})

    def test_a_log_with_no_suite_has_none(self) -> None:
        self.assertEqual(CHECK.passed_suites('Test run with 0 tests passed\n'), frozenset())


class ReadsTheList(unittest.TestCase):
    def test_a_name_a_line_with_the_comments_and_blank_lines_left_out_and_the_spaces_trimmed(self) -> None:
        self.assertEqual(CHECK.suites_of(LISTING), ["The page relay is the web's, byte for byte", "The page relay's scheme answers two files and nothing else"])

    def test_an_indented_comment_is_a_comment(self) -> None:
        self.assertEqual(CHECK.suites_of('  # note\nA\n'), ['A'])


class Missing(unittest.TestCase):
    def test_every_suite_of_the_list_passed(self) -> None:
        self.assertEqual(CHECK.missing(LOG, LISTING), [])

    def test_a_renamed_suite_is_missing(self) -> None:
        self.assertEqual(CHECK.missing(LOG.replace('byte for byte', 'byte by byte'), LISTING), ["The page relay is the web's, byte for byte"])

    def test_a_suite_that_did_not_run_is_missing_and_the_order_is_the_lists(self) -> None:
        self.assertEqual(CHECK.missing('', LISTING), ["The page relay is the web's, byte for byte", "The page relay's scheme answers two files and nothing else"])

    def test_a_suite_that_started_and_failed_is_missing(self) -> None:
        self.assertEqual(CHECK.missing('Suite "A" started.\nSuite "A" failed after 1 s\n', 'A\n'), ['A'])

    def test_a_suite_the_list_does_not_name_is_not_asked_for(self) -> None:
        self.assertEqual(CHECK.missing(LOG + 'Suite "Other" passed after 1 s\n', LISTING), [])


class Main(unittest.TestCase):
    def run_main(self, log: str, listing: str, argv_extra: list[str] | None = None) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as directory:
            log_path, list_path = Path(directory) / 'log', Path(directory) / 'list'
            log_path.write_text(log)
            list_path.write_text(listing)
            argv = ['page_tests.py', str(log_path), str(list_path), *(argv_extra or [])]
            with unittest.mock.patch('sys.stderr', new_callable=io.StringIO) as stderr:
                return CHECK.main(argv), stderr.getvalue()

    def test_it_passes_when_every_suite_passed_and_says_nothing(self) -> None:
        self.assertEqual(self.run_main(LOG, LISTING), (0, ''))

    def test_it_fails_naming_each_suite_that_did_not_pass(self) -> None:
        status, said = self.run_main(LOG.replace('byte for byte', 'x').replace('two files', 'y'), LISTING)
        self.assertEqual(status, 1)
        self.assertEqual(said.splitlines(), ["not run, or not passed: The page relay is the web's, byte for byte", "not run, or not passed: The page relay's scheme answers two files and nothing else"])

    def test_a_filter_that_matched_nothing_fails(self) -> None:
        self.assertEqual(self.run_main('Test run with 0 tests in 0 suites passed after 0.001 seconds.\n', LISTING)[0], 1)

    def test_an_empty_list_fails_because_it_asks_for_nothing(self) -> None:
        status, said = self.run_main(LOG, '# nothing\n\n')
        self.assertEqual(status, 1)
        self.assertIn('the list of suites is empty', said)

    def test_the_wrong_number_of_arguments_is_a_usage_error(self) -> None:
        with unittest.mock.patch('sys.stderr', new_callable=io.StringIO) as stderr:
            self.assertEqual(CHECK.main(['page_tests.py', 'only-one']), 2)
            self.assertEqual(CHECK.main(['page_tests.py', 'a', 'b', 'c']), 2)
        self.assertIn('page_tests.py <log of swift test> <list of suites>', stderr.getvalue())


class RunAsAProgram(unittest.TestCase):
    """The job runs the file as a program: its exit status is the check's."""

    def run_script(self, log: str, listing: str) -> subprocess.CompletedProcess:
        with tempfile.TemporaryDirectory() as directory:
            log_path, list_path = Path(directory) / 'log', Path(directory) / 'list'
            log_path.write_text(log)
            list_path.write_text(listing)
            return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'page_tests.py'), str(log_path), str(list_path)], capture_output=True, text=True, check=False)

    def test_it_exits_0_when_every_suite_passed(self) -> None:
        self.assertEqual(self.run_script(LOG, LISTING).returncode, 0)

    def test_it_exits_1_and_names_the_suite_that_did_not_pass(self) -> None:
        done = self.run_script('', LISTING)
        self.assertEqual(done.returncode, 1)
        self.assertIn("The page relay is the web's, byte for byte", done.stderr)


class TheListIsTheSourcesSuites(unittest.TestCase):
    """The list and the suites of the sources are the same set: a suite renamed, added or removed is changed in the list in the same pull request."""

    SUITE = re.compile(r'@Suite\("((?:[^"\\]|\\.)*)"')

    def source_suites(self) -> set[str]:
        names: set[str] = set()
        for path in TESTS.glob('*/Page*Tests.swift'):
            names.update(name.replace('\\"', '"') for name in self.SUITE.findall(path.read_text()))
        return names

    def test_the_list_names_the_suites_of_the_page_tests_and_no_others(self) -> None:
        listed = set(CHECK.suites_of(SUITES.read_text()))
        sources = self.source_suites()
        self.assertTrue(sources, 'the scan sees the sources')
        self.assertEqual((sorted(sources - listed), sorted(listed - sources)), ([], []), '(in the sources, not in the list), (in the list, not in the sources)')

    def test_the_list_has_each_suite_once(self) -> None:
        listed = CHECK.suites_of(SUITES.read_text())
        self.assertEqual(len(listed), len(set(listed)))

    def test_the_spikes_suite_is_not_in_the_list(self) -> None:
        self.assertNotIn('The page spike', ' '.join(CHECK.suites_of(SUITES.read_text())))


class TheSimulatorListIsTheUITestsSuites(unittest.TestCase):
    """The suites that run in an iOS simulator are those of the AgencyUITests target (the other target reads the sources and runs on Linux), and the job names each of their types."""

    SUITE = re.compile(r'@Suite\("((?:[^"\\]|\\.)*)"')
    UI_TESTS = TESTS / 'AgencyUITests'
    WORKFLOW = ROOT / '.github' / 'workflows' / 'apple-page-tests.yml'

    def ui_suites(self) -> set[str]:
        names: set[str] = set()
        for path in self.UI_TESTS.glob('Page*Tests.swift'):
            names.update(name.replace('\\"', '"') for name in self.SUITE.findall(path.read_text()))
        return names

    def test_the_simulator_list_names_the_suites_of_the_ui_tests_and_no_others(self) -> None:
        listed = set(CHECK.suites_of(SIMULATOR_SUITES.read_text()))
        sources = self.ui_suites()
        self.assertTrue(sources, 'the scan sees the sources')
        self.assertEqual((sorted(sources - listed), sorted(listed - sources)), ([], []), '(in the sources, not in the list), (in the list, not in the sources)')

    def test_every_suite_of_the_simulator_list_is_in_the_list_of_the_mac_run_too(self) -> None:
        self.assertLessEqual(set(CHECK.suites_of(SIMULATOR_SUITES.read_text())), set(CHECK.suites_of(SUITES.read_text())))

    def test_the_job_runs_the_type_of_each_file_and_no_others(self) -> None:
        loop = re.search(r'for suite in ([\w ]+); do', self.WORKFLOW.read_text())
        self.assertIsNotNone(loop, 'the job loops over the test types')
        asked = set(loop.group(1).split())
        types = {path.stem for path in self.UI_TESTS.glob('Page*Tests.swift')}
        self.assertTrue(types, 'the scan sees the sources')
        self.assertEqual((sorted(types - asked), sorted(asked - types)), ([], []), '(in the sources, not asked for), (asked for, not in the sources)')

    def test_each_file_declares_the_type_its_name_says(self) -> None:
        for path in self.UI_TESTS.glob('Page*Tests.swift'):
            self.assertRegex(path.read_text(), rf'(?m)^struct {path.stem} ', path.name)


if __name__ == '__main__':
    unittest.main()
