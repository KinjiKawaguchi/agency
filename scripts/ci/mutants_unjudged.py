#!/usr/bin/env python3
"""The added lines of a change that no mutant is made of (agency#1910).

The mutation run judges only what cargo-mutants makes mutants of, and it makes none of a function under `mutants::skip`, however that is
spelled (`cfg_attr(miri, mutants/**/::skip)`, an `impl` or a `mod` that carries it further up than a hunk shows). A decision written there
passes every leg with nothing having judged it. Instead of reading the source for the spellings, this asks cargo-mutants itself: of the
added lines outside the test files, each must lie in the span of a mutant it lists for the change (`cargo mutants --list --json --in-diff`),
or in the span of the function that mutant belongs to, which takes in the signature and the closing brace. An added line that no mutant's
span takes in is one the mutation run will not hold a test to.

    mutants_unjudged.py <diff> <list.json> [<config>]

    <diff>       the change, as `git diff` writes it: the same file cargo-mutants was given as `--in-diff`
    <list.json>  what `cargo mutants --list --json --in-diff <diff>` printed
    <config>     the machine-ready configuration, for the files that are tests (default: .github/machine-ready.json)

It prints `path:line: text` for each such line and exits 1; it exits 0 when there is none, and 2 for an input it cannot read (an answer it
cannot give is not guessed). A blank line and a line that is only a `//` comment are not code and are left out. What it does not take in is
a line outside every function (a `use`, a `struct`, an `impl` header, an attribute): those go to a reviewer too, as the safe side.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import machine_ready  # noqa: E402  (the one definition of which files are tests)

HUNK_START = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)")
NEW_FILE = re.compile(r"^\+\+\+ (?:b/)?(.+)$")


class Added(NamedTuple):
    path: str
    line: int
    text: str


def added_lines(diff: str) -> list[Added]:
    """Every line the diff adds to a Rust file, with its line number in the new file."""
    found: list[Added] = []
    path: str | None = None
    number = 0
    in_hunk = False
    for row in diff.splitlines():
        if row.startswith("diff --git "):
            path, in_hunk = None, False
        elif not in_hunk and (header := NEW_FILE.match(row)):
            path = header.group(1)
        elif start := HUNK_START.match(row):
            number, in_hunk = int(start.group(1)), True
        elif in_hunk and row.startswith("+"):
            if path is not None and path.endswith(".rs"):
                found.append(Added(path, number, row[1:]))
            number += 1
        elif in_hunk and row.startswith(" "):
            number += 1
    return found


def spans_by_file(mutants: list[dict]) -> dict[str, list[tuple[int, int]]]:
    """The lines each mutant's own span and its function's span take in, by file."""
    spans: dict[str, list[tuple[int, int]]] = {}
    for mutant in mutants:
        wanted = [mutant["span"], *([mutant["function"]["span"]] if mutant.get("function") else [])]
        spans.setdefault(mutant["file"], []).extend((span["start"]["line"], span["end"]["line"]) for span in wanted)
    return spans


def is_code(text: str) -> bool:
    stripped = text.strip()
    return bool(stripped) and not stripped.startswith("//")


def unjudged(diff: str, mutants: list[dict], config: dict) -> list[Added]:
    spans = spans_by_file(mutants)
    return [
        added
        for added in added_lines(diff)
        if is_code(added.text)
        and not machine_ready.is_test_file(added.path, config)
        and not any(first <= added.line <= last for first, last in spans.get(added.path, []))
    ]


def main(argv: list[str]) -> int:
    if len(argv) not in (3, 4):
        print(__doc__, file=sys.stderr)
        return 2
    root = Path(__file__).resolve().parents[2]
    try:
        diff = Path(argv[1]).read_text()
        mutants = json.loads(Path(argv[2]).read_text())
        if not isinstance(mutants, list):
            raise ValueError("the listing is not a list of mutants")
        config = json.loads(Path(argv[3] if len(argv) == 4 else root / ".github" / "machine-ready.json").read_text())
        found = unjudged(diff, mutants, config)
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"mutants_unjudged: cannot read the input: {error!r}", file=sys.stderr)
        return 2
    for added in found:
        print(f"{added.path}:{added.line}: {added.text.strip()[:100]}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
