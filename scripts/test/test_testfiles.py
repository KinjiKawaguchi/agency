"""scripts/ci/testfiles.py: which files only tests read, by the lists of .github/test-files.json.

    python3 -I -B -m unittest discover -s scripts/test -p test_testfiles.py
"""
import json
import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import testfiles  # noqa: E402

CONFIG = json.loads((ROOT / ".github" / "test-files.json").read_text())


class Glob(unittest.TestCase):
    def test_a_star_is_a_part_of_one_name_and_two_stars_are_any_number_of_folders(self):
        self.assertTrue(testfiles.matches("crates/a/tests/x.rs", ["crates/*/tests/**"]))
        self.assertTrue(testfiles.matches("crates/a/tests/deep/er/x.rs", ["crates/*/tests/**"]))
        self.assertFalse(testfiles.matches("crates/a/b/tests/x.rs", ["crates/*/tests/**"]), "a star does not cross a folder")
        self.assertTrue(testfiles.matches("web/src/x.test.ts", ["web/src/**/*.test.ts"]), "`**/` may be no folder at all")
        self.assertTrue(testfiles.matches("web/src/a/b/x.test.ts", ["web/src/**/*.test.ts"]))

    def test_the_whole_path_must_match_and_a_dot_is_a_dot(self):
        self.assertFalse(testfiles.matches("web/src/x.test.tsx", ["web/src/**/*.test.ts"]))
        self.assertFalse(testfiles.matches("web/src/xAtestAts", ["web/src/*.test.ts"]))
        self.assertFalse(testfiles.matches("other/crates/a/tests/x.rs", ["crates/*/tests/**"]))
        self.assertFalse(testfiles.matches("anything", []))


class IsTestFile(unittest.TestCase):
    def test_the_files_that_only_tests_read_are_test_files(self):
        for path in ("crates/agency-core/tests/new.rs", "crates/agency-core/src/units/tests.rs", "crates/agency-core/src/units/more_tests.rs",
                     "web/src/talk/New.test.tsx", "web/src/talk/New.test.ts", "scripts/test/test_x.py", "scripts/ci/rust-items/src/main.rs"):
            with self.subTest(path=path):
                self.assertTrue(testfiles.is_test_file(path, CONFIG))

    def test_a_file_under_src_bin_is_a_program_cargo_builds_not_a_test(self):
        # Cargo makes every src/bin/*.rs of a package a binary, and `cargo build --release -p agency-node` builds it into the release, so a file there
        # named like a test is code that runs.
        for path in ("crates/agency-node/src/bin/tests.rs", "crates/agency-node/src/bin/load_tests.rs", "crates/agency-core/src/bin/tests.rs", "crates/agency-core/src/bin/deep/tests.rs"):
            with self.subTest(path=path):
                self.assertFalse(testfiles.is_test_file(path, CONFIG))

    def test_the_code_of_the_app_is_not_a_test_file(self):
        for path in ("crates/agency-core/src/units.rs", "web/src/talk/New.tsx", "scripts/ci/pick-checks.py", "docs/protocol.md"):
            with self.subTest(path=path):
                self.assertFalse(testfiles.is_test_file(path, CONFIG))

    def test_a_file_is_a_test_only_when_it_is_on_the_list_and_not_on_the_other(self):
        config = {"testFiles": ["a/**"], "notTestFiles": ["a/bin/**"]}
        self.assertTrue(testfiles.is_test_file("a/x", config))
        self.assertFalse(testfiles.is_test_file("a/bin/x", config))
        self.assertFalse(testfiles.is_test_file("b/x", config))

    def test_the_config_holds_the_two_lists_and_nothing_that_is_no_longer_read(self):
        self.assertEqual(sorted(CONFIG), ["notTestFiles", "testFiles"])


if __name__ == "__main__":
    unittest.main()
