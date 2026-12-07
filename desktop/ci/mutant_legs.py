"""What the deciding-line mutant scripts share: which leg runs a case, and which test targets hold the test a case names.

A script's cases are split among the legs of its job by their order: with `MUTANTS_SHARD=k/n`, leg k runs the cases whose place in the
script, counted from 1, leaves k when divided by n (n, for k = n), so the legs together run every case once. Without it, one leg runs
them all.

A case's test is run from the targets that list a test whose full name holds the case's filter, the tests cargo's filter would run
from every target: a change of a source then builds those targets alone, not every test binary and doc test of the package. The
targets and their binaries are cargo's JSON messages, and the tests each binary's terse list, the forms made for tools.

With `MUTANTS_DRY_RUN=1` a script changes nothing and builds nothing: it says the cases its leg would run, for test_mutant_legs.py.
"""
from __future__ import annotations

import json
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


_listed: dict[str, dict[tuple[str, ...], list[str]]] = {}


def test_binaries(messages: str) -> dict[tuple[str, ...], str]:
    """The cargo arguments that pick each test target, and its test binary, from `cargo test --no-run --message-format=json`."""
    binaries: dict[tuple[str, ...], str] = {}
    for line in messages.splitlines():
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message.get("executable") or not message["profile"]["test"]:
            continue
        kind, name = message["target"]["kind"][0], message["target"]["name"]
        if kind == "lib":
            binaries[("--lib",)] = message["executable"]
        elif kind in ("bin", "test"):
            binaries[(f"--{kind}", name)] = message["executable"]
    return binaries


def test_names(listing: str) -> list[str]:
    """The tests a test binary lists with `--list --format terse`."""
    return [line[: -len(": test")] for line in listing.splitlines() if line.endswith(": test")]


def tests_by_target(package: str) -> dict[tuple[str, ...], list[str]]:
    """Every test of the package by its target, as its test binaries list them (the build is the one the mutants start from)."""
    if package not in _listed:
        # `--tests` builds every target that has tests (the library, the binaries, the integration tests), whichever the package has.
        built = subprocess.run(["cargo", "test", "--locked", "-p", package, "--tests", "--no-run", "--message-format=json"],
                               cwd=ROOT, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        assert built.returncode == 0, (package, "its tests are built", built.stderr)
        listed = {}
        for target, binary in test_binaries(built.stdout).items():
            listing = subprocess.run([binary, "--list", "--format", "terse"], cwd=ROOT / "crates" / package, text=True,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            assert listing.returncode == 0, (package, target, listing.stdout)
            listed[target] = test_names(listing.stdout)
        print(f"{package}: {sum(map(len, listed.values()))} tests in {len(listed)} targets", flush=True)
        _listed[package] = listed
    return _listed[package]


def targets(package: str, test: str, exact: bool = False) -> list[str]:
    """The cargo arguments for the targets that hold a test the filter `test` picks; a case whose filter picks none stops the run."""
    found = [target for target, names in tests_by_target(package).items()
             if any(name == test if exact else test in name for name in names)]
    assert found, (package, "no test target holds a test named", test, {" ".join(target): len(names) for target, names in
                                                                        tests_by_target(package).items()})
    return [word for target in found for word in target]
