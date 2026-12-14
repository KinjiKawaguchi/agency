"""The page spike's suite (agency#4111) says nothing per attempt in its output: its table goes to a file, because it names every attempt that reaches a sink.

What the suite may print, and every check it may make, is a fixed list of statements. A call is found by its token and read to its closing parenthesis, over lines, so that a call split
over several lines is found as well as one on a line; a statement that is not in the list fails, and so does any word that writes somewhere else or records an issue.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

SUITE = Path(__file__).resolve().parents[2] / 'apple' / 'AgencyKit' / 'Tests' / 'AgencyUITests' / 'PageSpike'

# The calls that print, check, or write a file, as they are written once their white space is collapsed.
ALLOWED_STATEMENTS = {
    'print("page spike: table written, \\(lines.count) lines")',
    'print("page spike: table not written")',
    '#require(compiled, "the rule list must compile")',
    'write(PageSpikeReport.lines(collector.rows, resolver: resolver, userAgent: agent, address: lan?.address ?? "none", isComplete: false))',
    'write(PageSpikeReport.lines(collector.rows, resolver: resolver, userAgent: agent, address: lan?.address ?? "none", isComplete: Date() < deadline))',
    'write(_ lines: [String])',
    'write(toFile: path, atomically: true, encoding: .utf8)',
}

# Calls found by their token: each is read to its closing parenthesis and must be one of the statements above.
CALL_TOKENS = ('#expect', '#require', 'print', 'write')

# Words that must not appear anywhere in the suite: another way to the log, to a file handle, to the process's output, a check that records a message, an attachment to the test result,
# or a way to qualify a name so that a call is not found by its token.
BANNED_WORDS = (
    'stdout', 'stderr', 'FileHandle', 'fputs', 'puts', 'fwrite', 'fflush', 'setvbuf', 'fdopen', 'NSLog', 'os_log', 'Logger', 'debugPrint', 'Issue', 'Attachment', 'Comment', 'withKnownIssue',
    'fatalError', 'precondition', 'preconditionFailure', 'assertionFailure', 'OutputStream', 'Swift', 'Darwin', 'Glibc', 'throw',
)
BANNED_CALLS = ('dump', 'exit', 'system', 'popen', 'open', 'assert', 'XCTFail', 'XCTAssert')


def sources() -> dict[str, str]:
    return {path.name: path.read_text() for path in sorted(SUITE.glob('*.swift'))}


def statements(text: str) -> list[str]:
    """Every call of a call token, read to its closing parenthesis, with its white space collapsed."""
    found = []
    for match in re.finditer(r'(?<!\w)(?:' + '|'.join(re.escape(token) for token in CALL_TOKENS) + r')(?=\s*\()', text):
        depth = 0
        index = text.index('(', match.end())
        for end in range(index, len(text)):
            depth += (text[end] == '(') - (text[end] == ')')
            if depth == 0:
                found.append(re.sub(r'\s+', ' ', text[match.start():end + 1]).replace('( ', '(').replace(' )', ')'))
                break
    return found


class ApplePageSpikeOutputTest(unittest.TestCase):
    def test_every_print_check_and_file_write_is_a_statement_of_the_fixed_list(self) -> None:
        for name, text in sources().items():
            for statement in statements(text):
                self.assertIn(statement, ALLOWED_STATEMENTS, f'{name}: {statement[:120]}')

    def test_the_suite_says_that_it_wrote_its_table_and_checks_one_thing(self) -> None:
        found = [statement for text in sources().values() for statement in statements(text)]
        self.assertEqual(sorted(set(found)), sorted(ALLOWED_STATEMENTS), 'each statement of the list is in the suite: a list entry nothing uses is a hole')

    def test_no_other_way_to_a_log_or_a_record_is_in_the_suite(self) -> None:
        for name, text in sources().items():
            for word in BANNED_WORDS:
                self.assertIsNone(re.search(r'\b' + re.escape(word) + r'\b', text), f'{name} has the word {word}')
            for call in BANNED_CALLS:
                self.assertIsNone(re.search(r'(?<![\w.])' + re.escape(call) + r'\s*\(', text), f'{name} calls {call}')

    def test_the_table_goes_to_the_file_the_run_names(self) -> None:
        text = sources()['PageSpikeTests.swift']
        self.assertIn('AGENCY_PAGE_SPIKE_OUT', text)
        self.assertIn('.write(toFile: path', text)


if __name__ == '__main__':
    unittest.main()
