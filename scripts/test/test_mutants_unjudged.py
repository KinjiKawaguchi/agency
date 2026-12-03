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
CONFIG = json.loads((ROOT / ".github" / "machine-ready.json").read_text())
FILE = "crates/agency-core/src/limits.rs"


def captured(name: str) -> list[str]:
    """The lines of `src/lib.rs` that the captured change adds and the captured listing and items do not take in."""
    items = mu.items_by_file(json.loads((CAPTURED / f"{name}.items.json").read_text()))
    found = mu.unjudged((CAPTURED / f"{name}.diff").read_text(), json.loads((CAPTURED / f"{name}.json").read_text()), CONFIG, items)
    return [f"{added.line}" for added in found]


def no_items() -> dict:
    return collections.defaultdict(lambda: mu.FileItems([], []))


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
        return {added.path: {"nested": [], "marked": []} for added in mu.added_lines(diff)}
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
        # `struct Config` and its braces (15, 18) are outside every function
        self.assertEqual(captured("marks"), ["2", "3", "9", "10", "15", "16", "17", "18", "22", "23", "32", "33", "38", "39", "44", "45", "46", "47"])

    def test_an_inner_attribute_naming_mutants_marks_the_whole_file(self):
        self.assertEqual(captured("file-mark"), ["1", "3", "4", "5"])

    def test_a_braced_const_argument_before_the_body_does_not_hide_a_nested_function(self):
        self.assertEqual(captured("where"), ["5", "6", "7", "8"])

    def test_a_nested_function_with_mutants_of_its_own_is_judged_and_the_items_around_it_are_not(self):
        # inner (2-5) and the method open (8-11) have mutants; `struct Gate;` (6), the header of the impl (7) and its closing brace (12) have none
        self.assertEqual(captured("owned"), ["6", "7", "12"])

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

    def test_a_function_that_is_compiled_for_tests_only_is_not_judged(self):
        self.assertEqual(captured("all-added")[5:], ["22", "23"])

    def test_a_line_outside_every_function_is_left_to_a_reviewer(self):
        self.assertIn("17", captured("all-added"))

    def test_a_plain_function_is_judged_whole_signature_body_and_closing_brace(self):
        flagged = captured("all-added")
        for line in ("1", "2", "3"):
            self.assertNotIn(line, flagged)

    def test_a_line_added_in_an_impl_that_was_under_the_mark_far_above_the_hunk_is_not_judged(self):
        self.assertEqual(captured("skip"), ["9"])


class WhichLinesCount(unittest.TestCase):
    def found(self, diff: str, mutants: list[dict], items: dict | None = None) -> list[str]:
        return [f"{added.path}:{added.line}" for added in mu.unjudged(diff, mutants, CONFIG, no_items() if items is None else items)]

    def nested_found(self, mutants: list[dict], nested: list[mu.Item], line: int) -> list[str]:
        return [x.rsplit(":", 1)[1] for x in self.found(diff_adding("src/lib.rs", line, "x"), mutants, {"src/lib.rs": mu.FileItems(nested, [])})]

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
        marked = {"src/lib.rs": mu.FileItems([], [((3, 5), (3, 30))])}
        self.assertEqual(self.found(diff_adding("src/lib.rs", 3, "x"), [outer], marked), ["src/lib.rs:3"])
        self.assertEqual(self.found(diff_adding("src/lib.rs", 2, "x"), [outer], marked), [])
        self.assertEqual(self.found(diff_adding("src/lib.rs", 4, "x"), [outer], marked), [])

    def test_a_marked_span_names_every_line_it_covers_first_and_last_included(self):
        outer = mutant("src/lib.rs", 3, (1, 9))
        marked = {"src/lib.rs": mu.FileItems([], [((3, 5), (6, 6))])}
        diff = diff_adding("src/lib.rs", 2, "a", "b", "c", "d", "e", "f")
        self.assertEqual(self.found(diff, [outer], marked), [f"src/lib.rs:{line}" for line in (3, 4, 5, 6)])

    def test_a_mark_in_another_file_names_nothing_here(self):
        outer = mutant("src/lib.rs", 3, (1, 6))
        marked = {"src/lib.rs": mu.FileItems([], []), "src/other.rs": mu.FileItems([], [((1, 1), (9, 1))])}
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
            (root / "items.json").write_text(json.dumps({FILE: {"nested": [], "marked": []}}))
            env = {**os.environ, "LC_ALL": "C", "PYTHONUTF8": "0", "PYTHONCOERCECLOCALE": "0"}
            script = str(ROOT / "scripts" / "ci" / "mutants_unjudged.py")
            arguments = [sys.executable, "-B", script, str(root / "change.diff"), str(root / "list.json"), str(root / "items.json")]
            done = subprocess.run(arguments, env=env, cwd=root, capture_output=True)
        self.assertEqual((done.returncode, done.stdout.decode("utf-8")), (1, f"{FILE}:5: let caf\u00e9 = 1;\n"), done.stderr)

    def test_items_that_are_not_given_or_not_items_exit_2_and_never_guess(self):
        diff = diff_adding(FILE, 5, "let a = 1;")
        nested = {"kind": "fn", "start": [1, 1], "end": [2, 3]}
        for items in ({}, "not json", "[]", {FILE: []}, {FILE: {"nested": [{"kind": "fn"}], "marked": []}},
                      {FILE: {"nested": [{**nested, "start": [1]}], "marked": []}}, {FILE: {"nested": []}},
                      {FILE: {"nested": [], "marked": [{"start": [1, 1]}]}}):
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
        as_item = {FILE: {"nested": [{"kind": "item", "start": [3, 5], "end": [3, 30]}], "marked": []}}
        as_function = {FILE: {"nested": [{"kind": "fn", "start": [3, 5], "end": [3, 30]}], "marked": []}}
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
