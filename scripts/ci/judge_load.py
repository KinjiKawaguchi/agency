#!/usr/bin/env python3
"""Judges how fast the web client draws the first request of the inbox, from many readings of one tree (docs/releasing.md, step 7).

    judge_load.py plan                     the numbers of the readings, as an output of a workflow's step
    judge_load.py files <process>          one filter for each test file of a process of a reading (1 or 2), for `playwright test`
    judge_load.py count <folder> <tree>    fails when the readings cannot be judged at all; it names the missing ones and tells no reading
    judge_load.py judge <folder> <tree>    judges the readings: 0 when both loads pass, 1 when one does not

A reading is what one run of web/e2e/load.spec.ts wrote, in `load-reading-<number>/load-reading.json` under the folder. One reading fails by chance, so one is never
judged alone. A fast runner gives a higher percent for the same client than a slow one, and the runners a run gets differ from one hour to another: so the readings of fast
and of slow runners are counted apart, and weighed by the shares that the two had when the rule was made. A reading that is missing counts as one over the limit.
A test that runs beside the load test makes the load slower, and by how much depends on the test. So a reading has the same files beside it every time, whatever the cut of
e2e.yml gives the load test there: PROCESSES_OF_A_READING. They stand for what ran beside the readings that the rule was made from, where page.spec.ts had begun about 9 seconds
after the load test and was at work for 7 tenths of its time.
<tree> is 1 for the first tree judged for a release, 2 for the second and so on: the more trees are tried, the more readings must be under the limits.
"""

from __future__ import annotations

import importlib.util
import json
import math
import re
import sys
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BUDGET = ROOT / 'web' / 'budget'
# The files of the two processes of a reading, in the order they run in. The first process ends with the load test; the second is still at work then. The files before the load
# test and before page.spec.ts set when the two meet. Another list is another measurement: the limits and NEEDED do not speak for it.
PROCESSES_OF_A_READING = (
    ('claim.spec.ts', 'drawings-again.spec.ts', 'load.spec.ts'),
    ('keyKept.spec.ts', 'org-convergence.spec.ts', 'page.spec.ts'),
)

# How many readings there are, and how many of them must be under a limit for the first tree, the second, and any later one. At 60 a client exactly at the limit passes 4 to 5
# times in 100, and the higher bars keep three such trees together under that.
READINGS = 101
NEEDED = (60, 63, 65)
# A runner is fast when the reference work of the cold loads took less than this, in milliseconds.
FAST_MS = 300
FAST_WEIGHT = Fraction(39, 100)
LEAST_OF_EACH = 10
MOST_MISSING = 10

Reading = dict[str, float]


def shards():
    """scripts/ci/e2e-shards.py, whose name is not one that `import` takes."""
    spec = importlib.util.spec_from_file_location('e2e_shards', Path(__file__).with_name('e2e-shards.py'))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def plan() -> str:
    return f'numbers={json.dumps(list(range(1, READINGS + 1)))}'


def files_of(process: int) -> str:
    """The filters of a process of a reading. A file that is not there is an error, not a reading with less beside it."""
    cutter = shards()
    files = PROCESSES_OF_A_READING[process - 1]
    absent = sorted(set(files) - set(cutter.test_files()))
    if absent:
        raise FileNotFoundError(f'web/e2e has no {", ".join(absent)}')
    return '\n'.join(cutter.filter_of(name) for name in files)


def reading_of(text: str) -> Reading | None:
    """The three numbers that are judged, or none when one of them is not a time."""
    try:
        told = json.loads(text)
        found = {'cold': told['cold']['firstDeskMs'], 'reference': told['cold']['referenceMs'], 'warm': told['warm']['firstDeskMs']}
    except (ValueError, KeyError, TypeError):
        return None
    if not all(isinstance(one, (int, float)) and math.isfinite(one) and one > 0 for one in found.values()):
        return None
    return {'coldPercent': 100 * found['cold'] / found['reference'], 'warmMs': found['warm'], 'referenceMs': found['reference']}


def readings_in(folder: Path) -> dict[int, Reading | None]:
    """Every reading by its number; none for one that is not there."""
    files = {number: folder / f'load-reading-{number}' / 'load-reading.json' for number in range(1, READINGS + 1)}
    return {number: reading_of(file.read_text()) if file.is_file() else None for number, file in files.items()}


def missing(readings: dict[int, Reading | None]) -> list[int]:
    return [number for number, reading in readings.items() if reading is None]


def told_missing(readings: dict[int, Reading | None]) -> str:
    absent = missing(readings)
    return f'{len(absent)} of {READINGS} readings are missing' + (f': {", ".join(map(str, absent))}.' if absent else '.')


def kinds(readings: dict[int, Reading | None]) -> tuple[list[Reading], list[Reading]]:
    """The readings that came, of the fast and of the slow runners."""
    given = [reading for reading in readings.values() if reading is not None]
    return [one for one in given if one['referenceMs'] < FAST_MS], [one for one in given if one['referenceMs'] >= FAST_MS]


def judged(readings: dict[int, Reading | None], key: str, limit: int, tree: int, missing_fast: int = 0, is_missing_under: bool = False) -> tuple[bool, str]:
    """Whether one load passes, and the line that says why. A missing reading is one of a slow runner, over the limit, unless it is told otherwise."""
    fast, slow = ([one[key] < limit for one in kind] for kind in kinds(readings))
    fast = fast + [is_missing_under] * missing_fast
    slow = slow + [is_missing_under] * (len(missing(readings)) - missing_fast)
    share = FAST_WEIGHT * Fraction(sum(fast), len(fast)) + (1 - FAST_WEIGHT) * Fraction(sum(slow), len(slow))
    needed = Fraction(NEEDED[min(tree, len(NEEDED)) - 1], READINGS)
    line = f'under the limit on {sum(fast)} of {len(fast)} fast runners and on {sum(slow)} of {len(slow)} slow ones'
    is_met = share >= needed
    return is_met, f'{"passes" if is_met else "does not pass"}: {line}, weighed {float(share):.3f} where {float(needed):.3f} is needed'


def limit_of(name: str) -> int:
    return int(json.loads((BUDGET / f'{name}.json').read_text()))


def limits() -> tuple[int, int]:
    return limit_of('firstDeskColdPercentOfReference'), limit_of('firstDeskWarmMs')


def passes_both(readings: dict[int, Reading | None], tree: int, missing_fast: int, is_missing_under: bool) -> bool:
    cold, warm = limits()
    return judged(readings, 'coldPercent', cold, tree, missing_fast, is_missing_under)[0] and judged(readings, 'warmMs', warm, tree, missing_fast, is_missing_under)[0]


def hangs_on_the_missing(readings: dict[int, Reading | None], tree: int) -> bool:
    """Whether the missing readings could still turn the result: any number of them may have been of fast runners, and all under the limits or all over."""
    splits = range(len(missing(readings)) + 1)
    could_pass = any(passes_both(readings, tree, fast, True) for fast in splits)
    must_pass = all(passes_both(readings, tree, fast, False) for fast in splits)
    return could_pass and not must_pass


def why_nothing_is_judged(readings: dict[int, Reading | None], tree: int) -> str | None:
    """Why the run judges nothing, or none when it does."""
    if min(map(len, kinds(readings))) < LEAST_OF_EACH:
        return f'Fewer than {LEAST_OF_EACH} readings are of fast runners, or of slow ones.'
    if len(missing(readings)) > MOST_MISSING and hangs_on_the_missing(readings, tree):
        return f'More than {MOST_MISSING} readings are missing, and the result hangs on them.'
    return None


def judge(readings: dict[int, Reading | None], tree: int) -> tuple[bool, str]:
    cold, warm = limits()
    is_cold_met, cold_line = judged(readings, 'coldPercent', cold, tree)
    is_warm_met, warm_line = judged(readings, 'warmMs', warm, tree)
    rows = [
        f'| {number} | {reading["coldPercent"]:.0f} | {reading["warmMs"]:.0f} | {reading["referenceMs"]:.0f} |' if reading is not None else f'| {number} | missing | missing | missing |'
        for number, reading in readings.items()
    ]
    lines = [
        f'- Cold (limit {cold}% of the reference work) {cold_line}.',
        f'- Warm (limit {warm} ms) {warm_line}.',
        f'- {told_missing(readings)}',
        '',
        '| reading | cold, % | warm, ms | reference work, ms |',
        '| --- | --- | --- | --- |',
        *rows,
    ]
    return is_cold_met and is_warm_met, '\n'.join(lines)


def main(argv: list[str]) -> int:
    if argv[1:] == ['plan']:
        print(plan())
        return 0
    if len(argv) == 3 and argv[1] == 'files' and argv[2] in ('1', '2'):
        print(files_of(int(argv[2])))
        return 0
    if len(argv) != 4 or argv[1] not in ('count', 'judge') or re.fullmatch('[1-9][0-9]*', argv[3]) is None:
        print(__doc__)
        return 2
    readings, tree = readings_in(Path(argv[2])), int(argv[3])
    if argv[1] == 'judge':
        passes, text = judge(readings, tree)
        print(text)
        return 0 if passes else 1
    print(told_missing(readings))
    why = why_nothing_is_judged(readings, tree)
    if why is not None:
        print(f'{why} Nothing is judged. A new run of this tree needs the lead\'s word, which is given only for jobs that failed before the browser tests began.')
    return 0 if why is None else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv))
