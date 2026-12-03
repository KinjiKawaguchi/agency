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
cannot give is not guessed): a listing that is not one, a source file it cannot read, and a file name that git still writes in quotes (the
diff is made with `core.quotePath=false`, which leaves those with a quote, a tab or a newline in them). It reads the sources of the changed
files from the working tree, so it runs in the checkout of the change. A function or `macro_rules!` written inside the body of another
function counts only when it has mutants of its own: the outer function's mutant spans it, but cargo-mutants makes none of a nested
function under `mutants::skip` or of a macro's body.

A blank line and a line that is only a `//` comment are not code and are left out. What it does not take in is a line outside every function
(a `use`, a `struct`, an `impl` header, an attribute): those go to a reviewer too, as the safe side.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path
from typing import Callable, NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import machine_ready  # noqa: E402  (the one definition of which files are tests)
import rust_nesting  # noqa: E402  (where the functions and macros inside another one are)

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
    for row in diff.split("\n"):  # git counts lines by \n alone: splitlines() also cuts at \r, \x0b, \x0c, \x85 and more
        if row.startswith("diff --git "):
            path, in_hunk = None, False
        elif not in_hunk and (header := NEW_FILE.match(row)):
            # Git ends the name with a tab when it holds a space, and writes it in quotes when it holds a character it escapes.
            path = header.group(1).rstrip("\t")
            if path.startswith('"'):
                raise ValueError(f"a file name that git writes in quotes: {path}")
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


def own_functions(mutants: list[dict]) -> dict[str, set[tuple[str, int]]]:
    """For each file, the functions cargo-mutants made mutants of: (name, the line their body closes on)."""
    owned: dict[str, set[tuple[str, int]]] = {}
    for mutant in mutants:
        if mutant.get("function"):
            owned.setdefault(mutant["file"], set()).add((mutant["function"]["function_name"], mutant["function"]["span"]["end"]["line"]))
    return owned


def innermost(items: list[rust_nesting.Item], line: int) -> rust_nesting.Item | None:
    inside = [item for item in items if item.first_line <= line <= item.last_line]
    return min(inside, key=lambda item: item.last_line - item.first_line, default=None)


def is_code(text: str) -> bool:
    stripped = text.strip()
    return bool(stripped) and not stripped.startswith("//")


def read_text(path: str | Path) -> str:
    """A file's text with its line ends as they are: read_text() would turn a lone \r into a line end, which git does not count."""
    return Path(path).read_bytes().decode("utf-8")


def read_source(path: str) -> str:
    return read_text(path)


def unjudged(diff: str, mutants: list[dict], config: dict, read: Callable[[str], str] = read_source) -> list[Added]:
    """The added lines that no mutant is made of; `read` gives the source of a file as it is in the change (the working tree by default).

    A line takes a mutant's span, or the span of the function of one. The span of a function takes in the functions and macros written in
    its body, which cargo-mutants may have made nothing of (a nested function under `mutants::skip`, the body of a `macro_rules!`), so a line
    of such an item counts only when the item has mutants of its own.
    """
    spans, owned = spans_by_file(mutants), own_functions(mutants)
    nested: dict[str, list[rust_nesting.Item]] = {}
    found: list[Added] = []
    for added in added_lines(diff):
        if not is_code(added.text) or machine_ready.is_test_file(added.path, config):
            continue
        if added.path not in nested:  # a file is read once however many of its lines the change adds
            nested[added.path] = rust_nesting.nested_items(read(added.path))
        inner = innermost(nested[added.path], added.line)
        has_own_mutants = inner is not None and (inner.name, inner.last_line) in owned.get(added.path, set())
        in_a_span = any(first <= added.line <= last for first, last in spans.get(added.path, []))
        if (inner is not None and not has_own_mutants) or not in_a_span:
            found.append(added)
    return found


def main(argv: list[str], read: Callable[[str], str] = read_source) -> int:
    if len(argv) not in (3, 4):
        print(__doc__, file=sys.stderr)
        return 2
    root = Path(__file__).resolve().parents[2]
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        diff = read_text(argv[1])
        mutants = json.loads(read_text(argv[2]))
        if not isinstance(mutants, list):
            raise ValueError("the listing is not a list of mutants")
        config = json.loads(read_text(argv[3] if len(argv) == 4 else root / ".github" / "machine-ready.json"))
        found = unjudged(diff, mutants, config, read)
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"mutants_unjudged: cannot read the input: {error!r}", file=sys.stderr)
        return 2
    for added in found:
        print(f"{added.path}:{added.line}: {added.text.strip()[:100]}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
