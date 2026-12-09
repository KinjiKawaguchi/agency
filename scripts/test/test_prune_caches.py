"""scripts/ci/prune_caches.py keeps the newest entry of each cache that saves a generation per change, deletes the rest and checks the budget (agency#2400)."""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import prune_caches as pc  # noqa: E402

MB = 1048576
NO_WORKFLOWS = Path('/nonexistent-repository')  # no workflow to read: no Rust cache is retired, as before


def cache(number: int, key: str, day: int, ref: str = 'refs/heads/main', size: int = 300) -> dict:
    return {'id': number, 'key': key, 'ref': ref, 'size_in_bytes': size * MB, 'created_at': f'2026-12-0{day}T10:00:00Z'}


RUST = 'v0-rust-rust-Linux-x64-{}-bd31effc'
HASH = '0123456789abcdef' * 4


def gradle(prefix: str, n: int) -> str:
    return f'{prefix}-{n:x}{HASH[1:]}'


class FakeGh:
    def __init__(self, caches: list[dict], gone: set[int] = frozenset()) -> None:
        self.caches, self.gone, self.deleted = caches, gone, []

    def pages(self, path: str, key: str | None = None) -> list:
        assert path.endswith('/actions/caches?per_page=100') and key == 'actions_caches'
        return self.caches

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        assert method == 'DELETE'
        number = int(path.rsplit('/', 1)[1])
        if number in self.gone:
            raise subprocess.CalledProcessError(1, 'gh', stderr='gh: Not Found (HTTP 404)')
        self.deleted.append(number)


def run(gh: FakeGh, *arguments: str) -> tuple[int, str]:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        status = pc.main(['--repo', 'acme/app', *arguments], gh, NO_WORKFLOWS)
    return status, out.getvalue()


class WhatIsStale(unittest.TestCase):
    def test_all_but_the_newest_of_a_kind_on_a_ref_are_stale(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 6)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 3, 4])

    def test_the_order_of_the_list_decides_nothing_the_creation_time_does(self) -> None:
        caches = [cache(5, RUST.format('00000005'), 5), cache(1, RUST.format('00000001'), 1), cache(4, RUST.format('00000004'), 4), cache(2, RUST.format('00000002'), 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 4])

    def test_each_kind_keeps_its_own(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in (1, 2)] + [cache(n, f'v0-rust-e2e-nodes-Linux-x64-0000000{n}-bd31effc', n) for n in (3, 4)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 3])

    def test_each_ref_keeps_its_own(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in (1, 2)] + [cache(n, RUST.format(f'0000000{n}'), n, ref='refs/pull/7/merge') for n in (3, 4)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 3])

    def test_the_entries_of_the_newest_key_stay_together_whatever_job_saved_each(self) -> None:
        # The Gradle wrapper is kept in two folders by different jobs: one key, two entries. Deleting the older entry took a job's cache away every half hour.
        key = gradle('gradle-wrapper-Linux-X64', 5)
        caches = [cache(1, key, 1), cache(2, key, 2), cache(3, gradle('gradle-wrapper-Linux-X64', 4), 1)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [3])

    def test_the_entries_of_an_older_key_all_go(self) -> None:
        caches = [cache(1, RUST.format('0c0b627b'), 1), cache(2, RUST.format('0c0b627b'), 2), cache(3, RUST.format('0c2fef6e'), 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=2)], [])

    def test_a_cache_of_no_kind_that_is_pruned_is_never_stale(self) -> None:
        caches = [cache(9, 'playwright-Linux-abc', 1), cache(10, 'v0-rust-rust-Linux-x64-nothash', 1), cache(11, 'v0-rust-rust-Linux-x64-0000000g-bd31effc', 1),
                  cache(12, 'playwright-Linux-abd', 2), cache(13, 'robolectric-sdk-nothing', 1), cache(14, 'robolectric-sdk-nothing', 2)]
        self.assertEqual(pc.stale(caches), [])

    def test_a_cache_with_the_same_two_hashes_but_not_the_rust_prefix_is_never_stale(self) -> None:
        caches = [cache(n, f'other-Linux-x64-0000000{n}-bd31effc', n) for n in range(1, 5)]
        self.assertEqual(pc.stale(caches), [])

    def test_a_kind_with_one_entry_loses_nothing(self) -> None:
        self.assertEqual(pc.stale([cache(1, RUST.format('00000001'), 1)]), [])

    def test_keep_says_how_many_stay(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 5)]
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=2)], [1, 2])
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=4)], [])

    def test_the_windows_and_the_mac_keys_of_a_job_are_kinds_of_their_own(self) -> None:
        caches = [cache(1, 'v0-rust-inbox-Windows_NT-x64-2bdf96a8-c31cfb7c', 1), cache(2, 'v0-rust-inbox-Linux-x64-efd5baa8-f132b1ae', 2), cache(3, 'v0-rust-macos-Darwin-arm64-5711143c-bd31effc', 3)]
        self.assertEqual(pc.stale(caches), [])


class TheGradleCaches(unittest.TestCase):
    KINDS = ('android-inbox-gradle-Linux-X64', 'android-inbox-wrapper-Linux-X64', 'android-protocol-gradle-Linux-X64', 'gradle-wrapper-Linux-X64',
             'setup-java-Linux-x64-gradle', 'setup-java-Linux-x64-gradle-wrapper')

    def test_each_gradle_key_keeps_its_newest_entry_on_main(self) -> None:
        caches = [cache(10 * index + n, gradle(prefix, n), n) for index, prefix in enumerate(self.KINDS, 1) for n in (1, 2, 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], sorted(10 * index + n for index in range(1, len(self.KINDS) + 1) for n in (1, 2)))

    def test_the_keys_of_one_job_are_kinds_of_their_own(self) -> None:
        # The files of the three Android jobs hash alike, but each job's gradle and wrapper entries belong to it.
        caches = [cache(n, gradle(prefix, 1), n) for n, prefix in enumerate(self.KINDS, 1)]
        self.assertEqual(pc.stale(caches), [])

    def test_a_pull_request_ref_keeps_its_own_newest(self) -> None:
        caches = [cache(1, gradle('setup-java-Linux-x64-gradle', 1), 1, ref='refs/pull/9/merge'), cache(2, gradle('setup-java-Linux-x64-gradle', 2), 2, ref='refs/pull/9/merge'),
                  cache(3, gradle('setup-java-Linux-x64-gradle', 3), 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1])

    def test_a_key_that_only_looks_like_one_is_left_alone(self) -> None:
        caches = [cache(1, f'android-other-gradle-Linux-X64-{HASH}', 1), cache(2, f'android-other-gradle-Linux-X64-{HASH[:-1]}0', 2),
                  cache(3, 'android-inbox-gradle-Linux-X64-' + HASH[:63], 3), cache(4, 'android-inbox-gradle-Linux-X64-' + HASH[:63], 4),
                  cache(5, f'android-inbox-gradle-Linux-X64-{HASH}-extra', 5), cache(6, f'android-inbox-gradle-Linux-X64-{HASH}-extra', 6)]
        self.assertEqual(pc.stale(caches), [])


class TheGradleCachesOfAGeneration(unittest.TestCase):
    """The key starts with the generation (the Gradle and plugin versions) and the hash of the Gradle files follows: two hashes, one kind (agency#3927)."""

    def test_entries_of_two_generations_are_one_kind_and_only_the_newest_stays(self) -> None:
        caches = [cache(1, f'android-inbox-gradle-Linux-X64-{gradle("g", 1)[2:]}-{gradle("h", 1)[2:]}', 1), cache(2, f'android-inbox-gradle-Linux-X64-{gradle("g", 1)[2:]}-{gradle("h", 2)[2:]}', 2),
                  cache(3, f'android-inbox-gradle-Linux-X64-{gradle("g", 2)[2:]}-{gradle("h", 3)[2:]}', 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])

    def test_an_entry_of_the_key_before_the_generation_and_one_of_the_key_after_it_are_one_kind(self) -> None:
        caches = [cache(1, gradle('android-protocol-gradle-Linux-X64', 1), 1), cache(2, f'android-protocol-gradle-Linux-X64-{HASH}-{HASH}', 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1])

    def test_a_key_with_three_hashes_is_left_alone(self) -> None:
        caches = [cache(1, f'android-inbox-gradle-Linux-X64-{HASH}-{HASH}-{HASH}', 1), cache(2, f'android-inbox-gradle-Linux-X64-{HASH}-{HASH}-{HASH}', 2)]
        self.assertEqual(pc.stale(caches), [])


class ThePlaywrightCaches(unittest.TestCase):
    """The browsers are saved under the hash of the lock file: a new entry for each change of it, which only the runs of that lock file read (agency#3927)."""

    def test_the_newest_entry_of_each_system_stays_and_the_ones_before_it_go(self) -> None:
        caches = [cache(n, f'playwright-Linux-{n:x}{HASH[1:]}', n) for n in (1, 2, 3)] + [cache(4, f'playwright-macOS-{HASH}', 1), cache(5, f'playwright-macOS-{HASH[:-1]}0', 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 4])

    def test_the_debs_and_a_key_that_only_looks_like_one_are_left_alone(self) -> None:
        caches = [cache(1, 'playwright-debs-Linux-X64-engines-2026-W50', 1), cache(2, 'playwright-debs-Linux-X64-engines-2026-W51', 2), cache(3, f'playwright-Linux-{HASH[:63]}', 3),
                  cache(4, f'playwright-Linux-{HASH[:63]}', 4), cache(5, f'playwright-Linux-{HASH}-extra', 5), cache(6, f'playwright-Linux-{HASH}-extra', 6)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1])


def repository(workflows: dict[str, str], actions: dict[str, str] | None = None) -> tempfile.TemporaryDirectory:
    """A tree with these workflows (name to text) and these actions (directory to the text of its action.yml)."""
    folder = tempfile.TemporaryDirectory()
    root = Path(folder.name)
    (root / '.github' / 'workflows').mkdir(parents=True)
    for name, text in workflows.items():
        (root / '.github' / 'workflows' / name).write_text(text)
    for name, text in (actions or {}).items():
        (root / '.github' / 'actions' / name).mkdir(parents=True)
        (root / '.github' / 'actions' / name / 'action.yml').write_text(text)
    return folder


def job(id_: str, shared_key: str | None = None) -> str:
    key = f'          shared-key: {shared_key}\n' if shared_key else ''
    return f'  {id_}:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: ./.github/actions/setup-rust\n        with:\n          cache: "true"\n{key}'


class TheRustCachesNoWorkflowSaves(unittest.TestCase):
    """A Rust cache is named by the shared key of its setup-rust call, or by the job that calls it. One no workflow names any more is never read or saved again, and the newest entry of a kind
    is never deleted otherwise: it stayed until someone deleted it by hand (agency#3927)."""

    def test_the_names_are_the_shared_keys_and_the_ids_of_the_jobs_that_give_none(self) -> None:
        with repository({'a.yml': 'jobs:\n' + job('lint') + job('build', 'desktop-prototype'), 'b.yml': 'jobs:\n' + job('lint', 'desktop-prototype')}) as folder:
            self.assertEqual(pc.saved_rust_names(Path(folder)), {'lint', 'desktop-prototype'})

    def test_a_step_that_is_not_the_setup_names_nothing(self) -> None:
        text = 'jobs:\n  x:\n    steps:\n      - uses: actions/checkout@v7\n      - run: echo\n  y:\n    uses: ./.github/workflows/b.yml\n'
        with repository({'a.yml': text}) as folder:
            self.assertEqual(pc.saved_rust_names(Path(folder)), set())

    def test_what_cannot_be_read_names_none_so_that_nothing_is_retired(self) -> None:
        for what, workflows, actions in (
            ('a key that is an expression', {'a.yml': 'jobs:\n' + job('x', '${{ matrix.key }}')}, None),
            ('an action that calls the setup', {'a.yml': 'jobs:\n' + job('x')}, {'wrapper': 'runs:\n  steps:\n    - uses: ./.github/actions/setup-rust\n'}),
            ('a workflow that does not parse', {'a.yml': 'jobs: [unclosed'}, None),
            ('a workflow that is not a mapping', {'a.yml': '- a\n- b\n'}, None),
            ('no workflow', {}, None),
        ):
            with self.subTest(what), repository(workflows, actions) as folder:
                self.assertIsNone(pc.saved_rust_names(Path(folder)))

    def test_the_setup_action_itself_may_name_itself(self) -> None:
        with repository({'a.yml': 'jobs:\n' + job('x')}, {'setup-rust': 'runs:\n  steps:\n    - run: echo ./.github/actions/setup-rust\n'}) as folder:
            self.assertEqual(pc.saved_rust_names(Path(folder)), {'x'})

    def test_every_entry_of_a_retired_name_goes_the_newest_too_on_every_ref_and_the_names_that_are_saved_stay(self) -> None:
        caches = [cache(1, 'v0-rust-desktop-mutants-Linux-x64-00000001-bd31effc', 1), cache(2, 'v0-rust-desktop-mutants-Linux-x64-00000002-bd31effc', 2),
                  cache(3, 'v0-rust-desktop-mutants-Linux-x64-00000003-bd31effc', 3, ref='refs/pull/9/merge'),
                  cache(4, 'v0-rust-desktop-prototype-Linux-x64-00000004-bd31effc', 4), cache(5, 'v0-rust-rust-lint-Windows_NT-x64-00000005-bd31effc', 5),
                  cache(6, 'v0-rust-rust-Linux-x64-00000006-bd31effc', 6), cache(7, 'v0-rust-linux-Darwin-arm64-00000007-bd31effc', 7), cache(8, 'v0-rust-macos-macOS-ARM64-00000008-bd31effc', 8)]
        saved = {'desktop-prototype', 'rust', 'rust-lint', 'linux', 'macos'}
        self.assertEqual([one['id'] for one in pc.stale(caches, saved_rust=saved)], [1, 2, 3])

    def test_a_name_that_only_begins_like_a_saved_one_is_not_saved(self) -> None:
        caches = [cache(1, 'v0-rust-rust-lint-Linux-x64-00000001-bd31effc', 1), cache(2, 'v0-rust-rust-Linux-x64-00000002-bd31effc', 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches, saved_rust={'rust'})], [1])
        self.assertEqual([one['id'] for one in pc.stale(caches, saved_rust={'rust-lint'})], [2])

    def test_with_no_names_nothing_is_retired_and_other_kinds_are_not_touched(self) -> None:
        caches = [cache(1, 'v0-rust-desktop-mutants-Linux-x64-00000001-bd31effc', 1), cache(2, gradle('android-inbox-gradle-Linux-X64', 1), 1)]
        self.assertEqual(pc.stale(caches, saved_rust=None), [])
        self.assertEqual([one['id'] for one in pc.stale(caches, saved_rust=set())], [1])

    def test_a_retired_entry_is_listed_once_and_counted_in_what_goes_not_in_what_is_left(self) -> None:
        caches = [cache(1, 'v0-rust-old-Linux-x64-00000001-bd31effc', 1, size=4096), cache(2, 'v0-rust-rust-Linux-x64-00000002-bd31effc', 2, size=1024)]
        with repository({'a.yml': 'jobs:\n' + job('rust')}) as folder:
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                status = pc.main(['--repo', 'acme/app'], FakeGh(caches), Path(folder))
        self.assertEqual(status, 0)
        self.assertEqual(out.getvalue().count('deleting v0-rust-old-Linux-x64-00000001-bd31effc'), 1)
        self.assertIn('1 caches left, 1.00 GB', out.getvalue())

    def test_the_workflows_of_this_repository_can_be_read_so_that_the_rule_is_on(self) -> None:
        self.assertEqual(pc.ROOT, ROOT, 'the run reads the checkout it is in')
        names = pc.saved_rust_names(ROOT)
        self.assertIsNotNone(names, 'a key the rule cannot read switches it off')
        self.assertIn('desktop-prototype', names or set())
        self.assertNotIn('desktop-mutants', names or set())


class TheRetiredCaches(unittest.TestCase):
    def test_every_entry_of_a_cache_no_job_uses_any_more_goes_the_newest_too_on_every_ref(self) -> None:
        caches = [cache(1, gradle('android-mock-gradle-Linux-X64', 1), 1), cache(2, gradle('android-mock-gradle-Linux-X64', 2), 2), cache(3, gradle('android-mock-gradle-Linux-X64', 3), 3, ref='refs/pull/9/merge'),
                  cache(4, gradle('android-client-gradle-Linux-X64', 1), 4), cache(5, gradle('android-client-gradle-Linux-X64', 2), 5)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 3, 4, 5])

    def test_the_entries_of_the_cache_that_replaced_it_and_a_key_that_only_looks_like_it_stay(self) -> None:
        caches = [cache(1, gradle('android-inbox-gradle-Linux-X64', 1), 1), cache(2, f'android-mock-gradle-Linux-X64-{HASH[:63]}', 2), cache(3, f'android-mock-gradle-Linux-X64-{HASH}-extra', 3),
                  cache(4, f'android-mocks-gradle-Linux-X64-{HASH}', 4)]
        self.assertEqual(pc.stale(caches), [])

    def test_an_entry_that_is_retired_and_a_kind_that_keeps_its_newest_are_listed_once_each(self) -> None:
        caches = [cache(1, gradle('android-mock-gradle-Linux-X64', 1), 1), cache(2, gradle('android-inbox-gradle-Linux-X64', 1), 1), cache(3, gradle('android-inbox-gradle-Linux-X64', 2), 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])

    def test_a_retired_entry_is_not_counted_in_what_is_left(self) -> None:
        caches = [cache(1, gradle('android-mock-gradle-Linux-X64', 1), 1, size=4096), cache(2, gradle('android-inbox-gradle-Linux-X64', 1), 1, size=1024)]
        self.assertIn('1 caches left, 1.00 GB', run(FakeGh(caches))[1])


def apple(n: int, week: int = 49) -> str:
    return f'apple-package-Linux-X64-{n:016x}-{HASH}-2026-W{week}'


def apple_tree(n: int) -> str:
    return f'apple-package-Linux-X64-{n:016x}-{HASH}-{n:040x}'


class TheOtherKindsThatSaveAGenerationEach(unittest.TestCase):
    def test_apple_robolectric_and_kani_keep_their_newest_entry_on_a_ref(self) -> None:
        caches = [cache(n, apple(n), n) for n in (1, 2, 3)] + [cache(n, f'robolectric-sdk-15-robolectric-1395432{n}-i{n}', n) for n in (4, 5)] + [
            cache(n, f'kani-build-Linux-X64-0.6{n}.0-2026-W49', n) for n in (6, 7)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 4, 6])

    def test_apple_keeps_its_newest_entry_whether_its_key_ends_with_a_tree_or_a_week(self) -> None:
        caches = [cache(1, apple(1), 1), cache(2, apple_tree(2), 2), cache(3, apple_tree(3), 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])
        self.assertEqual(pc.stale([cache(4, apple_tree(4)[:-1], 4), cache(5, apple_tree(5)[:-1], 5)]), [], 'a tree that is not 40 characters is not one')

    def test_the_system_packages_of_the_browsers_keep_the_newest_week_of_each_set(self) -> None:
        caches = [cache(10 * index + n, f'playwright-debs-Linux-X64-{kind}-2026-W{48 + n}', n) for index, kind in enumerate(('engines', 'shell'), 1) for n in (1, 2, 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [11, 12, 21, 22])
        self.assertEqual(pc.stale([cache(1, 'playwright-debs-Linux-X64-other-2026-W49', 1), cache(2, 'playwright-debs-Linux-X64-other-2026-W49', 2)]), [], 'a set that is not one of the two')

    def test_the_native_outputs_keep_two_of_each_kind_because_they_are_a_megabyte(self) -> None:
        caches = [cache(10 * index + n, f'android-native-{kind}-{n:024x}', n, size=1) for index, kind in enumerate(('host', 'android'), 1) for n in (1, 2, 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [11, 21])
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=3)], [], 'a keep above what the kind keeps at least is the keep')

    def test_a_key_that_only_looks_like_one_is_left_alone(self) -> None:
        caches = [cache(1, f'apple-package-Linux-X64-{HASH}', 1), cache(2, f'apple-package-Linux-X64-{HASH}', 2), cache(3, 'kani-build-Linux-X64-2026-W49', 3), cache(4, 'kani-build-Linux-X64-2026-W49', 4),
                  cache(5, 'android-native-host-0123', 5), cache(6, 'android-native-host-0124', 6), cache(7, 'android-native-host-0125', 7)]
        self.assertEqual(pc.stale(caches), [])


class TheBudget(unittest.TestCase):
    GB = 1024

    def caches(self, *sizes_in_mb: int) -> list[dict]:
        return [cache(n, RUST.format(f'{n:08x}').replace('rust-Linux', f'job{n}-Linux'), n, size=size) for n, size in enumerate(sizes_in_mb, 1)]

    def test_what_is_left_is_listed_by_kind_with_the_biggest_first(self) -> None:
        status, output = run(FakeGh(self.caches(300, 2000, 700)))
        self.assertEqual(status, 0)
        lines = output.splitlines()
        self.assertEqual(lines[lines.index('left, by kind (size, entries):') + 1:][:3], [
            '    2000 MB   1  v0-rust-job2-Linux-x64', '     700 MB   1  v0-rust-job3-Linux-x64', '     300 MB   1  v0-rust-job1-Linux-x64'])
        self.assertIn('3 caches left, 2.93 GB of a budget of 8 GB', output)

    def test_over_the_budget_is_red_and_names_what_to_shrink_and_nothing_newest_is_deleted(self) -> None:
        gh = FakeGh(self.caches(4 * self.GB, 3 * self.GB, 2 * self.GB))
        status, output = run(gh)
        self.assertEqual((status, gh.deleted), (1, []))
        self.assertIn('over the budget by 1.00 GB', output)
        self.assertLess(output.index('4096 MB'), output.index('3072 MB'))

    def test_the_stale_ones_are_not_counted_in_what_is_left(self) -> None:
        old = [cache(n, RUST.format(f'0000000{n}'), n, size=4 * self.GB) for n in (1, 2)]
        newest = cache(3, RUST.format('00000003'), 3, size=5 * self.GB)
        status, output = run(FakeGh(old + [newest]))
        self.assertEqual(status, 0)
        self.assertIn('1 caches left, 5.00 GB of a budget of 8 GB', output)

    def test_the_budget_can_be_said(self) -> None:
        self.assertEqual(run(FakeGh(self.caches(2 * self.GB)), '--budget-gb', '1')[0], 1)
        self.assertEqual(run(FakeGh(self.caches(2 * self.GB)), '--budget-gb', '2')[0], 0)

    def test_the_budget_is_8_gb_of_the_10_the_repository_has(self) -> None:
        self.assertEqual(pc.BUDGET_GB, 8)

    def test_a_dry_run_tells_the_same_budget(self) -> None:
        self.assertEqual(run(FakeGh(self.caches(9 * self.GB)), '--dry-run')[0], 1)


class ThePeak(unittest.TestCase):
    GB = 1024

    def rust(self, number: int, job: str, size: int, day: int = 1, ref: str = 'refs/heads/main') -> dict:
        return cache(number, f'v0-rust-{job}-Linux-x64-{number:08x}-bd31effc', day, ref=ref, size=size)

    def test_the_peak_is_what_is_left_plus_the_newest_rust_entry_of_each_cache_once_more(self) -> None:
        caches = [self.rust(1, 'a', 2 * self.GB), self.rust(2, 'b', 1 * self.GB), cache(3, 'robolectric-sdk-15-robolectric-1-2-i7', 1, size=1 * self.GB)]
        self.assertIn('peak at a new toolchain, no prune between the saves: 7.00 GB, under the 10 GB', run(FakeGh(caches))[1])

    def test_only_the_rust_caches_are_counted_again(self) -> None:
        self.assertEqual(pc.rust_generation_bytes([cache(1, 'kani-build-Linux-X64-0.68.0-2026-W49', 1, size=500), cache(2, 'apple-package-Linux-X64-a', 1, size=500),
                                                   cache(3, 'other-Linux-x64-00000003-bd31effc', 1, size=500)]), 0, 'a key that ends in two hashes is not a Rust cache')

    def test_the_older_entry_of_a_rust_cache_is_not_counted_again_only_the_newest(self) -> None:
        old, new = self.rust(1, 'a', 1 * self.GB, day=1), self.rust(2, 'a', 3 * self.GB, day=2)
        self.assertEqual(pc.rust_generation_bytes([old, new]), 3 * self.GB * MB)
        self.assertEqual(pc.rust_generation_bytes([new, old]), 3 * self.GB * MB)

    def test_each_ref_counts_its_own_newest(self) -> None:
        caches = [self.rust(1, 'a', 1 * self.GB), self.rust(2, 'a', 1 * self.GB, ref='refs/pull/7/merge')]
        self.assertEqual(pc.rust_generation_bytes(caches), 2 * self.GB * MB)

    def test_over_ten_gb_it_says_so_by_how_much_and_the_run_is_not_red_for_it(self) -> None:
        caches = [self.rust(1, 'a', 3 * self.GB), self.rust(2, 'b', 3 * self.GB)]
        status, output = run(FakeGh(caches))
        self.assertEqual(status, 0, 'the exit status is the budget\'s: 6 GB is under it')
        self.assertIn('peak at a new toolchain, no prune between the saves: 12.00 GB, OVER the 10 GB by 2.00 GB', output)

    def test_exactly_ten_gb_is_not_over(self) -> None:
        self.assertIn('10.00 GB, under the 10 GB', run(FakeGh([self.rust(1, 'a', 5 * self.GB)]))[1])

    def test_with_the_saves_apart_only_the_largest_rust_entry_exists_twice(self) -> None:
        caches = [self.rust(1, 'a', 3 * self.GB), self.rust(2, 'b', 3 * self.GB), self.rust(3, 'c', 1 * self.GB)]
        self.assertEqual(pc.largest_rust_generation_bytes(caches), 3 * self.GB * MB)
        output = run(FakeGh(caches))[1]
        self.assertIn('peak with the saves apart (the push run prunes every 20 s): 10.00 GB, under the 10 GB', output)
        self.assertIn('peak at a new toolchain, no prune between the saves: 14.00 GB, OVER the 10 GB by 4.00 GB', output)

    def test_with_the_saves_apart_it_says_over_by_how_much_too(self) -> None:
        output = run(FakeGh([self.rust(1, 'a', 6 * self.GB)]))[1]
        self.assertIn('peak with the saves apart (the push run prunes every 20 s): 12.00 GB, OVER the 10 GB by 2.00 GB', output)

    def test_no_rust_cache_means_no_second_generation(self) -> None:
        self.assertEqual(pc.largest_rust_generation_bytes([cache(1, 'kani-build-Linux-X64-0.68.0-2026-W49', 1)]), 0)
        self.assertEqual(pc.largest_rust_generation_bytes([]), 0)

    def test_the_limit_is_the_10_gb_of_the_repository(self) -> None:
        self.assertEqual(pc.LIMIT_GB, 10)


class TheWorkflow(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        parsed = yaml.safe_load((ROOT / '.github' / 'workflows' / 'prune-caches.yml').read_text())
        cls.workflow = parsed
        cls.job = (parsed.get(True) or parsed.get('on')), parsed['jobs']['prune']

    def test_it_runs_after_each_push_to_main_every_half_hour_and_by_hand_and_no_workflow_run_starts_it(self) -> None:
        # A trigger on the end of another workflow (`workflow_run`) is refused by zizmor (dangerous-triggers): the run of a push waits for main.yml's run itself.
        triggers = self.job[0]
        self.assertEqual(set(triggers), {'push', 'schedule', 'workflow_dispatch'})
        self.assertEqual(triggers['push'], {'branches': ['main']})
        self.assertEqual(triggers['schedule'], [{'cron': '7,37 * * * *'}])

    def test_the_run_of_a_push_prunes_while_main_goes_on_and_once_more_after_and_the_backstop_does_not_wait(self) -> None:
        steps = self.job[1]['steps']
        names = [step.get('name', '') for step in steps]
        loop, prune = (next(i for i, name in enumerate(names) if name.startswith(start)) for start in ('Delete the replaced entries while main', 'Delete the older entries'))
        self.assertLess(loop, prune)
        self.assertEqual(steps[loop]['if'], "github.event_name == 'push'")
        self.assertIn('--workflow main.yml --commit "$COMMIT"', steps[loop]['run'])
        self.assertNotIn('if', steps[prune])

    def test_the_wait_of_a_push_does_not_hold_the_backstop_and_fits_the_time_limit_of_the_job(self) -> None:
        self.assertEqual(self.workflow['concurrency']['group'], "prune-caches-${{ github.event_name == 'push' && github.sha || 'timed' }}")
        self.assertGreaterEqual(self.job[1]['timeout-minutes'], 30)

    def test_another_branch_cannot_run_it_and_it_may_delete_caches_and_read_the_repository_and_nothing_else(self) -> None:
        self.assertEqual(self.job[1]['if'], "github.ref == 'refs/heads/main'")
        self.assertEqual(self.job[1]['permissions'], {'actions': 'write', 'contents': 'read'})
        self.assertRegex(self.job[1]['runs-on'], r'^ubuntu-(latest|\d\d\.\d\d)$')


class TheLoop(unittest.TestCase):
    """The step of a push, run with a `gh`, a `python3` and a `sleep` that are stand-ins: what it asks, how often it prunes, and when it stops."""

    @classmethod
    def setUpClass(cls) -> None:
        parsed = yaml.safe_load((ROOT / '.github' / 'workflows' / 'prune-caches.yml').read_text())
        cls.script = next(step['run'] for step in parsed['jobs']['prune']['steps'] if step.get('name', '').startswith('Delete the replaced entries'))

    def run_step(self, statuses: list[str], run_id: str = '77', view_fails: bool = False) -> tuple[int, str, list[str]]:
        with tempfile.TemporaryDirectory() as folder:
            bin_dir = Path(folder)
            log = bin_dir / 'log'
            (bin_dir / 'statuses').write_text('\n'.join(statuses) + '\n')
            (bin_dir / 'gh').write_text(
                '#!/bin/bash\n'
                f'echo "gh $*" >> "{log}"\n'
                f'case "$*" in\n  "run list"*) echo "{run_id}" ;;\n'
                f'  "run view"*) {"exit 1" if view_fails else f"head -n 1 {bin_dir}/statuses; sed -i 1d {bin_dir}/statuses"} ;;\nesac\n')
            (bin_dir / 'python3').write_text(f'#!/bin/bash\necho "python3 $*" >> "{log}"\necho "deleting v0-rust-x-1 (refs/heads/main, 5 MB)"\necho "some table line"\n')
            (bin_dir / 'sleep').write_text(f'#!/bin/bash\necho "sleep $*" >> "{log}"\n')
            for name in ('gh', 'python3', 'sleep'):
                (bin_dir / name).chmod(0o755)
            # The step must reach only the stand-ins: a home of its own, so that no ~/.bashrc puts the real `gh` before them on PATH (bash reads
            # it when its stdin is a socket, as an agent's tool gives) and no `gh` writes its state there, and no stdin of the caller's.
            env = {'PATH': f'{bin_dir}:{os.environ["PATH"]}', 'HOME': str(bin_dir), 'REPO': 'o/r', 'COMMIT': 'abc'}
            done = subprocess.run(['bash', '-e', '-c', self.script], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
            self.assertTrue(log.exists(), f'the step ran no stand-in: exit {done.returncode}, stderr: {done.stderr}')
            return done.returncode, done.stdout, log.read_text().splitlines()

    def test_it_prunes_once_for_each_look_at_a_run_that_goes_on_and_stops_when_it_has_ended(self) -> None:
        status, output, log = self.run_step(['in_progress', 'queued', 'in_progress', 'completed'])
        self.assertEqual(status, 0)
        self.assertEqual(sum(line.startswith('python3 ') for line in log), 3)
        self.assertEqual([line for line in log if line.startswith('sleep ')], ['sleep 20'] * 3)
        self.assertEqual(sum(line.startswith('gh run view') for line in log), 4)

    def test_it_asks_for_the_run_of_the_commit_and_for_nothing_else_of_it_but_its_status(self) -> None:
        _, _, log = self.run_step(['completed'])
        self.assertEqual(log[0], 'gh run list --repo o/r --workflow main.yml --commit abc --event push --json databaseId --jq .[0].databaseId // empty')
        self.assertEqual(log[1], 'gh run view 77 --repo o/r --json status --jq .status')

    def test_a_run_that_has_ended_at_once_is_not_pruned_by_the_loop_since_the_step_after_it_does(self) -> None:
        _, _, log = self.run_step(['completed'])
        self.assertFalse(any(line.startswith('python3') for line in log))

    def test_only_the_lines_of_what_was_deleted_are_printed(self) -> None:
        _, output, _ = self.run_step(['in_progress', 'completed'])
        self.assertIn('deleting v0-rust-x-1', output)
        self.assertNotIn('some table line', output)

    def test_a_run_that_does_not_appear_is_not_waited_for_and_nothing_is_pruned_by_the_loop(self) -> None:
        status, output, log = self.run_step(['in_progress'], run_id='')
        self.assertEqual(status, 0)
        self.assertIn('pruning without waiting', output)
        self.assertFalse(any(line.startswith(('python3', 'gh run view')) for line in log))

    def test_a_status_that_cannot_be_read_ends_the_loop_and_the_step_goes_on(self) -> None:
        status, output, log = self.run_step([], view_fails=True)
        self.assertEqual(status, 0)
        self.assertIn('cannot be read: pruning now', output)
        self.assertEqual(sum(line.startswith('gh run view') for line in log), 1)

    def test_the_wait_is_twenty_seconds_so_that_the_calls_are_six_a_minute(self) -> None:
        self.assertIn('sleep 20', self.script)


class TheRun(unittest.TestCase):
    CACHES = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 5)] + [cache(9, 'playwright-Linux-abc', 1)]

    def test_it_deletes_the_stale_caches_one_by_one_and_says_how_much_it_freed(self) -> None:
        gh = FakeGh(list(self.CACHES))
        status, output = run(gh)
        self.assertEqual((status, gh.deleted), (0, [1, 2, 3]))
        self.assertIn('3 of 5 caches processed, 0.88 GB', output)
        self.assertIn('deleting v0-rust-rust-Linux-x64-00000001-bd31effc', output)

    def test_a_dry_run_deletes_nothing_and_says_what_would_go(self) -> None:
        gh = FakeGh(list(self.CACHES))
        status, output = run(gh, '--dry-run')
        self.assertEqual((status, gh.deleted), (0, []))
        self.assertIn('would delete v0-rust-rust-Linux-x64-00000002-bd31effc', output)
        self.assertIn('3 of 5 caches would go, 0.88 GB', output)

    def test_a_cache_that_is_gone_already_is_no_error_and_frees_nothing(self) -> None:
        gh = FakeGh(list(self.CACHES), gone={1})
        status, output = run(gh)
        self.assertEqual((status, gh.deleted), (0, [2, 3]))
        self.assertIn('0.59 GB', output)

    def test_another_error_of_a_delete_is_an_error(self) -> None:
        class Broken(FakeGh):
            def write(self, method: str, path: str, fields: dict | None = None) -> None:
                raise subprocess.CalledProcessError(1, 'gh', stderr='gh: Forbidden (HTTP 403)')
        with self.assertRaises(subprocess.CalledProcessError):
            run(Broken(list(self.CACHES)))

    def test_keeping_none_is_refused(self) -> None:
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            run(FakeGh(list(self.CACHES)), '--keep', '0')

    def test_a_run_that_says_nothing_keeps_one(self) -> None:
        self.assertEqual(pc.KEEP, 1)


if __name__ == '__main__':
    unittest.main()
