"""scripts/ci/nextest-retry.sh runs the tests with cargo-nextest, records the flaky ones and then runs the doc tests (agency#2400), against a stand-in for cargo."""

from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

CI = Path(__file__).resolve().parents[1] / 'ci'
FLAKY_JUNIT = '<testsuites><testsuite><testcase name="a::flaky" classname="x"><flakyFailure message="m">t</flakyFailure></testcase></testsuite></testsuites>'
OK_JUNIT = '<testsuites><testsuite><testcase name="a::fine" classname="x"/></testsuite></testsuites>'
FAKE_CARGO = """#!/bin/bash
echo "$*" >> "$FAKE_STATE/calls"
case "$1 $2" in
  "nextest run")
    mkdir -p "$FAKE_STATE/work/target/nextest/ci"
    case "$FAKE_MODE" in
      flaky) printf '%s' "$FLAKY_JUNIT" > "$FAKE_STATE/work/target/nextest/ci/junit.xml"; exit 0;;
      ok) printf '%s' "$OK_JUNIT" > "$FAKE_STATE/work/target/nextest/ci/junit.xml"; exit 0;;
      fail) printf '%s' "$FLAKY_JUNIT" > "$FAKE_STATE/work/target/nextest/ci/junit.xml"; exit 100;;
      build) exit 101;;
    esac;;
  "test --doc") [ "$FAKE_MODE" != doctest-fails ] || exit 101; exit 0;;
esac
"""


class TheRun(unittest.TestCase):
    def setUp(self) -> None:
        self.folder = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.folder)
        work = self.folder / 'work'
        (work / 'scripts' / 'ci').mkdir(parents=True)
        for name in ('nextest-retry.sh', 'nextest_flaky.py'):
            shutil.copy(CI / name, work / 'scripts' / 'ci' / name)
        (self.folder / 'bin').mkdir()
        fake = self.folder / 'bin' / 'cargo'
        fake.write_text(FAKE_CARGO)
        fake.chmod(0o755)
        # A stale file of an earlier run is not read for this one.
        stale = work / 'target' / 'nextest' / 'ci'
        stale.mkdir(parents=True)
        (stale / 'junit.xml').write_text(FLAKY_JUNIT)

    def run_script(self, mode: str, *args: str) -> tuple[int, str, list[str]]:
        report = self.folder / 'flaky.txt'
        env = {**os.environ, 'PATH': f'{self.folder / "bin"}:{os.environ["PATH"]}', 'FAKE_STATE': str(self.folder), 'FAKE_MODE': mode,
               'FLAKY_REPORT': str(report), 'FLAKY_JUNIT': FLAKY_JUNIT, 'OK_JUNIT': OK_JUNIT}
        result = subprocess.run(['bash', str(self.folder / 'work' / 'scripts' / 'ci' / 'nextest-retry.sh'), *args], env=env, capture_output=True, text=True)
        calls = (self.folder / 'calls').read_text().splitlines() if (self.folder / 'calls').exists() else []
        return result.returncode, report.read_text() if report.exists() else '', calls

    def test_a_run_with_no_retry_is_green_and_records_nothing(self) -> None:
        status, report, _ = self.run_script('ok')
        self.assertEqual((status, report), (0, ''))

    def test_a_test_that_passed_on_a_retry_is_recorded_and_the_run_is_green(self) -> None:
        status, report, _ = self.run_script('flaky')
        self.assertEqual((status, report), (0, 'rust: a::flaky\n'))

    def test_what_the_report_already_holds_is_kept(self) -> None:
        (self.folder / 'flaky.txt').write_text('web: earlier\n')
        self.assertEqual(self.run_script('flaky')[1], 'web: earlier\nrust: a::flaky\n')

    def test_a_test_that_failed_twice_fails_the_run_without_the_doc_tests(self) -> None:
        status, _, calls = self.run_script('fail')
        self.assertEqual(status, 100)
        self.assertFalse(any(call.startswith('test --doc') for call in calls))

    def test_a_build_that_fails_fails_the_run_and_leaves_the_stale_report_unread(self) -> None:
        status, report, _ = self.run_script('build')
        self.assertEqual((status, report), (101, ''))

    def test_the_doc_tests_run_after_the_tests_with_the_same_arguments(self) -> None:
        _, _, calls = self.run_script('ok')
        self.assertEqual(calls, ['nextest run --profile ci --workspace --locked', 'test --doc --workspace --locked'])
        self.assertEqual(self.run_script('ok', '-p', 'agency-core')[2][-2:], ['nextest run --profile ci -p agency-core', 'test --doc -p agency-core'])

    def test_a_doc_test_that_fails_fails_the_run(self) -> None:
        self.assertEqual(self.run_script('doctest-fails')[0], 101)


if __name__ == '__main__':
    unittest.main()
