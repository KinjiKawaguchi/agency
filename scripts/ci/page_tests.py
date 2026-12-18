#!/usr/bin/env python3
"""Which suites a run of the page folder's tests ran (apple-page-tests.yml).

`swift test --filter Page` passes when the filter matches nothing, so a renamed suite, a moved file or a changed filter would make the check green without a test. The log of
the run is read for each suite named in a list as `Suite "<name>" passed`, and the run fails naming each that is not there.

    page_tests.py <log of swift test> <list of suites>
"""
import re
import sys
from pathlib import Path

PASSED = re.compile(r'Suite "(.+?)" passed')


def passed_suites(log: str) -> frozenset[str]:
    """The display names of the suites the log says passed."""
    return frozenset(PASSED.findall(log))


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
