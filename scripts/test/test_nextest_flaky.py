"""scripts/ci/nextest_flaky.py names the tests that passed only on a retry, from the JUnit file cargo-nextest writes (agency#2400)."""

from __future__ import annotations

import io
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import nextest_flaky as nf  # noqa: E402

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'nextest_flaky.py'
JUNIT = """<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="4" failures="1">
  <testsuite name="demo" tests="4">
    <testcase name="tests::passes" classname="demo"/>
    <testcase name="tests::broken" classname="demo">
      <failure message="panicked">always</failure>
      <rerunFailure message="panicked">always</rerunFailure>
    </testcase>
    <testcase name="tests::flaky_once" classname="demo">
      <flakyFailure message="panicked">first try</flakyFailure>
    </testcase>
    <testcase name="tests::flaky_error" classname="demo">
      <flakyError message="timed out">first try</flakyError>
      <flakyFailure message="panicked">second try</flakyFailure>
    </testcase>
  </testsuite>
</testsuites>
"""


class TheFlakyTests(unittest.TestCase):
    def test_a_test_that_failed_and_then_passed_is_flaky(self) -> None:
        self.assertEqual(nf.flaky_tests(JUNIT), ['tests::flaky_once', 'tests::flaky_error'])

    def test_a_test_that_failed_every_time_is_not_flaky_and_one_that_passed_is_not(self) -> None:
        names = nf.flaky_tests(JUNIT)
        self.assertNotIn('tests::broken', names)
        self.assertNotIn('tests::passes', names)

    def test_a_test_in_two_binaries_with_the_same_name_is_named_once(self) -> None:
        twice = JUNIT.replace('</testsuite>', '<testcase name="tests::flaky_once" classname="other"><flakyFailure message="x">y</flakyFailure></testcase></testsuite>')
        self.assertEqual(nf.flaky_tests(twice).count('tests::flaky_once'), 1)

    def test_a_run_without_a_retry_names_nothing(self) -> None:
        self.assertEqual(nf.flaky_tests('<testsuites><testsuite><testcase name="a" classname="b"/></testsuite></testsuites>'), [])


class TheCommand(unittest.TestCase):
    def run_main(self, argv: list[str]) -> tuple[int, str]:
        out = io.StringIO()
        with redirect_stdout(out):
            status = nf.main(argv)
        return status, out.getvalue()

    def test_it_prints_each_name_as_the_flaky_report_holds_it(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'junit.xml'
            path.write_text(JUNIT)
            self.assertEqual(self.run_main([str(path)]), (0, 'rust: tests::flaky_once\nrust: tests::flaky_error\n'))

    def test_a_file_that_is_not_there_prints_nothing_and_is_no_failure(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(self.run_main([str(Path(folder) / 'none.xml')]), (0, ''))

    def test_it_takes_exactly_one_file(self) -> None:
        result = subprocess.run([sys.executable, '-I', '-B', str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual((result.returncode, result.stdout), (2, ''))
        self.assertIn('usage', result.stderr)


if __name__ == '__main__':
    unittest.main()
