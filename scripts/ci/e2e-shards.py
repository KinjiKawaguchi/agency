#!/usr/bin/env python3
"""Cuts the browser tests of web/e2e into legs of about equal time (agency#2569), and prints the test files of one leg.

    e2e-shards.py <leg>/<legs>          one filter for each test file of the leg, for `playwright test`
    e2e-shards.py --measure <report>    the table of the times of a run, from the JSON report of `playwright test --reporter=json`

The mock node keeps its state in memory, so the tests of one leg run one at a time and a file's tests are not split. A file is a piece of the cut, and its
weight is the seconds its tests took (web/e2e/timings.json: the file name, relative to web/e2e, and the seconds). A file the table does not know takes the
mean of the ones it does, so that a new test file needs no edit of the table to run once; the table is renewed with --measure when the legs have drifted.
The files are placed longest first, each on the leg with the least time so far, and the first leg starts with the time of the tests of the other engines
(e2e-browsers), which it runs after its own.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / 'web' / 'e2e'
TIMINGS = TESTS / 'timings.json'
# What playwright takes for a test file when its config sets no `testMatch`.
TEST_FILE = re.compile(r'.*(\.spec|\.test)\.[cm]?[jt]sx?$')
# Seconds that the first leg also spends: the install of Firefox and WebKit, and the tests in the three engines.
BROWSERS_SECONDS = 25.0


def test_files(directory: Path = TESTS) -> list[str]:
    """The test files of the directory, as playwright finds them, relative to it."""
    return sorted(str(path.relative_to(directory)) for path in directory.rglob('*') if path.is_file() and TEST_FILE.fullmatch(path.name))


def weights(files: list[str], timings: dict[str, float]) -> dict[str, float]:
    known = [timings[name] for name in files if name in timings]
    mean = sum(known) / len(known) if known else 1.0
    return {name: float(timings.get(name, mean)) for name in files}


def plan(files: list[str], timings: dict[str, float], legs: int, first_leg_extra: float = BROWSERS_SECONDS) -> list[list[str]]:
    """The files of each leg: every file once, longest first on the leg with the least time so far."""
    weight = weights(files, timings)
    loads = [first_leg_extra] + [0.0] * (legs - 1)
    cut: list[list[str]] = [[] for _ in range(legs)]
    for name in sorted(files, key=lambda name: (-weight[name], name)):
        leg = min(range(legs), key=lambda index: (loads[index], index))
        cut[leg].append(name)
        loads[leg] += weight[name]
    return [sorted(names) for names in cut]


def filter_of(name: str) -> str:
    """The argument that selects this file and no other: playwright takes it as a regular expression on the path."""
    return '/' + re.escape(name) + '$'


def measure(report: dict) -> dict[str, int | float]:
    """The seconds each file took in a run (the sum of its tests' durations, retries included)."""
    seconds: dict[str, float] = {}

    def visit(suite: dict) -> None:
        for inner in suite.get('suites', []):
            visit(inner)
        for spec in suite.get('specs', []):
            for test in spec['tests']:
                seconds[spec['file']] = seconds.get(spec['file'], 0.0) + sum(result['duration'] for result in test['results']) / 1000

    for suite in report['suites']:
        visit(suite)
    return {name: (round(value) if value >= 3 else round(value, 1)) for name, value in sorted(seconds.items())}


def main(argv: list[str]) -> int:
    if len(argv) == 3 and argv[1] == '--measure':
        print(json.dumps(measure(json.loads(Path(argv[2]).read_text())), indent=1, ensure_ascii=False))
        return 0
    match = re.fullmatch(r'([1-9][0-9]*)/([1-9][0-9]*)', argv[1]) if len(argv) == 2 else None
    if match is None or int(match.group(1)) > int(match.group(2)):
        print(__doc__)
        return 2
    leg, legs = int(match.group(1)), int(match.group(2))
    cut = plan(test_files(), json.loads(TIMINGS.read_text()), legs)
    if not cut[leg - 1]:
        print(f'e2e-shards: leg {leg} of {legs} has no test file', file=sys.stderr)
        return 1
    print('\n'.join(filter_of(name) for name in cut[leg - 1]))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
