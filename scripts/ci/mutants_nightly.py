#!/usr/bin/env python3
"""What the nightly run of the Rust mutants judges, and what it leaves for the next night (agency#3083).

The shards of a pull request waited for the three runners of the mutation pool for longer than the pull request's own checks take, so the mutants
of the Rust lines that `main` changes are judged once a night instead (.github/workflows/mutation-nightly.yml). The pool holds a budget of mutants a
night (700, 100 of them for the web client), so this orders the changed files and takes them while the budget lasts.

    mutants_nightly.py diffs   --repo DIR --head SHA --state FILE --first-since SHA --out DIR
    mutants_nightly.py choose  --files FILE --listed FILE --diff FILE --budget N --out DIR
    mutants_nightly.py state   --selection FILE --head SHA --shards DIR... --out FILE

The state is one small file kept as an artifact of the last run: `{"head": <the commit judged up to>, "pending": {<file>: <the commit its changes are
judged from>}}`. A file the budget or a shard's time limit left is `pending` with its old base, so the next night judges all of its changes since then, and
before the files that changed since: within a tier the older change goes first.

Order, the first tier first: the protocol crate (keys, signatures, envelopes, succession); the state and the keys of the core (the files that hold the
models and any file whose path names a key, a signature, an admission or an authentication); the rest of the core; the node; the adapters; the others.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

# The files of agency-core that the TLA+ models of the held owner change and of a seat's claim stand for, and the one that decides who may read.
STATE_FILES = frozenset({'owner_changes.rs', 'pending_root.rs', 'claims.rs', 'read_auth.rs'})
KEY_WORDS = re.compile(r'key|sign|admission|auth', re.IGNORECASE)
TIER_NAMES = (
    'the protocol crate', 'the state and the keys of the core', 'the rest of the core', 'the node', 'the adapters', 'the other Rust files',
)


def tier_of(path: str) -> int:
    """1 to 6: the lower the number, the sooner the file is judged."""
    if path.startswith('crates/agency-proto/'):
        return 1
    if path.startswith('crates/agency-core/'):
        name = path.rpartition('/')[2]
        return 2 if name in STATE_FILES or KEY_WORDS.search(path.removeprefix('crates/agency-core/')) else 3
    if path.startswith('crates/agency-node/'):
        return 4
    if path.startswith('crates/agency-adapters/'):
        return 5
    return 6


def split_diff(text: str) -> dict[str, str]:
    """The chunks of a diff of several files by the name each file has now, in the order they come."""
    chunks: dict[str, str] = {}
    current: str | None = None
    for line in text.splitlines(keepends=True):
        if line.startswith('diff --git '):
            current = line.rstrip('\n').partition(' b/')[2]
            chunks[current] = ''
        if current is not None:
            chunks[current] += line
    return chunks


def read_state(path: str) -> dict:
    """The state of the last run, or an empty one when there is no file (the first night)."""
    if not path or not Path(path).is_file():
        return {'head': None, 'pending': {}}
    state = json.loads(Path(path).read_text(encoding='utf-8'))
    return {'head': state.get('head'), 'pending': dict(state.get('pending') or {})}


def order(counts: dict[str, int], ages: dict[str, int]) -> list[str]:
    """The files with mutants, in the order they are judged: tier, then the older change, then the name."""
    return sorted((path for path, count in counts.items() if count > 0), key=lambda path: (tier_of(path), ages.get(path, 0), path))


def choose(counts: dict[str, int], ages: dict[str, int], budget: int) -> tuple[list[str], list[str]]:
    """(the files taken, the files left with mutants). A file is taken whole while it fits in what is left of the budget; one larger than the whole budget is taken
    alone when it is the first, so that it is not left for ever. A file that does not fit is left and the next one is tried."""
    taken: list[str] = []
    left: list[str] = []
    used = 0
    for path in order(counts, ages):
        count = counts[path]
        if used + count <= budget or not taken:
            taken.append(path)
            used += count
        else:
            left.append(path)
    return taken, left


def mutants_by_file(listed: list[dict]) -> dict[str, int]:
    """How many mutants `cargo mutants --list --json` made for each file."""
    counts: dict[str, int] = {}
    for mutant in listed:
        counts[mutant['file']] = counts.get(mutant['file'], 0) + 1
    return counts


def git(repo: str, *args: str) -> str:
    return subprocess.run(['git', '-C', repo, '-c', 'core.quotePath=false', *args], check=True, capture_output=True, text=True).stdout


def command_diffs(arguments: argparse.Namespace) -> int:
    """The diff of each Rust file from the commit its changes are judged from, and those commits: one diff for all of them."""
    state = read_state(arguments.state)
    since = state['head'] or arguments.first_since
    changed = set(git(arguments.repo, 'diff', '--name-only', '--no-renames', f'{since}..{arguments.head}', '--', '*.rs').split('\n')) - {''}
    files = changed | set(state['pending'])
    out = Path(arguments.out)
    out.mkdir(parents=True, exist_ok=True)
    combined, bases = '', {}
    for path in sorted(files):
        base = state['pending'].get(path, since)
        text = git(arguments.repo, 'diff', '--no-color', '--no-renames', f'{base}..{arguments.head}', '--', path)
        if not text:
            continue
        combined += text
        bases[path] = {'base': base, 'age': int(git(arguments.repo, 'show', '-s', '--format=%ct', base).strip())}
    (out / 'combined.diff').write_text(combined, encoding='utf-8')
    (out / 'files.json').write_text(json.dumps(bases), encoding='utf-8')
    print(f'base={since}')
    return 0


def tier_table(counts: dict[str, int], taken: list[str], left: list[str]) -> str:
    rows = ['| tier | judged | left for the next night |', '| --- | --- | --- |']
    for number, name in enumerate(TIER_NAMES, start=1):
        judged = sum(counts[path] for path in taken if tier_of(path) == number)
        later = sum(counts[path] for path in left if tier_of(path) == number)
        if judged or later:
            rows.append(f'| {number}. {name} | {judged} mutants | {later} mutants |')
    return '\n'.join(rows)


def command_choose(arguments: argparse.Namespace) -> int:
    files = json.loads(Path(arguments.files).read_text(encoding='utf-8'))
    counts = mutants_by_file(json.loads(Path(arguments.listed).read_text(encoding='utf-8') or '[]'))
    counts = {path: count for path, count in counts.items() if path in files}
    ages = {path: info['age'] for path, info in files.items()}
    taken, left = choose(counts, ages, arguments.budget)
    chunks = split_diff(Path(arguments.diff).read_text(encoding='utf-8'))
    out = Path(arguments.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / 'judged.diff').write_text(''.join(chunks[path] for path in taken if path in chunks), encoding='utf-8')
    selection = {'taken': taken, 'left': {path: files[path]['base'] for path in left}, 'counts': counts, 'budget': arguments.budget}
    (out / 'selection.json').write_text(json.dumps(selection), encoding='utf-8')
    total = sum(counts[path] for path in taken)
    print(f'### Mutants of the night: {total} of the {sum(counts.values())} that the Rust lines changed since the last run make (budget {arguments.budget})\n')
    print(tier_table(counts, taken, left))
    if left:
        print('\nFiles left for the next night, before the files that change then:\n')
        print('\n'.join(f'- `{path}` ({counts[path]} mutants)' for path in left))
    return 0


def mutant_file(name: str) -> str:
    """The file a mutant's name starts with (`path:line:column: replace ...`)."""
    return name.partition(':')[0]


def answered_by_file(shards: list[Path]) -> dict[str, int]:
    """How many mutants of each file the shards gave an answer for. A mutant the second pass had no time for (`Unconfirmed`) and one a shard never reached have none."""
    answered: dict[str, int] = {}
    for shard in shards:
        outcomes_file = shard / 'outcomes.json'
        if not outcomes_file.is_file():
            continue
        for outcome in json.loads(outcomes_file.read_text(encoding='utf-8')).get('outcomes', []):
            scenario = outcome.get('scenario')
            if isinstance(scenario, dict) and outcome.get('summary') != 'Unconfirmed':
                file = mutant_file(scenario['Mutant']['name'])
                answered[file] = answered.get(file, 0) + 1
    return answered


def next_pending(selection: dict, files: dict, answered: dict[str, int]) -> dict[str, str]:
    """The files the next night judges from their old base: the ones the budget left, and each one taken whose mutants were not all answered (a shard that did not
    run or ran out of time leaves its files here)."""
    pending = dict(selection['left'])
    for path in selection['taken']:
        if answered.get(path, 0) < selection['counts'][path]:
            pending[path] = files[path]['base']
    return pending


def command_state(arguments: argparse.Namespace) -> int:
    selection = json.loads(Path(arguments.selection).read_text(encoding='utf-8'))
    files = json.loads(Path(arguments.files).read_text(encoding='utf-8'))
    pending = next_pending(selection, files, answered_by_file(list(map(Path, arguments.shards))))
    Path(arguments.out).write_text(json.dumps({'head': arguments.head, 'pending': pending}, sort_keys=True), encoding='utf-8')
    print(f'{len(pending)} files are left for the next night')
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest='command', required=True)
    diffs = commands.add_parser('diffs')
    diffs.add_argument('--repo', default='.')
    diffs.add_argument('--head', required=True)
    diffs.add_argument('--state', default='')
    diffs.add_argument('--first-since', required=True)
    diffs.add_argument('--out', required=True)
    pick = commands.add_parser('choose')
    pick.add_argument('--files', required=True)
    pick.add_argument('--listed', required=True)
    pick.add_argument('--diff', required=True)
    pick.add_argument('--budget', type=int, required=True)
    pick.add_argument('--out', required=True)
    state = commands.add_parser('state')
    state.add_argument('--selection', required=True)
    state.add_argument('--files', required=True)
    state.add_argument('--head', required=True)
    state.add_argument('--shards', nargs='*', default=[])
    state.add_argument('--out', required=True)
    arguments = parser.parse_args(argv)
    return {'diffs': command_diffs, 'choose': command_choose, 'state': command_state}[arguments.command](arguments)


if __name__ == '__main__':
    sys.exit(main())
