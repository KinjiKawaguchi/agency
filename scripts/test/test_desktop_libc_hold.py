"""The desktop app holds libc below 0.2.190 while GPUI brings xattr 0.2, and lets go of it when GPUI no longer does (agency#2543, agency#2561).

xattr 0.2 uses the Linux ENOATTR alias that libc 0.2.190 removed. desktop/crates/inbox-prototype/Cargo.toml pins libc to an exact version
below that, and a rule of renovate.json keeps Renovate from offering a newer one. The two are kept together, and the cause they answer is read
from desktop/Cargo.lock: once GPUI brings xattr 1 or later (zed a1230fc5847e or later), the pin and the rule go.
"""

from __future__ import annotations

import json
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RENOVATE = ROOT / 'renovate.json'
PIN_MANIFEST = ROOT / 'desktop' / 'crates' / 'inbox-prototype' / 'Cargo.toml'
LOCK = ROOT / 'desktop' / 'Cargo.lock'
CEILING = (0, 2, 190)
LINUX = "cfg(target_os = \"linux\")"


def version(text: str) -> tuple[int, ...]:
    return tuple(int(part) for part in text.split('.'))


def rule(config: dict) -> dict | None:
    """The rule of renovate.json that holds the desktop's libc, if there is one."""
    rules = [entry for entry in config.get('packageRules', []) if entry.get('matchPackageNames') == ['libc'] and 'desktop/**' in entry.get('matchFileNames', [])]
    return rules[0] if len(rules) == 1 else None


def pin(manifest: dict) -> str | None:
    """The exact libc version the desktop's Linux build is pinned to (`=X.Y.Z`), if it is pinned."""
    requirement = manifest.get('target', {}).get(LINUX, {}).get('dependencies', {}).get('libc')
    return requirement[1:] if isinstance(requirement, str) and requirement.startswith('=') else None


def locked(lock: dict, name: str) -> list[str]:
    return [package['version'] for package in lock['package'] if package['name'] == name]


def holds(config: dict, manifest: dict, lock: dict) -> list[str]:
    """What is wrong with the hold: empty when the pin and the rule are both there while the lock needs them, or both gone when it does not."""
    rule_found, pinned = rule(config), pin(manifest)
    if not any(version(found)[0] == 0 for found in locked(lock, 'xattr')):
        return [what for what, there in (('the libc pin in inbox-prototype', pinned), ('the libc rule of renovate.json', rule_found)) if there]
    problems = []
    if rule_found is None:
        problems.append('renovate.json has no rule that keeps libc in desktop/** below 0.2.190')
    elif rule_found.get('allowedVersions') != '<0.2.190' or 'agency#2561' not in rule_found.get('description', ''):
        problems.append('the libc rule of renovate.json allows something else than "<0.2.190", or does not name agency#2561, which ends it')
    if pinned is None or version(pinned) >= CEILING:
        problems.append(f'inbox-prototype pins libc to {pinned!r}, not an exact version below 0.2.190')
    elif locked(lock, 'libc') != [pinned]:
        problems.append(f'desktop/Cargo.lock has libc {locked(lock, "libc")}, not the pinned {pinned}')
    return problems


class TheHold(unittest.TestCase):
    def read(self) -> tuple[dict, dict, dict]:
        return json.loads(RENOVATE.read_text()), tomllib.loads(PIN_MANIFEST.read_text()), tomllib.loads(LOCK.read_text())

    def test_the_pin_and_the_rule_are_there_together_while_the_lock_needs_them(self) -> None:
        self.assertEqual(holds(*self.read()), [])

    def test_the_desktop_builds_xattr_now(self) -> None:
        # A lock with no xattr at all would make the check above ask for nothing.
        self.assertTrue(locked(tomllib.loads(LOCK.read_text()), 'xattr'))

    def test_a_lock_with_xattr_1_asks_for_the_pin_and_the_rule_to_go(self) -> None:
        config, manifest, lock = self.read()
        moved = {'package': [dict(package, version='1.6.1') if package['name'] == 'xattr' else package for package in lock['package']]}
        self.assertEqual(holds(config, manifest, moved), ['the libc pin in inbox-prototype', 'the libc rule of renovate.json'])
        self.assertEqual(holds({'packageRules': []}, {}, moved), [])

    def test_a_missing_rule_a_wider_rule_and_a_newer_pin_are_each_found(self) -> None:
        config, manifest, lock = self.read()
        without = {'packageRules': [entry for entry in config['packageRules'] if rule({'packageRules': [entry]}) is None]}
        self.assertEqual(len(holds(without, manifest, lock)), 1)
        wider = {'packageRules': [dict(entry, allowedVersions='<0.2.200') if rule({'packageRules': [entry]}) else entry for entry in config['packageRules']]}
        self.assertEqual(len(holds(wider, manifest, lock)), 1)
        newer = {**manifest, 'target': {LINUX: {'dependencies': {'libc': '=0.2.191'}}}}
        self.assertEqual(len(holds(config, newer, lock)), 1)


if __name__ == '__main__':
    unittest.main()
