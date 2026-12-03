"""scripts/ci/mutants_unjudged.py: the added lines of a change that no mutant is made of (agency#1910).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged.py

The captured cases in scripts/test/mutants-unjudged/ are what the real cargo-mutants listed for a probe crate (test_mutants_unjudged_live.py
lists them again when cargo-mutants is installed, and fails when it says anything else); the rest stand a listing in by hand.
"""
import contextlib
import io
import json
import os
import pathlib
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


SOURCES = {"all-added": "all-added.rs.txt", "skip": "skip-head.rs.txt", "nested": "nested.rs.txt"}


def captured(name: str) -> list[str]:
    """The lines of `src/lib.rs` that the captured change adds and the captured listing does not take in."""
    source = (CAPTURED / SOURCES[name]).read_text()
    found = mu.unjudged((CAPTURED / f"{name}.diff").read_text(), json.loads((CAPTURED / f"{name}.json").read_text()), CONFIG, lambda path: source)
    return [f"{added.line}" for added in found]


def no_source(path: str) -> str:
    return ""


def diff_adding(path: str, first: int, *lines: str, removed: tuple[str, ...] = ()) -> str:
    body = "".join(f"-{line}\n" for line in removed) + "".join(f"+{line}\n" for line in lines)
    return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -{first},{len(removed)} +{first},{len(lines)} @@\n{body}"


def mutant(path: str, line: int, function: tuple[int, int] | None = None) -> dict:
    def span(first: int, last: int) -> dict:
        return {"start": {"line": first, "column": 1}, "end": {"line": last, "column": 2}}

    return {"file": path, "span": span(line, line), "function": {"function_name": "f", "span": span(*function)} if function else None}


def run_main(diff: str, mutants: object, config: object = CONFIG) -> tuple[int, str]:
    with tempfile.TemporaryDirectory() as folder:
        root = pathlib.Path(folder)
        (root / "change.diff").write_text(diff)
        (root / "list.json").write_text(mutants if isinstance(mutants, str) else json.dumps(mutants))
        (root / "config.json").write_text(config if isinstance(config, str) else json.dumps(config))
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            status = mu.main(["mutants_unjudged.py", str(root / "change.diff"), str(root / "list.json"), str(root / "config.json")], no_source)
        return status, out.getvalue()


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
    def found(self, diff: str, mutants: list[dict]) -> list[str]:
        return [f"{added.path}:{added.line}" for added in mu.unjudged(diff, mutants, CONFIG, no_source)]

    def nested_found(self, source: str, mutants: list[dict], line: int) -> list[str]:
        diff = diff_adding("src/lib.rs", line, "x")
        return [f"{added.line}" for added in mu.unjudged(diff, mutants, CONFIG, lambda path: source)]

    def test_a_line_of_a_nested_function_counts_only_when_that_function_has_mutants_of_its_own(self):
        source = "fn outer() {\n    fn inner() {\n        1\n    }\n    inner()\n}\n"
        outer = mutant("src/lib.rs", 2, (1, 6))
        inner = mutant("src/lib.rs", 3, (2, 4))
        inner["function"]["function_name"] = "inner"
        outer["function"]["function_name"] = "outer"
        self.assertEqual(self.nested_found(source, [outer], 3), ["3"])
        self.assertEqual(self.nested_found(source, [outer, inner], 3), [])
        self.assertEqual(self.nested_found(source, [outer], 5), [])

    def test_a_nested_function_is_known_by_its_name_and_where_it_ends(self):
        source = "fn outer() {\n    fn inner() {\n        1\n    }\n    inner()\n}\nfn inner() {\n    2\n}\n"
        outer = mutant("src/lib.rs", 2, (1, 6))
        outer["function"]["function_name"] = "outer"
        other = mutant("src/lib.rs", 8, (7, 9))
        other["function"]["function_name"] = "inner"
        self.assertEqual(self.nested_found(source, [outer, other], 3), ["3"])

    def test_the_innermost_item_decides_for_a_line_in_a_function_in_a_function_in_a_function(self):
        source = "fn a() {\n    fn b() {\n        fn c() {\n            1\n        }\n    }\n}\n"
        mutants = []
        for name, body, whole in (("a", 2, (1, 7)), ("b", 3, (2, 6))):
            made = mutant("src/lib.rs", body, whole)
            made["function"]["function_name"] = name
            mutants.append(made)
        self.assertEqual(self.nested_found(source, mutants, 4), ["4"])

    def test_a_file_is_read_once_however_many_lines_the_change_adds_to_it(self):
        reads = []

        def read(path: str) -> str:
            reads.append(path)
            return "fn f() {\n    1\n}\n"

        diff = diff_adding("src/lib.rs", 1, "fn f() {", "    1", "}")
        mu.unjudged(diff, [mutant("src/lib.rs", 2, (1, 3))], CONFIG, read)
        self.assertEqual(reads, ["src/lib.rs"])

    def test_a_character_that_python_but_not_git_ends_a_line_at_moves_no_line_number(self):
        existing = mutant("src/lib.rs", 5, (4, 6))
        for separator in ("\r", "\x0b", "\x0c", "\x1c", "\x1d", "\x1e", "\x85", "\u2028", "\u2029"):
            with self.subTest(repr(separator)):
                diff = diff_adding("src/lib.rs", 1, f"// n{separator} {separator} ", "#[mutants::skip]", "fn s() { decide(); }")
                self.assertEqual([f"{added.line}" for added in mu.unjudged(diff, [existing], CONFIG, no_source)], ["2", "3"])

    def test_the_same_characters_in_a_source_line_move_no_line_number_of_a_nested_item(self):
        outer = mutant("src/lib.rs", 3, (2, 5))
        outer["function"]["function_name"] = "outer"
        for separator in ("\r", "\x0b", "\x0c", "\x85", "\u2028"):
            with self.subTest(repr(separator)):
                source = f"// note{separator} x\nfn outer() {{\n    fn inner() {{}}\n}}\n"
                self.assertEqual(self.nested_found(source, [outer], 3), ["3"])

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
        self.assertEqual([f"{added.line}" for added in mu.unjudged(diff, [existing], CONFIG, no_source)], ["2", "3"])

    def test_the_files_are_read_with_their_line_ends_as_they_are(self):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / "a.rs"
            path.write_bytes(b"// note\r x\r\ny\n")
            self.assertEqual(mu.read_source(str(path)), "// note\r x\r\ny\n")

    def test_a_source_that_cannot_be_read_exits_2(self):
        def unreadable(path: str) -> str:
            raise FileNotFoundError(path)

        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            (root / "change.diff").write_text(diff_adding(FILE, 5, "x"))
            (root / "list.json").write_text("[]")
            with contextlib.redirect_stderr(io.StringIO()):
                status = mu.main(["mutants_unjudged.py", str(root / "change.diff"), str(root / "list.json")], unreadable)
        self.assertEqual(status, 2)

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
            (root / "crates" / "agency-core" / "src").mkdir(parents=True)
            (root / FILE).write_text("let caf\u00e9 = 1;\n", encoding="utf-8")
            env = {**os.environ, "LC_ALL": "C", "PYTHONUTF8": "0", "PYTHONCOERCECLOCALE": "0"}
            script = str(ROOT / "scripts" / "ci" / "mutants_unjudged.py")
            done = subprocess.run([sys.executable, "-B", script, str(root / "change.diff"), str(root / "list.json")], env=env, cwd=root, capture_output=True)
        self.assertEqual((done.returncode, done.stdout.decode("utf-8")), (1, f"{FILE}:5: let caf\u00e9 = 1;\n"), done.stderr)

    def test_a_file_name_that_git_still_writes_in_quotes_exits_2_and_never_guesses(self):
        for quoted in ('"b/src/\\303\\251.rs"', '"b/src/a\\"b.rs"', '"b/src/a\\tb.rs"'):
            with self.subTest(quoted):
                diff = f'diff --git {quoted} {quoted}\n--- {quoted}\n+++ {quoted}\n@@ -5,0 +5,1 @@\n+let a = 1;\n'
                self.assertEqual(run_main(diff, [])[0], 2)

    def test_a_file_that_is_not_there_exits_2(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mu.main(["mutants_unjudged.py", "/nonexistent/a.diff", "/nonexistent/b.json"]), 2)

    def test_the_wrong_number_of_arguments_exits_2(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(mu.main(["mutants_unjudged.py"]), 2)


if __name__ == "__main__":
    unittest.main()
