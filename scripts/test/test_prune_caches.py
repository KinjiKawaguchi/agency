"""scripts/ci/prune_caches.py keeps the newest entries of each Rust cache and deletes the rest (agency#2400)."""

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
    def test_all_but_the_newest_two_of_a_kind_on_a_ref_are_stale(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 6)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2, 3])

    def test_the_order_of_the_list_decides_nothing_the_creation_time_does(self) -> None:
        caches = [cache(5, RUST.format('00000005'), 5), cache(1, RUST.format('00000001'), 1), cache(4, RUST.format('00000004'), 4), cache(2, RUST.format('00000002'), 2)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 2])

    def test_each_kind_keeps_its_own_two(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in (1, 2, 3)] + [cache(n, f'v0-rust-e2e-nodes-Linux-x64-0000000{n}-bd31effc', n) for n in (4, 5, 6)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 4])

    def test_each_ref_keeps_its_own_two(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in (1, 2, 3)] + [cache(n, RUST.format(f'0000000{n}'), n, ref='refs/pull/7/merge') for n in (4, 5, 6)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1, 4])

    def test_two_entries_of_one_key_count_as_two(self) -> None:
        caches = [cache(1, RUST.format('0c0b627b'), 1), cache(2, RUST.format('0c0b627b'), 2), cache(3, RUST.format('0c2fef6e'), 3)]
        self.assertEqual([one['id'] for one in pc.stale(caches)], [1])

    def test_a_cache_that_is_not_a_rust_cache_is_never_stale(self) -> None:
        caches = [cache(n, f'android-inbox-gradle-Linux-X64-{n:040x}', n) for n in range(1, 5)] + [cache(9, 'playwright-Linux-abc', 1), cache(10, 'v0-rust-rust-Linux-x64-nothash', 1), cache(11, 'v0-rust-rust-Linux-x64-0c0b627b', 1)]
        self.assertEqual(pc.stale(caches), [])

    def test_a_cache_with_the_same_two_hashes_but_not_the_rust_prefix_is_never_stale(self) -> None:
        caches = [cache(n, f'other-Linux-x64-0000000{n}-bd31effc', n) for n in range(1, 5)]
        self.assertEqual(pc.stale(caches), [])

    def test_a_kind_with_no_more_than_two_loses_nothing(self) -> None:
        self.assertEqual(pc.stale([cache(1, RUST.format('00000001'), 1), cache(2, RUST.format('00000002'), 2)]), [])

    def test_keep_says_how_many_stay(self) -> None:
        caches = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 5)]
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=1)], [1, 2, 3])
        self.assertEqual([one['id'] for one in pc.stale(caches, keep=4)], [])

    def test_the_windows_and_the_mac_keys_of_a_job_are_kinds_of_their_own(self) -> None:
        caches = [cache(1, 'v0-rust-inbox-Windows_NT-x64-2bdf96a8-c31cfb7c', 1), cache(2, 'v0-rust-inbox-Linux-x64-efd5baa8-f132b1ae', 2), cache(3, 'v0-rust-macos-Darwin-arm64-5711143c-bd31effc', 3)]
        self.assertEqual(pc.stale(caches), [])


class TheRun(unittest.TestCase):
    CACHES = [cache(n, RUST.format(f'0000000{n}'), n) for n in range(1, 5)] + [cache(9, 'playwright-Linux-abc', 1)]

    def test_it_deletes_the_stale_caches_one_by_one_and_says_how_much_it_freed(self) -> None:
        gh = FakeGh(list(self.CACHES))
        status, output = run(gh)
        self.assertEqual((status, gh.deleted), (0, [1, 2]))
        self.assertIn('2 of 5 caches processed, 0.59 GB', output)
        self.assertIn('deleting v0-rust-rust-Linux-x64-00000001-bd31effc', output)

    def test_a_dry_run_deletes_nothing_and_says_what_would_go(self) -> None:
        gh = FakeGh(list(self.CACHES))
        status, output = run(gh, '--dry-run')
        self.assertEqual((status, gh.deleted), (0, []))
        self.assertIn('would delete v0-rust-rust-Linux-x64-00000002-bd31effc', output)
        self.assertIn('2 of 5 caches would go, 0.59 GB', output)

    def test_a_cache_that_is_gone_already_is_no_error_and_frees_nothing(self) -> None:
        gh = FakeGh(list(self.CACHES), gone={1})
        status, output = run(gh)
        self.assertEqual((status, gh.deleted), (0, [2]))
        self.assertIn('0.29 GB', output)

    def test_another_error_of_a_delete_is_an_error(self) -> None:
        class Broken(FakeGh):
            def write(self, method: str, path: str, fields: dict | None = None) -> None:
                raise subprocess.CalledProcessError(1, 'gh', stderr='gh: Forbidden (HTTP 403)')
        with self.assertRaises(subprocess.CalledProcessError):
            run(Broken(list(self.CACHES)))

    def test_keeping_none_is_refused(self) -> None:
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            run(FakeGh(list(self.CACHES)), '--keep', '0')


if __name__ == '__main__':
    unittest.main()
