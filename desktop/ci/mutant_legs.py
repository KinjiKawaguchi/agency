"""What the deciding-line mutant scripts share: which leg runs a case, and which test targets hold the test a case names.

A script's cases are split among the legs of its job by their order: with `MUTANTS_SHARD=k/n`, leg k runs the cases whose place in the
script, counted from 1, leaves k when divided by n (n, for k = n), so the legs together run every case once. Without it, one leg runs
them all.

A case's test is run from the targets that list a test whose full name holds the case's filter, the tests cargo's filter would run
from every target: a change of a source then builds those targets alone, not every test binary and doc test of the package.

With `MUTANTS_DRY_RUN=1` a script changes nothing and builds nothing: it says the cases its leg would run, for test_mutant_legs.py.
"""
from __future__ import annotations

import os
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
IS_DRY_RUN = os.environ.get("MUTANTS_DRY_RUN") == "1"


def shard(value: str | None) -> tuple[int, int]:
    """This leg and the number of legs, from `MUTANTS_SHARD` ("k/n"); one leg of one without it."""
    if not value:
        return 1, 1
    match = re.fullmatch(r"([1-9][0-9]*)/([1-9][0-9]*)", value)
    assert match, ("MUTANTS_SHARD is k/n", value)
    leg, legs = int(match[1]), int(match[2])
    assert leg <= legs, ("MUTANTS_SHARD names a leg of its job", value)
    return leg, legs


LEG, LEGS = shard(os.environ.get("MUTANTS_SHARD"))
_seen = 0


def picked(name: str) -> bool:
    """Whether this leg runs the next case of the script; a dry run says the case instead of running it."""
    global _seen
    _seen += 1
    mine = _seen % LEGS == LEG % LEGS
    if mine and IS_DRY_RUN:
        print(f"CASE {name}", flush=True)
    return mine and not IS_DRY_RUN


# `Running unittests src/lib.rs (...)`, `Running unittests src/main.rs (...)`, `Running tests/adapter.rs (...)`
_RUNNING = re.compile(r"^\s*Running (?:unittests )?(\S+) \(")
_listed: dict[str, dict[tuple[str, ...], list[str]]] = {}


def target_of(path: str) -> tuple[str, ...]:
    """The cargo arguments that pick the target a `Running` line names."""
    if path == "src/lib.rs":
        return ("--lib",)
    if path == "src/main.rs" or path.startswith("src/bin/"):
        return ("--bins",)
    match = re.fullmatch(r"tests/([^/]+?)(?:\.rs|/main\.rs)", path)
    assert match, ("a test target cargo names", path)
    return ("--test", match[1])


def tests_by_target(package: str) -> dict[tuple[str, ...], list[str]]:
    """Every test of the package by its target, as the test binaries list them (the build is the one the mutants start from)."""
    if package not in _listed:
        result = subprocess.run(["cargo", "test", "--locked", "-p", package, "--lib", "--bins", "--tests", "--", "--list"],
                                cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        assert result.returncode == 0, (package, "its tests are listed", result.stdout)
        _listed[package] = parse_listing(result.stdout)
    return _listed[package]


def parse_listing(text: str) -> dict[tuple[str, ...], list[str]]:
    """The tests of each target in what `cargo test -- --list` prints."""
    listed: dict[tuple[str, ...], list[str]] = {}
    target: tuple[str, ...] | None = None
    for line in text.splitlines():
        running = _RUNNING.match(line)
        if running:
            target = target_of(running[1])
            listed.setdefault(target, [])
        elif target is not None and line.endswith(": test"):
            listed[target].append(line[: -len(": test")])
    return listed


def targets(package: str, test: str, exact: bool = False) -> list[str]:
    """The cargo arguments for the targets that hold a test the filter `test` picks; a case whose filter picks none stops the run."""
    found = [target for target, names in tests_by_target(package).items()
             if any(name == test if exact else test in name for name in names)]
    assert found, (package, "no test target holds a test named", test)
    return [word for target in found for word in target]
