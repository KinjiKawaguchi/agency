#!/usr/bin/env python3
"""A given list of Rust mutants, judged by the tests of the whole workspace on hosted runners (mutation-judge.yml, agency#4919).

    mutants_judge.py plan  --names FILE --shards N --out DIR
    mutants_judge.py merge --names FILE --shards DIR... --out DIR

The open issue of a crate lists mutants that survived the tests of their own crate and that the nightly run had no time to judge by the tests of the
whole workspace. On one machine that takes a day; this judges them in shards of at most six hours each.

`plan` reads the names, one per line, as `cargo mutants --list` writes them (`<file>:<line>:<column>: <change>`), and writes `options.txt`: a `--file`
for each file the names are in, then for each name a `--re` that matches the mutant of that file and that change at any line and column, since `main`
moves lines between the day a name was written and the day it is judged (two mutants of one change in one file are both judged). cargo-mutants 27.1.0
lets every `delete field` mutant through `--re` and `--exclude-re`, so without the `--file` options a run would judge those of the whole workspace too
(some 350, more than the shards have time for); with them, only those of the listed files come along. It prints the matrix of the shards, `0/N` to
`N-1/N`, with no more shards than names. A line that is not such a name is an error: a list read wrong would judge nothing and say nothing.

`merge` puts the shards' answers (each a folder with `mutants.json` and `outcomes.json`, scripts/ci/mutants-nightly-answers.sh) into one folder of the
same two files, as one cargo-mutants run writes them, and prints a summary: the count of each outcome, the mutants that survived or timed out, and the
names no shard answered (not made on this commit, or not reached in time).
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

NAME = re.compile(r'^(?P<file>[^:\s][^:]*\.rs):(?P<line>\d+):(?P<column>\d+): (?P<change>.+)$')
MOST_SHARDS = 40


def read_names(text: str) -> list[str]:
    """The names of the list, once each, in its order. Blank lines are left out; any other line that is not a name is an error."""
    names: list[str] = []
    for number, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        if not line:
            continue
        if not NAME.match(line):
            raise ValueError(f'line {number} is not a mutant name (<file>:<line>:<column>: <change>): {line!r}')
        if line not in names:
            names.append(line)
    return names


def pattern_of(name: str) -> str:
    """The regular expression of the mutant of the name's file and change, at any line and column."""
    found = NAME.match(name)
    assert found is not None
    return '^' + re.escape(found['file']) + r':\d+:\d+: ' + re.escape(found['change']) + '$'


def key_of(name: str) -> tuple[str, str]:
    found = NAME.match(name)
    assert found is not None
    return found['file'], found['change']


def shard_matrix(names: int, shards: int) -> list[str]:
    if not 1 <= shards <= MOST_SHARDS:
        raise ValueError(f'shards must be from 1 to {MOST_SHARDS}, not {shards}')
    count = max(1, min(shards, names))
    return [f'{index}/{count}' for index in range(count)]


def command_plan(arguments: argparse.Namespace) -> int:
    names = read_names(Path(arguments.names).read_text(encoding='utf-8'))
    if not names:
        print('The list names no mutant.', file=sys.stderr)
        return 1
    out = Path(arguments.out)
    out.mkdir(parents=True, exist_ok=True)
    files = list(dict.fromkeys(key_of(name)[0] for name in names))
    patterns = list(dict.fromkeys(pattern_of(name) for name in names))
    options = [f'--file\n{file}\n' for file in files] + [f'--re\n{pattern}\n' for pattern in patterns]
    (out / 'options.txt').write_text(''.join(options), encoding='utf-8')
    (out / 'names.txt').write_text(''.join(f'{name}\n' for name in names), encoding='utf-8')
    print(f'matrix={json.dumps(shard_matrix(len(names), arguments.shards))}')
    print(f'count={len(names)}')
    return 0


def merged(shards: list[Path]) -> tuple[list[dict], dict]:
    """The mutants every shard listed and the outcomes of their mutants, one list each, as one run writes them."""
    listed: list[dict] = []
    outcomes: list[dict] = []
    for shard in shards:
        mutants_file, outcomes_file = shard / 'mutants.json', shard / 'outcomes.json'
        if not (mutants_file.is_file() and outcomes_file.is_file()):
            continue
        listed.extend(json.loads(mutants_file.read_text(encoding='utf-8')))
        for outcome in json.loads(outcomes_file.read_text(encoding='utf-8')).get('outcomes', []):
            if isinstance(outcome.get('scenario'), dict):
                outcomes.append(outcome)
    counts: dict[str, int] = {}
    for outcome in outcomes:
        counts[outcome['summary']] = counts.get(outcome['summary'], 0) + 1
    document = {
        'outcomes': outcomes,
        'total_mutants': len(outcomes),
        'caught': counts.get('CaughtMutant', 0),
        'missed': counts.get('MissedMutant', 0),
        'timeout': counts.get('Timeout', 0),
        'unviable': counts.get('Unviable', 0),
    }
    return listed, document


def summary(names: list[str], document: dict) -> str:
    answered = {key_of(outcome['scenario']['Mutant']['name']) for outcome in document['outcomes']}
    unanswered = [name for name in names if key_of(name) not in answered]
    lines = [
        '### Mutants judged by the tests of the whole workspace',
        '',
        f"{len(names)} names asked; {document['total_mutants']} mutants judged: {document['caught']} caught, {document['missed']} survived, "
        f"{document['timeout']} timed out, {document['unviable']} did not compile.",
    ]
    for title, kind in (('Survivors', 'MissedMutant'), ('Timeouts', 'Timeout')):
        found = [outcome['scenario']['Mutant']['name'] for outcome in document['outcomes'] if outcome['summary'] == kind]
        if found:
            lines += ['', f'**{title}**:', ''] + [f'- `{name}`' for name in found]
    if unanswered:
        lines += ['', '**Not answered** (no such mutant on this commit, or its shard ran out of time):', ''] + [f'- `{name}`' for name in unanswered]
    return '\n'.join(lines) + '\n'


def command_merge(arguments: argparse.Namespace) -> int:
    names = read_names(Path(arguments.names).read_text(encoding='utf-8'))
    listed, document = merged([Path(shard) for shard in arguments.shards])
    out = Path(arguments.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / 'mutants.json').write_text(json.dumps(listed), encoding='utf-8')
    (out / 'outcomes.json').write_text(json.dumps(document), encoding='utf-8')
    print(summary(names, document), end='')
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest='command', required=True)
    plan = commands.add_parser('plan')
    plan.add_argument('--names', required=True)
    plan.add_argument('--shards', type=int, required=True)
    plan.add_argument('--out', required=True)
    merge = commands.add_parser('merge')
    merge.add_argument('--names', required=True)
    merge.add_argument('--shards', nargs='*', default=[])
    merge.add_argument('--out', required=True)
    arguments = parser.parse_args(argv)
    try:
        return command_plan(arguments) if arguments.command == 'plan' else command_merge(arguments)
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
