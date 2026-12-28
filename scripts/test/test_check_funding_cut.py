"""scripts/ci/check_funding_cut.py: a client that works the status of a usage window out from a cut of its own fails the check (agency#2194)."""

import contextlib
import datetime
import importlib.util
import io
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("check_funding_cut", ROOT / "scripts" / "ci" / "check_funding_cut.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

TODAY = datetime.date(2026, 12, 8)
WEB = "web/src/funding/projection.ts"
SWIFT = "apple/AgencyKit/Sources/AgencyModel/Funding/Verdict.swift"
KOTLIN = "android/inbox/src/main/kotlin/agency/android/organization/budget/FundingVerdict.kt"
DESKTOP = "desktop/crates/app/src/funding/forecast.rs"


def problems(texts, today=TODAY, exceptions=None):
    """What the check says of these files, with the exception list of the repository unless one is given."""
    original = check.EXCEPTIONS
    check.EXCEPTIONS = original if exceptions is None else exceptions
    try:
        return check.problems_of(check.findings_in(texts), today)
    finally:
        check.EXCEPTIONS = original


class TheCutHasOneHome(unittest.TestCase):
    def test_the_repository_holds_no_cut_outside_its_exceptions_today(self):
        self.assertEqual(problems(check.tracked_texts()), [])

    def test_a_cut_planted_in_each_client_fails(self):
        planted = {
            WEB: "export const status = (p: number) => (p < 85 ? 'low' : 'ok')\n",
            SWIFT: "let waste = projected < 85.0\n",
            KOTLIN: "val unused = projected < 0.85\n",
            DESKTOP: "let enough = elapsed >= length * 0.02;\n",
        }
        for path, text in planted.items():
            with self.subTest(path=path):
                self.assertEqual(len(problems({path: text}, exceptions={})), 1)

    def test_each_form_of_the_number_fails(self):
        for number in ("85", "85.0", "0.85", "0.02", ".02"):
            with self.subTest(number=number):
                self.assertEqual(len(problems({WEB: f"const below = {number}\n"}, exceptions={})), 1)

    def test_each_name_of_the_cut_fails_without_its_number(self):
        names = ("wasteBelowPercent", "minimumElapsedShare", "UNUSED_BELOW_PERCENT", "MIN_ELAPSED_SHARE", "unusedBelow", "minElapsed", "hasEnoughElapsed")
        for name in names:
            with self.subTest(name=name):
                self.assertEqual(len(problems({SWIFT: f"let {name} = limit\n"}, exceptions={})), 1)

    def test_each_status_of_the_node_named_in_a_file_that_does_not_read_the_node_fails(self):
        for status in ("onPace", "willRunOut", "'unused'", '"unused"', "ON_PACE", "WILL_RUN_OUT"):
            with self.subTest(status=status):
                found = problems({WEB: f"const status = full ? {status} : other\n"}, exceptions={})
                self.assertEqual(len(found), 1)
                self.assertIn("outside READERS", found[0])

    def test_the_word_unused_alone_is_not_a_status(self):
        self.assertEqual(problems({WEB: "const unusedImports = 0\n// unused\n"}, exceptions={}), [])

    def test_one_line_that_holds_the_cut_in_two_ways_is_one_finding(self):
        self.assertEqual(len(problems({WEB: "const wasteBelowPercent = 85\n"}, exceptions={})), 1)

    def test_a_file_that_reads_the_nodes_statuses_may_name_them(self):
        reader = check.READERS[0]
        self.assertEqual(problems({reader: "const STATUSES = ['unused', 'onPace', 'willRunOut'] as const\n"}, exceptions={}), [])

    def test_a_reader_may_not_hold_the_cut(self):
        reader = check.READERS[0]
        self.assertEqual(len(problems({reader: "const STATUSES = ['unused'] as const\nconst below = 85\n"}, exceptions={})), 1)


class WhatIsNotACut(unittest.TestCase):
    def test_a_comment_may_say_what_the_cut_was(self):
        text = "// below 85 percent the node says unused\n/// 0.02 of the window\n * a cut of 85\nlet shown = 1 // was 85\n"
        self.assertEqual(problems({SWIFT: text}, exceptions={}), [])

    def test_a_number_that_only_contains_the_digits_is_not_the_cut(self):
        text = "let a = 185\nlet b = 850\nlet c = 0.025\nlet d = 1.85\nlet e = v85\nlet f = 20.02\n"
        self.assertEqual(problems({SWIFT: text}, exceptions={}), [])

    def test_tests_mocks_words_and_files_that_name_no_funding_are_not_read(self):
        text = "let cut = 85\n"
        for path in (
            "web/src/funding/forecast.test.ts",
            "web/src/mock/funding.ts",
            "web/src/i18n/en/funding.ts",
            "apple/AgencyKit/Tests/AgencyModelTests/Funding/WindowForecastTests.swift",
            "android/client/src/test/kotlin/agency/android/client/organization/budget/FundingReaderTest.kt",
            "android/inbox/src/androidTest/kotlin/agency/android/FundingScreen.kt",
            "android/inbox/src/main/kotlin/agency/android/FundingCheckTest.kt",
            "web/src/metrics/BudgetCard.tsx",
            "web/src/funding/funding.css",
        ):
            with self.subTest(path=path):
                self.assertEqual(problems({path: text}, exceptions={}), [])

    def test_the_node_is_not_a_client(self):
        self.assertEqual(problems({"crates/agency-core/src/funding_window.rs": "pub const UNUSED_BELOW_PERCENT: f64 = 85.0;\n"}, exceptions={}), [])


class AnExceptionIsADebtWithAnEnd(unittest.TestCase):
    CUT = "static let wasteBelowPercent = 85.0\n"
    HELD = {SWIFT: ("#1", datetime.date(2026, 12, 22))}

    def test_a_file_in_the_list_may_hold_the_cut_until_its_last_day(self):
        self.assertEqual(problems({SWIFT: self.CUT}, today=datetime.date(2026, 12, 22), exceptions=self.HELD), [])

    def test_the_day_after_it_fails_and_names_the_issue(self):
        found = problems({SWIFT: self.CUT}, today=datetime.date(2026, 12, 23), exceptions=self.HELD)
        self.assertEqual(len(found), 1)
        self.assertIn("#1", found[0])

    def test_a_file_that_no_longer_holds_the_cut_leaves_the_list(self):
        found = problems({SWIFT: "let shown = node.status\n"}, exceptions=self.HELD)
        self.assertEqual(len(found), 1)
        self.assertIn("remove it from EXCEPTIONS", found[0])

    def test_a_status_named_in_a_file_of_the_list_is_not_a_cut_it_holds(self):
        found = problems({SWIFT: "case onPace\n"}, exceptions=self.HELD)
        self.assertEqual(len(found), 1)
        self.assertIn("remove it from EXCEPTIONS", found[0])

    def test_a_status_named_in_a_file_of_the_list_does_not_hide_a_cut_elsewhere(self):
        found = problems({SWIFT: self.CUT, WEB: "const below = 85\n"}, exceptions=self.HELD)
        self.assertEqual(len(found), 1)
        self.assertIn(WEB, found[0])

    def test_each_exception_of_the_repository_names_an_issue(self):
        for path, (issue, _last_day) in check.EXCEPTIONS.items():
            with self.subTest(path=path):
                self.assertRegex(issue, r"^#\d+$")


class WhatTheCheckSays(unittest.TestCase):
    def run_main(self, texts):
        printed = io.StringIO()
        with mock.patch.object(check, "tracked_texts", return_value=texts), mock.patch.object(check, "EXCEPTIONS", {}), \
                mock.patch.object(sys, "argv", ["check_funding_cut.py", "--today", "2026-12-08"]), contextlib.redirect_stdout(printed):
            code = check.main()
        return code, printed.getvalue()

    def test_a_clean_tree_passes_and_says_nothing(self):
        self.assertEqual(self.run_main({SWIFT: "let shown = node.status\n"}), (0, ""))

    def test_a_planted_cut_fails_and_names_the_file_and_line(self):
        code, printed = self.run_main({SWIFT: "let shown = node.status\nlet waste = projected < 85\n"})
        self.assertEqual(code, 1)
        self.assertIn(f"FAILED: {SWIFT}:2: holds the funding cut", printed)
        self.assertIn("agency#2194", printed)


    def test_a_tree_in_which_no_file_was_read_fails(self):
        code, printed = self.run_main({})
        self.assertEqual(code, 1)
        self.assertIn("no client file was read", printed)

    def test_the_script_run_on_its_own_passes_on_the_files_of_the_repository(self):
        run = subprocess.run([sys.executable, "-I", "-B", str(check.ROOT / "scripts/ci/check_funding_cut.py")], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout)

    def test_an_exception_that_has_ended_fails_the_script_run_on_its_own(self):
        """The failing path of an end date, run as the script is run: a throwaway tree holding one cut, listed with a last day that has passed."""
        with tempfile.TemporaryDirectory() as root:
            tree = pathlib.Path(root)
            held = tree / "apple/AgencyKit/Sources/AgencyModel/Funding/Cut.swift"
            held.parent.mkdir(parents=True)
            held.write_text("static let wasteBelowPercent = 85.0\n")
            script = tree / "scripts/ci/check_funding_cut.py"
            script.parent.mkdir(parents=True)
            script.write_text(pathlib.Path(check.__file__).read_text().replace("EXCEPTIONS: dict[str, tuple[str, datetime.date]] = {}", 'EXCEPTIONS = {"apple/AgencyKit/Sources/AgencyModel/Funding/Cut.swift": ("#1", datetime.date(2026, 12, 22))}'))
            for command in (["git", "init", "-q"], ["git", "add", "-A"]):
                subprocess.run(command, cwd=tree, check=True)
            after = subprocess.run([sys.executable, "-I", "-B", str(script), "--today", "2026-12-23"], capture_output=True, text=True, cwd=tree)
            self.assertEqual(after.returncode, 1)
            self.assertIn("FAILED:", after.stdout)
            until = subprocess.run([sys.executable, "-I", "-B", str(script), "--today", "2026-12-22"], capture_output=True, text=True, cwd=tree)
            self.assertEqual(until.returncode, 0, until.stdout)

    def test_the_tracked_files_are_those_of_git_and_a_failing_git_fails_the_check(self):
        with tempfile.TemporaryDirectory() as empty, mock.patch.object(check, "ROOT", pathlib.Path(empty)):
            with self.assertRaises(subprocess.CalledProcessError):
                check.tracked_texts()

    def test_a_long_line_is_cut_at_120_characters_in_what_is_printed(self):
        found = check.findings_in({WEB: "const below = 85; " + "const other = 1; " * 20 + "\n"})
        self.assertEqual([len(one.text) for one in found], [120])


class TheFilesItReads(unittest.TestCase):
    def test_a_path_that_names_only_a_forecast_is_read(self):
        self.assertEqual(len(problems({"web/src/pages/org-chart/ui/Forecast.tsx": "const below = 85\n"}, exceptions={})), 1)

    def test_a_path_that_names_a_usage_window_in_lower_case_is_read(self):
        self.assertEqual(len(problems({"desktop/crates/app/src/usagewindow.rs": "let below = 85;\n"}, exceptions={})), 1)


if __name__ == "__main__":
    unittest.main()
