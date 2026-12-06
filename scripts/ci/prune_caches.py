#!/usr/bin/env python3
"""Keeps the newest entry of each Rust and Gradle cache and deletes the older ones (agency#2400).

    prune_caches.py --repo OWNER/NAME [--keep 1] [--dry-run]

rust-cache saves a new entry for each hash of the lock files and the environment, and the Gradle caches (`cache-on-main`, setup-java) a new one for each hash of the Gradle
files; none of them deletes the old ones: GitHub removes them only when the repository's caches pass 10 GB, oldest read first, and takes whatever is oldest, not what is of no
use. A Cargo.lock that changes twice a day fills the limit with generations nobody reads. A pull request or a train builds on a merge with today's main, so it restores the
newest entry of its kind (its own key, or the newest of the key's prefix); the second one serves only a run on an older main. For each Rust cache (a key
`v0-rust-<job>-<os>-<arch>-<hash>-<hash>`) and each Gradle cache (`android-<job>-gradle|wrapper-<os>-<arch>-<hash>`, `setup-java-<os>-<arch>-gradle[-wrapper]-<hash>`) on each ref,
the newest `--keep` entries are kept; the rest are deleted. Other caches are not touched. A cache that is gone already (404) is not an error.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from github_api import Gh  # noqa: E402

KEEP = 1
RUST_KEY = re.compile(r'^(v0-rust-.+)-[0-9a-f]{8}-[0-9a-f]{8}$')
GRADLE_KEY = re.compile(
    r'^((?:android-(?:client|inbox|mock|protocol)-(?:gradle|wrapper)-[A-Za-z0-9]+-[A-Za-z0-9]+|setup-java-[A-Za-z0-9]+-[A-Za-z0-9]+-gradle(?:-wrapper)?))-[0-9a-f]{64}$'
)
KINDS = (RUST_KEY, GRADLE_KEY)


def stale(caches: list[dict], keep: int = KEEP) -> list[dict]:
    """The Rust and Gradle caches to delete: on each ref, all but the `keep` newest of each kind (the key without its hash)."""
    groups: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for cache in caches:
        found = next((match for kind in KINDS if (match := kind.match(cache.get('key', '')))), None)
        if found:
            groups[(found.group(1), cache.get('ref', ''))].append(cache)
    older = []
    for group in groups.values():
        newest_first = sorted(group, key=lambda one: (one['created_at'], one['id']), reverse=True)
        older.extend(newest_first[keep:])
    return sorted(older, key=lambda one: one['id'])


def delete(gh: Gh, repo: str, cache: dict) -> bool:
    """Deletes one cache; False when it was gone already."""
    try:
        gh.write('DELETE', f"repos/{repo}/actions/caches/{cache['id']}")
    except subprocess.CalledProcessError as problem:
        if 'HTTP 404' in f'{problem.stderr or ""}{problem.output or ""}':
            return False
        raise
    return True


def describe(cache: dict) -> str:
    return f"{cache['key']} ({cache['ref']}, {round(cache['size_in_bytes'] / 1048576)} MB, saved {cache['created_at']})"


def main(argv: list[str], gh: Gh | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--repo', required=True)
    parser.add_argument('--keep', type=int, default=KEEP)
    parser.add_argument('--dry-run', action='store_true')
    arguments = parser.parse_args(argv)
    if arguments.keep < 1:
        parser.error('--keep must be at least 1: a cache that keeps none deletes what the next run needs')
    gh = gh or Gh()
    caches = gh.pages(f'repos/{arguments.repo}/actions/caches?per_page=100', 'actions_caches')
    doomed = stale(caches, arguments.keep)
    freed = 0
    for cache in doomed:
        print(('would delete ' if arguments.dry_run else 'deleting ') + describe(cache))
        if not arguments.dry_run and delete(gh, arguments.repo, cache):
            freed += cache['size_in_bytes']
    if arguments.dry_run:
        freed = sum(cache['size_in_bytes'] for cache in doomed)
    print(f"{len(doomed)} of {len(caches)} caches {'would go' if arguments.dry_run else 'processed'}, {freed / 1073741824:.2f} GB")
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
