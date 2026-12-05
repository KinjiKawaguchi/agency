#!/usr/bin/env python3
"""Names the tests that passed only on a retry, from the JUnit file cargo-nextest writes.

    nextest_flaky.py junit.xml            prints `rust: <test name>` for each, one line each, as FLAKY_REPORT holds them

A test nextest ran again after it failed and that then passed has a `flakyFailure` (or `flakyError`) in its `testcase`; one that failed every try has a
`failure` and no entry here (it fails the run). A file that is not there prints nothing: a run that ended before any test ran has no report.
"""
from __future__ import annotations

import sys
import xml.etree.ElementTree as ElementTree
from pathlib import Path

FLAKY_TAGS = ('flakyFailure', 'flakyError')


def flaky_tests(junit: str) -> list[str]:
    names: list[str] = []
    for case in ElementTree.fromstring(junit).iter('testcase'):
        if any(child.tag in FLAKY_TAGS for child in case) and case.get('name') not in names:
            names.append(case.get('name'))
    return names


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print('usage: nextest_flaky.py junit.xml', file=sys.stderr)
        return 2
    path = Path(argv[0])
    if not path.is_file():
        return 0
    for name in flaky_tests(path.read_text()):
        print(f'rust: {name}')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
