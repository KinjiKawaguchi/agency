#!/usr/bin/env python3
"""Mutants of the Swift files a pull request changes in the Apple package (agency#3670, the apple leg of agency#2405), put to the tests that came with the change.

    apple_mutants.py plan --repo . --base <sha> --head <sha> --out plan.json   which files are judged and by which suites; prints `judged=true|false`
    apple_mutants.py plan --repo . --source Sources/AgencyModel/Funding/WindowForecast.swift --out plan.json   the same for files named by hand (a run by hand)
    apple_mutants.py run --plan plan.json --muter <binary> --out result.json   runs Muter on the judged files; prints the summary (markdown)

A changed file `Sources/<module>/.../Foo.swift` of `apple/AgencyKit` is judged by every suite that exercises it: the suite `FooTests` when a test file of the package
declares one, each suite whose body names a type that the file declares (read from the code, not kept by hand; at most MAX_SUITES a file), and the suites that the changed
test files declare; Muter runs that one filter for every mutant of every judged file (so a mutant of one file may be caught by the suite of
another that the same change names). A file with no suite of that name, none that names a type of it, and no changed test file to be judged by is not judged, and the summary says so. At most MAX_FILES files are judged; the rest are named.
A function or property that returns `some View` is left out of the mutation, since Muter cannot build a mutant of one (it puts the mutated and the original body in two branches, whose
types differ: the build of the package fails and the run ends with no verdict for any file): the run fences each with Muter's `// muter:disable` and `// muter:enable` in the files it
hands to Muter, puts them back as they were, and the result says how many it left out in each file.
Muter is run on one file at a time, the smallest file first (the time a file takes goes with its mutants, so that the most verdicts land before the limit), each with its share of the
time that is left of the limit: the time left over the files left, never less than SHARE_FLOOR_SECONDS (a baseline run takes minutes) and never more than is left. The verdict of a file is
kept when its run ends. A file that does not end in its share is killed with everything it started (the processes that left its group too), is named as not judged, and the next file is run:
one file that takes the whole limit does not leave the others unjudged. Muter runs on a terminal of its own, so that what it printed is there when it is killed. Muter is run with
`--skip-coverage`, which leaves one build of the package for each file.

The result document (`result.json`) holds the counts and each survivor, so that the runs of many pull requests can be read by the API, not by eye: `judged`, `suites`,
`notJudged` (file and reason), `mutants`, `caught`, `survived`, `otherOutcomes` (a mutant that did not compile and the like), `survivors` (file, line, mutant),
`seconds`, `limitReached`, `error`, and `files`: a record of each file that was run (its seconds, the number of suites, the mutants Muter found, the last one it began, how far it got and how it ended),
so that a file that did not end in its time is named with the part of the run it was in. Muter's four operators change a comparison, drop a call with a side effect, change `&&` and `||`, and swap a ternary; none
changes a constant or the edge of a range, removes a `case` or a `guard`, or does arithmetic, so a file with no survivor is not a file whose tests hold those lines.
"""
from __future__ import annotations

import argparse
import contextlib
import json
import os
import pty
import re
import select
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path
from typing import Iterator, NamedTuple

PACKAGE = 'apple/AgencyKit'
# What Muter does when it finds nothing in a file to change: it says this, exits with 255 and writes no report.
NO_MUTANT_EXIT = 255
NO_MUTANT_SAID = "wasn't able to discover any code it could mutation test"
SOURCE = re.compile(r'^apple/AgencyKit/(Sources/.+\.swift)$')
TEST_FILE = re.compile(r'^apple/AgencyKit/Tests/.+\.swift$')
SUITE = re.compile(r'^[ \t]*(?:(?:public|internal|fileprivate|private|final)\s+)*(?:struct|class|enum)\s+(\w+Tests)\b', re.MULTILINE)
MAX_FILES = 12
MAX_SUITES = 30
TYPE = re.compile(r'^[ \t]*(?:(?:public|internal|fileprivate|private|final|open)\s+)*(struct|class|enum|actor|protocol|extension)\s+(\w+)', re.MULTILINE)
LIMIT_SECONDS = 1500
# The least a file is given when it has company: a run of Muter builds the package and runs the suites once as its baseline (141 to 173 s measured), before its first mutant.
SHARE_FLOOR_SECONDS = 450
# A function or a computed property that returns `some View`: its modifiers (attributes too), `func name` or `var name`.
VIEW_DECLARATION = re.compile(r'^[ \t]*(?:(?:@\w+(?:\([^)\n]*\))?|public|internal|private|fileprivate|open|static|final|override|mutating|nonisolated)\s+)*(func|var)\s+\w+', re.MULTILINE)
VIEW_RETURN = {'func': re.compile(r'->\s*some\s+View\b'), 'var': re.compile(r':\s*some\s+View\b')}
NEXT_DECLARATION = re.compile(r'\n[ \t]*(?:func|var|let|struct|class|enum|case|init|extension)\b')
CAUGHT = 'failed'  # Muter's word for a mutant that made the suite fail
SURVIVED = 'passed'


class Plan(NamedTuple):
    files: list[str]  # relative to the package
    suites: list[str]
    not_judged: list[dict[str, str]]


def declared_suites(text: str) -> list[str]:
    """The suites a Swift test file declares (a type whose name ends in `Tests`), in order, each once."""
    return list(dict.fromkeys(SUITE.findall(text)))


def declared_types(text: str) -> list[str]:
    """The types a Swift source declares, in order, each once; the types it extends when it declares none (a file of extensions is exercised by what exercises them).
    A type that a file only extends is not named when it declares others, since the suites of that type are the ones of the file that declares it."""
    found = TYPE.findall(text)
    declared = [name for kind, name in found if kind != 'extension']
    return list(dict.fromkeys(declared or [name for _, name in found]))


def suites_exercising(source: str, tests: dict[str, str]) -> list[str]:
    """The suites, among those the test files hold, that exercise a Swift source: the ones whose body names a type the source declares, as a whole word.

    A suite's body runs from its declaration to the next suite of the file (or its end), so a helper type between two suites belongs to the first. At most MAX_SUITES
    are kept, in the order of the paths and of the files, so that the run does not grow with how widely a type is used."""
    names = declared_types(source)
    if not names:
        return []
    word = re.compile(r'\b(?:' + '|'.join(re.escape(name) for name in names) + r')\b')
    found: list[str] = []
    for path in sorted(tests):
        text = tests[path]
        starts = list(SUITE.finditer(text))
        for index, start in enumerate(starts):
            end = starts[index + 1].start() if index + 1 < len(starts) else len(text)
            if start.group(1) not in found and word.search(text[start.start():end]):
                found.append(start.group(1))
    return found[:MAX_SUITES]


def plan_of(changed: list[str], declared: dict[str, list[str]], exercising: dict[str, list[str]] | None = None) -> Plan:
    """What a change is judged by. `declared` maps each test file of the package (a path of the repository) to the suites it declares; `exercising` maps a source (as
    in the package) to the suites that exercise it (`suites_exercising`).

    A changed source is judged by the suite that carries its name, the suites that exercise it, and the suites of the test files the change touches: with none it has
    nothing to be judged by."""
    exercising = exercising or {}
    known = {suite for suites in declared.values() for suite in suites}
    touched = sorted({suite for path in changed if TEST_FILE.match(path) for suite in declared.get(path, [])})
    suites = set(touched)
    files: list[str] = []
    not_judged: list[dict[str, str]] = []
    for path in sorted(changed):
        match = SOURCE.match(path)
        if not match:
            continue
        source = match.group(1)
        own = f'{Path(source).stem}Tests'
        if own not in known and not touched and not exercising.get(source):
            not_judged.append({'file': source, 'reason': f'no suite named {own}, none that names a type of it, and no test file changed'})
        elif len(files) >= MAX_FILES:
            not_judged.append({'file': source, 'reason': f'over the {MAX_FILES} files a run judges'})
        else:
            files.append(source)
            suites.update([own] if own in known else [])
            suites.update(exercising.get(source, []))
    return Plan(files, sorted(suites), not_judged)


def find_or_end(text: str, needle: str, start: int) -> int:
    """The index of the first `needle` from `start`; the length of the text when there is none."""
    position = text.find(needle, start)
    return len(text) if position < 0 else position


def skip_string(text: str, index: int, quote: str) -> int:
    """The index after a string literal whose opening quote ends just before `index`; an interpolation is read as code."""
    while index < len(text):
        if text.startswith('\\(', index):
            index = scan(text, index + 2, ')') + 1
        elif text[index] == '\\':
            index += 2
        elif text.startswith(quote, index):
            return index + len(quote)
        else:
            index += 1
    return len(text)


def scan(text: str, index: int, stop: str) -> int:
    """The index of the first character of `stop` from `index` that is outside brackets, comments and strings; the length of the text when there is none."""
    depth = 0
    while index < len(text):
        character = text[index]
        if text.startswith('//', index):
            index = find_or_end(text, '\n', index)
        elif text.startswith('/*', index):
            index = find_or_end(text, '*/', index + 2) + 2
        elif text.startswith('"""', index):
            index = skip_string(text, index + 3, '"""')
        elif character == '"':
            index = skip_string(text, index + 1, '"')
        elif character in stop and depth == 0:
            return index
        else:
            depth = max(depth + (character in '({[') - (character in ')}]'), 0)
            index += 1
    return len(text)


def view_spans(text: str) -> list[tuple[int, int]]:
    """Where the functions and computed properties that return `some View` are in a Swift source: from the first line of each (its attributes included) to the end of its body, in order;
    one inside another is not named."""
    spans: list[tuple[int, int]] = []
    for found in VIEW_DECLARATION.finditer(text):
        if spans and found.start() in range(*spans[-1]):
            continue
        opening = scan(text, found.end(), '{')
        signature = text[found.start():opening]
        if opening >= len(text) or not VIEW_RETURN[found.group(1)].search(signature) or NEXT_DECLARATION.search(signature):
            continue
        spans.append((found.start(), min(scan(text, opening + 1, '}') + 1, len(text))))
    return spans


def line_end(text: str, index: int) -> int:
    """The index after the line that holds `index`, and its newline; the length of the text for a last line with none."""
    return min(find_or_end(text, '\n', index) + 1, len(text))


def fence_views(text: str) -> tuple[str, int]:
    """The source with each function and computed property that returns `some View` between `// muter:disable` and `// muter:enable`, and how many there are.

    Views with nothing but blank lines and comments between them share one fence: an `enable` and a `disable` in the same leading trivia are read one after the other by every
    node that holds it, so each flips what the one before it set, and the code under them is then mutated or not by the depth of its node."""
    spans = [(start, line_end(text, end)) for start, end in view_spans(text)]
    fences: list[tuple[int, int]] = []
    for start, end in spans:
        between = text[fences[-1][1]:start] if fences else None
        if between is not None and all(not line.strip() or line.strip().startswith('//') for line in between.split('\n')):
            fences[-1] = (fences[-1][0], end)
        else:
            fences.append((start, end))
    for start, end in reversed(fences):
        indent = text[start:len(text) - len(text[start:].lstrip(' \t'))]
        text = text[:start] + f'{indent}// muter:disable\n' + text[start:end] + f'{indent}// muter:enable\n' + text[end:]
    return text, len(spans)


@contextlib.contextmanager
def fenced(package: Path, files: list[str]) -> Iterator[dict[str, int]]:
    """Fences the views of each file of the package that exists, for the time of the block, and puts the files back as they were. Gives the count of each file that has any."""
    originals = {path: path.read_bytes() for path in (package / name for name in files) if path.is_file()}
    counts: dict[str, int] = {}
    try:
        for name in files:
            path = package / name
            if path in originals:
                text, count = fence_views(originals[path].decode('utf-8', 'surrogateescape'))
                if count:
                    path.write_bytes(text.encode('utf-8', 'surrogateescape'))
                    counts[name] = count
        yield counts
    finally:
        for path, data in originals.items():
            path.write_bytes(data)


def muter_config(suites: list[str]) -> str:
    return f'executable: /usr/bin/swift\narguments:\n- test\n- --filter\n- {"|".join(suites)}\nexclude: []\nexcludeCalls: []\n'


def source_of(path: str) -> str:
    """A file of Muter's copy of the package (`.../AgencyKit_mutated/Sources/..`) as the path in the package."""
    return path.split('_mutated/', 1)[-1]


def summarize(report: dict) -> dict:
    """The counts and the survivors of Muter's JSON report. An entry with no file path stands for a file Muter did not mutate."""
    mutants = [(entry, operator) for entry in report.get('fileReports', []) for operator in entry.get('appliedOperators', []) if operator['mutationPoint']['filePath']]
    outcomes = [operator['testSuiteOutcome'] for _, operator in mutants]
    other: dict[str, int] = {}
    for outcome in outcomes:
        if outcome not in (CAUGHT, SURVIVED):
            other[outcome] = other.get(outcome, 0) + 1
    survivors = [{'file': source_of(operator['mutationPoint']['filePath']), 'line': operator['mutationPoint']['position']['line'],
                  'mutant': operator['mutationSnapshot']['description']}
                 for _, operator in mutants if operator['testSuiteOutcome'] == SURVIVED]
    return {'mutants': len(outcomes), 'caught': outcomes.count(CAUGHT), 'survived': len(survivors), 'otherOutcomes': other, 'survivors': survivors}


def combine(counts: list[dict]) -> dict:
    """The counts and the survivors of several reports as one."""
    other: dict[str, int] = {}
    for one in counts:
        for name, count in one['otherOutcomes'].items():
            other[name] = other.get(name, 0) + count
    return {'mutants': sum(one['mutants'] for one in counts), 'caught': sum(one['caught'] for one in counts), 'survived': sum(one['survived'] for one in counts),
            'otherOutcomes': other, 'survivors': [survivor for one in counts for survivor in one['survivors']]}


def result_of(plan: Plan, verdicts: dict[str, dict], not_judged: list[dict[str, str]], seconds: int, limit_reached: bool, error: str | None,
              left_out: dict[str, int] | None = None, files: list[dict] | None = None) -> dict:
    """The result of a run: `verdicts` are the reports of the files whose run ended, by file; `not_judged` the files whose run did not, with why; `files` the record of each file
    that was run (`judge_each`)."""
    return {'judged': [name for name in plan.files if name in verdicts], 'suites': plan.suites, 'notJudged': [*plan.not_judged, *not_judged],
            **combine([summarize(report) for report in verdicts.values()]),
            'seconds': seconds, 'limitReached': limit_reached, 'error': error,
            'viewsLeftOut': [{'file': name, 'functions': count} for name, count in sorted((left_out or {}).items())], 'files': list(files or [])}


def cause_of(record: dict) -> str:
    """Why a file did not end in its time, from its record: the part of the run it was in when the time ended."""
    seconds, suites, found, started = record['seconds'], record['suites'], record['found'], record['started']
    if record['phase'] == 'not started':
        return 'no time was left for it'
    if record['phase'] == 'before mutants':
        return f'{seconds} s, and Muter had not found its mutants (the copy of the package and the reading of the file)'
    if record['phase'] == 'baseline':
        return f'{found} mutants found; the build of the package and the {suites} suites had not ended as the baseline run after {seconds} s'
    begun = 'none of them begun' if started is None else f'{started} of them begun'
    return f'{found} mutants found, the baseline run ended and {begun}, in {seconds} s'


def render(result: dict) -> str:
    """The summary of a run, in markdown."""
    lines = ['### Muter on the changed Swift files of the package (advisory, agency#3670)', '']
    if result['error']:
        lines += [f'The run did not end: {result["error"]}', '']
    if result['judged']:
        other = ''.join(f', {count} {name}' for name, count in sorted(result['otherOutcomes'].items()))
        lines += [f'{len(result["judged"])} files judged by `{"|".join(result["suites"])}`: {result["mutants"]} mutants, {result["caught"]} caught, '
                  f'{result["survived"]} survived{other}, in {result["seconds"]} s.', '']
    if result['survivors']:
        lines += ['Mutants no test caught:', ''] + [f'- `{one["file"]}:{one["line"]}` {one["mutant"]}' for one in result['survivors']] + ['']
    if result['viewsLeftOut']:
        lines += ['Left out of the mutation (a function that returns `some View`: Muter cannot build a mutant of one):', ''] + [
            f'- `{one["file"]}`: {one["functions"]}' for one in result['viewsLeftOut']] + ['']
    if result['notJudged']:
        lines += ['Not judged:', ''] + [f'- `{one["file"]}`: {one["reason"]}' for one in result['notJudged']] + ['']
    cut = [one for one in result['files'] if one['outcome'] == 'limit']
    if cut:
        lines += ['Where the time went in the files that did not end in theirs:', ''] + [f'- `{one["file"]}`: {cause_of(one)}' for one in cut] + ['']
    lines.append('Muter changes a comparison, drops a call with a side effect, changes the logical connectors and swaps a ternary. It does not change a constant or '
                 'the edge of a range, remove a `case` or a `guard`, or do arithmetic: a file with no survivor is not a file whose tests hold those lines.')
    return '\n'.join(lines) + '\n'


def git_changed(repo: str, base: str, head: str) -> list[str]:
    raw = subprocess.run(['git', '-C', repo, 'diff', '--no-ext-diff', '--no-renames', '--diff-filter=AM', '--name-only', '-z', f'{base}...{head}', '--'],
                         check=True, capture_output=True).stdout
    return [name.decode('utf-8', 'surrogateescape') for name in raw.split(b'\0') if name]


def declared_in(repo: str) -> dict[str, list[str]]:
    tests = Path(repo) / PACKAGE / 'Tests'
    return {str(path.relative_to(repo)): declared_suites(path.read_text(encoding='utf-8', errors='replace')) for path in sorted(tests.rglob('*.swift'))}


def descendants(root: int) -> list[int]:
    """The processes below `root`, as `ps` lists them now: a process that leaves the group of its parent (`swift test` does) is still found by its parent, until the parent ends."""
    # mutants: skip next line: `text` only makes the fields strings, and `int` reads bytes the same
    listing = subprocess.run(['ps', '-axo', 'pid=,ppid='], capture_output=True, text=True).stdout
    children: dict[int, list[int]] = {}
    for line in listing.splitlines():
        pid, parent = (int(field) for field in line.split())
        children.setdefault(parent, []).append(pid)
    found, queue = [], [root]
    while queue:
        for child in children.get(queue.pop(), []):
            found.append(child)
            queue.append(child)
    return found


def kill_tree(process: subprocess.Popen) -> None:
    """Kills Muter and everything it started, the processes that left its group too: the next file is run beside none of them. The tree is read before the group is killed, since a
    process that loses its parent is no longer found by it."""
    below = descendants(process.pid)
    with contextlib.suppress(ProcessLookupError, PermissionError):
        os.killpg(process.pid, signal.SIGKILL)
    for pid in below:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.kill(pid, signal.SIGKILL)


def copy_terminal(master: int, into, finished: threading.Event) -> None:
    """Copies what a process writes to its terminal into a file as it writes it, until the terminal closes or `finished` is set and nothing is left to read. It waits for the
    terminal in slices, so that it can stop while a process that Muter left behind still holds the terminal: a read that waits cannot be woken by closing the terminal."""
    while True:
        readable, _, _ = select.select([master], [], [], 0.2)
        if not readable:
            if finished.is_set():
                return
            continue
        try:
            # mutants: skip next line: the size of a read only decides how many reads a long output takes
            chunk = os.read(master, 65536)
        except OSError:
            return
        if not chunk:
            return
        into.write(chunk)
        into.flush()


def run_muter(command: list[str], cwd: str, limit: int, log: Path | None = None) -> tuple[int | None, bool]:
    """Runs Muter in its own process group, which is killed at the limit with what it started. Gives the exit code (None at the limit) and whether the limit was reached.
    With `log`, Muter runs on a terminal of its own and what it prints goes to that file as it prints (a process that writes to a file keeps its text until it ends, so that one killed
    at the limit would leave nothing), and is written to the output once Muter has ended, so that the run can read what it said."""
    if log is None:
        process = subprocess.Popen(command, cwd=cwd, start_new_session=True)
        reader = None
        # mutants: skip next line: not read when there is no terminal
        master = -1
    else:
        master, slave = pty.openpty()
        process = subprocess.Popen(command, cwd=cwd, start_new_session=True, stdin=subprocess.DEVNULL, stdout=slave, stderr=slave)
        os.close(slave)
        printed = open(log, 'wb')
        finished = threading.Event()
        # mutants: skip next line: the thread has ended when it is joined below, whatever it is
        reader = threading.Thread(target=copy_terminal, args=(master, printed, finished), daemon=True)
        reader.start()
    try:
        outcome: tuple[int | None, bool] = (process.wait(timeout=limit), False)
    except subprocess.TimeoutExpired:
        kill_tree(process)
        # mutants: skip next line: reaps the killed process, which nothing in a run can tell from one left to the operating system
        process.wait()
        outcome = (None, True)
    if reader is not None:
        finished.set()
        reader.join()
        os.close(master)
        # mutants: skip next line: each write is flushed, and the file is closed when this function ends
        printed.close()
        sys.stdout.write(log.read_text(errors='replace'))
        # mutants: skip next line: only makes the log of a run show what Muter printed before whatever the run prints next; the output is the same either way
        sys.stdout.flush()
    return outcome


def exercising_in(repo: str, changed: list[str]) -> dict[str, list[str]]:
    """For each changed source of the package that exists in `repo`, the suites of the package's tests that exercise it."""
    tests = {str(path.relative_to(repo)): path.read_text(encoding='utf-8', errors='replace') for path in sorted((Path(repo) / PACKAGE / 'Tests').rglob('*.swift'))}
    found: dict[str, list[str]] = {}
    for path in changed:
        match = SOURCE.match(path)
        if match and (Path(repo) / path).is_file():
            found[match.group(1)] = suites_exercising((Path(repo) / path).read_text(encoding='utf-8', errors='replace'), tests)
    return found


def command_plan(args: argparse.Namespace) -> int:
    changed = [f'{PACKAGE}/{name}' for name in args.source] if args.source else git_changed(args.repo, args.base, args.head)
    plan = plan_of(changed, declared_in(args.repo), exercising_in(args.repo, changed))
    Path(args.out).write_text(json.dumps(plan._asdict()) + '\n')
    print(f'judged={"true" if plan.files else "false"}')
    return 0


def finish(out: str, result: dict) -> int:
    """Writes the result document and the summary; 1 when the run broke, not when it reached its limit or found a survivor."""
    Path(out).write_text(json.dumps(result) + '\n')
    sys.stdout.write(render(result))
    return 1 if result['error'] and not result['limitReached'] else 0


def muter_command(muter: str, config: Path, name: str, report_file: Path) -> list[str]:
    return [str(Path(muter).resolve()), 'run', '--skip-update-check', '--skip-coverage', '-c', str(config), '--files-to-mutate', name, '--format', 'json', '--output', str(report_file)]


TERMINAL_CODES = re.compile(r'\x1b\[[0-9;?]*[A-Za-z]')
FOUND = re.compile(r'Muter discovered (\d+) mutants')
BASELINE_DONE = 'Determined baseline for mutation testing'
INSERTING = re.compile(r'Inserting mutant (\d+) of (\d+)')


def seen_in(text: str) -> dict:
    """How far a run of Muter got, from what it printed: `phase` is `before mutants` (it had not found its mutants), `baseline` (it had, and the build of the package and the suites
    had not ended as the baseline run) or `mutants`; `found` is the number of mutants it found and `started` the last one it began, each `None` when the text does not say."""
    plain = TERMINAL_CODES.sub('', text)
    found = FOUND.findall(plain)
    inserting = INSERTING.findall(plain)
    if not found:
        phase = 'before mutants'
    elif BASELINE_DONE not in plain:
        phase = 'baseline'
    else:
        phase = 'mutants'
    return {'phase': phase, 'found': int(found[-1]) if found else None, 'started': int(inserting[-1][0]) if inserting else None}


def share_of(remaining: float, files_left: int) -> float:
    """What a file may take: its part of the time left, and never less than the floor (so that a file has the time of a baseline), nor more than is left."""
    return min(remaining, max(remaining / files_left, SHARE_FLOOR_SECONDS))


def judge_each(plan: Plan, muter: str, work: Path, package: Path, limit: int, started: float) -> tuple[dict[str, dict], list[dict[str, str]], bool, str | None, list[dict]]:
    """Runs Muter on each file of the plan in turn, each with its share of the time left (`share_of`): a file that does not end in its share is killed and named, and the next one
    is run, so that one file that takes the time of the limit does not leave the others unjudged. Gives the reports of the files whose run ended, the files whose run did not
    with why, whether a file did not end in its time, the first reason a run broke, and a record of each file: its seconds, the suites, the mutants Muter found and the last one it
    began, how far it got, and how it ended."""
    verdicts: dict[str, dict] = {}
    not_judged: list[dict[str, str]] = []
    records: list[dict] = []
    is_limit_reached = False
    error: str | None = None
    ordered = sorted(plan.files, key=lambda name: ((package / name).stat().st_size if (package / name).is_file() else 0, name))
    for index, name in enumerate(ordered):
        report_file = work / f'muter-report-{index}.json'
        report_file.unlink(missing_ok=True)
        remaining = limit - (time.monotonic() - started)
        share = share_of(remaining, len(ordered) - index)
        log = work / f'muter-log-{index}.txt'
        log.unlink(missing_ok=True)
        file_started = time.monotonic()
        # mutants: skip next line: with exactly no time left a started Muter is killed at once, the same as one that is not started; no clock reads exactly zero
        code, is_reached = (None, True) if remaining <= 0 else run_muter(muter_command(muter, work / 'muter.conf.yml', name, report_file), str(package), share, log)
        record = {'file': name, 'seconds': round(time.monotonic() - file_started), 'suites': len(plan.suites),
                  **(seen_in(log.read_text(errors='replace')) if log.exists() else {'phase': 'not started', 'found': None, 'started': None})}
        if is_reached:
            is_limit_reached = True
            reason = 'the time limit was reached' if share >= remaining else f'its share of the time limit ({round(share)} s) was reached'
            not_judged.append({'file': name, 'reason': reason})
            records.append({**record, 'outcome': 'limit'})
            error = error or 'the time limit was reached'
            continue
        if report_file.exists():
            verdicts[name] = json.loads(report_file.read_text())
            records.append({**record, 'outcome': 'judged', 'found': summarize(verdicts[name])['mutants']})
            continue
        if code == NO_MUTANT_EXIT and NO_MUTANT_SAID in log.read_text(errors='replace'):
            # A file with no comparison, no call with a side effect, no logical connector and no ternary (outside the views left out) has nothing for Muter to change: that is no run that broke.
            not_judged.append({'file': name, 'reason': 'Muter finds nothing in it to change'})
            records.append({**record, 'outcome': 'nothing to change'})
            continue
        reason = f'Muter exited with {code} and wrote no report'
        not_judged.append({'file': name, 'reason': reason})
        records.append({**record, 'outcome': 'no report'})
        error = error or reason
    return verdicts, not_judged, is_limit_reached, error, records


def command_run(args: argparse.Namespace) -> int:
    plan = Plan(**json.loads(Path(args.plan).read_text()))
    if not plan.files:
        return finish(args.out, result_of(plan, {}, [], 0, False, None))
    work = Path(args.out).resolve().parent
    (work / 'muter.conf.yml').write_text(muter_config(plan.suites))
    started = time.monotonic()
    package = Path(args.repo) / PACKAGE
    with fenced(package, plan.files) as left_out:
        verdicts, not_judged, limit_reached, error, records = judge_each(plan, args.muter, work, package, args.limit, started)
    return finish(args.out, result_of(plan, verdicts, not_judged, round(time.monotonic() - started), limit_reached, error, left_out, records))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description='Mutants of the Swift files a change makes in the Apple package.')
    commands = parser.add_subparsers(dest='command', required=True)
    plan = commands.add_parser('plan')
    plan.add_argument('--repo', default='.')
    plan.add_argument('--base')
    plan.add_argument('--head')
    plan.add_argument('--source', action='append', default=[])
    plan.add_argument('--out', required=True)
    run = commands.add_parser('run')
    run.add_argument('--repo', default='.')
    run.add_argument('--plan', required=True)
    run.add_argument('--muter', required=True)
    run.add_argument('--limit', type=int, default=LIMIT_SECONDS)
    run.add_argument('--out', required=True)
    args = parser.parse_args(argv)
    if args.command == 'plan':
        if not args.source and not (args.base and args.head):
            parser.error('plan needs --base and --head, or --source')
        return command_plan(args)
    return command_run(args)


if __name__ == '__main__':
    sys.exit(main())
