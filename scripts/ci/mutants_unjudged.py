#!/usr/bin/env python3
"""The added lines of a change that no mutant is made of (agency#1910).

The mutation run judges only what cargo-mutants makes mutants of, and it makes none of a function under `mutants::skip`, however that is
spelled (`cfg_attr(miri, mutants/**/::skip)`, an `impl` or a `mod` that carries it further up than a hunk shows). A decision written there
passes every leg with nothing having judged it. Instead of reading the source for the spellings, this asks cargo-mutants itself: of the
added lines outside the test files, each must lie in the span of a mutant it lists for the change (`cargo mutants --list --json --in-diff`),
or in the span of the function that mutant belongs to, which takes in the signature and the closing brace. An added line that no mutant's
span takes in is one the mutation run will not hold a test to.

cargo-mutants also makes no mutant of what an attribute naming `mutants` is on when that is a statement or an expression (`#[cfg_attr(miri,
mutants::skip)] out.push(n > 3);`) while the function around it keeps its mutants and its span. So `rust-items` also reports every node, of
any kind, that carries an attribute naming `mutants` (`cfg_attr` and any spelling included), and every such attribute: an added line inside
one of those spans is named, and so is an added attribute naming `mutants` wherever it is.

The span of a function's mutant takes in the items written inside its body, and cargo-mutants makes none of a nested function under
`mutants::skip` or of the body of a `macro_rules!`. So where the items nested in a function body are comes from `scripts/ci/rust-items`, which
reads the source with the parser cargo-mutants reads it with: an added line inside such an item counts only when that item has mutants of
its own (a nested function is the function of a listed mutant; any other item holds a mutant's span).

    mutants_unjudged.py --files <diff> [<config>]
    mutants_unjudged.py <diff> <list.json> <items.json> [<config>] [--test-code <file>]
    mutants_unjudged.py --inside <root> <diff> [<manifest>]
    mutants_unjudged.py --outside <root> <diff> [<manifest>]
    mutants_unjudged.py --below <directory> <diff>
    mutants_unjudged.py --relative <directory> <diff>

    <diff>        the change, as `git diff` writes it: the same file cargo-mutants was given as `--in-diff`
    <list.json>   what `cargo mutants --list --json --in-diff <diff>` printed
    <items.json>  what `rust-items` printed for the files that `--files` named
    <config>      the lists of the files that are tests (default: .github/test-files.json)

`--files` prints the Rust files outside the tests that the diff adds lines to, one to a line, to be given to `rust-items`. The other form
prints `path:line: text` for each unjudged line and exits 1; it exits 0 when there is none, and 2 for an input it cannot read (an answer it
cannot give is not guessed): a listing or an items file that is not one, no items for a file, and a file name that git still writes in quotes
(the diff is made with `core.quotePath=false`, which leaves those with a quote, a tab or a newline in them). Lines are counted by `\n` alone,
as git does, and the files are read as they are: a lone `\r` or `\x0b` in a comment is not a line end.

An added line in code compiled for tests only (`#[cfg(test)]` or `#[test]` on an item, `#![cfg(test)]` on a file: `rust-items` says where) is not
unjudged: no mutant can be made of it and it holds no decision of the program. With `--test-code <file>` those lines are written to the file as
`path:first-last`, one run to a line, for the summary to show them. A test attribute on anything but an item (a statement, a field, a generic
parameter) says nothing of how far test code goes, so the lines it is on stay unjudged.

A Rust file that is in no member of the workspace at `<root>` (`desktop/` is a workspace of its own) is one that cargo-mutants of the root does not
reach, so this run judges nothing of it and has no business naming its lines: `--inside` prints the diff of the files that are in the root's workspace
(what the run gives cargo-mutants and the check above), `--outside` prints the paths of the others, one to a line, for the summary to say so. The
members are the members of `<root>/Cargo.toml` and of `<manifest>`, the manifest of the base the change goes to (the run gives it; a `members`
pattern may end in `*` and is matched against the directories of `<root>`, and `exclude` is honoured). A manifest with no `[workspace]` table is
one package, which holds every file. Both are read so that a change that drops a member from the checked-out manifest does not move that member's
files out of the mutation run, and one that adds a member has its files judged.

`--below` and `--relative` are for a workspace that sits below the top of the repository (`crates/agency-client-protocol`, with a `[workspace]` of its
own), judged by a run of its own: `--below` prints the diff of the files below `<directory>` as it is, with the paths from the top (what the check of
the added lines reads), and `--relative` the same files with that part of their paths taken off, since cargo-mutants run in that directory matches a
diff by paths relative to it. Only the file headers are rewritten, never a line of code. A `<directory>` that is not the name of a directory below the
top is an error.

A blank line and a line that is only a `//` comment are not code and are left out, and so is a line of pure syntax that is only added (`rust-items` says
where they are, and declarations.rs there says which, and which it leaves out; a line of a file whose diff removes a line is named, since it may replace one, and a
`use` or a `mod name;` only when the file removes one). The diff is read with rename detection (`git diff -M`): the lines a moved file keeps are not added lines.
What it does not take in is any other line outside every function: those go to a reviewer too, as the safe side.
"""
from __future__ import annotations

import json
import re
import sys
import tomllib
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import testfiles  # noqa: E402  (the one definition of which files are tests)

# A line that starts a `use` or a `mod name;` (or `mod name {`): the removal of one is what an added import may be the replacement of.
IMPORT_START = re.compile(r"^\s*(?:pub(?:\((?:crate|super|self|in\s+[\w:]+)\))?\s+)?(?:use|mod)\b")

# Lines that no mutation tool can mutate and that hold no expression, so that nothing could be asked of them: an attribute alone on its line,
# a line of closing or opening brackets, a lone `else`, and the header of a `struct` (unit, tuple or braced) whose generics and fields are names. Narrow on
# purpose: a line with an expression, a `where` clause, a bound (`T: Clone`), an array length, a number or a macro is none of these and stays named.
# An attribute that names `mutants` (or a test attribute that is not on an item) is read from rust-items first and stays named whatever this says.
VISIBILITY = r"(?:pub(?:\((?:crate|super|self|in\s+[\w:]+)\))?\s+)?"
TYPE_TOKENS = r"(?:[A-Za-z_]\w*|::|[<>,&'() ])*"
CLOSING_ONLY = re.compile(r"^[})\]]+[;,]?$")
OPENING_ONLY = re.compile(r"^\{$")
LONE_ELSE = re.compile(r"^(?:\}\s*)?else\s*\{$")
STRUCT_HEADER = re.compile(rf"^{VISIBILITY}struct\s+[A-Za-z_]\w*(?:<{TYPE_TOKENS}>)?(?:\({TYPE_TOKENS}\))?\s*[;{{]?$")
HUNK_START = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)")
NEW_FILE = re.compile(r"^\+\+\+ (?:b/)?(.+)$")
OLD_FILE = re.compile(r"^--- (?:a/)?(.+)$")


class Added(NamedTuple):
    path: str
    line: int
    text: str
    replaces: bool = False  # the diff of its file also removes a line: it may stand where another one was
    replaces_import: bool = False  # the diff of its file also removes a line that starts a `use` or a `mod`: an import may stand where another was


def added_lines(diff: str) -> list[Added]:
    """Every line the diff adds to a Rust file, with its line number in the new file, and whether the diff of that file removes a line too."""
    found: list[Added] = []
    path: str | None = None
    number = 0
    in_hunk = False
    file_first = 0  # where in `found` the lines of the file being read start
    removes = False
    removes_import = False

    def close_file() -> None:
        # A removal in one hunk and the line that replaces it in another (a `use` moved down and changed) are one replacement: it is the file's.
        if removes:
            found[file_first:] = [added._replace(replaces=True, replaces_import=removes_import) for added in found[file_first:]]

    for row in diff.split("\n"):  # git counts lines by \n alone: splitlines() also cuts at \r, \x0b, \x0c, \x85 and more
        if row.startswith("diff --git "):
            path, in_hunk = None, False
        elif not in_hunk and (header := NEW_FILE.match(row)):
            close_file()
            removes, removes_import, file_first = False, False, len(found)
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
        elif in_hunk and row.startswith("-"):
            removes = True
            removes_import = removes_import or bool(IMPORT_START.match(row[1:]))
        elif in_hunk and row.startswith(" "):
            number += 1
    close_file()
    return found


Position = tuple[int, int]  # (line, column), both from 1; the column after the last character ends a span
Span = tuple[Position, Position]


class Item(NamedTuple):
    """An item written inside a function body, as rust-items reports it: a function (`fn`) or anything else (`item`)."""

    kind: str
    span: Span


class FileItems(NamedTuple):
    """What rust-items says of a file: the items nested in a function body, the spans an attribute naming `mutants` (or a test attribute that is
    not on an item) is on, the spans of code compiled for tests only (a test attribute on an item or on the file), and the spans of pure
    syntax (a `use` with no `as` and no `*`, a field or a variant with a name and a type, a plain header, a closing brace)."""

    nested: list[Item]
    marked: list[Span]
    tests: list[Span]
    declarations: list[Span]
    imports: list[Span] = []  # the part of `declarations` that is a `use` or a `mod name;`


class Listing(NamedTuple):
    """What cargo-mutants listed for one file: the span of each mutant, and the span of the function each belongs to."""

    mutant_spans: list[Span]
    function_spans: set[Span]


def span_of(raw: dict) -> Span:
    return (raw["start"]["line"], raw["start"]["column"]), (raw["end"]["line"], raw["end"]["column"])


def listings_by_file(mutants: list[dict]) -> dict[str, Listing]:
    listings: dict[str, Listing] = {}
    for mutant in mutants:
        listing = listings.setdefault(mutant["file"], Listing([], set()))
        listing.mutant_spans.append(span_of(mutant["span"]))
        if mutant.get("function"):
            listing.function_spans.add(span_of(mutant["function"]["span"]))
    return listings


def position(raw: list) -> Position:
    return raw[0], raw[1]


def items_by_file(raw: dict) -> dict[str, FileItems]:
    if not isinstance(raw, dict):
        raise ValueError("the items are not an object of files")
    return {
        path: FileItems(
            [Item(item["kind"], (position(item["start"]), position(item["end"]))) for item in entry["nested"]],
            [(position(mark["start"]), position(mark["end"])) for mark in entry["marked"]],
            [(position(mark["start"]), position(mark["end"])) for mark in entry["tests"]],
            [(position(mark["start"]), position(mark["end"])) for mark in entry["declarations"]],
            [(position(mark["start"]), position(mark["end"])) for mark in entry.get("imports", [])],
        )
        for path, entry in raw.items()
    }


def inside(inner: Span, outer: Span) -> bool:
    return outer[0] <= inner[0] and inner[1] <= outer[1]


def holds_line(span: Span, line: int) -> bool:
    return span[0][0] <= line <= span[1][0]


def is_judged_item(item: Item, line: int, listing: Listing) -> bool:
    """A nested function is judged when it is the function of a mutant; any other item when a mutant's span is inside it and holds the line."""
    if item.kind == "fn":
        return item.span in listing.function_spans
    return any(inside(mutant, item.span) and holds_line(mutant, line) for mutant in listing.mutant_spans)


def innermost_items(items: list[Item], line: int) -> list[Item]:
    """The items that hold the line and hold no other, smaller item that holds it: where the line is written, once nesting is taken out."""
    holding = [item for item in items if holds_line(item.span, line)]
    return [item for item in holding if not any(other.span != item.span and inside(other.span, item.span) for other in holding)]


def is_attribute_only(text: str) -> bool:
    """A line that is one attribute, `#[...]` or `#![...]`, closed on the line and followed by nothing (`#[derive(Default)]`)."""
    stripped = text.strip()
    if not stripped.startswith(("#[", "#![")) or "mutants" in stripped:
        return False  # an attribute naming `mutants` is an exclusion: it is named, whatever rust-items says of it
    depth, in_string, escaped = 0, False, False
    for at in range(stripped.index("["), len(stripped)):
        char = stripped[at]
        if in_string:
            escaped, in_string = (not escaped and char == "\\"), not (char == '"' and not escaped)
        elif char == '"':
            in_string = True
        elif char == "[":
            depth += 1
        elif char == "]":
            depth -= 1
            if depth == 0:
                return at == len(stripped) - 1
    return False


def is_syntax_only(text: str) -> bool:
    """A line no mutation tool can mutate and that holds no expression: a lone attribute, closing brackets, an opening brace, a lone `else`, a
    plain `struct` header. See the patterns above for how narrow each is."""
    stripped = text.strip()
    return is_attribute_only(stripped) or any(pattern.match(stripped) for pattern in (CLOSING_ONLY, OPENING_ONLY, LONE_ELSE, STRUCT_HEADER))


def is_code(text: str) -> bool:
    stripped = text.strip()
    return bool(stripped) and not stripped.startswith("//")


def read_text(path: str | Path) -> str:
    """A file's text with its line ends as they are: read_text() would turn a lone \r into a line end, which git does not count."""
    return Path(path).read_bytes().decode("utf-8")


def members_of(root: Path, manifest: Path) -> set[str]:
    """The directories below `root` that the workspace table of `manifest` names (`.` for a manifest that is one package)."""
    workspace = tomllib.loads(read_text(manifest)).get("workspace")
    if workspace is None:
        return {"."}

    def expand(patterns: list[str]) -> set[str]:
        return {path.relative_to(root).as_posix() for pattern in patterns for path in root.glob(pattern) if path.is_dir()}

    return expand(workspace.get("members", [])) - expand(workspace.get("exclude", []))


def workspace_directories(root: Path, base_manifest: Path | None = None) -> list[str]:
    """The directories of the members of the workspace at `root` and, when given, of the manifest of the base, as paths below `root`."""
    found = members_of(root, root / "Cargo.toml") | (members_of(root, base_manifest) if base_manifest else set())
    return sorted(found)


def in_workspace(path: str, directories: list[str]) -> bool:
    return any(directory == "." or path.startswith(directory + "/") for directory in directories)


def section_path(rows: list[str]) -> str | None:
    """The file a section of a diff is about: the new name, or the old one for a file that is deleted."""
    for pattern in (NEW_FILE, OLD_FILE):
        for row in rows:
            if (header := pattern.match(row)) and header.group(1) != "/dev/null":
                path = header.group(1).rstrip("\t")
                if path.startswith('"'):
                    raise ValueError(f"a file name that git writes in quotes: {path}")
                return path
    return None


def sections(diff: str) -> list[tuple[str | None, list[str]]]:
    """The diff cut at each `diff --git` line, each with its file (None before the first, and for one that names none), in the order of the diff."""
    cut: list[list[str]] = [[]]
    for row in diff.split("\n"):
        if row.startswith("diff --git "):
            cut.append([])
        cut[-1].append(row)
    return [(section_path(rows), rows) for rows in cut]


def inside_workspace(diff: str, directories: list[str]) -> str:
    """The diff without the Rust files that no member of the workspace holds."""
    kept = [rows for path, rows in sections(diff) if path is None or not path.endswith(".rs") or in_workspace(path, directories)]
    text = "\n".join(row for rows in kept for row in rows)
    return text if not text or text.endswith("\n") else text + "\n"


def outside_workspace(diff: str, directories: list[str]) -> list[str]:
    """The Rust files of the diff that no member of the workspace holds, in the order of the diff."""
    return list(dict.fromkeys(path for path, _ in sections(diff) if path is not None and path.endswith(".rs") and not in_workspace(path, directories)))


def check_directory(directory: str) -> None:
    if directory in ("", ".") or directory.startswith("/") or directory.endswith("/") or ".." in directory.split("/"):
        raise ValueError(f"not the name of a directory below the top: {directory!r}")


def below(diff: str, directory: str) -> str:
    """The diff of the files below `directory`, with their paths from the top."""
    check_directory(directory)
    return inside_workspace(diff, [directory])


def relative_to(diff: str, directory: str) -> str:
    """The diff of the files below `directory`, with `directory/` taken off the paths of their headers (the lines before the first hunk)."""
    check_directory(directory)
    prefix = re.escape(directory) + "/"

    def header(row: str) -> str:
        if row.startswith("diff --git "):
            return re.sub(rf" ([ab])/{prefix}", r" \1/", row)
        if row.startswith(("--- ", "+++ ")):
            return re.sub(rf"^(--- |\+\+\+ )([ab])/{prefix}", r"\1\2/", row)
        if row.startswith(("rename ", "copy ")):
            return re.sub(rf"^((?:rename|copy) (?:from|to) ){prefix}", r"\1", row)
        return row

    kept = []
    for path, rows in sections(diff):
        if path is None or not path.startswith(directory + "/"):
            continue
        hunks_at = next((at for at, row in enumerate(rows) if row.startswith("@@")), len(rows))
        kept.append([header(row) for row in rows[:hunks_at]] + rows[hunks_at:])
    text = "\n".join(row for rows in kept for row in rows)
    return text if not text or text.endswith("\n") else text + "\n"


def changed_files(diff: str, config: dict) -> list[str]:
    """The Rust files outside the tests that the diff adds code to, in the order of the diff."""
    paths = [added.path for added in added_lines(diff) if is_code(added.text) and not testfiles.is_test_file(added.path, config)]
    return list(dict.fromkeys(paths))


class Judged(NamedTuple):
    """The added lines of a change outside the test files, apart: those that no mutant is made of, and those in code compiled for tests only."""

    unjudged: list[Added]
    test_code: list[Added]


def unjudged(diff: str, mutants: list[dict], config: dict, items: dict[str, FileItems]) -> list[Added]:
    return judge(diff, mutants, config, items).unjudged


def judge(diff: str, mutants: list[dict], config: dict, items: dict[str, FileItems]) -> Judged:
    """The added lines that no mutant is made of, and those in code compiled for tests only.

    A line inside code compiled for tests only (`#[cfg(test)]` or `#[test]` on an item, or `#![cfg(test)]` on the file) is `test_code`, whatever
    else the listing or a mark says: no mutant can be made of it, and it holds no decision of the program. It is told apart from the rest so that
    a reviewer is shown it and the run is not red for it.

    A line inside a node that an attribute naming `mutants` is on is named whatever the listing says: cargo-mutants makes no mutant of a
    function, a statement or an expression it marks, and which kinds of node it reads the mark on is its own business.

    A line that is pure syntax (`declarations`, which `rust-items` reads: a `use` with no `as` and no `*`, a field or a variant that is a name and a
    type, the header of an item with no attribute, no `where` clause and no default parameter, a closing brace) is no unjudged line either:
    cargo-mutants makes no mutant of it, and it holds nothing a test could be asked about. It is checked after the marks, so that one naming
    `mutants` on a field, a `use` or an `impl` is still named. It is skipped only where it is added and nothing is taken away: a line of a file whose
    diff also removes a line (in any hunk) may replace one (`strict::check` for `lenient::check`, `u32` for `u8`, `Wrapper<Strict>` for `Wrapper<Lenient>`), which
    changes what the program does though it is still only syntax. The exception is a `use` or a `mod name;` (`imports`, which `rust-items` reads): it
    is a replacement only of another one, so it is named only when the diff of its file also removes a line that starts a `use` or a `mod`. Whatever
    can change what the program does stays named: an `as` or a glob, a discriminant, an array length, an `unsafe impl`, an impl with no member, a
    header with a `where` clause, a `const`, a `static`, a `type` and a macro.

    A line that no mutation tool can mutate and that holds no expression is no unjudged line either, wherever it is (`is_syntax_only`): an attribute
    alone on its line (`derive`, `serde`, `cfg`, `repr`, `path`; one naming `mutants` is read from the marks above and from its own text, and is named), a
    line of closing brackets, an opening brace, a lone `else`, and the header of a plain `struct`. Each is a narrow pattern, written above with
    why.

    A line takes a mutant's span, or the span of the function of one. The span of a function takes in the items written in its body, which
    cargo-mutants may have made nothing of (a nested function under `mutants::skip`, the body of a `macro_rules!`): of the items that hold the
    line, each innermost one must have mutants of its own.
    """
    listings = listings_by_file(mutants)
    found: list[Added] = []
    in_tests: list[Added] = []
    for added in added_lines(diff):
        if not is_code(added.text) or testfiles.is_test_file(added.path, config):
            continue
        listing = listings.get(added.path, Listing([], set()))
        in_file = items[added.path]  # KeyError: rust-items was not asked about the file
        if any(holds_line(span, added.line) for span in in_file.tests):
            in_tests.append(added)
            continue
        if any(holds_line(span, added.line) for span in in_file.marked):
            found.append(added)
            continue
        if is_syntax_only(added.text):
            continue
        if any(holds_line(span, added.line) for span in in_file.declarations):
            # A `use` or a `mod name;` is a replacement only of another one; any other pure syntax of a file that removes a line may replace one.
            is_import = any(holds_line(span, added.line) for span in in_file.imports)
            if not (added.replaces_import if is_import else added.replaces):
                continue
        nested = innermost_items(in_file.nested, added.line)
        every_nested_item_judged = all(is_judged_item(item, added.line, listing) for item in nested)
        in_a_span = any(holds_line(span, added.line) for span in [*listing.mutant_spans, *listing.function_spans])
        if not (in_a_span and every_nested_item_judged):
            found.append(added)
    return Judged(found, in_tests)


def line_ranges(diff: str, lines: list[Added]) -> list[str]:
    """`path:first-last` for the runs of `lines` (the lines of one file, in the order of the diff); a blank or comment line added between two of them
    does not end a run, and a line of code that is not one of `lines`, or one the change leaves as it was, does."""
    added_numbers: dict[str, set[int]] = {}
    for added in added_lines(diff):
        if not is_code(added.text):
            added_numbers.setdefault(added.path, set()).add(added.line)
    runs: list[list] = []
    for line in lines:
        last = runs[-1] if runs else None
        if last and last[0] == line.path and all(number in added_numbers.get(line.path, set()) for number in range(last[2] + 1, line.line)):
            last[2] = line.line
        else:
            runs.append([line.path, line.line, line.line])
    return [f"{path}:{first}" if first == last else f"{path}:{first}-{last}" for path, first, last in runs]


def default_config() -> Path:
    return Path(__file__).resolve().parents[2] / ".github" / "test-files.json"


def print_changed_files(arguments: list[str]) -> int:
    diff = read_text(arguments[0])
    config = json.loads(read_text(arguments[1] if len(arguments) == 2 else default_config()))
    for path in changed_files(diff, config):
        print(path)
    return 0


def print_unjudged(arguments: list[str], test_code_file: str | None = None) -> int:
    diff = read_text(arguments[0])
    mutants = json.loads(read_text(arguments[1]))
    if not isinstance(mutants, list):
        raise ValueError("the listing is not a list of mutants")
    items = items_by_file(json.loads(read_text(arguments[2])))
    config = json.loads(read_text(arguments[3] if len(arguments) == 4 else default_config()))
    judged = judge(diff, mutants, config, items)
    for added in judged.unjudged:
        print(f"{added.path}:{added.line}: {added.text.strip()[:100]}")
    if test_code_file is not None:
        Path(test_code_file).write_text("".join(f"{run}\n" for run in line_ranges(diff, judged.test_code)), encoding="utf-8")
    return 1 if judged.unjudged else 0


def print_workspace_split(mode: str, arguments: list[str]) -> int:
    directories = workspace_directories(Path(arguments[0]), Path(arguments[2]) if len(arguments) == 3 else None)
    diff = read_text(arguments[1])
    if mode == "--inside":
        sys.stdout.write(inside_workspace(diff, directories))
    else:
        for path in outside_workspace(diff, directories):
            print(path)
    return 0


def main(argv: list[str]) -> int:
    arguments = argv[1:]
    test_code_file = None
    if "--test-code" in arguments[:-1]:
        at = arguments.index("--test-code")
        test_code_file = arguments[at + 1]
        arguments = arguments[:at] + arguments[at + 2:]
    mode = arguments[0] if arguments[:1] in (["--files"], ["--inside"], ["--outside"], ["--below"], ["--relative"]) else None
    allowed = {"--files": (1, 2), "--inside": (2, 3), "--outside": (2, 3), "--below": (2, 2), "--relative": (2, 2), None: (3, 4)}[mode]
    if not allowed[0] <= len(arguments) - (mode is not None) <= allowed[1] or (test_code_file is not None and mode is not None):
        print(__doc__, file=sys.stderr)
        return 2
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        if mode == "--files":
            return print_changed_files(arguments[1:])
        if mode in ("--below", "--relative"):
            sys.stdout.write((below if mode == "--below" else relative_to)(read_text(arguments[2]), arguments[1]))
            return 0
        return print_unjudged(arguments, test_code_file) if mode is None else print_workspace_split(mode, arguments[1:])
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        print(f"mutants_unjudged: cannot read the input: {error!r}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
