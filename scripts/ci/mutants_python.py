#!/usr/bin/env python3
"""Mutants of the Python lines a change adds (agency#2405): each one puts a changed line wrong, and the tests that name the file must then fail.

    mutants_python.py list <diff>                   the mutants of the added lines, one `path:line: what` to a line
    mutants_python.py run <diff> [--limit SECONDS]  runs them; prints the summary and exits 0 (1 with MUTANTS_BLOCKING=1 and a survivor)

<diff> is `git diff -U0` of the change (the lines it adds say where a mutant may be). Only a Python file outside the tests (`.github/test-files.json`) is
mutated. A mutant is one edit of one node on an added line: a comparison turned over (`==` for `!=`, `<` for `<=`, `in` for `not in`), `and` for `or`, a
`not` taken out or put in front of a condition, `+` for `-`, a `True` for a `False`, a number one more, a call written as a statement taken out, a returned
value that is not a constant put to `None` (a returned `True` is the `True` for `False` above). Strings are not mutated (they are messages more often than decisions).
A line that decides nothing (a call that only writes a log line) is left out by a comment right above it, `# mutants: skip next line: <why>`, so that the
exclusion and its reason are lines of the diff; a comment with no reason leaves nothing out. The tests of a file are the Python files of `scripts/test/`
that name it (its module name as a word): each is run as `python3 -I -B -m unittest` and the mutant is caught when one fails, or does not end in
`MUTANT_TEST_SECONDS` (60). A test file that takes more than `MUTANT_SLOW_SECONDS` (20) unmutated is left out (the summary names it): a mutant would cost
that much each time. A file no kept test names has no mutant caught: its mutants are listed as not judged, apart from the survivors. The unmutated tests must
pass first.

The source is rewritten in place and put back whatever happens (the run is in a checkout of its own, as cargo-mutants' is); `ast.unparse` writes
the mutant, so a mutant's text differs from the file's in formatting only apart from the edit.
"""
from __future__ import annotations

import ast
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Callable, Iterator, NamedTuple

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import testfiles  # noqa: E402

NEW_FILE = re.compile(r'^\+\+\+ (?:b/)?(.+?)\t?$')
HUNK = re.compile(r'^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@')
LINE_END = re.compile(r'\r\n|\r|\n')
SKIP_NEXT_LINE = re.compile(r'\s*#\s*mutants:\s*skip next line:\s*\S')
TEST_SECONDS = float(os.environ.get('MUTANT_TEST_SECONDS', '60'))
SLOW_SECONDS = float(os.environ.get('MUTANT_SLOW_SECONDS', '20'))  # a test file that takes longer unmutated is not one to judge a mutant by
SWAPS = {ast.Eq: ast.NotEq, ast.NotEq: ast.Eq, ast.Lt: ast.LtE, ast.LtE: ast.Lt, ast.Gt: ast.GtE, ast.GtE: ast.Gt,
         ast.In: ast.NotIn, ast.NotIn: ast.In, ast.Is: ast.IsNot, ast.IsNot: ast.Is}
ARITHMETIC = {ast.Add: ast.Sub, ast.Sub: ast.Add}


class Mutant(NamedTuple):
    path: str
    line: int
    what: str
    apply: Callable[[ast.Module], None]  # edits a fresh parse of the file, in place


def added_lines(diff: str) -> dict[str, set[int]]:
    """The lines a `git diff -U0` adds to each Python file, by number in the new file."""
    found: dict[str, set[int]] = {}
    path: str | None = None
    for row in diff.split('\n'):
        header = NEW_FILE.match(row)
        if header:
            path = header.group(1)
            continue
        hunk = HUNK.match(row)
        if hunk and path and path.endswith('.py'):
            first, count = int(hunk.group(1)), int(hunk.group(2) or '1')
            if count:
                found.setdefault(path, set()).update(range(first, first + count))
    return found


def nodes_in_order(tree: ast.Module) -> list[ast.AST]:
    return list(ast.walk(tree))


def index_of(tree: ast.Module, node: ast.AST) -> int:
    return nodes_in_order(tree).index(node)


def edit_at(index: int, change: Callable[[ast.AST], None]) -> Callable[[ast.Module], None]:
    """An edit of the node that stands at `index` in the walk of the parse: a fresh parse walks in the same order."""
    def apply(tree: ast.Module) -> None:
        change(nodes_in_order(tree)[index])
    return apply


def replace_at(index: int, build: Callable[[ast.AST], ast.AST]) -> Callable[[ast.Module], None]:
    """An edit that puts `build(node)` where the node at `index` stood, in its parent."""
    def apply(tree: ast.Module) -> None:
        nodes = nodes_in_order(tree)
        target = nodes[index]
        for parent in nodes:
            for name, child in ast.iter_fields(parent):
                if child is target:
                    setattr(parent, name, build(target))
                elif isinstance(child, list) and any(item is target for item in child):
                    child[:] = [build(target) if item is target else item for item in child]
    return apply


def sites(tree: ast.Module, path: str, lines: set[int]) -> Iterator[Mutant]:
    for index, node in enumerate(nodes_in_order(tree)):
        line = getattr(node, 'lineno', None)
        if line not in lines:
            continue
        yield from mutants_of(node, index, path, line)


def mutants_of(node: ast.AST, index: int, path: str, line: int) -> Iterator[Mutant]:
    def make(what: str, change: Callable[[ast.AST], None]) -> Mutant:
        return Mutant(path, line, what, edit_at(index, change))

    if isinstance(node, ast.Compare):
        for at, operator in enumerate(node.ops):
            if type(operator) in SWAPS:
                yield make(f'`{type(operator).__name__}` for `{SWAPS[type(operator)].__name__}`', lambda n, at=at: n.ops.__setitem__(at, SWAPS[type(n.ops[at])]()))
    elif isinstance(node, ast.BoolOp):
        other = ast.Or if isinstance(node.op, ast.And) else ast.And
        yield make(f'`{type(node.op).__name__}` for `{other.__name__}`', lambda n, other=other: setattr(n, 'op', other()))
    elif isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
        yield Mutant(path, line, '`not` taken out', replace_at(index, lambda n: n.operand))
    elif isinstance(node, ast.BinOp) and type(node.op) in ARITHMETIC:
        yield make(f'`{type(node.op).__name__}` for `{ARITHMETIC[type(node.op)].__name__}`', lambda n: setattr(n, 'op', ARITHMETIC[type(n.op)]()))
    elif isinstance(node, ast.Constant):
        yield from constant_mutants(node, make)
    elif isinstance(node, ast.If):
        yield make('condition negated', lambda n: setattr(n, 'test', ast.UnaryOp(ast.Not(), n.test)))
    elif isinstance(node, ast.Return) and node.value is not None and not isinstance(node.value, ast.Constant):
        yield make('returned value put to `None`', lambda n: setattr(n, 'value', ast.Constant(None)))
    elif isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
        yield make('call taken out', lambda n: _make_pass(n))


def constant_mutants(node: ast.Constant, make: Callable[[str, Callable[[ast.AST], None]], Mutant]) -> Iterator[Mutant]:
    value = node.value
    if isinstance(value, bool):
        yield make(f'`{value}` for `{not value}`', lambda n: setattr(n, 'value', not n.value))
    elif isinstance(value, int):
        yield make(f'`{value}` for `{value + 1}`', lambda n: setattr(n, 'value', n.value + 1))


def _make_pass(node: ast.Expr) -> None:
    node.value = ast.Constant(None)


def parse(path: Path) -> ast.Module:
    return ast.parse(path.read_text(encoding='utf-8'))


def skipped_lines(source: str) -> set[int]:
    """The numbers of the lines that a `# mutants: skip next line: <why>` comment right above leaves out."""
    # Lines end as Python's own parser ends them (\n, \r\n, \r), which `str.splitlines` does not: it also splits at U+2028, U+2029, form feed and others that a string or a
    # regular expression of a script may hold, and every number after one would be too high.
    return {number + 1 for number, text in enumerate(LINE_END.split(source), start=1) if SKIP_NEXT_LINE.match(text)}


def mutants_of_diff(diff: str, config: dict) -> list[Mutant]:
    found: list[Mutant] = []
    for path, lines in sorted(added_lines(diff).items()):
        if testfiles.is_test_file(path, config) or not (ROOT / path).is_file():
            continue
        kept = lines - skipped_lines((ROOT / path).read_text(encoding='utf-8'))
        found += list(sites(parse(ROOT / path), path, kept))
    return found


def tests_naming(path: str) -> list[str]:
    """The Python tests of `scripts/test/` that name the file by its module name, as a word."""
    stem = Path(path).stem
    word = re.compile(rf'(?<![A-Za-z0-9_]){re.escape(stem)}(?![A-Za-z0-9_])')
    return sorted(test.name for test in (ROOT / 'scripts' / 'test').glob('test_*.py') if word.search(test.read_text(encoding='utf-8', errors='replace')))


class Suite(NamedTuple):
    """The tests that judge the mutants of one file: those that pass and are quick unmutated, those left out as slow, and those that fail unmutated."""

    kept: list[str]
    slow: list[str]
    broken: list[str]


def suite_for(path: str) -> Suite:
    kept: list[str] = []
    slow: list[str] = []
    broken: list[str] = []
    for name in tests_naming(path):
        started = time.monotonic()
        passed = run_tests([name])
        took = time.monotonic() - started
        (slow if took > SLOW_SECONDS else kept if passed else broken).append(name)
    return Suite(kept, slow, broken)


def run_tests(tests: list[str]) -> bool:
    """Whether every one of the tests passes, each as its own process (a hang counts as a failure after TEST_SECONDS)."""
    for name in tests:
        try:
            done = subprocess.run([sys.executable, '-I', '-B', '-m', 'unittest', 'discover', '-s', 'scripts/test', '-p', name], cwd=ROOT,
                                  capture_output=True, timeout=TEST_SECONDS)
        except subprocess.TimeoutExpired:
            return False
        if done.returncode != 0:
            return False
    return True


class Outcome(NamedTuple):
    mutant: Mutant
    result: str  # caught | survived | not judged
    seconds: float


def judge(mutant: Mutant, original: str, tests: list[str]) -> Outcome:
    started = time.monotonic()
    if not tests:
        return Outcome(mutant, 'not judged', 0.0)
    target = ROOT / mutant.path
    tree = ast.parse(original)
    mutant.apply(tree)
    ast.fix_missing_locations(tree)
    try:
        target.write_text(ast.unparse(tree) + '\n', encoding='utf-8')
        passed = run_tests(tests)
    finally:
        target.write_text(original, encoding='utf-8')
    return Outcome(mutant, 'survived' if passed else 'caught', time.monotonic() - started)


def summary(outcomes: list[Outcome], suites: dict[str, Suite], left: int) -> str:
    count = {kind: sum(1 for outcome in outcomes if outcome.result == kind) for kind in ('caught', 'survived', 'not judged')}
    lines = ['### Mutation testing of the Python lines changed', '',
             f'{len(outcomes)} mutants ({count["caught"]} caught, {count["survived"]} survived, {count["not judged"]} not judged: no test judges their file).']
    if left:
        lines += ['', f'**Not judged in time:** {left} mutants.']
    for path, suite in sorted(suites.items()):
        if suite.broken:
            lines += ['', f'**Fail before any mutant, so not used for `{path}`:** ' + ', '.join(f'`{name}`' for name in suite.broken)]
        if suite.slow:
            lines += ['', f'**Left out as too slow (over {SLOW_SECONDS:g} s) for `{path}`:** ' + ', '.join(f'`{name}`' for name in suite.slow)]
    survivors = [outcome for outcome in outcomes if outcome.result == 'survived']
    if survivors:
        lines += ['', '**Survived** (no kept test that names the file failed):', ''] + [f'- `{o.mutant.path}:{o.mutant.line}`: {o.mutant.what}' for o in survivors]
    unjudged = sorted({o.mutant.path for o in outcomes if o.result == 'not judged'})
    if unjudged:
        lines += ['', 'No kept test names these files: ' + ', '.join(f'`{path}`' for path in unjudged)]
    return '\n'.join(lines)


def run(diff: str, limit: float) -> tuple[str, bool]:
    config = json.loads((ROOT / '.github' / 'test-files.json').read_text(encoding='utf-8'))
    planned = mutants_of_diff(diff, config)
    started = time.monotonic()
    suites: dict[str, Suite] = {}
    originals: dict[str, str] = {}
    outcomes: list[Outcome] = []
    for position, mutant in enumerate(planned):
        if time.monotonic() - started > limit:
            return summary(outcomes, suites, len(planned) - position), any(o.result == 'survived' for o in outcomes)
        if mutant.path not in suites:
            suites[mutant.path] = suite_for(mutant.path)
            originals[mutant.path] = (ROOT / mutant.path).read_text(encoding='utf-8')
        outcomes.append(judge(mutant, originals[mutant.path], suites[mutant.path].kept))
    return summary(outcomes, suites, 0), any(o.result == 'survived' for o in outcomes)


def main(argv: list[str]) -> int:
    if len(argv) < 3 or argv[1] not in ('list', 'run'):
        print(__doc__, file=sys.stderr)
        return 2
    diff = Path(argv[2]).read_text(encoding='utf-8')
    if argv[1] == 'list':
        config = json.loads((ROOT / '.github' / 'test-files.json').read_text(encoding='utf-8'))
        for mutant in mutants_of_diff(diff, config):
            print(f'{mutant.path}:{mutant.line}: {mutant.what}')
        return 0
    limit = float(argv[argv.index('--limit') + 1]) if '--limit' in argv else 1200.0
    text, survived = run(diff, limit)
    print(text)
    return 1 if survived and os.environ.get('MUTANTS_BLOCKING') == '1' else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
