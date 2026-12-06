"""No shell script pipes into a reader that can stop before it has read everything.

`grep -q`, `grep -m`, `head`, `awk ... { exit }` and `sed ... q` end at their first answer. Whatever writes into them, a variable through
`printf` or `echo` or any command, may still be writing then: it is cut off by SIGPIPE, and under `set -o pipefail` the pipeline fails. Bash's
`printf` writes into a pipe a line at a time, so even a text of two lines can be cut off, and whether it is depends on the order the processes
run in: the same input can read as "not found", or pass a check it should fail, on one run in thousands. The reader takes a here-string
(`grep -q ... <<<"$text"`, `grep -q ... <<<"$(command)"`), which is whole before it starts, or reads everything (`sed -n 1p` for the first
line).

Every shell script the repository tracks is read: a `.sh` file, and a file with no extension whose first line runs bash or sh (the stand-ins
of the tests).
"""

from __future__ import annotations

import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EARLY_READER = r"""(?:grep\s+(?:-[\w-]+\s+)*-\w*[qm]\w*\b|grep\s+(?:-[\w-]+\s+)*-m\s*\d|grep\s+--(?:quiet|silent|max-count)\b|awk\b[^|]*\bexit\b|head\b|sed\s+-n\b[^|]*;?\s*\d*q\b)"""
# A pipe, not `||`, into an early reader.
PIPE_INTO_EARLY_READER = re.compile(r'(?<!\|)\|(?!\|)\s*' + EARLY_READER)
SINGLE_QUOTED = re.compile(r"'[^']*'")


def is_shell_script(path: Path) -> bool:
    if path.suffix == '.sh':
        return True
    if path.suffix or not path.is_file():
        return False
    with path.open('rb') as file:
        first = file.readline()
    return first.startswith(b'#!') and re.search(rb'\b(?:bash|sh)\s*$', first.rstrip()) is not None


def shell_scripts() -> list[Path]:
    tracked = subprocess.run(['git', 'ls-files', '-z'], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split('\0')
    return sorted(ROOT / name for name in tracked if name and is_shell_script(ROOT / name))


def unquoted_pipes(line: str) -> str:
    """The line with each `|` inside single quotes made a space: a single-quoted `|` is text (`sed 's|grep -q|true|'`), not a pipe."""
    return SINGLE_QUOTED.sub(lambda quoted: quoted.group().replace('|', ' '), line)


def findings(text: str) -> list[tuple[int, str]]:
    """The lines that pipe into an early reader."""
    return [(number, line.strip()) for number, line in enumerate(text.splitlines(), 1)
            if not line.lstrip().startswith('#') and PIPE_INTO_EARLY_READER.search(unquoted_pipes(line))]


class ThePattern(unittest.TestCase):
    def test_it_names_a_pipe_into_a_reader_that_stops_early(self) -> None:
        for line in ('printf \'%s\\n\' "$job" | grep -qF -- "$x"', 'x="$(printf \'%s\\n\' "$b" | awk \'/a/ { exit }\')"', 'printf \'%s\' "$t" | head -n 1',
                     'echo "$out" | grep -m1 foo', 'printf \'%s\\n\' "$o" | grep -qxF -- "$t"',
                     'if printf \'%s\\n%s\\n\' "$a" "$b" | grep -vqE \'^x$\'; then', 'git tag --points-at HEAD | grep -Fxq "v$version" || die',
                     'v="$(sed -n \'s/^version = //p\' Cargo.toml | head -n 1)"', 'grep -i x "$log" | grep -qF "$id" || fail', '  | sed -n \'s/a/b/p\' | head -1)"',
                     'readelf -S "$bin" | grep -q \' \\.symtab \'', 'cmd | grep --quiet x', 'cmd | grep -i -q x', 'cmd | sed -n \'/x/{p;q}\''):
            with self.subTest(line):
                self.assertTrue(findings(line), line)

    def test_it_leaves_a_here_string_a_reader_that_reads_everything_and_text(self) -> None:
        for line in ('grep -qF -- "$x" <<<"$job"', 'printf \'%s\\n\' "$text" | sed \'s/^/  /\'', 'printf \'%s\\n\' "$b" | grep -c foo || true',
                     'printf \'%s\\n\' "$x" | awk \'{ print }\'', '# printf \'%s\' "$x" | grep -q y', 'v="$(sed -n \'s/x/y/p\' f | sed -n 1p)"',
                     '[ -n "$x" ] || grep -q y "$file"', "broken x f '/a/ s|grep -qE .b.|true|' y", 'grep -q x "$file" && echo y'):
            with self.subTest(line):
                self.assertEqual(findings(line), [])

    def test_a_shell_script_is_a_sh_file_or_a_stand_in_that_runs_bash_or_sh(self) -> None:
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        cases = {'a.sh': '', 'bash-fake': '#!/bin/bash\n', 'env-fake': '#!/usr/bin/env bash\n', 'sh-fake': '#!/bin/sh\n', 'python-fake': '#!/usr/bin/env python3\n',
                 'data.json': '{}', 'no-line': ''}
        for name, text in cases.items():
            (folder / name).write_text(text)
        self.assertEqual({name for name in cases if is_shell_script(folder / name)}, {'a.sh', 'bash-fake', 'env-fake', 'sh-fake'})


class TheScripts(unittest.TestCase):
    def test_the_repository_has_scripts_and_stand_ins_to_read(self) -> None:
        names = [str(path.relative_to(ROOT)) for path in shell_scripts()]
        self.assertGreaterEqual(len(names), 100)
        self.assertIn('desktop/release/windows/test/fakes/powershell', names)
        self.assertIn('desktop/release/windows/verify-signature.sh', names)

    def test_no_script_pipes_into_a_reader_that_stops_early(self) -> None:
        for path in shell_scripts():
            with self.subTest(str(path.relative_to(ROOT))):
                self.assertEqual(findings(path.read_text(errors='replace')), [])


if __name__ == '__main__':
    unittest.main()
