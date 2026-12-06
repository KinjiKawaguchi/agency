"""scripts/ci/mutants_unjudged.py: what is not an added line that no mutant is made of: a renamed file's unchanged lines, a line no mutation tool can
mutate (an attribute alone on its line, brackets, a lone `else`, a plain `struct` header), and a `use` or `mod name;` that replaces none.

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged_syntax.py

Each pattern of the script is held by a case that it takes in and a near one that it leaves named, so that removing a branch, or widening it, fails one.
"""
import json
import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import mutants_unjudged as mu  # noqa: E402
from test_mutants_unjudged import CAPTURED, CONFIG, FILE, diff_adding, no_items  # noqa: E402


def named(*lines: str, removed: tuple[str, ...] = ()) -> list[str]:
    """The lines (of those added together, in a file no mutant is made of and no item is declared) that the check names."""
    diff = diff_adding(FILE, 1, *lines, removed=removed)
    return [added.text.strip() for added in mu.unjudged(diff, [], CONFIG, no_items())]


class ARenamedFile(unittest.TestCase):
    """A file that moved keeps its lines: the diff, made with rename detection, adds only what the move changed."""

    RENAME = (
        "diff --git a/crates/agency-core/src/limits.rs b/crates/agency-core/src/limits/mod.rs\n"
        "similarity index {similarity}%\n"
        "rename from crates/agency-core/src/limits.rs\n"
        "rename to crates/agency-core/src/limits/mod.rs\n"
    )

    def judged(self, diff: str) -> list[str]:
        paths = {"crates/agency-core/src/limits/mod.rs": {"nested": [], "marked": [], "tests": [], "declarations": []}}
        return [added.text.strip() for added in mu.unjudged(diff, [], CONFIG, mu.items_by_file(paths))]

    def test_a_pure_rename_adds_no_line(self):
        diff = self.RENAME.format(similarity=100)
        self.assertEqual(mu.added_lines(diff), [])
        self.assertEqual(self.judged(diff), [])

    def test_a_renamed_file_with_one_changed_code_line_is_named_on_that_line_only(self):
        diff = self.RENAME.format(similarity=90) + (
            "--- a/crates/agency-core/src/limits.rs\n+++ b/crates/agency-core/src/limits/mod.rs\n"
            "@@ -3,3 +3,3 @@\n let kept = 1;\n-let limit = 5;\n+let limit = 6;\n let also_kept = 2;\n"
        )
        self.assertEqual(self.judged(diff), ["let limit = 6;"])

    def test_the_diff_of_a_run_is_made_with_rename_detection_whatever_the_configuration_says(self):
        self.assertIn("diff --no-color -M ", (ROOT / "scripts" / "ci" / "mutants-in-diff.sh").read_text())

    def test_a_module_moved_and_given_its_declarations_is_named_on_no_line(self):
        """The change of agency#2907 (plugins.rs became plugins/mod.rs, with a new file beside it), as it was listed and read by the real tools."""
        items = mu.items_by_file(json.loads((CAPTURED / "renamed-module.items.json").read_text()))
        found = mu.unjudged((CAPTURED / "renamed-module.diff").read_text(), json.loads((CAPTURED / "renamed-module.json").read_text()), CONFIG, items)
        self.assertEqual([f"{added.path}:{added.line}" for added in found], [])


class AnAttributeAlone(unittest.TestCase):
    def test_a_complete_attribute_alone_on_its_line_is_not_named(self):
        for line in ("#[derive(Default)]", "    #![allow(dead_code)]", '#[doc = "a ] inside"]', "#[cfg(feature = \"x\")]  ",
                     '#[doc = "say \\"]\\" now"]'):
            with self.subTest(line):
                self.assertEqual(named(line), [])

    def test_an_attribute_with_more_on_its_line_or_not_closed_on_it_is_named(self):
        for line in ("#[a] let x = v[0]", "#[cfg_attr(", "#[a] fn f() {}", "#[a]]", "#[a"):
            with self.subTest(line):
                self.assertEqual(named(line), [line])

    def test_an_attribute_naming_mutants_is_named_even_when_nothing_else_marks_it(self):
        for line in ("#[mutants::skip]", "#[cfg_attr(miri, mutants::skip)]"):
            with self.subTest(line):
                self.assertEqual(named(line), [line])


class AnyOtherSyntax(unittest.TestCase):
    def test_closing_brackets_an_opening_brace_and_a_lone_else_are_not_named(self):
        for line in ("}", "    };", "  }),", "})));", "]", "{", "else {", "} else {"):
            with self.subTest(line):
                self.assertEqual(named(line), [])

    def test_a_line_with_an_expression_beside_a_bracket_is_named(self):
        for line in ("} else if ready {", "let a = {", "x;", "}.run()", "{ run() }", "else run();"):
            with self.subTest(line):
                self.assertEqual(named(line), [line])

    def test_a_plain_struct_header_is_not_named_whatever_its_form(self):
        for line in ("struct A;", "pub struct A {", "pub(crate) struct A<T, 'a> {", "pub struct Descriptions(Mutex<HashMap<Id, (Config, Description)>>);",
                     "pub struct A(pub u8, String);"):
            with self.subTest(line):
                self.assertEqual(named(line), [])

    def test_a_struct_header_with_a_bound_a_length_a_number_a_where_clause_or_a_default_is_named(self):
        for line in ("struct A<T: Clone>(T);", "struct A<const N: usize>(u8);", "struct A([u8; 4]);", "struct A(u8, 3);", "struct A where T {", "struct A([u8; N]);",
                     "struct A<T = u8>(T);", "pub struct A(m!());", "struct A<{ N }>;"):
            with self.subTest(line):
                self.assertEqual(named(line), [line])

    def test_an_enum_a_trait_and_an_impl_header_are_still_named_without_a_mutant(self):
        for line in ("enum E {", "trait T {", "impl A {"):
            with self.subTest(line):
                self.assertEqual(named(line), [line])


def import_items(path: str, imports: tuple[tuple[int, int], ...], others: tuple[tuple[int, int], ...] = ()) -> dict:
    """A file whose declarations are `imports` (a `use` or `mod name;`, first and last line) and `others` (a field, a brace)."""
    spans = lambda pairs: [((first, 1), (last, 2)) for first, last in pairs]  # noqa: E731
    return {path: mu.FileItems([], [], [], spans(imports + others), spans(imports))}


class AnImport(unittest.TestCase):
    """An added `use` or `mod name;` stands where another one was only when the file also removes one."""

    def judged(self, removed: tuple[str, ...], added: tuple[str, ...] = ("mod described;",), imports=((1, 1),), others=()) -> list[int]:
        diff = diff_adding(FILE, 1, *added, removed=removed)
        return [found.line for found in mu.unjudged(diff, [], CONFIG, import_items(FILE, imports, others))]

    def test_an_added_mod_of_a_file_that_removes_only_code_or_comments_is_not_named(self):
        self.assertEqual(self.judged(removed=("let a = 1;", "// mod old;", "    }")), [])

    def test_an_added_use_of_a_file_that_removes_nothing_is_not_named(self):
        self.assertEqual(self.judged(removed=(), added=("use a::b;",)), [])

    def test_an_added_mod_or_use_is_named_when_the_file_removes_one(self):
        for removed in ("mod old;", "pub mod old;", "    use a::old;", "pub use a::old;", "pub(crate) use a::old;", "mod old {", "use{a::b};"):
            with self.subTest(removed):
                self.assertEqual(self.judged(removed=(removed,)), [1])

    def test_it_is_the_removal_of_any_line_that_counts_not_the_last_one(self):
        self.assertEqual(self.judged(removed=("use a::old;", "let a = 1;")), [1])

    def test_a_removed_name_that_only_starts_like_the_keywords_is_not_an_import(self):
        for removed in ("module_count();", "used = 1;", "modify(a);", "pub fn use_it() {}"):
            with self.subTest(removed):
                self.assertEqual(self.judged(removed=(removed,)), [])

    def test_the_removal_in_another_hunk_of_the_same_file_counts(self):
        diff = (
            f"diff --git a/{FILE} b/{FILE}\n--- a/{FILE}\n+++ b/{FILE}\n"
            "@@ -1,0 +1,1 @@\n+mod described;\n@@ -20,1 +20,0 @@\n-use a::old;\n"
        )
        found = mu.unjudged(diff, [], CONFIG, import_items(FILE, ((1, 1),)))
        self.assertEqual([added.line for added in found], [1])

    def test_a_multi_line_use_list_added_to_is_not_named_when_no_import_starts_in_what_the_file_removes(self):
        added = ("    Description, PluginAttachInput,", "    UnitOf, MAX_ATTACHMENTS,")
        self.assertEqual(self.judged(removed=("    PluginAttachInput, UnitOf,",), added=added, imports=((1, 2),)), [])

    def test_a_multi_line_use_list_is_named_when_the_file_removes_a_use(self):
        added = ("    Description, PluginAttachInput,", "    UnitOf, MAX_ATTACHMENTS,")
        self.assertEqual(self.judged(removed=("use old::{",), added=added, imports=((1, 2),)), [1, 2])

    def test_any_other_pure_syntax_of_a_file_that_removes_a_line_is_still_named(self):
        for removed in ("let a = 1;", "use a::old;"):
            with self.subTest(removed):
                self.assertEqual(self.judged(removed=(removed,), added=("    pub limit: u32,",), imports=(), others=((1, 1),)), [1])

    def test_an_import_that_carries_a_mark_or_no_declaration_is_judged_as_before(self):
        diff = diff_adding(FILE, 1, "mod described;", removed=())
        marked = {FILE: mu.FileItems([], [((1, 1), (1, 2))], [], [((1, 1), (1, 2))], [((1, 1), (1, 2))])}
        self.assertEqual([found.line for found in mu.unjudged(diff, [], CONFIG, marked)], [1])
        self.assertEqual([found.line for found in mu.unjudged(diff, [], CONFIG, no_items())], [1])


if __name__ == "__main__":
    unittest.main()
