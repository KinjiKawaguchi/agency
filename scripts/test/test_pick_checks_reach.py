"""What a check reads that the change's areas must reach: files no rule may leave without the check that reads them (agency#1823)."""

import importlib.util
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'pick-checks.py'
SPEC = importlib.util.spec_from_file_location('pick_checks_reach', SCRIPT)
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)


def selected(path: str) -> set[str]:
    return {area for area, is_on in PICK.pick([path])[0].items() if is_on}


class WhatChecksRead(unittest.TestCase):
    def test_a_file_the_conflict_marker_check_reads_selects_that_check(self):
        # scripts/check-conflict-markers.sh greps every tracked file (`git grep -- .`), and runs with the repository's checks.
        for path in ('CHANGELOG.md', 'SECURITY.md', 'LICENSE-MIT', '.gitignore', 'web/.gitignore', 'apple/CHANGELOG.md'):
            with self.subTest(path=path):
                self.assertIn('repo', selected(path), f'{path} selects {sorted(selected(path))}')

    def test_a_gitattributes_file_anywhere_selects_every_area_as_the_root_one_does(self):
        # `* -diff` or `* binary` in a folder's .gitattributes makes `git grep -I` (the conflict-marker check) skip every file below it,
        # and `eol`, `text` and `filter` change the files every check of that folder reads.
        for path in ('web/.gitattributes', 'crates/agency-core/.gitattributes', 'docs/.gitattributes'):
            with self.subTest(path=path):
                self.assertEqual(selected(path), set(PICK.AREAS))

    def test_an_attribute_below_a_folder_hides_a_conflict_marker_from_the_check(self):
        with tempfile.TemporaryDirectory() as repo:
            run = lambda *args: subprocess.run(['git', '-C', repo, *args], check=False, capture_output=True, text=True)
            run('init', '-q')
            Path(repo, 'web').mkdir()
            Path(repo, 'web', 'x.css').write_text('a\n<<<<<<< HEAD\nb\n')
            Path(repo, 'web', '.gitattributes').write_text('* -diff\n')
            run('add', '.')
            found = run('grep', '-nIE', '^(<<<<<<<|>>>>>>>)( |$)', '--', '.')
            self.assertNotEqual(found.returncode, 0, 'the attribute hides the marker: so a change to it must run what it hides from')
            self.assertIn('repo', selected('web/.gitattributes'))

    def test_the_root_cargo_settings_select_the_clients_whose_cargo_reads_them(self):
        # Cargo reads .cargo/config.toml in every folder from where it runs up to the root: the desktop workspace (desktop/, with its own
        # .cargo/config.toml) merges the root one, and android/tools/native_protocol.py runs cargo from the repository's root.
        self.assertTrue({'desktop', 'android'} <= selected('.cargo/config.toml'), sorted(selected('.cargo/config.toml')))

    def test_the_scripts_only_the_workflow_lint_job_runs_select_it(self):
        # workflows.yml's workflow-lint job runs these (and no other job runs the test); the patch and its pins decide what it builds.
        for path in ('scripts/ci/check-zizmor-ignores.sh', 'scripts/test/zizmor-ignores.sh', 'scripts/ci/build-actionlint.sh', 'scripts/ci/check-actionlint-patch.sh',
                     'scripts/test/actionlint-patch.sh', 'scripts/test/actionlint-parallel/ok-keys.yaml', '.github/actionlint/parallel-steps.patch'):
            with self.subTest(path=path):
                self.assertIn('workflows', selected(path), f'{path} selects {sorted(selected(path))}')


ROOT = Path(__file__).resolve().parents[2]
WEB = ROOT / 'web' / 'src'
# The tools that generate words from the web client's catalogs, by the area that checks them: they import the catalog files by a path with the language in it.
TOOLS = {'android': 'android/tools/*.mjs', 'desktop-words': 'desktop/tools/*.mjs'}
CATALOG_IN_TOOL = re.compile(r'i18n/(?:\$\{\w+\}|[a-z]+)/(\w+)\.ts')
# The iPhone tests read the Japanese files through WebWords (`WebWords.named("talk")`, `WebWords.inbox()`).
CATALOG_IN_SWIFT = re.compile(r'WebWords\.(?:named\("(\w+)"|(inbox)\()')
# What a file of the web client loads when it runs: a static import of a relative path, not an `import type` (it is erased).
IMPORT = re.compile(r"^\s*(?:import|export)\s+(?!type\b)[^;'\"]*?from\s+'(\.[^']+)'", re.MULTILINE)


def languages_of(name: str) -> list[Path]:
    return sorted(folder / f'{name}.ts' for folder in (WEB / 'i18n').iterdir() if re.fullmatch('[a-z]{2}', folder.name) and (folder / f'{name}.ts').is_file())


def loaded_by(file: Path) -> set[Path]:
    """The files of the web client that loading `file` loads too, and theirs."""
    found: set[Path] = set()
    pending = [file]
    while pending:
        current = pending.pop()
        for relative in IMPORT.findall(current.read_text()):
            base = (current.parent / relative).resolve()
            target = next((candidate for candidate in (base.with_suffix('.ts'), base.with_suffix('.tsx'), base / 'index.ts') if candidate.is_file()), None)
            if target is not None and target not in found:
                found.add(target)
                pending.append(target)
    return found


def catalog_reads() -> set[tuple[str, str, str]]:
    """(area, the file that reads, the web file it reads): from the tools themselves, and through what the files they read load."""
    reads: set[tuple[str, str, str]] = set()
    for area, pattern in TOOLS.items():
        for tool in sorted(ROOT.glob(pattern)):
            for name in CATALOG_IN_TOOL.findall(tool.read_text()):
                for file in languages_of(name):
                    for read in {file} | loaded_by(file):
                        reads.add((area, str(tool.relative_to(ROOT)), str(read.relative_to(ROOT))))
    for test in sorted((ROOT / 'apple').glob('**/*.swift')):
        for named, inbox in CATALOG_IN_SWIFT.findall(test.read_text()):
            file = WEB / 'i18n' / 'ja' / f'{named or inbox}.ts'
            if file.is_file():
                reads.add(('apple', str(test.relative_to(ROOT)), str(file.relative_to(ROOT))))
    return reads


class WhatTheWordsToolsRead(unittest.TestCase):
    def test_a_check_that_reads_a_file_of_words_runs_when_that_file_changes(self):
        reads = catalog_reads()
        missed = sorted(f'{reader} (checked by {area}) reads {path}, which selects {sorted(selected(path))}' for area, reader, path in reads if area not in selected(path))
        self.assertEqual(missed, [], 'a tool or a test reads a file the picker does not map to its check: add the area to that file\'s rule (ANDROID_WORDS for the Android tools)')

    def test_the_scan_finds_what_the_tools_and_the_tests_open(self):
        found = {(area, path) for area, _, path in catalog_reads()}
        for area, path in (
            ('android', 'web/src/i18n/ja/talk.ts'), ('android', 'web/src/i18n/en/talk.ts'), ('android', 'web/src/i18n/ja/icons.ts'),
            ('android', 'web/src/i18n/ja/rootChanges.ts'), ('android', 'web/src/icons/names.ts'),
            ('desktop-words', 'web/src/i18n/en/rootChanges.ts'), ('apple', 'web/src/i18n/ja/talk.ts'), ('apple', 'web/src/i18n/ja/settingsScreen.ts'),
        ):
            with self.subTest(area=area, path=path):
                self.assertIn((area, path), found)

    def test_a_catalog_file_that_only_the_android_tools_read_selects_the_android_inbox_check(self):
        for path in ('web/src/i18n/ja/talk.ts', 'web/src/i18n/en/talk.ts', 'web/src/i18n/ja/icons.ts', 'web/src/icons/names.ts'):
            with self.subTest(path):
                self.assertIn('android', selected(path))


if __name__ == '__main__':
    unittest.main()
