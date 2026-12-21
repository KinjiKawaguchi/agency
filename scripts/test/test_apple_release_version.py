"""The apple release pull request raises `MARKETING_VERSION` of `apple/project.yml` and leaves every other line as it is.

release-please's `yaml` updater wrote the whole file back and folded a long line (`NSFaceIDUsageDescription`) into two, which `FaceIDPurposeGuardTests` then read as a
different text, so each apple release pull request failed until someone put the line back by hand. The `generic` updater changes the version on the line that carries the
marker and no other text, so the config names it and the file marks exactly one line.
"""

from __future__ import annotations

import json
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MARKER = 'x-release-please-version'
# What release-please's generic updater looks for on a marked line: a semantic version.
VERSION = re.compile(r'\d+\.\d+\.\d+')


def apple_extra_files() -> list[dict]:
    config = json.loads((ROOT / 'release-please-config.json').read_text())
    return config['packages']['apple']['extra-files']


def project_lines() -> list[str]:
    return (ROOT / 'apple' / 'project.yml').read_text().split('\n')


def raised(lines: list[str], version: str) -> list[str]:
    """The lines as the generic updater leaves them: the version of each marked line replaced, nothing else touched."""
    return [VERSION.sub(version, line, count=1) if MARKER in line else line for line in lines]


class AppleReleaseVersionTests(unittest.TestCase):
    def test_the_config_updates_project_yml_with_the_generic_updater_and_no_other(self) -> None:
        files = [one for one in apple_extra_files() if one['path'] == 'project.yml']
        self.assertEqual(files, [{'type': 'generic', 'path': 'project.yml'}])

    def test_exactly_one_line_of_project_yml_is_marked_and_it_is_the_marketing_version(self) -> None:
        marked = [line for line in project_lines() if MARKER in line]
        self.assertEqual(len(marked), 1)
        self.assertRegex(marked[0], r'^    MARKETING_VERSION: \d+\.\d+\.\d+ # ' + MARKER + r'$')

    def test_a_release_changes_the_marked_line_and_no_other(self) -> None:
        before = project_lines()
        after = raised(before, '9.8.7')
        changed = [index for index, (one, two) in enumerate(zip(before, after)) if one != two]
        self.assertEqual(len(changed), 1)
        self.assertIn('MARKETING_VERSION: 9.8.7', after[changed[0]])
        self.assertEqual(len(before), len(after))

    def test_the_script_reads_the_version_of_the_marked_line(self) -> None:
        script = ROOT / 'apple' / 'scripts' / 'lib' / 'common.sh'
        read = subprocess.run(
            ['bash', '-c', f'. "{script}"; read_marketing_version "$1"', 'bash', str(ROOT / 'apple' / 'project.yml')], capture_output=True, text=True, check=True
        ).stdout.strip()
        self.assertRegex(read, r'^\d+\.\d+\.\d+$')


if __name__ == '__main__':
    unittest.main()
