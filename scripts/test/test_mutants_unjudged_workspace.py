"""scripts/ci/mutants_unjudged.py --inside and --outside: the Rust files that the workspace at the root does not hold (agency#1910).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_unjudged_workspace.py

cargo-mutants of the root makes no mutant of a file in a workspace of its own (`desktop/`), so the mutation run leaves those files out of what it
judges and says so, instead of naming each of their lines as one that no mutant is made of.
"""
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import mutants_unjudged as mu  # noqa: E402


def section(path: str, line: str = "new") -> str:
    return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+{line}\n"


def tree(root: pathlib.Path, manifest: str, *directories: str) -> pathlib.Path:
    (root / "Cargo.toml").write_text(manifest)
    for directory in directories:
        (root / directory).mkdir(parents=True)
    return root


def main_output(*arguments: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        status = mu.main(["mutants_unjudged.py", *arguments])
    return status, out.getvalue(), err.getvalue()


class WhichDirectoriesTheWorkspaceHolds(unittest.TestCase):
    def directories(self, manifest: str, *made: str) -> list[str]:
        with tempfile.TemporaryDirectory() as folder:
            return mu.workspace_directories(tree(pathlib.Path(folder), manifest, *made))

    def test_the_members_are_the_directories_the_table_names(self):
        manifest = '[workspace]\nmembers = ["crates/a", "crates/b"]\n'
        self.assertEqual(self.directories(manifest, "crates/a", "crates/b", "desktop"), ["crates/a", "crates/b"])

    def test_a_star_takes_every_directory_it_matches_and_exclude_takes_some_away(self):
        manifest = '[workspace]\nmembers = ["crates/*"]\nexclude = ["crates/old"]\n'
        self.assertEqual(self.directories(manifest, "crates/a", "crates/b", "crates/old"), ["crates/a", "crates/b"])

    def test_a_pattern_that_matches_a_file_is_not_a_member(self):
        with tempfile.TemporaryDirectory() as folder:
            root = tree(pathlib.Path(folder), '[workspace]\nmembers = ["crates/*"]\n', "crates/a")
            (root / "crates" / "README.md").write_text("x")
            self.assertEqual(mu.workspace_directories(root), ["crates/a"])

    def test_a_root_that_is_one_package_holds_every_file(self):
        self.assertEqual(self.directories('[package]\nname = "a"\n'), ["."])

    def test_a_workspace_with_no_members_holds_nothing(self):
        self.assertEqual(self.directories("[workspace]\n"), [])

    def test_a_root_whose_manifest_cannot_be_read_is_an_error_and_not_everything(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(OSError):
                mu.workspace_directories(pathlib.Path(folder))
            tree(pathlib.Path(folder), "[workspace\n")
            with self.assertRaises(ValueError):
                mu.workspace_directories(pathlib.Path(folder))

    def test_a_directory_holds_its_files_and_not_those_of_a_neighbour_that_starts_with_its_name(self):
        self.assertTrue(mu.in_workspace("crates/a/src/lib.rs", ["crates/a"]))
        self.assertFalse(mu.in_workspace("crates/a2/src/lib.rs", ["crates/a"]))
        self.assertFalse(mu.in_workspace("crates/a", ["crates/a"]))
        self.assertFalse(mu.in_workspace("desktop/crates/x/src/lib.rs", ["crates/a"]))
        self.assertFalse(mu.in_workspace("src/lib.rs", []))
        self.assertTrue(mu.in_workspace("src/lib.rs", ["."]))


class WhichMembersCount(unittest.TestCase):
    """The members of the checked-out manifest and of the base's: a change to the table must not take a member's files out of the run."""

    def test_a_member_the_checkout_drops_is_still_one_when_the_base_has_it(self):
        with tempfile.TemporaryDirectory() as folder:
            root = tree(pathlib.Path(folder), '[workspace]\nmembers = ["crates/a"]\n', "crates/a", "crates/b")
            base = pathlib.Path(folder) / "base.toml"
            base.write_text('[workspace]\nmembers = ["crates/a", "crates/b"]\n')
            self.assertEqual(mu.workspace_directories(root), ["crates/a"])
            self.assertEqual(mu.workspace_directories(root, base), ["crates/a", "crates/b"])

    def test_a_member_the_checkout_adds_is_one_though_the_base_lacks_it(self):
        with tempfile.TemporaryDirectory() as folder:
            root = tree(pathlib.Path(folder), '[workspace]\nmembers = ["crates/a", "crates/new"]\n', "crates/a", "crates/new")
            base = pathlib.Path(folder) / "base.toml"
            base.write_text('[workspace]\nmembers = ["crates/a"]\n')
            self.assertEqual(mu.workspace_directories(root, base), ["crates/a", "crates/new"])

    def test_a_manifest_of_the_base_that_cannot_be_read_is_an_error(self):
        with tempfile.TemporaryDirectory() as folder:
            root = tree(pathlib.Path(folder), '[workspace]\nmembers = ["crates/a"]\n', "crates/a")
            with self.assertRaises(OSError):
                mu.workspace_directories(root, pathlib.Path(folder) / "absent.toml")

    def test_the_command_reads_the_manifest_it_is_given_and_the_checkouts(self):
        with tempfile.TemporaryDirectory() as folder:
            base = pathlib.Path(folder)
            root = tree(base, '[workspace]\nmembers = ["crates/a"]\n', "crates/a", "crates/b")
            (base / "base.toml").write_text('[workspace]\nmembers = ["crates/a", "crates/b"]\n')
            (base / "changes.diff").write_text(section("crates/b/src/lib.rs") + section("desktop/x.rs"))
            args = (str(root), str(base / "changes.diff"))
            self.assertEqual(main_output("--outside", *args)[1], "crates/b/src/lib.rs\ndesktop/x.rs\n")
            self.assertEqual(main_output("--outside", *args, str(base / "base.toml"))[1], "desktop/x.rs\n")
            self.assertEqual(main_output("--inside", *args, str(base / "base.toml"))[1], section("crates/b/src/lib.rs"))


class WhichFilesOfADiffAreLeftOut(unittest.TestCase):
    DIRECTORIES = ["crates/a"]

    def test_only_the_files_of_the_workspace_are_kept_in_the_order_of_the_diff(self):
        diff = section("desktop/x/src/lib.rs") + section("crates/a/src/one.rs") + section("desktop/y.rs") + section("crates/a/src/two.rs", "two")
        self.assertEqual(mu.inside_workspace(diff, self.DIRECTORIES), section("crates/a/src/one.rs") + section("crates/a/src/two.rs", "two"))
        self.assertEqual(mu.outside_workspace(diff, self.DIRECTORIES), ["desktop/x/src/lib.rs", "desktop/y.rs"])

    def test_a_diff_of_the_workspace_alone_is_returned_as_it_is(self):
        diff = section("crates/a/src/one.rs") + section("crates/a/src/two.rs")
        self.assertEqual(mu.inside_workspace(diff, self.DIRECTORIES), diff)
        self.assertEqual(mu.outside_workspace(diff, self.DIRECTORIES), [])

    def test_a_diff_of_other_files_alone_leaves_nothing(self):
        diff = section("desktop/x.rs") + section("desktop/y.rs")
        self.assertEqual(mu.inside_workspace(diff, self.DIRECTORIES), "")
        self.assertEqual(mu.outside_workspace(diff, self.DIRECTORIES), ["desktop/x.rs", "desktop/y.rs"])

    def test_what_is_kept_still_ends_with_a_newline_when_the_last_file_is_left_out(self):
        self.assertEqual(mu.inside_workspace(section("crates/a/src/one.rs") + section("desktop/x.rs"), self.DIRECTORIES), section("crates/a/src/one.rs"))

    def test_a_file_that_is_deleted_is_judged_by_its_old_name(self):
        gone = "diff --git a/desktop/x.rs b/desktop/x.rs\ndeleted file mode 100644\n--- a/desktop/x.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-old\n"
        self.assertEqual(mu.outside_workspace(gone, self.DIRECTORIES), ["desktop/x.rs"])
        self.assertEqual(mu.inside_workspace(gone + section("crates/a/src/one.rs"), self.DIRECTORIES), section("crates/a/src/one.rs"))

    def test_a_file_whose_name_has_a_space_is_read_whole(self):
        diff = "diff --git a/desktop/a b.rs b/desktop/a b.rs\n--- a/desktop/a b.rs\t\n+++ b/desktop/a b.rs\t\n@@ -1 +1 @@\n-old\n+new\n"
        self.assertEqual(mu.outside_workspace(diff, self.DIRECTORIES), ["desktop/a b.rs"])

    def test_a_line_that_looks_like_a_header_inside_a_hunk_is_not_a_file(self):
        body = "diff --git a/crates/a/src/one.rs b/crates/a/src/one.rs\n--- a/crates/a/src/one.rs\n+++ b/crates/a/src/one.rs\n@@ -1,2 +1,2 @@\n--- a/desktop/x.rs\n+++ b/desktop/x.rs\n"
        self.assertEqual(mu.outside_workspace(body, self.DIRECTORIES), [])
        self.assertEqual(mu.inside_workspace(body, self.DIRECTORIES), body)

    def test_a_file_name_that_git_writes_in_quotes_is_an_error(self):
        diff = 'diff --git "a/d\\"x.rs" "b/d\\"x.rs"\n--- "a/d\\"x.rs"\n+++ "b/d\\"x.rs"\n@@ -1 +1 @@\n-a\n+b\n'
        with self.assertRaises(ValueError):
            mu.outside_workspace(diff, self.DIRECTORIES)

    def test_a_file_that_is_not_rust_is_kept(self):
        diff = section("desktop/notes.md") + section("desktop/x.rs")
        self.assertEqual(mu.inside_workspace(diff, self.DIRECTORIES), section("desktop/notes.md"))
        self.assertEqual(mu.outside_workspace(diff, self.DIRECTORIES), ["desktop/x.rs"])


class WhatTheCommandPrints(unittest.TestCase):
    def run_in(self, mode: str, diff: str) -> tuple[int, str, str]:
        with tempfile.TemporaryDirectory() as folder:
            base = pathlib.Path(folder)
            root = tree(base, '[workspace]\nmembers = ["crates/a"]\n', "crates/a")
            (base / "changes.diff").write_text(diff)
            return main_output(mode, str(root), str(base / "changes.diff"))

    def test_inside_prints_the_diff_of_the_workspace_and_outside_the_names_of_the_others(self):
        diff = section("desktop/x.rs") + section("crates/a/src/one.rs")
        self.assertEqual(self.run_in("--inside", diff), (0, section("crates/a/src/one.rs"), ""))
        self.assertEqual(self.run_in("--outside", diff), (0, "desktop/x.rs\n", ""))

    def test_a_root_without_a_manifest_or_a_wrong_number_of_arguments_is_exit_2(self):
        with tempfile.TemporaryDirectory() as folder:
            (pathlib.Path(folder) / "changes.diff").write_text(section("desktop/x.rs"))
            for mode in ("--inside", "--outside"):
                status, out, err = main_output(mode, folder, str(pathlib.Path(folder) / "changes.diff"))
                self.assertEqual((status, out), (2, ""))
                self.assertIn("cannot read the input", err)
                for arguments in ((mode, folder), (mode, folder, "a", "b", "c")):
                    status, out, err = main_output(*arguments)
                    self.assertEqual((status, out), (2, ""))
                    self.assertIn(f"mutants_unjudged.py {mode} <root> <diff> [<manifest>]", err)


if __name__ == "__main__":
    unittest.main()
