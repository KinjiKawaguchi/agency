"""A script never pipes a variable into a reader that can stop before it has read everything.

`printf '%s\\n' "$text" | grep -q ...` (and `awk ... { exit }`, `head`, `grep -m`) ends the reader at its first answer; the writer, cut off by SIGPIPE,
makes the pipeline fail under `set -o pipefail` when the text is longer than the pipe holds, which reads as "not found" or fails a run that is right
(a release check failed that way on a long job block). The text goes in as a here-string (`grep -q ... <<<"$text"`), which no reader cuts off.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WRITER = r"""(?:printf\s+'[^']*'\s+(?:"[^"]*"|\$\w+)|echo\s+(?:"[^"]*"|\$\w+))"""
EARLY_READER = r"""(?:grep\s+-\w*[qm]\w*\b|grep\s+-m\s*\d|awk\b[^|]*\bexit\b|head\b|sed\s+-n\b[^|]*;?\s*\d*q\b)"""
PIPE_INTO_EARLY_READER = re.compile(WRITER + r'\s*\|\s*' + EARLY_READER)


def shell_scripts() -> list[Path]:
    return sorted(path for path in (ROOT / 'scripts').rglob('*.sh') if 'node_modules' not in path.parts)


def findings(text: str) -> list[tuple[int, str]]:
    return [(number, line.strip()) for number, line in enumerate(text.splitlines(), 1)
            if not line.lstrip().startswith('#') and PIPE_INTO_EARLY_READER.search(line)]


class ThePattern(unittest.TestCase):
    def test_it_names_a_variable_piped_into_a_reader_that_stops_early(self) -> None:
        for line in ('printf \'%s\\n\' "$job" | grep -qF -- "$x"', 'x="$(printf \'%s\\n\' "$b" | awk \'/a/ { exit }\')"', 'printf \'%s\' "$t" | head -n 1',
                     'echo "$out" | grep -m1 foo', 'printf \'%s\\n\' "$o" | grep -qxF -- "$t"'):
            with self.subTest(line):
                self.assertTrue(findings(line), line)

    def test_it_leaves_a_here_string_and_a_reader_that_reads_everything(self) -> None:
        for line in ('grep -qF -- "$x" <<<"$job"', 'printf \'%s\\n\' "$text" | sed \'s/^/  /\'', 'printf \'%s\\n\' "$b" | grep -c foo || true',
                     'printf \'%s\\n\' "$x" | awk \'{ print }\'', '# printf \'%s\' "$x" | grep -q y'):
            with self.subTest(line):
                self.assertEqual(findings(line), [])


class TheScripts(unittest.TestCase):
    def test_no_script_pipes_a_variable_into_a_reader_that_stops_early(self) -> None:
        for path in shell_scripts():
            with self.subTest(str(path.relative_to(ROOT))):
                self.assertEqual(findings(path.read_text()), [])


if __name__ == '__main__':
    unittest.main()
