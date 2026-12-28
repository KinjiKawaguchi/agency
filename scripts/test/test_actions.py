"""The composite actions under .github/actions (agency#1830): the setup that jobs share lives there once."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ACTIONS = ROOT / '.github' / 'actions'
WORKFLOWS = ROOT / '.github' / 'workflows'

# Setup that a workflow must take from an action, not repeat: the action holds the pinned version.
SHARED = {
    'dtolnay/rust-toolchain@': 'setup-rust',
    'Swatinem/rust-cache@': 'setup-rust',
    'actions/cache@': 'cache-on-main',
    'actions/cache/restore@': 'cache-on-main',
    'actions/setup-node@': 'setup-web',
    'ms-playwright': 'playwright',
    'apt.conf.d/80-retries': 'apt-setup',
    'flaky-summary.sh': 'flaky-summary',
}

# A step that only restores, on purpose: compose-inbox must not be able to save the native outputs (test_compose_inbox_native.py), which cache-on-main would do on main.
RESTORE_ONLY = {('android-inbox.yml', 'actions/cache/restore@')}

# The browsers' cache is a step of the job that wants it, since the save of a cache that a composite action calls is skipped (agency#3454): its path names the directory.
CACHES_THEIR_FILES = {('e2e.yml', 'ms-playwright'), ('web-load.yml', 'ms-playwright')}

# Workflows that still repeat it. They run on a tag or a release, so a pull request cannot show that the action works there.
STILL_INLINE: set[str] = set()


def action_files() -> list[Path]:
    return sorted(ACTIONS.glob('*/action.yml'))


def run_blocks(text: str) -> list[str]:
    """The text of every `run:` of a file: the line itself and, for a block scalar, the lines under it."""
    blocks, lines, index = [], text.splitlines(), 0
    while index < len(lines):
        found = re.match(r'(\s*)(?:- )?run:(.*)', lines[index])
        if not found:
            index += 1
            continue
        indent, block = len(found.group(1)), [found.group(2)]
        index += 1
        while index < len(lines) and (not lines[index].strip() or len(lines[index]) - len(lines[index].lstrip()) > indent):
            block.append(lines[index])
            index += 1
        blocks.append('\n'.join(block))
    return blocks


def path_filters(text: str) -> list[list[str]]:
    """The items of each `paths:` filter of a workflow, written as a list or inline."""
    filters, lines, index = [], text.splitlines(), 0
    while index < len(lines):
        found = re.match(r'(\s*)paths:(.*)', lines[index])
        index += 1
        if not found:
            continue
        if found.group(2).strip().startswith('['):
            filters.append(found.group(2).strip().strip('[]').split(','))
            continue
        items = []
        while index < len(lines) and re.match(r'\s+- ', lines[index]):
            items.append(re.sub(r'^\s+- ', '', lines[index]).strip())
            index += 1
        filters.append(items)
    return filters


def glob_matches(pattern: str, path: str) -> bool:
    """A path against a pattern of a workflow's `paths:` filter: `*` is any characters but `/`, `**` any characters, and `**/` any directories or none."""
    regex, index = '', 0
    while index < len(pattern):
        if pattern.startswith('**/', index):
            regex, index = regex + '(?:.*/)?', index + 3
        elif pattern.startswith('**', index):
            regex, index = regex + '.*', index + 2
        elif pattern[index] == '*':
            regex, index = regex + '[^/]*', index + 1
        else:
            regex, index = regex + re.escape(pattern[index]), index + 1
    return re.fullmatch(regex, path) is not None


class ActionsTest(unittest.TestCase):
    def test_there_are_actions(self):
        self.assertGreaterEqual(len(action_files()), 5)

    def test_each_action_is_a_composite_action_with_a_description(self):
        for path in action_files():
            with self.subTest(path.parent.name):
                text = path.read_text()
                self.assertRegex(text, r'(?m)^name: \S')
                self.assertRegex(text, r'(?m)^description: \S')
                self.assertRegex(text, r'(?m)^  using: composite$')

    def test_each_third_party_action_is_pinned_to_a_commit(self):
        for path in action_files():
            for line in path.read_text().splitlines():
                found = re.match(r'\s*(?:- )?uses: (\S+)', line)
                if found and not found.group(1).startswith('./'):
                    with self.subTest(f'{path.parent.name}: {found.group(1)}'):
                        self.assertRegex(found.group(1), r'@[0-9a-f]{40}$')

    def test_each_run_step_names_its_shell(self):
        for path in action_files():
            text = path.read_text()
            with self.subTest(path.parent.name):
                self.assertEqual(len(run_blocks(text)), len(re.findall(r'(?m)^\s+(?:- )?shell: bash$', text)))

    def test_an_input_reaches_a_command_through_the_environment(self):
        for path in action_files():
            for block in run_blocks(path.read_text()):
                with self.subTest(f'{path.parent.name}: {block.strip()[:40]}'):
                    self.assertNotIn('${{', block, 'an expression in a command is a script injection: pass it with env')

    def test_a_workflow_uses_only_actions_that_exist(self):
        names = {path.parent.name for path in action_files()}
        for path in [*WORKFLOWS.glob('*.yml'), *action_files()]:
            for used in re.findall(r'uses: \./\.github/actions/([\w-]+)', path.read_text()):
                with self.subTest(f'{path.name}: {used}'):
                    self.assertIn(used, names)

    def test_every_action_is_used(self):
        text = '\n'.join(path.read_text() for path in [*WORKFLOWS.glob('*.yml'), *action_files()])
        for path in action_files():
            with self.subTest(path.parent.name):
                self.assertIn(f'uses: ./.github/actions/{path.parent.name}', text)

    def test_a_workflow_does_not_repeat_what_an_action_holds(self):
        for path in sorted(WORKFLOWS.glob('*.yml')):
            if path.name in STILL_INLINE:
                continue
            text = path.read_text()
            for marker, action in SHARED.items():
                if (path.name, marker) in RESTORE_ONLY | CACHES_THEIR_FILES:
                    continue
                with self.subTest(f'{path.name}: {marker}'):
                    self.assertNotIn(marker, text, f'use .github/actions/{action}')

    def test_no_action_calls_the_action_that_saves_a_cache_only_on_main(self):
        # The save of a cache action that another composite action calls is skipped with no failure ("Input required and not supplied: path"; agency#3454): the
        # call is a step of a job.
        for action in action_files():
            with self.subTest(action=action.parent.name):
                self.assertNotRegex(action.read_text(), r'uses:\s*\./\.github/actions/cache-on-main', 'a job calls cache-on-main, not an action')

    def test_a_workflow_that_filters_by_path_runs_when_an_action_it_uses_changes(self):
        for path in sorted(WORKFLOWS.glob('*.yml')):
            text = path.read_text()
            if './.github/actions/' not in text:
                continue
            filters = path_filters(text)
            for index, paths in enumerate(filters):
                with self.subTest(f'{path.name}: filter {index + 1} of {len(filters)}'):
                    self.assertTrue(any(item.strip('\'" ') == '.github/actions/**' for item in paths), 'list .github/actions/** in the paths')

    def test_a_workflow_that_is_still_inline_still_needs_the_exception(self):
        for name in sorted(STILL_INLINE):
            text = (WORKFLOWS / name).read_text()
            with self.subTest(name):
                self.assertTrue(any(marker in text for marker in SHARED), 'it no longer repeats anything: take it off STILL_INLINE')

    def test_a_change_of_a_gradle_file_of_the_android_release_build_runs_the_release_workflow(self):
        # The release build has no cache, so it is the only job that resolves every artifact: a dependency changed in a module (android/app/build.gradle.kts)
        # that does not run it can pass each check of the pull request and break the release (agency#3164).
        android = ROOT / 'android'
        projects = re.findall(r'":(\w[\w-]*)"', re.search(r'include\((.*?)\)', (android / 'settings.gradle.kts').read_text(), re.S).group(1))
        self.assertIn('app', projects)
        files = ['settings.gradle.kts', 'build.gradle.kts', 'gradle.properties', 'gradlew', 'gradle/verification-metadata.xml', 'gradle/wrapper/gradle-wrapper.properties']
        files += [f'{name}/build.gradle.kts' for name in projects]
        (paths,) = path_filters((WORKFLOWS / 'release-android.yml').read_text())
        patterns = [item.strip('\'" ') for item in paths]
        for name in files:
            with self.subTest(name):
                self.assertTrue((android / name).is_file(), 'the list of files of this test is out of date')
                self.assertTrue(any(glob_matches(pattern, f'android/{name}') for pattern in patterns), f'a change of android/{name} does not run release-android.yml')

    def test_a_pattern_of_a_paths_filter_means_what_it_does_on_github(self):
        self.assertTrue(glob_matches('android/**/*.gradle.kts', 'android/app/build.gradle.kts'))
        self.assertTrue(glob_matches('android/**/*.gradle.kts', 'android/build.gradle.kts'))
        self.assertTrue(glob_matches('android/*.gradle.kts', 'android/build.gradle.kts'))
        self.assertFalse(glob_matches('android/*.gradle.kts', 'android/app/build.gradle.kts'))
        self.assertTrue(glob_matches('android/gradle/**', 'android/gradle/wrapper/gradle-wrapper.properties'))
        self.assertFalse(glob_matches('android/gradlew*', 'android/other/gradlew'))

    def test_the_mutation_shards_restore_the_cache_that_the_rust_checks_save(self):
        keys = {name: re.findall(r'shared-key: (\S+)', (WORKFLOWS / name).read_text()) for name in ('rust.yml', 'mutation-rust.yml')}
        # The lint job's cache is of check mode, which the mutants do not build; the tests' cache is the one they restore.
        self.assertEqual(keys['rust.yml'], ['rust-lint', 'rust'])
        self.assertEqual(set(keys['mutation-rust.yml']), {'rust'}, 'the plan and the shards restore the cache of the tests')
        self.assertEqual(len(keys['mutation-rust.yml']), 2, 'one for the plan and one for the shards')


if __name__ == '__main__':
    unittest.main()
