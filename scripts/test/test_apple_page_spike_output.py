"""The page spike's suite (agency#4111) says nothing per attempt in its output: its table goes to a file, because it names every attempt that reaches a sink."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

SUITE = Path(__file__).resolve().parents[2] / 'apple' / 'AgencyKit' / 'Tests' / 'AgencyUITests' / 'PageSpike'
ALLOWED_PRINTS = {
    'print("page spike: table written, \\(lines.count) lines")',
    'print("page spike: table not written")',
}


def sources() -> dict[str, str]:
    return {path.name: path.read_text() for path in sorted(SUITE.glob('*.swift'))}


class ApplePageSpikeOutputTest(unittest.TestCase):
    def test_the_suite_prints_only_the_number_of_lines_it_wrote(self) -> None:
        found = [call.strip() for text in sources().values() for call in re.findall(r'^\s*print\(.*\)\s*$', text, re.MULTILINE)]
        self.assertTrue(found, 'the suite says that it wrote its table')
        self.assertEqual(set(found), ALLOWED_PRINTS)

    def test_nothing_else_writes_to_a_log(self) -> None:
        for name, text in sources().items():
            for call in ('NSLog(', 'debugPrint(', 'dump(', 'Logger(', 'os_log(', 'FileHandle.standardOutput', 'FileHandle.standardError'):
                self.assertNotIn(call, text, f'{name} writes to a log')

    def test_a_failed_check_names_no_attempt(self) -> None:
        for name, text in sources().items():
            for message in re.findall(r'#expect\([^\n]*', text):
                self.assertNotRegex(message, r'attempt|\\\(', f'{name}: a failure message must not interpolate or name an attempt')

    def test_the_table_goes_to_the_file_the_run_names(self) -> None:
        text = sources()['PageSpikeTests.swift']
        self.assertIn('AGENCY_PAGE_SPIKE_OUT', text)
        self.assertIn('.write(toFile: path', text)


if __name__ == '__main__':
    unittest.main()
