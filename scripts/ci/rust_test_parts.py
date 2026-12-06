#!/usr/bin/env python3
"""The parts the tests of the Rust workspace run in, one job of rust.yml each (agency#2506).

    rust_test_parts.py <part>      the arguments of `cargo nextest run` for that part, 1 to PARTS, on one line
    rust_test_parts.py check       compares the test targets read here with `cargo metadata` (needs cargo), and exits 1 if they differ

A part builds only the test binaries it runs: the build, not the run, is most of the tests' time (each binary of agency-node links the whole node),
and nextest's `--partition` would build every binary in every part. So the parts are made of cargo's own target selection:

- part 1 is the unit tests of every crate (`--lib --bins`) and every test target of the crates other than agency-node;
- the test targets of agency-node go to parts 2 to PARTS in turn, by name. They are three binaries, `node_0` to `node_2`, each holding the test files
  whose names hash to it (the crate agency-node-test-list, which pins a file to a part where the hash puts a very slow test in the part that ends
  last), and the few files that need a process of their own (`[[test]]` in agency-node's Cargo.toml).

A test target is chosen by its name (`--test NAME`), which selects it in every crate of the workspace that has one: a name two crates share is in one
part, with both of its binaries. The targets are read from the manifests and the `tests` folders by cargo's rules, so the script needs no
build and no cargo; `check` compares that reading with cargo's own in the job that has cargo.
"""
from __future__ import annotations

import glob
import json
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PARTS = 4
# The crate whose test binaries are split among the parts after the first.
SPLIT = 'agency-node'


def members(root: Path = ROOT) -> list[Path]:
    """The folders of the workspace's crates, as the root manifest's `members` names them."""
    patterns = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['members']
    return sorted(Path(folder) for pattern in patterns for folder in glob.glob(str(root / pattern)) if (Path(folder) / 'Cargo.toml').is_file())


def tests_of(crate: Path) -> set[str]:
    """The names of a crate's test targets: `tests/*.rs` and `tests/*/main.rs` unless `autotests = false`, and each `[[test]]`."""
    manifest = tomllib.loads((crate / 'Cargo.toml').read_text())
    names = {entry['name'] for entry in manifest.get('test', [])}
    if manifest.get('package', {}).get('autotests', True):
        names |= {path.stem for path in (crate / 'tests').glob('*.rs')}
        names |= {path.parent.name for path in (crate / 'tests').glob('*/main.rs')}
    return names


def targets(root: Path = ROOT) -> dict[str, set[str]]:
    """Each test target's name, with the crates that have one of that name."""
    found: dict[str, set[str]] = {}
    for crate in members(root):
        package = tomllib.loads((crate / 'Cargo.toml').read_text())['package']['name']
        for name in tests_of(crate):
            found.setdefault(name, set()).add(package)
    return found


def parts(found: dict[str, set[str]], count: int = PARTS) -> list[list[str]]:
    """The cargo arguments of each part, the first part first."""
    split = sorted(name for name, crates in found.items() if SPLIT in crates)
    rest = sorted(name for name, crates in found.items() if SPLIT not in crates)
    names: list[list[str]] = [rest] + [split[index::count - 1] for index in range(count - 1)]
    return [['--workspace'] + (['--lib', '--bins'] if index == 0 else []) + [word for name in group for word in ('--test', name)] for index, group in enumerate(names)]


def from_cargo() -> dict[str, set[str]]:
    """The test targets as `cargo metadata` reads them."""
    metadata = json.loads(subprocess.run(['cargo', 'metadata', '--no-deps', '--format-version', '1', '--locked'], cwd=ROOT, capture_output=True, text=True, check=True).stdout)
    found: dict[str, set[str]] = {}
    for package in metadata['packages']:
        for target in package['targets']:
            if 'test' in target['kind']:
                found.setdefault(target['name'], set()).add(package['name'])
    return found


def main(argv: list[str]) -> int:
    if argv == ['check']:
        read, cargo = targets(), from_cargo()
        if read == cargo:
            print(f'The {len(read)} test target names read from the manifests are the ones cargo reads.')
            return 0
        for name in sorted(read.keys() | cargo.keys()):
            if read.get(name) != cargo.get(name):
                print(f'{name}: read here in {sorted(read.get(name, ()))}, by cargo in {sorted(cargo.get(name, ()))}', file=sys.stderr)
        return 1
    if len(argv) == 1 and argv[0].isdigit() and 1 <= int(argv[0]) <= PARTS:
        print(' '.join(parts(targets())[int(argv[0]) - 1]))
        return 0
    print(f'usage: rust_test_parts.py <1 to {PARTS}> | check', file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
