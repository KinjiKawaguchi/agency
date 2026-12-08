#!/usr/bin/env python3
"""The crates whose Kani proofs CI runs, and the groups they run in, one job each (agency#2484, agency#3701).

`scripts/ci/kani-groups.json` names each crate that holds harnesses (its folder, the arguments `cargo kani` builds it with, its groups) and the harnesses of
each group, as `<module>::<function>`: the harness's path in its crate, which `cargo kani --harness` takes as a filter. The harnesses of a group run on parallel
threads in one job, so that the set-up and the compile are paid once (docs/proto-proofs.md); each group is a job of the matrix of `proto-kani.yml`.

  kani_groups.py check               fail unless every tracked `#[kani::proof]` is in a crate the file names, and each crate's groups name exactly its harnesses, each once
  kani_groups.py harness-args GROUP  the arguments of cargo kani that build the group's crate and select the group, one to a line
  kani_groups.py verified GROUP      read the output of cargo kani on stdin (one thread or several, `-j`); fail unless it checked and verified exactly the harnesses of the group, each once
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / 'crates' / 'agency-proto' / 'src'
GROUPS = ROOT / 'scripts' / 'ci' / 'kani-groups.json'

PROOF = re.compile(r'^\s*#\[kani::proof\w*')
FUNCTION = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)')
# A module written inside a file (`mod proofs {`): its harnesses are in its path.
INLINE_MODULE = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{')
# What a brace in it does not count for: a line comment, a string, a character.
NOT_CODE = re.compile(r'//.*$|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'')
# `Checking harness keys::proofs::<module>::<function>...`, which a run on several threads (`-j`) prefixes with `Thread N: `.
CHECKED = re.compile(r'^(?:Thread \d+: )?Checking harness (\S+?)\.\.\.$', re.MULTILINE)
SUMMARY = re.compile(r'Complete - (\d+) successfully verified harnesses, (\d+) failures, (\d+) total')


def module_of(path: Path, sources: Path) -> str:
    """The modules a file stands for, from the crate's source folder: `proofs/succession.rs` is `proofs::succession`, `proofs/mod.rs` is `proofs`."""
    parts = list(path.relative_to(sources).with_suffix('').parts)
    return '::'.join(parts[:-1] if parts[-1] == 'mod' else parts)


def harnesses_in(text: str) -> list[str]:
    """The functions that follow a `#[kani::proof...]` attribute, in order, each in the path of the modules written around it in the file (`proofs::name`)."""
    found, is_marked, modules = [], False, []
    # mutants: skip next line: the depth is only compared with depths taken from it, so where it starts decides nothing
    depth = 0
    for line in text.splitlines():
        inline = INLINE_MODULE.match(line)
        if inline:
            modules.append((inline.group(1), depth))
        if PROOF.match(line):
            is_marked = True
        else:
            named = FUNCTION.match(line)
            if is_marked and named:
                found.append('::'.join([*(name for name, _ in modules), named.group(1)]))
                is_marked = False
        code = NOT_CODE.sub('', line)
        depth += code.count('{') - code.count('}')
        modules = [(name, opened) for name, opened in modules if depth > opened]
    return found


def harnesses_of(sources: Path = SOURCES) -> list[str]:
    """Every harness the crate writes, as `<module>::<function>`."""
    return sorted(f'{module_of(path, sources)}::{name}' for path in sources.rglob('*.rs') for name in harnesses_in(path.read_text()))


def groups_of(path: Path = GROUPS) -> dict[str, list[str]]:
    return json.loads(path.read_text())['groups']


def crates_of(path: Path = GROUPS) -> dict[str, dict]:
    """The crates whose harnesses CI runs, by folder: the arguments of `cargo kani` and the groups of each."""
    return json.loads(path.read_text())['crates']


def crate_of(file: str, root: Path = ROOT) -> str:
    """The folder of the crate a source file is in: the nearest folder above it with a `Cargo.toml`."""
    folder = Path(file).parent
    while folder != Path('.') and not (root / folder / 'Cargo.toml').is_file():
        folder = folder.parent
    return folder.as_posix()


def tracked_sources(root: Path = ROOT) -> list[str]:
    listed = subprocess.run(['git', '-C', str(root), 'ls-files', '-z', '--', '*.rs'], capture_output=True, check=True).stdout
    return sorted(name.decode() for name in listed.split(b'\0') if name)


def uncovered(files: list[str], crates: dict[str, dict], root: Path = ROOT) -> list[str]:
    """A file with a harness in a crate that no job runs: its proofs would never run."""
    return [f'a harness in a crate no Kani job runs ({crate_of(file, root)}): {file}' for file in files
            if crate_of(file, root) not in crates and harnesses_in((root / file).read_text(errors='ignore'))]


def crate_problems(crates: dict[str, dict], groups: dict[str, list[str]], root: Path = ROOT) -> list[str]:
    """Each crate's groups against its harnesses, and each group in exactly one crate."""
    owners = [group for crate in crates.values() for group in crate['groups']]
    found = [f'group {group} is in no crate' for group in groups if group not in owners]
    found += [f'group {group} is in more than one crate, or named by none' for group in sorted(set(owners)) if owners.count(group) != 1 or group not in groups]
    for folder, crate in crates.items():
        written = harnesses_of(root / folder / 'src')
        found += [f'{folder}: {line}' for line in problems({group: groups.get(group, []) for group in crate['groups']}, written)]
    return found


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


def is_path_of(path: str, harness: str) -> bool:
    """Whether Kani's path of a checked harness is the harness: the same path, or one with the crate's own modules before it."""
    return path == harness or path.endswith(f'::{harness}')


def verified_problems(output: str, expected: list[str]) -> list[str]:
    """What is wrong with a run's output: no summary, a failure, or not exactly the harnesses the group names (each checked once, whatever the thread)."""
    summary = SUMMARY.search(output)
    if summary is None:
        return ['the output has no summary line ("Complete - N successfully verified harnesses ...")']
    passed, failed, total = (int(number) for number in summary.groups())
    if failed != 0 or passed != total:
        return [f'{failed} of {total} harnesses failed']
    checked = CHECKED.findall(output)
    found = [f'not checked: {harness}' for harness in expected if sum(is_path_of(path, harness) for path in checked) != 1]
    found += [f'checked, and the group does not name it: {path}' for path in checked if not any(is_path_of(path, harness) for harness in expected)]
    if total != len(expected):
        found.append(f'verified {total} harnesses, the group names {len(expected)}')
    return found


def main(arguments: list[str]) -> int:
    command, *rest = arguments or ['']
    groups = groups_of()
    if command == 'check' and not rest:
        crates = crates_of()
        found = uncovered(tracked_sources(), crates) + crate_problems(crates, groups)
        for line in found:
            print(f'kani-groups.json: {line}', file=sys.stderr)
        return 1 if found else 0
    if command in ('harness-args', 'verified') and len(rest) == 1 and rest[0] in groups:
        if command == 'harness-args':
            crate = next(crate for crate in crates_of().values() if rest[0] in crate['groups'])
            print('\n'.join([*crate['arguments'], *(argument for harness in groups[rest[0]] for argument in ('--harness', harness))]))
            return 0
        found = verified_problems(sys.stdin.read(), groups[rest[0]])
        for line in found:
            print(f'group {rest[0]}: {line}', file=sys.stderr)
        return 1 if found else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
