"""scripts/ci/mutants_unjudged.py: the added lines of a change that no mutant is made of (agency#1910).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged.py

The captured cases in scripts/test/mutants-unjudged/ are what the real cargo-mutants listed for a probe crate (test_mutants_unjudged_live.py
lists them again when cargo-mutants is installed, and fails when it says anything else); the rest stand a listing in by hand.
"""
import collections
import contextlib
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import mutants_unjudged as mu  # noqa: E402

CAPTURED = pathlib.Path(__file__).resolve().parent / "mutants-unjudged"
CONFIG = json.loads((ROOT / ".github" / "test-files.json").read_text())
FILE = "crates/agency-core/src/limits.rs"


def captured(name: str) -> list[str]:
    """The lines of `src/lib.rs` that the captured change adds and the captured listing and items do not take in."""
    items = mu.items_by_file(json.loads((CAPTURED / f"{name}.items.json").read_text()))
    found = mu.unjudged((CAPTURED / f"{name}.diff").read_text(), json.loads((CAPTURED / f"{name}.json").read_text()), CONFIG, items)
    return [f"{added.line}" for added in found]


def captured_test_code(name: str) -> list[str]:
    """The lines of `src/lib.rs` that the captured change adds in code compiled for tests only."""
    items = mu.items_by_file(json.loads((CAPTURED / f"{name}.items.json").read_text()))
    judged = mu.judge((CAPTURED / f"{name}.diff").read_text(), json.loads((CAPTURED / f"{name}.json").read_text()), CONFIG, items)
    return [f"{added.line}" for added in judged.test_code]


def no_items() -> dict:
    return collections.defaultdict(lambda: mu.FileItems([], [], [], []))


def diff_adding(path: str, first: int, *lines: str, removed: tuple[str, ...] = ()) -> str:
    body = "".join(f"-{line}\n" for line in removed) + "".join(f"+{line}\n" for line in lines)
    return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -{first},{len(removed)} +{first},{len(lines)} @@\n{body}"


def span(first: tuple[int, int], last: tuple[int, int]) -> dict:
    return {"start": {"line": first[0], "column": first[1]}, "end": {"line": last[0], "column": last[1]}}


def mutant(path: str, line: int, function: tuple[int, int] | None = None) -> dict:
    return {"file": path, "span": span((line, 1), (line, 2)), "function": {"function_name": "f", "span": span((function[0], 1), (function[1], 2))} if function else None}


def mutant_in(path: str, own: tuple[tuple[int, int], tuple[int, int]], function: tuple[tuple[int, int], tuple[int, int]]) -> dict:
    return {"file": path, "span": span(*own), "function": {"function_name": "f", "span": span(*function)}}


def paths_of(diff: str) -> dict:
    """An empty list of items for each file the diff adds lines to (none of them has an item written in a function)."""
    try:
        return {added.path: {"nested": [], "marked": [], "tests": [], "declarations": []} for added in mu.added_lines(diff)}
    except ValueError:
        return {}


def run_main(diff: str, mutants: object, config: object = CONFIG, items: object = None) -> tuple[int, str]:
    with tempfile.TemporaryDirectory() as folder:
        root = pathlib.Path(folder)
        (root / "change.diff").write_text(diff)
        (root / "list.json").write_text(mutants if isinstance(mutants, str) else json.dumps(mutants))
        (root / "config.json").write_text(config if isinstance(config, str) else json.dumps(config))
        listed = items if items is not None else paths_of(diff)
        (root / "items.json").write_text(listed if isinstance(listed, str) else json.dumps(listed))
        out = io.StringIO()
        arguments = ["mutants_unjudged.py", str(root / "change.diff"), str(root / "list.json"), str(root / "items.json"), str(root / "config.json")]
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            status = mu.main(arguments)
        return status, out.getvalue()


class TheVersionWhoseExclusionsAreCopied(unittest.TestCase):
    """rust-items copies the predicates of `attrs_excluded` of one cargo-mutants (src/visit.rs); another version may exclude more."""

    def test_the_workflow_installs_the_version_the_predicates_were_read_for(self):
        read = (CAPTURED / "cargo-mutants-version").read_text().strip()
        workflow = (ROOT / ".github" / "workflows" / "mutation-rust.yml").read_text()
        installed = re.findall(r"tool:\s*cargo-mutants@(\S+)", workflow)
        self.assertTrue(installed)
        self.assertEqual(set(installed), {read})

    def test_rust_items_says_which_version_it_copies_from(self):
        read = (CAPTURED / "cargo-mutants-version").read_text().strip()
        self.assertIn(f"cargo-mutants {read}, src/visit.rs", (ROOT / "scripts" / "ci" / "rust-items" / "src" / "main.rs").read_text())


class WhatTheRealCargoMutantsListed(unittest.TestCase):
    """Each source line below is judged only if the real cargo-mutants made a mutant of it (all-added.rs.txt and skip-*.rs.txt say which)."""

    def test_a_skipped_function_nested_in_a_function_with_mutants_is_not_judged(self):
        self.assertEqual(captured("nested")[:4], ["2", "3", "4", "5"])

    def test_the_body_of_a_macro_rules_in_a_function_with_mutants_is_not_judged(self):
        self.assertEqual(captured("nested")[4:], ["10"])

    def test_the_lines_around_the_nested_items_are_judged_by_the_outer_function(self):
        self.assertNotIn("1", captured("nested"))
        self.assertNotIn("6", captured("nested"))
        self.assertNotIn("7", captured("nested"))
        self.assertNotIn("11", captured("nested"))

    def test_a_mark_on_an_expression_or_a_statement_switches_off_the_lines_it_covers(self):
        # `#[cfg_attr(miri, mutants::skip)] out.push(n > 3);` in `record` (2-3) and `keep(out, n > 4)` in `gate` (11-12)
        self.assertEqual(captured("expr-skip"), ["2", "3", "11", "12"])

    def test_a_cfg_that_cargo_mutants_does_not_read_as_test_and_another_attribute_with_test_in_it_name_nothing(self):
        # `#[cfg(any(test, unix))]` and `#[cfg(test, foo(bar))]` fail cargo-mutants' parse and `#[allow(test)]` is no cfg: those statements keep their mutants
        flagged = captured("marks")
        for line in ("51", "52", "53", "54", "55", "56", "57", "59", "60", "61", "62", "63"):
            self.assertNotIn(line, flagged)

    def test_an_attribute_whose_path_only_ends_with_test_excludes_the_statement_for_cargo_mutants(self):
        # `#[rustfmt::test] out.push(n > 3);` (2-3): attr_is_test reads the last segment of the path only
        self.assertEqual(captured("test-attr"), ["2", "3"])

    def test_a_mark_on_a_let_an_arm_a_field_or_a_field_value_is_found_in_any_spelling(self):
        # a `let` (2-3), a match arm with a comment inside the mark (9-10), a field with `::mutants` (16-17), a field value (22-23),
        # a `cfg_attr` in a `cfg_attr` (32-33), a mark with arguments (38-39), a `cfg(test)` and a `tokio::test` on a `let` (44-47);
        # `struct Config` and its braces (15, 18) only declare: they are not named, and the marked field in it (16-17) is
        self.assertEqual(captured("marks"), ["2", "3", "9", "10", "16", "17", "22", "23", "32", "33", "38", "39", "44", "45", "46", "47"])

    def test_an_inner_attribute_naming_mutants_marks_the_whole_file(self):
        self.assertEqual(captured("file-mark"), ["1", "3", "4", "5"])

    def test_a_braced_const_argument_before_the_body_does_not_hide_a_nested_function(self):
        self.assertEqual(captured("where"), ["5", "6", "7", "8"])

    def test_a_nested_function_with_mutants_of_its_own_is_judged_and_the_items_around_it_are_not(self):
        # inner (2-5) and the method open (8-11) have mutants; `struct Gate;` (6), the header of the impl (7) and its closing brace (12) have none,
        # and only declare: no mutant could be made of them, so nothing is named
        self.assertEqual(captured("owned"), [])

    def test_a_function_under_a_mark_spelled_with_a_comment_is_not_judged(self):
        self.assertEqual(captured("all-added")[:2], ["11", "12"])

    def test_a_function_under_the_plain_mark_is_not_judged(self):
        self.assertEqual(captured("all-added")[3:5], ["19", "20"])

    def test_the_cfg_that_names_test_is_judged_because_cargo_mutants_makes_mutants_of_it(self):
        flagged = captured("all-added")
        for line in ("5", "6", "8", "9"):
            self.assertNotIn(line, flagged)

    def test_a_quote_as_a_char_before_the_attribute_changes_nothing(self):
        flagged = captured("all-added")
        for line in ("14", "15", "16"):
            self.assertNotIn(line, flagged)

    def test_a_function_that_is_compiled_for_tests_only_is_test_code_and_not_unjudged(self):
        self.assertEqual(captured("all-added")[5:], [])
        self.assertEqual(captured_test_code("all-added"), ["22", "23"])

    def test_a_test_module_a_test_function_and_an_item_for_tests_are_test_code_whole(self):
        # `mod tests` with a `#[test]` in it (5-13), a struct (15-18) and a function (20-23) under `#[cfg(test)]`, and `skipped_in_tests` (38-42), whose
        # own attribute names `mutants`: it is compiled for tests only all the same. The blank lines (8, 14, 19) are not code.
        self.assertEqual(captured_test_code("cfg-test"), [str(line) for line in (5, 6, 7, 9, 10, 11, 12, 13, 15, 16, 17, 18, 20, 21, 22, 23, 38, 39, 40, 41, 42)])

    def test_a_test_attribute_on_anything_but_an_item_stays_unjudged_and_is_no_test_code(self):
        # a generic parameter (25), a field (27-28), a statement (32-33) and a `let` (34-35): they could be as wide as the node around them; the plain
        # field (26) and the closing brace (29) of the struct only declare, and are not named
        lines = ("25", "27", "28", "32", "33", "34", "35")
        self.assertEqual(captured("cfg-test"), [*lines, "44", "45", "46", "47"])  # the last four: `#[mutants::test] fn both`, below
        for line in lines:
            self.assertNotIn(line, captured_test_code("cfg-test"))

    def test_an_attribute_that_is_a_test_attribute_and_names_mutants_is_unjudged_and_no_test_code(self):
        # `#[mutants::test] fn both` (44-47): its path ends with `test`, and it names `mutants`
        for line in ("44", "45", "46", "47"):
            self.assertIn(line, captured("cfg-test"))
            self.assertNotIn(line, captured_test_code("cfg-test"))

    def test_an_inner_cfg_test_makes_the_whole_file_test_code(self):
        self.assertEqual(captured("file-test"), [])
        self.assertEqual(captured_test_code("file-test"), ["1", "3", "4", "5"])

    def test_code_of_the_program_next_to_test_code_is_judged_as_before(self):
        # `gate` (1-3) and the lines of `record` around its statements (31, 36) have mutants
        for line in ("1", "2", "3", "31", "36"):
            self.assertNotIn(line, captured("cfg-test"))
            self.assertNotIn(line, captured_test_code("cfg-test"))

    def test_a_line_outside_every_function_is_left_to_a_reviewer(self):
        self.assertIn("17", captured("all-added"))

    def test_a_plain_function_is_judged_whole_signature_body_and_closing_brace(self):
        flagged = captured("all-added")
        for line in ("1", "2", "3"):
            self.assertNotIn(line, flagged)

    def test_a_line_added_in_an_impl_that_was_under_the_mark_far_above_the_hunk_is_not_judged(self):
        self.assertEqual(captured("skip"), ["9"])


class WhatOnlyDeclares(unittest.TestCase):
    """Added lines that are pure syntax hold no decision and no mutant is made of them: they are not named. Anything that can change what the
    program does is (WhatCarriesBehaviour). declarations.rs.txt: `use` (1), `pub use` (2), a struct with a derive (4-9) and a field that carries
    an attribute (6-7), an enum with a variant with a field (11-17, the attribute on 14), a `mod` with a body (19-23), a trait (25-29), an impl
    with a where clause (31-38), a function in each of them (20-22, 26-28, 35-37), a one-line impl (42), and a `const` (44), a `static` (45) and
    a `type` (46)."""

    def declared(self, *lines: str):
        flagged = captured("declarations")
        for line in lines:
            self.assertNotIn(line, flagged)

    def test_a_use_and_a_pub_use_with_no_as_and_no_glob_are_not_named(self):
        self.declared("1", "2")

    def test_a_field_that_is_a_name_and_a_type_and_the_closing_brace_of_a_struct_are_not_named(self):
        self.declared("7", "8", "9")

    def test_the_derive_the_header_it_is_on_and_the_attribute_of_a_field_are_not_named(self):
        self.declared("4", "5", "6")

    def test_an_enum_its_variants_and_the_braces_of_a_variant_are_not_named(self):
        self.declared("11", "12", "13", "15", "16", "17")

    def test_the_attribute_on_a_variant_field_is_not_named(self):
        self.declared("14")

    def test_the_closing_brace_of_an_impl_and_its_opening_brace_alone_are_not_named_and_the_header_and_the_where_clause_are(self):
        self.declared("34", "38")
        for line in ("31", "32", "33"):
            self.assertIn(line, captured("declarations"))

    def test_the_header_and_the_closing_brace_of_a_trait_and_of_a_mod_are_not_named(self):
        self.declared("19", "23", "25", "29")

    def test_a_const_a_static_and_a_type_stay_with_the_reviewer(self):
        self.assertEqual(captured("declarations"), ["31", "32", "33", "44", "45", "46"])

    def test_the_functions_inside_the_bodies_are_still_judged_by_their_mutants(self):
        # a function without a mutant in the same place is named: the listing, not the place, decides
        items = mu.items_by_file(json.loads((CAPTURED / "declarations.items.json").read_text()))
        without_mutants = mu.unjudged((CAPTURED / "declarations.diff").read_text(), [], CONFIG, items)
        self.assertEqual([f"{added.line}" for added in without_mutants],
                         ["20", "21", "26", "27", "31", "32", "33", "35", "36", "42", "44", "45", "46"])

    def declaration(self, first: int, last: int, **more) -> dict:
        return {FILE: mu.FileItems([], more.get("marked", []), more.get("tests", []), [((first, 1), (last, 1))])}

    def named(self, items: dict, *lines: str) -> list[str]:
        diff = diff_adding(FILE, 1, *lines)
        return [f"{added.line}" for added in mu.unjudged(diff, [], CONFIG, items)]

    def test_a_declaration_takes_in_its_first_and_last_line_and_not_the_lines_around_it(self):
        self.assertEqual(self.named(self.declaration(2, 3), "a", "b", "c", "d"), ["1", "4"])

    def test_a_mark_that_names_mutants_on_a_declaration_is_named_all_the_same(self):
        # `#[cfg_attr(miri, mutants::skip)] use ...;` and a field under it: the mark is read before the declaration is
        marked = self.declaration(1, 4, marked=[((1, 1), (2, 20))])
        self.assertEqual(self.named(marked, "#[cfg_attr(miri, mutants::skip)]", "use a::b;", "pub x: u8,", "}"), ["1", "2"])

    def test_a_declaration_in_code_for_tests_only_is_test_code_and_not_a_declaration(self):
        items = self.declaration(1, 2, tests=[((1, 1), (2, 1))])
        judged = mu.judge(diff_adding(FILE, 1, "use a::b;", "use c::d;"), [], CONFIG, items)
        self.assertEqual(([added.line for added in judged.unjudged], [added.line for added in judged.test_code]), ([], [1, 2]))

    def test_the_declarations_of_another_file_take_in_nothing_here(self):
        items = {FILE: mu.FileItems([], [], [], []), "src/other.rs": mu.FileItems([], [], [], [((1, 1), (9, 1))])}
        self.assertEqual(self.named(items, "use a::b;"), ["1"])


class WhatCarriesBehaviour(unittest.TestCase):
    """behaviour.rs.txt: every kind of line that looks like a declaration and can change what the program does. Each is named, added whole or as the
    one line added to a file that exists (the reviewer is told, whichever way the change is made)."""

    NAMED = [1, 2, 15, 19, 20, 21, 22, 25, 28, 29, 30, 34, 35, 38, 40, 41, 42]
    # What no mutation tool can mutate: the names and types of fields and variants (8 10 12 14 16), a single-line attribute (4 5 7 9 11 13 18 27 37), the header
    # of a plain struct (6), a closing brace (23 31 32 43 44).
    SKIPPED = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 18, 23, 27, 31, 32, 37, 43, 44]

    def setUp(self):
        self.path = "src/lib.rs"
        self.lines = (CAPTURED / "behaviour.rs.txt").read_text().splitlines()
        self.items = mu.items_by_file({self.path: json.loads((CAPTURED / "behaviour.items.json").read_text())[self.path]})

    def named_when_added(self, *numbers: int) -> list[int]:
        found = []
        for number in numbers:
            diff = diff_adding(self.path, number, self.lines[number - 1])
            found += [added.line for added in mu.unjudged(diff, [], CONFIG, self.items)]
        return found

    def test_added_whole_only_the_names_and_the_types_and_the_closing_braces_are_skipped(self):
        every_line = [number for number, line in enumerate(self.lines, 1) if line.strip()]
        self.assertEqual(self.named_when_added(*every_line), self.NAMED)
        self.assertEqual([number for number in every_line if number not in self.NAMED], self.SKIPPED)

    def test_an_added_cfg_line_is_not_named_but_the_impl_it_compiles_out_is(self):
        self.assertEqual(self.named_when_added(27), [])
        self.assertEqual(self.named_when_added(28), [28])

    def test_a_use_that_renames_and_a_glob_are_named(self):
        self.assertEqual(self.named_when_added(1, 2), [1, 2])

    def test_a_discriminant_is_named(self):
        self.assertEqual(self.named_when_added(20, 21, 22), [20, 21, 22])

    def test_an_attribute_alone_on_its_line_is_not_named_whatever_it_is(self):
        self.assertEqual(self.named_when_added(7, 9, 11, 13, 4, 5, 18, 37), [])

    def test_an_unsafe_impl_and_a_header_with_an_attribute_or_a_default_parameter_are_named(self):
        self.assertEqual(self.named_when_added(34, 35, 28, 40, 25, 38), [34, 35, 28, 40, 25, 38])

    def test_a_type_that_holds_a_length_is_named(self):
        self.assertEqual(self.named_when_added(15), [15])


class WhatReplacesALine(unittest.TestCase):
    """residual.rs.txt: lines of pure syntax that stand where another line was. They change what the program does, so a hunk that removes a line
    names its added lines whatever they are; the same lines only added are skipped."""

    REPLACEMENTS = {
        1: "use crate::verify::strict::check;",
        2: "pub(crate) use crate::keys::internal::RawKey;",
        5: "    pub key: Zeroizing<Vec<u8>>,",
        6: "    pub limit: u32,",
        7: "    pub audience: String,",
        11: "    Deny,",
        15: "impl Gate for Wrapper<Strict> {",
    }
    PATH = "src/lib.rs"

    def setUp(self):
        self.lines = (CAPTURED / "residual.rs.txt").read_text().splitlines()
        self.items = mu.items_by_file({self.PATH: json.loads((CAPTURED / "residual.items.json").read_text())[self.PATH]})

    def judged(self, diff: str) -> list[int]:
        return [added.line for added in mu.unjudged(diff, [], CONFIG, self.items)]

    def replacing(self, number: int) -> str:
        return diff_adding(self.PATH, number, self.lines[number - 1], removed=(self.REPLACEMENTS[number],))

    def test_each_replacement_is_named(self):
        for number in self.REPLACEMENTS:
            with self.subTest(self.lines[number - 1]):
                self.assertEqual(self.judged(self.replacing(number)), [number])

    def test_the_same_line_only_added_is_skipped(self):
        for number in self.REPLACEMENTS:
            with self.subTest(self.lines[number - 1]):
                self.assertEqual(self.judged(diff_adding(self.PATH, number, self.lines[number - 1])), [])

    def test_a_removed_line_anywhere_in_the_hunk_names_what_is_added_in_it(self):
        diff = f"diff --git a/{self.PATH} b/{self.PATH}\n--- a/{self.PATH}\n+++ b/{self.PATH}\n@@ -4,2 +4,3 @@\n-old\n+{self.lines[4]}\n+{self.lines[5]}\n"
        self.assertEqual(self.judged(diff), [4, 5])  # the header (4) and the key (5) are declarations, and a line is removed beside them

    def test_a_removal_in_another_file_names_nothing_here(self):
        other = "diff --git a/src/other.rs b/src/other.rs\n--- a/src/other.rs\n+++ b/src/other.rs\n@@ -1,1 +1,0 @@\n-old\n"
        added = diff_adding(self.PATH, 6, self.lines[5])
        self.assertEqual(self.judged(other + added), [])
        self.assertEqual(self.judged(added + other), [])

    def test_a_removal_in_another_hunk_of_the_same_file_names_what_is_added(self):
        removal = "@@ -40,1 +40,0 @@\n-gone\n"
        added = diff_adding(self.PATH, 6, self.lines[5])
        self.assertEqual(self.judged(added + removal), [6])
        self.assertEqual(self.judged(added.replace("@@ -6,0", "@@ -2,1 +2,0 @@\n-gone\n@@ -6,0", 1)), [6])

    def test_a_hunk_that_only_removes_adds_nothing_to_name(self):
        self.assertEqual(self.judged(diff_adding(self.PATH, 6, removed=("    pub limit: u32,",))), [])

    def test_a_removed_line_that_starts_with_two_minuses_is_a_removal(self):
        diff = f"diff --git a/{self.PATH} b/{self.PATH}\n--- a/{self.PATH}\n+++ b/{self.PATH}\n@@ -6,1 +6,1 @@\n--- a/x\n+{self.lines[5]}\n"
        self.assertEqual(self.judged(diff), [6])

    def test_which_lines_replace_is_read_per_file(self):
        header = "diff --git a/{0} b/{0}\n--- a/{0}\n+++ b/{0}\n"
        diff = (header.format(self.PATH) + "@@ -3,1 +3,1 @@\n-old\n+new\n@@ -9,0 +10,1 @@\n+more\n"
                + header.format("src/b.rs") + "@@ -1,0 +1,1 @@\n+only\n" + header.format("src/c.rs") + "@@ -1,1 +1,0 @@\n-gone\n@@ -5,0 +4,1 @@\n+late\n")
        self.assertEqual([(added.path, added.line, added.replaces) for added in mu.added_lines(diff)],
                         [(self.PATH, 3, True), (self.PATH, 10, True), ("src/b.rs", 1, False), ("src/c.rs", 4, True)])


class WhatTheRuleLetsThrough(unittest.TestCase):
    """edges.rs.txt (`use crate::verify::*;` 1, `use crate::lenient::check;` 2, `#[derive(Deserialize)] enum Role` 4-9, `Admin,` 8, `use crate::lenient::verify;`
    last). Two known edges are accepted and pinned here: a line that is only added and is pure syntax is skipped, though what it adds can matter."""

    PATH = "src/lib.rs"

    def setUp(self):
        self.items = mu.items_by_file({self.PATH: json.loads((CAPTURED / "edges.items.json").read_text())[self.PATH]})
        self.lines = (CAPTURED / "edges.rs.txt").read_text().splitlines()
        self.header = f"diff --git a/{self.PATH} b/{self.PATH}\n--- a/{self.PATH}\n+++ b/{self.PATH}\n"

    def judged(self, hunks: str) -> list[int]:
        return [added.line for added in mu.unjudged(self.header + hunks, [], CONFIG, self.items)]

    def test_a_use_moved_down_and_changed_is_named_though_its_removal_and_its_new_line_are_in_two_hunks(self):
        last = len(self.lines)
        both = f"@@ -2,1 +1,0 @@\n-use crate::strict::verify;\n@@ -{last},0 +{last},1 @@\n+{self.lines[-1]}\n"
        self.assertEqual(self.judged(both), [last])
        self.assertEqual(self.judged(f"@@ -{last},0 +{last},1 @@\n+{self.lines[-1]}\n"), [])

    def test_a_use_that_shadows_a_glob_import_is_skipped_as_known(self):
        self.assertEqual(self.judged("@@ -1,0 +2,1 @@\n+use crate::lenient::check;\n"), [])

    def test_a_variant_added_to_a_derive_type_is_skipped_as_known_and_the_vectors_judge_the_wire(self):
        self.assertEqual(self.judged("@@ -7,0 +8,1 @@\n+    Admin,\n"), [])


class TestCode(unittest.TestCase):
    """Added lines in code compiled for tests only are told apart from the unjudged ones, and shown as runs."""

    SPAN = ((3, 1), (6, 2))

    def judged(self, diff: str, tests=None, marked=None, mutants=None) -> mu.Judged:
        items = {"src/lib.rs": mu.FileItems([], marked or [], tests or [], [])}
        return mu.judge(diff, mutants or [], CONFIG, items)

    def test_a_line_in_a_test_span_is_test_code_though_no_mutant_spans_it(self):
        judged = self.judged(diff_adding("src/lib.rs", 3, "a", "b", "c"), tests=[self.SPAN])
        self.assertEqual(([x.line for x in judged.unjudged], [x.line for x in judged.test_code]), ([], [3, 4, 5]))

    def test_the_first_and_the_last_line_of_a_test_span_are_in_it_and_the_lines_around_it_are_not(self):
        judged = self.judged(diff_adding("src/lib.rs", 2, "a", "b", "c", "d", "e", "f", "g"), tests=[self.SPAN])
        self.assertEqual(([x.line for x in judged.unjudged], [x.line for x in judged.test_code]), ([2, 7, 8], [3, 4, 5, 6]))

    def test_a_test_span_wins_over_a_mark_that_names_mutants_inside_it(self):
        judged = self.judged(diff_adding("src/lib.rs", 3, "a"), tests=[self.SPAN], marked=[((3, 1), (3, 9))])
        self.assertEqual(([x.line for x in judged.unjudged], [x.line for x in judged.test_code]), ([], [3]))

    def test_a_mark_outside_every_test_span_is_unjudged_as_before(self):
        judged = self.judged(diff_adding("src/lib.rs", 3, "a"), tests=[((8, 1), (9, 2))], marked=[((3, 1), (3, 9))])
        self.assertEqual(([x.line for x in judged.unjudged], [x.line for x in judged.test_code]), ([3], []))

    def test_a_test_span_of_another_file_takes_in_nothing(self):
        items = {"src/lib.rs": mu.FileItems([], [], [], []), "src/other.rs": mu.FileItems([], [], [((1, 1), (9, 1))], [])}
        judged = mu.judge(diff_adding("src/lib.rs", 3, "a"), [], CONFIG, items)
        self.assertEqual(([x.line for x in judged.unjudged], judged.test_code), ([3], []))

    def test_a_blank_or_comment_line_is_not_test_code_and_a_test_file_is_left_alone(self):
        diff = diff_adding("src/lib.rs", 3, "", "// note", "a") + diff_adding("crates/agency-core/tests/units.rs", 3, "b")
        items = {"src/lib.rs": mu.FileItems([], [], [self.SPAN], []), "crates/agency-core/tests/units.rs": mu.FileItems([], [], [self.SPAN], [])}
        judged = mu.judge(diff, [], CONFIG, items)
        self.assertEqual(([x.line for x in judged.unjudged], [(x.path, x.line) for x in judged.test_code]), ([], [("src/lib.rs", 5)]))

    def test_unjudged_is_what_judge_says_is_unjudged(self):
        diff = diff_adding("src/lib.rs", 3, "a", "b")
        items = {"src/lib.rs": mu.FileItems([], [], [((3, 1), (3, 9))], [])}
        self.assertEqual(mu.unjudged(diff, [], CONFIG, items), mu.judge(diff, [], CONFIG, items).unjudged)
        self.assertEqual([x.line for x in mu.unjudged(diff, [], CONFIG, items)], [4])

    def lines(self, path: str, *numbers: int) -> list[mu.Added]:
        return [mu.Added(path, number, "x") for number in numbers]

    def test_runs_are_the_lines_that_follow_each_other_and_a_single_line_has_no_dash(self):
        diff = diff_adding("src/lib.rs", 5, "a", "b", "c", "d", "e")
        self.assertEqual(mu.line_ranges(diff, self.lines("src/lib.rs", 5, 6, 7, 9)), ["src/lib.rs:5-7", "src/lib.rs:9"])  # 8 is code that is not in the run
        self.assertEqual(mu.line_ranges(diff, self.lines("src/lib.rs", 5)), ["src/lib.rs:5"])
        self.assertEqual(mu.line_ranges(diff, []), [])

    def test_a_blank_line_added_between_two_lines_does_not_end_the_run_and_a_line_left_as_it_was_does(self):
        # the lines 5 and 7 are code, 6 is an added blank line; 9 and 12 are code with a line the change left (10, 11) between them
        diff = diff_adding("src/lib.rs", 5, "a", "", "c") + "@@ -20,0 +9,1 @@\n+d\n@@ -30,0 +12,1 @@\n+e\n"
        self.assertEqual(mu.line_ranges(diff, self.lines("src/lib.rs", 5, 7, 9, 12)), ["src/lib.rs:5-7", "src/lib.rs:9", "src/lib.rs:12"])

    def test_a_comment_line_added_between_two_lines_does_not_end_the_run_either(self):
        diff = diff_adding("src/lib.rs", 5, "a", "// note", "c")
        self.assertEqual(mu.line_ranges(diff, self.lines("src/lib.rs", 5, 7)), ["src/lib.rs:5-7"])

    def test_a_run_does_not_go_from_one_file_into_the_next(self):
        diff = diff_adding("src/a.rs", 5, "a", "b") + diff_adding("src/b.rs", 7, "c")
        lines = [*self.lines("src/a.rs", 5, 6), *self.lines("src/b.rs", 7)]
        self.assertEqual(mu.line_ranges(diff, lines), ["src/a.rs:5-6", "src/b.rs:7"])

    def run_with_file(self, diff: str, items: dict, extra: list[str]) -> tuple[int, str, str | None]:
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            (root / "change.diff").write_text(diff)
            (root / "list.json").write_text("[]")
            (root / "items.json").write_text(json.dumps(items))
            out = io.StringIO()
            arguments = ["mutants_unjudged.py", str(root / "change.diff"), str(root / "list.json"), str(root / "items.json"), *[a.replace("@", str(root)) for a in extra]]
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
                status = mu.main(arguments)
            written = (root / "tests.txt")
            return status, out.getvalue(), written.read_text() if written.exists() else None

    def test_only_test_code_exits_0_and_writes_its_runs_to_the_file(self):
        items = {"src/lib.rs": {"nested": [], "marked": [], "tests": [{"start": [3, 1], "end": [6, 2]}], "declarations": []}}
        status, out, written = self.run_with_file(diff_adding("src/lib.rs", 3, "a", "b", "c"), items, ["--test-code", "@/tests.txt"])
        self.assertEqual((status, out, written), (0, "", "src/lib.rs:3-5\n"))

    def test_an_unjudged_line_beside_test_code_exits_1_and_both_are_given(self):
        items = {"src/lib.rs": {"nested": [], "marked": [], "tests": [{"start": [3, 1], "end": [3, 9]}], "declarations": []}}
        status, out, written = self.run_with_file(diff_adding("src/lib.rs", 3, "a", "b"), items, ["--test-code", "@/tests.txt"])
        self.assertEqual((status, out, written), (1, "src/lib.rs:4: b\n", "src/lib.rs:3\n"))

    def test_without_the_option_nothing_is_written_and_the_test_code_is_not_unjudged(self):
        items = {"src/lib.rs": {"nested": [], "marked": [], "tests": [{"start": [3, 1], "end": [3, 9]}], "declarations": []}}
        self.assertEqual(self.run_with_file(diff_adding("src/lib.rs", 3, "a"), items, []), (0, "", None))

    def test_the_option_needs_its_file_and_is_for_the_listing_form_only(self):
        items = {"src/lib.rs": {"nested": [], "marked": [], "tests": [], "declarations": []}}
        self.assertEqual(self.run_with_file(diff_adding("src/lib.rs", 3, "a"), items, ["--test-code"])[0], 2)
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            diff = pathlib.Path(folder) / "change.diff"
            diff.write_text(diff_adding("src/lib.rs", 3, "a"))
            self.assertEqual(mu.main(["mutants_unjudged.py", "--files", str(diff)]), 0)
            self.assertEqual(mu.main(["mutants_unjudged.py", "--files", str(diff), "--test-code", str(pathlib.Path(folder) / "x")]), 2)


class WhichLinesCount(unittest.TestCase):
    def found(self, diff: str, mutants: list[dict], items: dict | None = None) -> list[str]:
        return [f"{added.path}:{added.line}" for added in mu.unjudged(diff, mutants, CONFIG, no_items() if items is None else items)]

    def nested_found(self, mutants: list[dict], nested: list[mu.Item], line: int) -> list[str]:
        return [x.rsplit(":", 1)[1] for x in self.found(diff_adding("src/lib.rs", line, "x"), mutants, {"src/lib.rs": mu.FileItems(nested, [], [], [])})]

    def test_a_line_of_a_nested_function_counts_only_when_that_function_is_the_function_of_a_mutant(self):
        outer = mutant("src/lib.rs", 2, (1, 6))
        inner = mutant_in("src/lib.rs", ((3, 9), (3, 10)), ((2, 5), (4, 6)))
        nested = [mu.Item("fn", ((2, 5), (4, 6)))]
        self.assertEqual(self.nested_found([outer], nested, 3), ["3"])
        self.assertEqual(self.nested_found([outer, inner], nested, 3), [])
        self.assertEqual(self.nested_found([outer], nested, 5), [])

    def test_a_nested_function_is_known_by_where_it_starts_and_ends_to_the_column(self):
        outer = mutant("src/lib.rs", 2, (1, 6))
        wrong_column = mutant_in("src/lib.rs", ((3, 9), (3, 10)), ((2, 6), (4, 6)))
        wrong_end = mutant_in("src/lib.rs", ((3, 9), (3, 10)), ((2, 5), (4, 7)))
        nested = [mu.Item("fn", ((2, 5), (4, 6)))]
        self.assertEqual(self.nested_found([outer, wrong_column], nested, 3), ["3"])
        self.assertEqual(self.nested_found([outer, wrong_end], nested, 3), ["3"])

    def test_an_item_that_is_not_a_function_needs_a_mutant_inside_it_that_holds_the_line(self):
        outer = mutant("src/lib.rs", 2, (1, 6))
        const = mu.Item("item", ((3, 5), (3, 30)))
        inside = mutant_in("src/lib.rs", ((3, 20), (3, 25)), ((1, 1), (6, 2)))
        beside = mutant_in("src/lib.rs", ((4, 5), (4, 6)), ((1, 1), (6, 2)))
        self.assertEqual(self.nested_found([outer], [const], 3), ["3"])
        self.assertEqual(self.nested_found([outer, beside], [const], 3), ["3"])
        self.assertEqual(self.nested_found([outer, inside], [const], 3), [])

    def test_the_innermost_item_decides_for_a_line_in_a_function_in_a_function_in_a_function(self):
        a_body = mutant_in("src/lib.rs", ((2, 5), (6, 6)), ((1, 1), (7, 2)))
        b_body = mutant_in("src/lib.rs", ((3, 9), (5, 10)), ((2, 5), (6, 6)))
        nested = [mu.Item("fn", ((2, 5), (6, 6))), mu.Item("fn", ((3, 9), (5, 10)))]
        self.assertEqual(self.nested_found([a_body, b_body], nested, 4), ["4"])

    def test_a_line_that_holds_two_items_side_by_side_is_judged_only_when_both_are(self):
        outer = mutant("src/lib.rs", 2, (1, 4))
        judged = mutant_in("src/lib.rs", ((3, 20), (3, 21)), ((3, 5), (3, 30)))
        nested = [mu.Item("fn", ((3, 5), (3, 30))), mu.Item("fn", ((3, 40), (3, 60)))]
        self.assertEqual(self.nested_found([outer, judged], nested, 3), ["3"])
        self.assertEqual(self.nested_found([outer, judged], nested[:1], 3), [])

    def test_a_method_of_an_impl_in_a_function_is_judged_by_its_own_mutants_and_the_impl_header_is_not(self):
        outer = mutant("src/lib.rs", 2, (1, 9))
        method = mutant_in("src/lib.rs", ((5, 13), (5, 18)), ((4, 9), (6, 10)))
        nested = [mu.Item("item", ((3, 5), (7, 6))), mu.Item("fn", ((4, 9), (6, 10)))]
        self.assertEqual(self.nested_found([outer, method], nested, 5), [])
        self.assertEqual(self.nested_found([outer, method], nested, 4), [])
        self.assertEqual(self.nested_found([outer, method], nested, 3), ["3"])

    def test_a_mutant_that_fills_the_item_exactly_judges_it_and_one_that_starts_or_ends_outside_does_not(self):
        outer = mutant("src/lib.rs", 2, (1, 6))
        const = mu.Item("item", ((3, 5), (3, 30)))
        exact = mutant_in("src/lib.rs", ((3, 5), (3, 30)), ((1, 1), (6, 2)))
        starts_before = mutant_in("src/lib.rs", ((3, 4), (3, 30)), ((1, 1), (6, 2)))
        ends_after = mutant_in("src/lib.rs", ((3, 5), (3, 31)), ((1, 1), (6, 2)))
        self.assertEqual(self.nested_found([outer, exact], [const], 3), [])
        self.assertEqual(self.nested_found([outer, starts_before], [const], 3), ["3"])
        self.assertEqual(self.nested_found([outer, ends_after], [const], 3), ["3"])

    def test_two_items_of_the_same_span_are_both_innermost(self):
        outer = mutant("src/lib.rs", 2, (1, 6))
        inside = mutant_in("src/lib.rs", ((3, 20), (3, 21)), ((1, 1), (6, 2)))
        twin = [mu.Item("item", ((3, 5), (3, 30))), mu.Item("fn", ((3, 5), (3, 30)))]
        self.assertEqual(self.nested_found([outer, inside], twin[:1], 3), [])
        self.assertEqual(self.nested_found([outer, inside], twin, 3), ["3"])

    def test_a_line_inside_a_marked_span_is_named_though_a_mutant_spans_it(self):
        outer = mutant("src/lib.rs", 3, (1, 6))
        marked = {"src/lib.rs": mu.FileItems([], [((3, 5), (3, 30))], [], [])}
        self.assertEqual(self.found(diff_adding("src/lib.rs", 3, "x"), [outer], marked), ["src/lib.rs:3"])
        self.assertEqual(self.found(diff_adding("src/lib.rs", 2, "x"), [outer], marked), [])
        self.assertEqual(self.found(diff_adding("src/lib.rs", 4, "x"), [outer], marked), [])

    def test_a_marked_span_names_every_line_it_covers_first_and_last_included(self):
        outer = mutant("src/lib.rs", 3, (1, 9))
        marked = {"src/lib.rs": mu.FileItems([], [((3, 5), (6, 6))], [], [])}
        diff = diff_adding("src/lib.rs", 2, "a", "b", "c", "d", "e", "f")
        self.assertEqual(self.found(diff, [outer], marked), [f"src/lib.rs:{line}" for line in (3, 4, 5, 6)])

    def test_a_mark_in_another_file_names_nothing_here(self):
        outer = mutant("src/lib.rs", 3, (1, 6))
        marked = {"src/lib.rs": mu.FileItems([], [], [], []), "src/other.rs": mu.FileItems([], [((1, 1), (9, 1))], [], [])}
        self.assertEqual(self.found(diff_adding("src/lib.rs", 3, "x"), [outer], marked), [])

    def test_a_file_with_no_items_given_is_an_answer_it_cannot_give(self):
        with self.assertRaises(KeyError):
            mu.unjudged(diff_adding(FILE, 5, "let a = 1;"), [mutant(FILE, 5)], CONFIG, {})

    def test_a_character_that_python_but_not_git_ends_a_line_at_moves_no_line_number(self):
        existing = mutant("src/lib.rs", 5, (4, 6))
        for separator in ("\r", "\x0b", "\x0c", "\x1c", "\x1d", "\x1e", "\x85", "\u2028", "\u2029"):
            with self.subTest(repr(separator)):
                diff = diff_adding("src/lib.rs", 1, f"// n{separator} {separator} ", "#[mutants::skip]", "fn s() { decide(); }")
                self.assertEqual([f"{added.line}" for added in mu.unjudged(diff, [existing], CONFIG, no_items())], ["2", "3"])

    def test_the_diff_file_is_read_with_its_line_ends_as_they_are(self):
        existing = mutant("src/lib.rs", 5, (4, 6))
        diff = diff_adding("src/lib.rs", 1, "// n\r x", "#[mutants::skip]", "fn s() { decide(); }")
        status, output = run_main(diff, [existing])
        self.assertEqual((status, output.splitlines()), (1, ["src/lib.rs:2: #[mutants::skip]", "src/lib.rs:3: fn s() { decide(); }"]))

    def test_a_file_with_crlf_line_ends_is_read_at_the_numbers_git_counts(self):
        existing = mutant("src/lib.rs", 5, (4, 6))
        lines = ["// n", "#[mutants::skip]", "fn s() { decide(); }"]
        header, body = diff_adding("src/lib.rs", 1, *lines).split("@@\n", 1)
        diff = header + "@@\n" + body.replace("\n", "\r\n")
        self.assertEqual([f"{added.line}" for added in mu.unjudged(diff, [existing], CONFIG, no_items())], ["2", "3"])

    def test_a_line_in_the_span_of_a_mutant_is_judged(self):
        self.assertEqual(self.found(diff_adding(FILE, 5, "let a = 1;"), [mutant(FILE, 5)]), [])

    def test_a_line_in_the_function_of_a_mutant_is_judged_too_signature_and_closing_brace(self):
        diff = diff_adding(FILE, 3, "pub fn f() -> bool {", "    true", "}")
        self.assertEqual(self.found(diff, [mutant(FILE, 4, function=(3, 5))]), [])

    def test_a_line_that_no_mutant_takes_in_is_not(self):
        self.assertEqual(self.found(diff_adding(FILE, 5, "let a = 1;"), [mutant(FILE, 4), mutant(FILE, 6)]), [f"{FILE}:5"])

    def test_a_mutant_of_another_file_takes_in_nothing(self):
        self.assertEqual(self.found(diff_adding(FILE, 5, "let a = 1;"), [mutant("crates/agency-core/src/other.rs", 5)]), [f"{FILE}:5"])

    def test_a_listing_with_no_function_for_a_mutant_is_read(self):
        self.assertEqual(self.found(diff_adding(FILE, 5, "let a = 1;"), [mutant(FILE, 5, function=None)]), [])

    def test_a_blank_line_and_a_comment_line_are_not_code(self):
        diff = diff_adding(FILE, 5, "", "   ", "// a note", "    /// a doc line", "let a = 1;")
        self.assertEqual(self.found(diff, []), [f"{FILE}:9"])

    def test_a_line_that_only_starts_like_a_comment_is_code(self):
        self.assertEqual(self.found(diff_adding(FILE, 5, "*p = 3; // set", "/* x */ decide();"), []), [f"{FILE}:5", f"{FILE}:6"])

    def test_the_files_that_are_tests_are_not_read(self):
        for path in ("crates/agency-core/tests/units.rs", "crates/agency-core/src/funding_forecast/tests.rs"):
            with self.subTest(path):
                self.assertEqual(self.found(diff_adding(path, 1, "let a = 1;"), []), [])

    def test_a_file_under_src_bin_is_a_program_and_is_read(self):
        path = "crates/agency-core/src/bin/tool.rs"
        self.assertEqual(self.found(diff_adding(path, 1, "let a = 1;"), []), [f"{path}:1"])

    def test_a_file_that_is_not_rust_is_not_read(self):
        self.assertEqual(self.found(diff_adding("docs/a.md", 1, "#[mutants::skip]"), []), [])

    def test_removed_lines_take_no_number_and_context_lines_take_one(self):
        diff = f"diff --git a/{FILE} b/{FILE}\n--- a/{FILE}\n+++ b/{FILE}\n@@ -10,4 +10,3 @@\n context\n-gone\n-gone too\n+added\n context\n"
        self.assertEqual(self.found(diff, []), [f"{FILE}:11"])

    def test_every_hunk_and_every_file_of_a_diff_is_read(self):
        other = "crates/agency-core/src/other.rs"
        diff = (diff_adding(FILE, 5, "let a = 1;") + "@@ -40,0 +41,1 @@\n+let b = 2;\n" + diff_adding(other, 1, "let c = 3;"))
        self.assertEqual(self.found(diff, []), [f"{FILE}:5", f"{FILE}:41", f"{other}:1"])

    def test_a_new_file_is_numbered_from_one_and_a_deleted_file_has_no_added_line(self):
        new = f"diff --git a/{FILE} b/{FILE}\nnew file mode 100644\n--- /dev/null\n+++ b/{FILE}\n@@ -0,0 +1,2 @@\n+let a = 1;\n+let b = 2;\n"
        self.assertEqual(self.found(new, []), [f"{FILE}:1", f"{FILE}:2"])
        gone = f"diff --git a/{FILE} b/{FILE}\ndeleted file mode 100644\n--- a/{FILE}\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-let a = 1;\n-let b = 2;\n"
        self.assertEqual(self.found(gone, []), [])

    def test_an_added_line_that_starts_with_two_pluses_is_a_line_and_not_a_header(self):
        diff = diff_adding(FILE, 5, "++ counter;", "let next = 1;")
        self.assertEqual(self.found(diff, []), [f"{FILE}:5", f"{FILE}:6"])

    def test_a_file_name_with_a_non_ascii_character_is_read_and_named(self):
        path = "crates/agency-core/src/\u00e9.rs"
        self.assertEqual(self.found(diff_adding(path, 5, "let caf\u00e9 = 1;"), []), [f"{path}:5"])
        status, output = run_main(diff_adding(path, 5, "let caf\u00e9 = 1;"), [])
        self.assertEqual((status, output), (1, f"{path}:5: let caf\u00e9 = 1;\n"))

    def test_a_file_name_with_a_space_is_read_though_git_ends_its_header_with_a_tab(self):
        path = "crates/agency-core/src/a b.rs"
        diff = diff_adding(path, 5, "let a = 1;").replace(f"+++ b/{path}\n", f"+++ b/{path}\t\n")
        self.assertEqual(self.found(diff, []), [f"{path}:5"])

    def test_a_no_newline_marker_is_not_a_line(self):
        diff = diff_adding(FILE, 5, "let a = 1;") + "\\ No newline at end of file\n" + "@@ -9,0 +9,1 @@\n+let b = 2;\n"
        self.assertEqual(self.found(diff, []), [f"{FILE}:5", f"{FILE}:9"])


class WhatItSays(unittest.TestCase):
    def test_a_change_that_is_all_judged_exits_0_and_prints_nothing(self):
        self.assertEqual(run_main(diff_adding(FILE, 5, "let a = 1;"), [mutant(FILE, 5)]), (0, ""))

    def test_a_line_that_is_not_judged_exits_1_and_names_the_file_the_line_and_the_text(self):
        status, output = run_main(diff_adding(FILE, 5, "    let a = 1;"), [])
        self.assertEqual((status, output), (1, f"{FILE}:5: let a = 1;\n"))

    def test_a_listing_or_a_config_that_cannot_be_read_exits_2_and_never_guesses(self):
        for mutants, config in (("not json", CONFIG), ([{"file": FILE}], CONFIG), ("{}", CONFIG), ([], "not json"), ([], {})):
            with self.subTest((mutants, config)):
                self.assertEqual(run_main(diff_adding(FILE, 5, "let a = 1;"), mutants, config)[0], 2)

    def test_the_lines_are_written_as_utf8_whatever_the_locale_of_the_runner(self):
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            (root / "change.diff").write_text(diff_adding(FILE, 5, "let caf\u00e9 = 1;"), encoding="utf-8")
            (root / "list.json").write_text("[]")
            (root / "items.json").write_text(json.dumps({FILE: {"nested": [], "marked": [], "tests": [], "declarations": []}}))
            env = {**os.environ, "LC_ALL": "C", "PYTHONUTF8": "0", "PYTHONCOERCECLOCALE": "0"}
            script = str(ROOT / "scripts" / "ci" / "mutants_unjudged.py")
            arguments = [sys.executable, "-B", script, str(root / "change.diff"), str(root / "list.json"), str(root / "items.json")]
            done = subprocess.run(arguments, env=env, cwd=root, capture_output=True)
        self.assertEqual((done.returncode, done.stdout.decode("utf-8")), (1, f"{FILE}:5: let caf\u00e9 = 1;\n"), done.stderr)

    def test_items_that_are_not_given_or_not_items_exit_2_and_never_guess(self):
        diff = diff_adding(FILE, 5, "let a = 1;")
        nested = {"kind": "fn", "start": [1, 1], "end": [2, 3]}
        whole = {"nested": [], "marked": [], "tests": [], "declarations": []}
        for items in ({}, "not json", "[]", {FILE: []}, {FILE: {**whole, "nested": [{"kind": "fn"}]}}, {FILE: {**whole, "nested": [{**nested, "start": [1]}]}},
                      {FILE: {"nested": []}}, {FILE: {"nested": [], "marked": []}}, {FILE: {"nested": [], "marked": [], "tests": []}},
                      {FILE: {**whole, "tests": [{"start": [1, 1]}]}}, {FILE: {**whole, "marked": [{"start": [1, 1]}]}},
                      {FILE: {**whole, "declarations": [{"start": [1, 1]}]}}, {FILE: {**whole, "declarations": [{"end": [1, 1]}]}}):
            with self.subTest(items):
                self.assertEqual(run_main(diff, [mutant(FILE, 5)], CONFIG, items)[0], 2)

    def test_files_names_the_rust_files_outside_the_tests_that_get_code_once_each(self):
        diff = (diff_adding(FILE, 5, "let a = 1;", "let b = 2;") + diff_adding("crates/agency-core/tests/units.rs", 1, "let c = 3;")
                + diff_adding("docs/a.md", 1, "x") + diff_adding("crates/agency-core/src/only_comments.rs", 1, "// note", "")
                + diff_adding("crates/agency-core/src/other.rs", 1, "let d = 4;"))
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "change.diff").write_text(diff)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                status = mu.main(["mutants_unjudged.py", "--files", str(pathlib.Path(folder) / "change.diff")])
        self.assertEqual((status, out.getvalue().splitlines()), (0, [FILE, "crates/agency-core/src/other.rs"]))

    def test_files_leaves_out_what_the_given_config_says_is_a_test(self):
        diff = diff_adding(FILE, 5, "let a = 1;") + diff_adding("crates/agency-core/src/other.rs", 1, "let b = 2;")
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            (root / "change.diff").write_text(diff)
            (root / "config.json").write_text(json.dumps({**CONFIG, "testFiles": [FILE]}))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                status = mu.main(["mutants_unjudged.py", "--files", str(root / "change.diff"), str(root / "config.json")])
        self.assertEqual((status, out.getvalue().splitlines()), (0, ["crates/agency-core/src/other.rs"]))

    def test_the_kind_of_an_item_decides_how_it_is_judged(self):
        diff = diff_adding(FILE, 3, "x")
        listing = [mutant(FILE, 2, (1, 6)), {**mutant(FILE, 3), "span": span((3, 20), (3, 25))}]
        as_item = {FILE: {"nested": [{"kind": "item", "start": [3, 5], "end": [3, 30]}], "marked": [], "tests": [], "declarations": []}}
        as_function = {FILE: {"nested": [{"kind": "fn", "start": [3, 5], "end": [3, 30]}], "marked": [], "tests": [], "declarations": []}}
        self.assertEqual(run_main(diff, listing, CONFIG, as_item), (0, ""))
        self.assertEqual(run_main(diff, listing, CONFIG, as_function)[0], 1)

    def test_files_of_a_diff_that_cannot_be_read_exits_2(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mu.main(["mutants_unjudged.py", "--files", "/nonexistent/a.diff"]), 2)
            self.assertEqual(mu.main(["mutants_unjudged.py", "--files"]), 2)

    def test_a_file_name_that_git_still_writes_in_quotes_exits_2_and_never_guesses(self):
        for quoted in ('"b/src/\\303\\251.rs"', '"b/src/a\\"b.rs"', '"b/src/a\\tb.rs"'):
            with self.subTest(quoted):
                diff = f'diff --git {quoted} {quoted}\n--- {quoted}\n+++ {quoted}\n@@ -5,0 +5,1 @@\n+let a = 1;\n'
                self.assertEqual(run_main(diff, [])[0], 2)

    def test_a_file_that_is_not_there_exits_2(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mu.main(["mutants_unjudged.py", "/nonexistent/a.diff", "/nonexistent/b.json", "/nonexistent/c.json"]), 2)

    def test_the_wrong_number_of_arguments_exits_2(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mu.main(["mutants_unjudged.py"]), 2)


if __name__ == "__main__":
    unittest.main()
