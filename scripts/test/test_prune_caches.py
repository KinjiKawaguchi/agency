"""scripts/ci/prune_caches.py keeps the newest entry of each Rust and Gradle cache and deletes the rest (agency#2400)."""

from __future__ import annotations

import contextlib
import io
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ci'))

import prune_caches as pc  # noqa: E402

MB = 1048576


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
        status = pc.main(['--repo', 'acme/app', *arguments], gh)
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

    def test_two_entries_of_one_key_count_as_two(self) -> None:
        caches = [cache(1, RUST.format('0c0b627b'), 1), cache(2, RUST.format('0c0b627b'), 2), cache(3, RUST.format('0c2fef6e'), 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])

    def test_a_cache_that_is_neither_a_rust_nor_a_gradle_cache_is_never_stale(self) -> None:
        caches = [cache(n, f'apple-package-Linux-X64-{n:016x}-{HASH}-2026-W49', n) for n in range(1, 5)] + [
            cache(9, 'playwright-Linux-abc', 1), cache(10, 'v0-rust-rust-Linux-x64-nothash', 1), cache(11, 'v0-rust-rust-Linux-x64-0000000g-bd31effc', 1),
            cache(12, 'robolectric-sdk-15-robolectric-13954326-i7', 1), cache(13, 'robolectric-sdk-15-robolectric-13954327-i7', 2)]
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
    KINDS = ('android-client-gradle-Linux-X64', 'android-inbox-gradle-Linux-X64', 'android-inbox-wrapper-Linux-X64', 'android-mock-gradle-Linux-X64', 'android-protocol-gradle-Linux-X64',
             'setup-java-Linux-x64-gradle', 'setup-java-Linux-x64-gradle-wrapper')

    def test_each_gradle_key_keeps_its_newest_entry_on_main(self) -> None:
        caches = [cache(10 * index + n, gradle(prefix, n), n) for index, prefix in enumerate(self.KINDS, 1) for n in (1, 2, 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], sorted(10 * index + n for index in range(1, 8) for n in (1, 2)))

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
