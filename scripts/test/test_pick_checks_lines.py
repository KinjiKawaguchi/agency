"""What a change selects by the lines it adds or removes, not by the file it touches (agency#1823)."""

import importlib.util
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'ci' / 'pick-checks.py'
SPEC = importlib.util.spec_from_file_location('pick_checks_lines', SCRIPT)
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)

MACOS = 'let key = 1;\n#[cfg(target_os = "macos")]\nfn keychain() {}\n'
PLAIN = 'let key = 1;\nfn other() {}\n'
WORDS = 'let words = WebWords.named("talk")\n'


class Repository:
    """A scratch repository: `commit` writes files and commits them, `picked` is what the picker says for the change since the first commit."""

    def __init__(self, folder: str) -> None:
        self.folder = folder
        self.run('init', '-q', '-b', 'main')
        self.run('config', 'user.email', 'a@example.test')
        self.run('config', 'user.name', 'a')
        self.run('config', 'commit.gpgsign', 'false')

    def run(self, *args: str) -> str:
        return subprocess.run(['git', '-C', self.folder, *args], check=True, capture_output=True, text=True).stdout

    def commit(self, files: dict[str, str | None]) -> str:
        for name, text in files.items():
            path = Path(self.folder, name)
            if text is None:
                path.unlink()
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.run('add', '-A')
        self.run('commit', '-q', '-m', 'c')
        return self.run('rev-parse', 'HEAD').strip()

    def picked(self, base: str, head: str) -> dict[str, bool]:
        done = subprocess.run(['python3', '-I', '-B', str(SCRIPT), '--repo', self.folder, base, head], check=True, capture_output=True, text=True, env={**os.environ})
        return {line.split('=')[0]: line.split('=')[1] == 'true' for line in done.stdout.split()}


def change(before: dict[str, str], after: dict[str, str | None]) -> dict[str, bool]:
    with tempfile.TemporaryDirectory() as folder:
        repo = Repository(folder)
        base = repo.commit(before)
        return repo.picked(base, repo.commit(after))


def selected(picked: dict[str, bool]) -> set[str]:
    return {area for area, is_on in picked.items() if is_on}


class TheMacosMarker(unittest.TestCase):
    FILE = 'crates/agency-core/src/new_thing.rs'

    def test_a_line_added_with_the_marker_runs_the_macos_tests_and_the_test_of_the_list(self):
        self.assertTrue({'macos', 'repo'} <= selected(change({self.FILE: PLAIN}, {self.FILE: MACOS})))

    def test_a_line_removed_with_the_marker_runs_them_too(self):
        self.assertTrue({'macos', 'repo'} <= selected(change({self.FILE: MACOS}, {self.FILE: PLAIN})))

    def test_a_file_deleted_that_held_the_marker_runs_them(self):
        self.assertTrue({'macos', 'repo'} <= selected(change({self.FILE: MACOS}, {self.FILE: None})))

    def test_a_new_file_that_holds_the_marker_runs_them(self):
        self.assertTrue({'macos', 'repo'} <= selected(change({'crates/agency-core/src/a.rs': PLAIN}, {self.FILE: MACOS})))

    def test_the_marker_in_a_manifest_counts(self):
        manifest = '[target.\'cfg(target_os = "macos")\'.dependencies]\nsecurity = "1"\n'
        self.assertTrue({'macos', 'repo'} <= selected(change({'crates/agency-core/Cargo.toml': '[package]\n'}, {'crates/agency-core/Cargo.toml': '[package]\n' + manifest})))

    def test_a_change_to_a_file_that_holds_the_marker_but_not_on_a_changed_line_does_not(self):
        picked = selected(change({self.FILE: MACOS}, {self.FILE: MACOS + 'fn more() {}\n'}))
        self.assertTrue({'rust', 'mutation'} <= picked)
        self.assertFalse({'macos', 'repo'} & picked, sorted(picked))

    def test_a_change_with_no_marker_runs_no_macos_tests_and_not_the_scripts(self):
        picked = selected(change({self.FILE: PLAIN}, {self.FILE: PLAIN + 'fn more() {}\n'}))
        self.assertFalse({'macos', 'repo'} & picked, sorted(picked))

    def test_a_line_that_looks_like_a_file_header_but_was_removed_is_read(self):
        # A removed line "-- target_os..." reads in a diff as `--- target_os...`: only the rows before the first hunk are headers.
        tricky = '// header\n-- note target_os = "macos"\n'
        self.assertTrue({'macos', 'repo'} <= selected(change({self.FILE: tricky}, {self.FILE: '// header\n'})))

    def test_the_other_apple_marker_counts(self):
        self.assertTrue('macos' in selected(change({self.FILE: PLAIN}, {self.FILE: 'cfg(target_vendor = "apple")\n'})))

    def test_a_marker_outside_crates_selects_nothing_by_this_rule(self):
        self.assertFalse('macos' in selected(change({'docs/x.md': 'a\n'}, {'docs/x.md': 'target_os = "macos"\n'})))


class TheWebWordsOfTheAppleTests(unittest.TestCase):
    FILE = 'apple/AgencyKit/Tests/AgencyUITests/NewTests.swift'

    def test_a_swift_file_that_starts_reading_the_web_words_runs_the_test_that_scans_for_it(self):
        self.assertIn('repo', selected(change({self.FILE: 'let a = 1\n'}, {self.FILE: WORDS})))

    def test_a_swift_file_that_stops_reading_them_runs_it_too(self):
        self.assertIn('repo', selected(change({self.FILE: WORDS}, {self.FILE: 'let a = 1\n'})))

    def test_a_path_of_the_web_catalog_in_a_swift_line_counts(self):
        self.assertIn('repo', selected(change({self.FILE: 'let a = 1\n'}, {self.FILE: 'let p = "web/src/i18n/ja/talk.ts"\n'})))

    def test_a_swift_change_that_reads_no_words_runs_the_apple_checks_alone(self):
        self.assertEqual(selected(change({self.FILE: 'let a = 1\n'}, {self.FILE: 'let a = 2\n'})), {'apple'})

    def test_a_swift_file_that_keeps_its_use_unchanged_runs_the_apple_checks_alone(self):
        self.assertEqual(selected(change({self.FILE: WORDS}, {self.FILE: WORDS + 'let a = 2\n'})), {'apple'})


class AKaniHarnessAddedOrRemoved(unittest.TestCase):
    """A harness anywhere picks the proofs, so that their first step finds a crate no job runs (agency#3701)."""
    FILE = 'desktop/crates/desktop-talk/src/lib.rs'

    def test_a_harness_added_in_any_crate_picks_the_proofs(self):
        self.assertTrue(change({self.FILE: PLAIN}, {self.FILE: PLAIN + '#[kani::proof]\nfn holds() {}\n'})['kani'])

    def test_a_harness_removed_picks_the_proofs(self):
        self.assertTrue(change({self.FILE: PLAIN + '#[kani::proof]\nfn holds() {}\n'}, {self.FILE: PLAIN})['kani'])

    def test_a_rust_change_with_no_harness_line_does_not(self):
        self.assertFalse(change({self.FILE: PLAIN}, {self.FILE: PLAIN + 'fn more() {}\n'})['kani'])


class TheRulesFollowWhatTheTestsRead(unittest.TestCase):
    def test_the_macos_marker_matches_both_spellings_and_no_other_system(self):
        self.assertTrue(PICK.MACOS_MARKER.search('cfg(target_os = "macos")'))
        self.assertTrue(PICK.MACOS_MARKER.search('target_vendor="apple"'))
        self.assertIsNone(PICK.MACOS_MARKER.search('target_os = "linux"'))

    def test_the_swift_words_pattern_matches_what_the_reach_test_scans_for(self):
        swift_rule = next(rule for rule in PICK.LINE_RULES if rule[0] == ('apple/**/*.swift',))
        scanned = re.compile(r'WebWords\.(?:named\("(\w+)"|(inbox)\()')
        for line in ('try WebWords.named("talk")', 'WebWords.inbox()'):
            with self.subTest(line):
                self.assertTrue(scanned.search(line) and swift_rule[1].search(line))


class TheDiffOfSeveralFiles(unittest.TestCase):
    DIFF = 'diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old\n+new\ndiff --git a/b.rs b/b.rs\n--- a/b.rs\n+++ b/b.rs\n@@ -1 +1,2 @@\n x\n+extra\n'

    def test_the_lines_of_each_file_are_its_own(self):
        self.assertEqual(PICK.changed_lines_of(self.DIFF, 'a.rs'), ['old', 'new'])
        self.assertEqual(PICK.changed_lines_of(self.DIFF, 'b.rs'), ['extra'])

    def test_a_file_the_diff_does_not_name_reads_as_unread_so_that_its_areas_are_selected(self):
        self.assertIsNone(PICK.changed_lines_of(self.DIFF, 'c.rs'))
        with tempfile.TemporaryDirectory() as folder:
            repo = Repository(folder)
            base = repo.commit({'crates/a/src/a.rs': 'x\n'})
            head = repo.commit({'crates/a/src/a.rs': 'x\ny\n'})
            with unittest.mock.patch.object(PICK, 'changed_lines_of', return_value=None):
                found = PICK.lines_selected(folder, base, head, ['crates/a/src/a.rs'])
        self.assertEqual([(path, set(areas)) for path, areas, _ in found], [('crates/a/src/a.rs', {'macos', 'repo'}), ('crates/a/src/a.rs', {'kani'})])


if __name__ == '__main__':
    unittest.main()
