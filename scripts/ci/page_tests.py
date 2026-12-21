#!/usr/bin/env python3
"""Which suites a run of the page folder's tests ran (apple-page-tests.yml).

`swift test --filter Page` passes when the filter matches nothing, so a renamed suite, a moved file or a changed filter would make the check green without a test. The log of
the run is read for each suite named in a list as `Suite "<name>" passed`, and the run fails naming each that is not there.

The simulator's processes write their own lines to the same stream while XCTest writes its line, so a line of the log can be cut in the middle by one of theirs and go on in the next
line. The log is put back together before it is read: a suite that passed is not reported as not run because another process wrote in the middle of its name.

    page_tests.py <log of swift test> <list of suites>
"""
import re
import sys
from pathlib import Path

PASSED = re.compile(r'Suite "(.+?)" passed')
# A line that a process of the system wrote into the middle of another line: the text before it, then its own timestamp, process name and ids (`2026-12-20 12:58:38.926362+0000 xctest[23281:69117] ...`).
INTERRUPTION = re.compile(r'^(?P<text>\S.*?)\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+(?: ?[+-]\d{4})? \S+\[\d+:\d+\] .*$')


def rejoined(log: str) -> str:
    """The log with each line that another process cut in the middle put back in one piece: the text before the cut is joined to the next line, and the other process's own line is dropped."""
    lines: list[str] = []
    cut = ''
    for line in log.split('\n'):
        line = cut + line
        interrupted = INTERRUPTION.match(line)
        cut = interrupted['text'] if interrupted else ''
        if not interrupted:
            lines.append(line)
    if cut:
        lines.append(cut)
    return '\n'.join(lines)


def passed_suites(log: str) -> frozenset[str]:
    """The display names of the suites the log says passed."""
    return frozenset(PASSED.findall(rejoined(log)))


def suites_of(listing: str) -> list[str]:
    """The suites of a list: one display name a line; a line that starts with `#` and an empty line are not one."""
    return [line.strip() for line in listing.splitlines() if line.strip() and not line.lstrip().startswith('#')]


def missing(log: str, listing: str) -> list[str]:
    """The suites of the list that the log does not say passed, in the order of the list."""
    passed = passed_suites(log)
    return [name for name in suites_of(listing) if name not in passed]


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    log, listing = Path(argv[1]).read_text(errors='replace'), Path(argv[2]).read_text()
    if not suites_of(listing):
        print('the list of suites is empty: a run that names none judges nothing', file=sys.stderr)
        return 1
    absent = missing(log, listing)
    for name in absent:
        print(f'not run, or not passed: {name}', file=sys.stderr)
    return 1 if absent else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
