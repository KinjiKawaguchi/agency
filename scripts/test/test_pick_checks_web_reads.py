"""What the web client's own tests and sources read outside web/: each file must select the web checks, or a change to it breaks them on main (agency#1823)."""

import importlib.util
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location('pick_checks_web_reads', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = PICK
SPEC.loader.exec_module(PICK)

WEB = ROOT / 'web'
SOURCE_SUFFIXES = {'.ts', '.tsx', '.mjs'}
# A relative import or re-export, with or without names (`import x from '../a'`, `import '../a'`, `import a from '../a.json' with {...}`).
RELATIVE_IMPORT = re.compile(r"""^\s*(?:import|export)\b[^;'"]*?(?:from\s+)?['"](\.[^'"]+)['"]""", re.MULTILINE)
# A path built from the folder the tests run in (web/): `join(process.cwd(), '..', 'testdata', 'x.json')` or `join(process.cwd(), '../docs/x.md')`.
FROM_WORKING_FOLDER = re.compile(r"process\.cwd\(\)\s*,((?:\s*['\"`][^'\"`]*['\"`]\s*,?)+)")
STRING = re.compile(r"['\"`]([^'\"`]*)['\"`]")
TEMPLATE_PART = re.compile(r'\$\{[^}]*\}')


def selected(path: str) -> set[str]:
    return {area for area, is_on in PICK.pick([path])[0].items() if is_on}


def web_sources() -> list[Path]:
    skipped = {'node_modules', 'dist', 'test-results', 'playwright-report'}
    return sorted(path for path in WEB.rglob('*') if path.suffix in SOURCE_SUFFIXES and not skipped & set(path.relative_to(WEB).parts))


def files_below(target: Path) -> list[Path]:
    return [path for path in target.rglob('*') if path.is_file()] if target.is_dir() else [target]


def reads_outside_web() -> set[tuple[str, str]]:
    """(the web file, the file outside web/ it reads): imports that leave web/, and paths built from the working folder that go up out of it."""
    found: set[tuple[str, str]] = set()
    for source in web_sources():
        text = source.read_text()
        targets = [(source.parent / relative).resolve() for relative in RELATIVE_IMPORT.findall(text)]
        for arguments in FROM_WORKING_FOLDER.findall(text):
            # A `${language}` in a name stands for any name: the files it could be.
            names = TEMPLATE_PART.sub('*', '/'.join(STRING.findall(arguments))).split('/')
            if names[0] == '..' and any(names[1:]):
                targets.extend(path.resolve() for path in ROOT.glob('/'.join(names[1:])))
        for target in targets:
            if WEB not in target.parents and target != WEB and ROOT in target.parents and target.exists():
                found.update((str(source.relative_to(ROOT)), str(path.relative_to(ROOT))) for path in files_below(target))
    return found


class WhatTheWebClientReads(unittest.TestCase):
    def test_a_file_outside_web_that_the_web_tests_or_sources_read_selects_the_web_checks(self):
        missed = sorted(f'{reader} reads {path}, which selects {sorted(selected(path))}' for reader, path in reads_outside_web() if 'web' not in selected(path))
        self.assertEqual(missed, [], 'a web test or source reads a file the picker does not map to the web checks: add web to that file\'s rule')

    def test_the_scan_finds_what_the_web_tests_open(self):
        found = {path for _, path in reads_outside_web()}
        for path in (
            'android/inbox/src/main/resources/agency/inbox/en.json', 'android/inbox/src/main/resources/agency/inbox/ja.json', 'crates/agency-proto/src/envelope.rs',
            'docs/protocol.md', 'testdata/client/me-home-nodes.json', 'testdata/label-hidden-chars.json', 'testdata/about.sample.json', 'testdata/client/tickets.json',
            'apple/Shared/en.lproj/Localizable.strings', 'apple/Shared/ja.lproj/Localizable.strings',
        ):
            with self.subTest(path):
                self.assertIn(path, found)


if __name__ == '__main__':
    unittest.main()
