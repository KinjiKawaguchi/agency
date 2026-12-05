#!/usr/bin/env python3
"""The groups the Kani proofs of the protocol crate run in, one job each (agency#2484).

`scripts/ci/kani-groups.json` names the harnesses of each group, as `proofs::<file>::<function>`: a suffix of the harness's path, which `cargo kani --harness`
takes as a filter. The harnesses are one group, run on parallel threads in one job, so that the set-up and the compile are paid once (docs/proto-proofs.md); the
file can hold more groups, each a job of the matrix of `proto-kani.yml`.

  kani_groups.py check               fail unless the groups together name exactly the harnesses written in the crate, each once
  kani_groups.py harness-args GROUP  the arguments of cargo kani that select the group, one to a line
  kani_groups.py verified GROUP      read the output of cargo kani on stdin (one thread or several, `-j`); fail unless it checked and verified exactly the harnesses of the group, each once
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / 'crates' / 'agency-proto' / 'src'
GROUPS = ROOT / 'scripts' / 'ci' / 'kani-groups.json'

PROOF = re.compile(r'^\s*#\[kani::proof\w*')
FUNCTION = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)')
# `Checking harness keys::proofs::<module>::<function>...`, which a run on several threads (`-j`) prefixes with `Thread N: `.
CHECKED = re.compile(r'^(?:Thread \d+: )?Checking harness (\S+?)\.\.\.$', re.MULTILINE)
SUMMARY = re.compile(r'Complete - (\d+) successfully verified harnesses, (\d+) failures, (\d+) total')


def module_of(path: Path, sources: Path) -> str:
    """The modules a file stands for, from the crate's source folder: `proofs/succession.rs` is `proofs::succession`, `proofs/mod.rs` is `proofs`."""
    parts = list(path.relative_to(sources).with_suffix('').parts)
    return '::'.join(parts[:-1] if parts[-1] == 'mod' else parts)


def harnesses_in(text: str) -> list[str]:
    """The functions that follow a `#[kani::proof...]` attribute, in order."""
    found, is_marked = [], False
    for line in text.splitlines():
        if PROOF.match(line):
            is_marked = True
            continue
        named = FUNCTION.match(line)
        if is_marked and named:
            found.append(named.group(1))
            is_marked = False
    return found


def harnesses_of(sources: Path = SOURCES) -> list[str]:
    """Every harness the crate writes, as `<module>::<function>`."""
    return sorted(f'{module_of(path, sources)}::{name}' for path in sources.rglob('*.rs') for name in harnesses_in(path.read_text()))


def groups_of(path: Path = GROUPS) -> dict[str, list[str]]:
    return json.loads(path.read_text())['groups']


def problems(groups: dict[str, list[str]], written: list[str]) -> list[str]:
    """What is wrong with the groups: a harness in none or in two, a name that is no harness, a name that selects another harness too, an empty group."""
    named = [harness for members in groups.values() for harness in members]
    found = [f'a harness no group names, so it would not run: {harness}' for harness in written if harness not in named]
    found += [f'named by no harness of the crate: {harness}' for harness in sorted(set(named) - set(written))]
    found += [f'named more than once: {harness}' for harness in sorted({one for one in named if named.count(one) > 1})]
    found += [f'group {group} has no harness' for group, members in groups.items() if not members]
    # `--harness` is a substring of the path: a name that is part of another harness's would select both.
    found += [f'{one} also selects {other}' for one in sorted(set(named)) for other in sorted(set(written)) if one != other and one in other]
    return found


def verified_problems(output: str, expected: list[str]) -> list[str]:
    """What is wrong with a run's output: no summary, a failure, or not exactly the harnesses the group names (each checked once, whatever the thread)."""
    summary = SUMMARY.search(output)
    if summary is None:
        return ['the output has no summary line ("Complete - N successfully verified harnesses ...")']
    passed, failed, total = (int(number) for number in summary.groups())
    if failed != 0 or passed != total:
        return [f'{failed} of {total} harnesses failed']
    checked = CHECKED.findall(output)
    found = [f'not checked: {harness}' for harness in expected if sum(path.endswith(f'::{harness}') for path in checked) != 1]
    found += [f'checked, and the group does not name it: {path}' for path in checked if not any(path.endswith(f'::{harness}') for harness in expected)]
    if total != len(expected):
        found.append(f'verified {total} harnesses, the group names {len(expected)}')
    return found


def main(arguments: list[str]) -> int:
    command, *rest = arguments or ['']
    groups = groups_of()
    if command == 'check' and not rest:
        found = problems(groups, harnesses_of())
        for line in found:
            print(f'kani-groups.json: {line}', file=sys.stderr)
        return 1 if found else 0
    if command in ('harness-args', 'verified') and len(rest) == 1 and rest[0] in groups:
        if command == 'harness-args':
            print('\n'.join(argument for harness in groups[rest[0]] for argument in ('--harness', harness)))
            return 0
        found = verified_problems(sys.stdin.read(), groups[rest[0]])
        for line in found:
            print(f'group {rest[0]}: {line}', file=sys.stderr)
        return 1 if found else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
