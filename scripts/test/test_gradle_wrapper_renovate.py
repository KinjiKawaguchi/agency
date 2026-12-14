"""Renovate changes a Gradle wrapper's version and its distribution checksum together (agency#4470).

Renovate's own gradle-wrapper manager writes distributionSha256Sum only where the installation lets it run ./gradlew
(allowedUnsafeExecutions); elsewhere it changes distributionUrl alone, and the wrapper then refuses the zip it downloads.
renovate.json turns that manager off and reads the two lines with one custom manager, whose digest is the checksum that
services.gradle.org/versions/all gives for the version. These tests keep that true: the built-in manager stays off, and the
custom manager's pattern takes both lines of every wrapper in the repository, so none is left for nobody to update.
"""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RENOVATE = ROOT / 'renovate.json'
DATASOURCE = 'custom.gradle-distributions'


def wrappers() -> list[Path]:
    return sorted(path for path in ROOT.glob('**/gradle/wrapper/gradle-wrapper.properties') if 'node_modules' not in path.parts)


def wrapper_manager(config: dict) -> dict | None:
    """The custom manager of renovate.json that reads the Gradle wrappers, if there is exactly one."""
    managers = [entry for entry in config.get('customManagers', []) if entry.get('datasourceTemplate') == DATASOURCE]
    return managers[0] if len(managers) == 1 else None


def pattern(match_string: str) -> re.Pattern[str]:
    """A Renovate match string as a Python pattern: Renovate names groups `(?<name>`, Python `(?P<name>`."""
    return re.compile(match_string.replace('(?<', '(?P<'))


def matches(config: dict, text: str) -> list[dict[str, str]]:
    manager = wrapper_manager(config)
    if manager is None:
        return []
    return [found.groupdict() for match_string in manager.get('matchStrings', []) for found in pattern(match_string).finditer(text)]


def property_value(text: str, name: str) -> str | None:
    lines = [line for line in text.splitlines() if line.startswith(f'{name}=')]
    return lines[0].split('=', 1)[1] if len(lines) == 1 else None


class TheWrapperUpdate(unittest.TestCase):
    def setUp(self) -> None:
        self.config = json.loads(RENOVATE.read_text(encoding='utf-8'))

    def test_the_built_in_gradle_wrapper_manager_is_off(self) -> None:
        self.assertIs(self.config.get('gradle-wrapper', {}).get('enabled'), False,
                      'renovate.json must turn off the gradle-wrapper manager: it changes distributionUrl without distributionSha256Sum')

    def test_the_datasource_gives_the_checksum_as_the_digest(self) -> None:
        source = self.config.get('customDatasources', {}).get(DATASOURCE.removeprefix('custom.'), {})
        self.assertEqual(source.get('defaultRegistryUrlTemplate'), 'https://services.gradle.org/versions/all')
        self.assertTrue(any('"digest": checksum' in template for template in source.get('transformTemplates', [])),
                        'the datasource must give each release the checksum of its -bin.zip as its digest')

    def test_a_change_of_the_checksum_alone_is_never_offered(self) -> None:
        rules = [entry for entry in self.config.get('packageRules', []) if DATASOURCE in entry.get('matchDatasources', [])]
        digest_rules = [entry for entry in rules if entry.get('matchUpdateTypes') == ['digest']]
        self.assertEqual(len(digest_rules), 1, f'renovate.json must have one rule that matches the digest updates of {DATASOURCE}')
        self.assertIs(digest_rules[0].get('enabled'), False, 'a digest update of a Gradle wrapper (the sum alone) must not be offered')
        self.assertEqual(set(digest_rules[0]) - {'description', 'matchDatasources', 'matchUpdateTypes', 'enabled'}, set(),
                         'the rule must match the digest updates of the datasource and nothing narrower')
        later = rules[rules.index(digest_rules[0]) + 1:]
        self.assertFalse(any(entry.get('enabled') is True for entry in later), 'a later rule enables the updates of the datasource again')

    def test_the_repository_has_wrappers(self) -> None:
        self.assertGreaterEqual(len(wrappers()), 2)

    def test_every_wrapper_has_its_version_and_checksum_read_together(self) -> None:
        manager = wrapper_manager(self.config)
        self.assertIsNotNone(manager, f'renovate.json has no single custom manager with the datasource {DATASOURCE}')
        file_patterns = [re.compile(entry.strip('/')) for entry in manager.get('managerFilePatterns', [])]
        for path in wrappers():
            relative = path.relative_to(ROOT).as_posix()
            with self.subTest(wrapper=relative):
                text = path.read_text(encoding='utf-8')
                self.assertTrue(any(file_pattern.search(relative) for file_pattern in file_patterns), f'{relative} is not a file of the manager')
                found = matches(self.config, text)
                self.assertEqual(len(found), 1, f'the manager does not take the two lines of {relative} once')
                self.assertEqual(found[0]['currentDigest'], property_value(text, 'distributionSha256Sum'))
                url = property_value(text, 'distributionUrl') or ''
                self.assertTrue(url.endswith(f"/gradle-{found[0]['currentValue']}-bin.zip"), f'{relative}: {url}')

    def test_a_wrapper_without_its_checksum_is_not_taken(self) -> None:
        text = 'distributionUrl=https\\://services.gradle.org/distributions/gradle-9.9.4-bin.zip\n'
        self.assertEqual(matches(self.config, text), [])


if __name__ == '__main__':
    unittest.main()
