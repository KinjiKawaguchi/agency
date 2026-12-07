"""What the real cargo-mutants lists for the probe sources of scripts/test/mutants-unjudged/ (agency#1910).

mutants_unjudged.py reads the listing of `cargo mutants --list --json --in-diff`, so a cargo-mutants that spells its answer or decides what to
skip differently changes what it finds. This lists the probes with the cargo-mutants on the PATH and compares with the captured listings the
other tests read: the files, the spans, and the functions they belong to. It runs where cargo-mutants is installed (the plan of the Rust
mutation run) and is skipped elsewhere.

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged_live.py
    AGENCY_WRITE_MUTANTS_FIXTURES=1 python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged_live.py   # captures them again
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import mutants_unjudged as mu  # noqa: E402

CAPTURED = pathlib.Path(__file__).resolve().parent / "mutants-unjudged"
# The version of cargo-mutants whose `attrs_excluded` (src/visit.rs) scripts/ci/rust-items/src/main.rs copies. test_mutants_unjudged.py fails
# when the workflow installs another one, until the predicates are read again and this file is changed with them.
READ_VERSION = (CAPTURED / "cargo-mutants-version").read_text().strip()
# case -> (the source before the change, or None for a new file; the source after it)
# The sources end in `.txt` so that no Rust check takes them for code of the workspace.
CASES = {
    "all-added": (None, "all-added.rs.txt"),
    "skip": ("skip-base.rs.txt", "skip-head.rs.txt"),
    "nested": (None, "nested.rs.txt"),
    "where": (None, "where.rs.txt"),
    "owned": (None, "nested-owned.rs.txt"),
    "expr-skip": (None, "expr-skip.rs.txt"),
    "marks": (None, "marks.rs.txt"),
    "file-mark": (None, "file-mark.rs.txt"),
    "test-attr": (None, "test-attr.rs.txt"),
    "cfg-test": (None, "cfg-test.rs.txt"),
    "file-test": (None, "file-test.rs.txt"),
    "declarations": (None, "declarations.rs.txt"),
}
# Sources that only rust-items reads: cargo-mutants would follow their `mod x;` to a file the probe does not have, so there is no listing of them.
ITEMS_ONLY = {"behaviour": "behaviour.rs.txt", "residual": "residual.rs.txt", "edges": "edges.rs.txt"}
RUST_ITEMS = pathlib.Path(__file__).resolve().parents[1] / "ci" / "rust-items" / "Cargo.toml"
MANIFEST = '[package]\nname = "probe"\nversion = "0.1.0"\nedition = "2021"\n\n[lib]\npath = "src/lib.rs"\n'


def git(folder: pathlib.Path, *args: str) -> str:
    env = {**os.environ, "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null"}
    config = ["-c", "user.name=probe", "-c", "user.email=probe@example.com", "-c", "commit.gpgsign=false"]
    return subprocess.run(["git", *config, *args], cwd=folder, env=env, check=True, capture_output=True, text=True).stdout


def trimmed(mutants: list[dict]) -> list[dict]:
    """What mutants_unjudged.py reads of a listing, plus the name, so that a changed answer shows."""
    keep = ({"function_name": m["function"]["function_name"], "span": m["function"]["span"]} if m["function"] else None for m in mutants)
    return [{"file": m["file"], "function": f, "genre": m["genre"], "name": m["name"], "span": m["span"]} for m, f in zip(mutants, keep)]


def one_file_crate(folder: str, before: str | None, after: str) -> pathlib.Path:
    """A git repository of a one-file crate whose `src/lib.rs` is `before` (empty for None) at the first commit and `after` in the tree."""
    crate = pathlib.Path(folder)
    (crate / "src").mkdir()
    (crate / "Cargo.toml").write_text(MANIFEST)
    (crate / "src" / "lib.rs").write_text((CAPTURED / before).read_text() if before else "")
    git(crate, "init", "-q")
    git(crate, "add", "-A")
    git(crate, "commit", "-q", "-m", "base")
    (crate / "src" / "lib.rs").write_text((CAPTURED / after).read_text())
    return crate


def list_with_cargo_mutants(before: str | None, after: str) -> tuple[str, list[dict]]:
    """The diff from `before` to `after` as a source file of a one-file crate, and what cargo-mutants lists for it."""
    with tempfile.TemporaryDirectory() as folder:
        crate = one_file_crate(folder, before, after)
        diff = git(crate, "diff", "--no-color", "--", "src/lib.rs")
        (crate / "change.diff").write_text(diff)
        listed = subprocess.run(["cargo", "mutants", "--list", "--json", "--in-diff", "change.diff"], cwd=crate, check=True, capture_output=True, text=True)
        return diff, trimmed(json.loads(listed.stdout or "[]"))  # a change with no mutant is answered with nothing at all


def items_with_rust_items(after: str, target: str) -> dict:
    """What scripts/ci/rust-items prints for the source `after`, read as `src/lib.rs`."""
    with tempfile.TemporaryDirectory() as folder:
        crate = one_file_crate(folder, None, after)
        env = {**os.environ, "CARGO_TARGET_DIR": target}
        done = subprocess.run(["cargo", "run", "--quiet", "--locked", "--manifest-path", str(RUST_ITEMS), "--", "src/lib.rs"],
                              cwd=crate, env=env, check=True, capture_output=True, text=True)
        return json.loads(done.stdout)


@unittest.skipUnless(shutil.which("cargo-mutants"), "cargo-mutants is not installed")
class TheListingOfTheInstalledCargoMutants(unittest.TestCase):
    def test_it_lists_what_was_captured(self):
        for name, (before, after) in CASES.items():
            with self.subTest(name):
                diff, listed = list_with_cargo_mutants(before, after)
                if os.environ.get("AGENCY_WRITE_MUTANTS_FIXTURES") == "1":
                    (CAPTURED / f"{name}.diff").write_text(diff)
                    (CAPTURED / f"{name}.json").write_text(json.dumps(listed, indent=1, sort_keys=True) + "\n")
                self.assertEqual(diff, (CAPTURED / f"{name}.diff").read_text())
                self.assertEqual(listed, json.loads((CAPTURED / f"{name}.json").read_text()))


@unittest.skipUnless(shutil.which("cargo-mutants"), "cargo-mutants is not installed")
class TheInstalledVersion(unittest.TestCase):
    def test_it_is_the_one_whose_exclusions_rust_items_copies(self):
        done = subprocess.run(["cargo-mutants", "mutants", "--version"], check=True, capture_output=True, text=True)
        self.assertEqual(done.stdout.split()[-1], READ_VERSION)


@unittest.skipUnless(shutil.which("cargo"), "cargo is not installed")
class TheMembersOfTheRootWorkspace(unittest.TestCase):
    def test_the_directories_read_from_cargo_toml_are_the_ones_cargo_says_and_desktop_is_not_one(self):
        done = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline"], check=True, capture_output=True, text=True, cwd=ROOT)
        said = sorted(pathlib.Path(package["manifest_path"]).parent.relative_to(ROOT).as_posix() for package in json.loads(done.stdout)["packages"])
        self.assertEqual(mu.workspace_directories(ROOT), said)
        self.assertFalse(mu.in_workspace("desktop/crates/desktop-words/src/lib.rs", said))


@unittest.skipUnless(shutil.which("cargo"), "cargo is not installed")
class TheItemsOfTheHelper(unittest.TestCase):
    def test_it_finds_what_was_captured(self):
        with tempfile.TemporaryDirectory() as target:
            for name, (_, after) in [*CASES.items(), *((name, (None, source)) for name, source in ITEMS_ONLY.items())]:
                with self.subTest(name):
                    items = items_with_rust_items(after, target)
                    if os.environ.get("AGENCY_WRITE_MUTANTS_FIXTURES") == "1":
                        (CAPTURED / f"{name}.items.json").write_text(json.dumps(items, indent=1, sort_keys=True) + "\n")
                    self.assertEqual(items, json.loads((CAPTURED / f"{name}.items.json").read_text()))


def declared_lines(source: str, target: str, key: str = "declarations") -> list[tuple[int, int]]:
    """The first and last line of each span of `key` (declarations, or imports) that scripts/ci/rust-items finds in `source`, written as `src/lib.rs`, in order."""
    with tempfile.TemporaryDirectory() as folder:
        crate = pathlib.Path(folder)
        (crate / "src").mkdir()
        (crate / "src" / "lib.rs").write_text(source)
        done = subprocess.run(["cargo", "run", "--quiet", "--locked", "--manifest-path", str(RUST_ITEMS), "--", "src/lib.rs"],
                              cwd=crate, env={**os.environ, "CARGO_TARGET_DIR": target}, check=True, capture_output=True, text=True)
        return sorted((span["start"][0], span["end"][0]) for span in json.loads(done.stdout)["src/lib.rs"][key])


@unittest.skipUnless(shutil.which("cargo"), "cargo is not installed")
class TheDeclarationsOfTheHelper(unittest.TestCase):
    """Code is never taken for a declaration because it shares a line with one."""

    def declared(self, source: str) -> list[tuple[int, int]]:
        with tempfile.TemporaryDirectory() as target:
            return declared_lines(source, target)

    def imported(self, source: str) -> list[tuple[int, int]]:
        with tempfile.TemporaryDirectory() as target:
            return declared_lines(source, target, "imports")

    def test_the_imports_are_the_use_and_the_mod_with_no_body_and_a_use_list_is_one_span(self):
        source = "use a::b;\npub use c::{\n    d,\n    e,\n};\nmod f;\npub mod g {\n    pub fn h() {}\n}\npub struct I {\n    pub j: u8,\n}\nuse k::l as m;\n"
        self.assertEqual(self.imported(source), [(1, 1), (2, 5), (6, 6)])  # `use k::l as m;` renames: no import
        self.assertEqual(self.declared(source), [(1, 1), (2, 5), (6, 6), (7, 7), (9, 9), (10, 10), (11, 11), (12, 12)])

    def test_a_mod_with_no_body_and_no_attribute_is_a_declaration(self):
        self.assertEqual(self.declared("pub mod outer;\n"), [(1, 1)])

    def test_an_impl_with_a_body_on_one_line_declares_nothing(self):
        self.assertEqual(self.declared("impl A { pub fn a(&self) -> bool { true } }\n"), [])

    def test_a_member_on_the_line_of_the_opening_brace_keeps_that_line_out_of_the_header(self):
        self.assertEqual(self.declared("impl A\n    for B\n{ fn a(&self) -> bool { true }\n}\n"), [(1, 2), (4, 4)])

    def test_a_member_that_ends_on_the_line_of_the_closing_brace_keeps_that_line_out(self):
        self.assertEqual(self.declared("impl A {\n    fn a(&self) -> bool {\n        true\n    } }\n"), [(1, 1)])

    def test_an_impl_with_no_member_is_a_marker_and_declares_nothing(self):
        self.assertEqual(self.declared("impl A {}\nimpl Eq for B {}\n"), [])

    def test_a_use_is_skipped_unless_it_renames_or_takes_a_glob(self):
        self.assertEqual(self.declared("use a::{b, c as d};\nuse e::*;\nuse f::g;\npub use h::{i, j};\n"), [(3, 3), (4, 4)])

    def test_a_use_with_an_attribute_on_its_own_line_is_skipped_and_one_with_it_on_the_same_line_is_not(self):
        self.assertEqual(self.declared("#[cfg(x)]\nuse a::b;\n#[cfg(y)] use c::d;\n"), [(2, 2)])

    def test_a_tuple_struct_is_skipped_when_its_types_are_names_and_it_has_no_attribute_or_default(self):
        source = "pub struct A(u8, String);\npub struct B([u8; 2]);\n#[derive(Debug)]\npub struct C(u8);\npub struct D<T = u8>(T);\npub struct E;\n"
        self.assertEqual(self.declared(source), [(1, 1), (6, 6)])

    def test_a_doc_comment_is_not_an_attribute_and_any_other_attribute_is(self):
        self.assertEqual(self.declared("/// text\npub struct A {\n    pub x: u8,\n}\n"), [(1, 2), (3, 3), (4, 4)])
        self.assertEqual(self.declared("#[derive(Debug)]\npub struct A {\n    pub x: u8,\n}\n"), [(3, 3), (4, 4)])

    def test_a_default_parameter_and_a_where_clause_keep_the_header_out_and_the_closing_brace_stays(self):
        self.assertEqual(self.declared("pub struct A<T = u8> {\n    pub x: T,\n}\npub struct B<T>\nwhere\n    T: C,\n{\n    pub x: T,\n}\n"),
                         [(2, 2), (3, 3), (8, 8), (9, 9)])

    def test_a_field_with_a_length_a_macro_or_an_associated_binding_is_not_skipped(self):
        source = "pub struct A {\n    pub a: [u8; 4],\n    pub b: m!(),\n    pub c: Box<dyn Iterator<Item = u8>>,\n    pub d: Vec<u8>,\n}\n"
        self.assertEqual(self.declared(source), [(1, 1), (5, 5), (6, 6)])

    def test_a_field_with_an_attribute_on_its_own_line_is_skipped_and_one_with_it_on_the_same_line_is_not(self):
        self.assertEqual(self.declared("pub struct A {\n    #[serde(skip)]\n    pub a: u8,\n    #[serde(skip)] pub b: u8,\n}\n"), [(1, 1), (3, 3), (5, 5)])

    def test_a_variant_with_a_discriminant_is_not_skipped_and_one_with_types_is(self):
        self.assertEqual(self.declared("pub enum E {\n    A = 1,\n    B,\n    C(u8, String),\n    D([u8; 2]),\n}\n"), [(1, 1), (3, 3), (4, 4), (6, 6)])

    def test_an_unsafe_impl_and_an_unsafe_trait_keep_their_headers_out(self):
        self.assertEqual(self.declared("unsafe impl Send for A {\n    fn f(&self) {}\n}\nunsafe trait B {\n    fn g(&self);\n}\n"), [(3, 3), (6, 6)])

    def test_a_mod_with_no_body_is_skipped_unless_an_attribute_is_on_it(self):
        self.assertEqual(self.declared("#[path = \"a.rs\"]\nmod a;\n#[cfg(x)]\nmod b {\n}\npub mod c;\n"), [(5, 5), (6, 6)])


if __name__ == "__main__":
    unittest.main()
