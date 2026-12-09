#!/usr/bin/env python3
"""Keeps the newest entry of each cache that saves a new one per change and deletes the older ones; says what is left and fails over a budget (agency#2400).

    prune_caches.py --repo OWNER/NAME [--keep 1] [--budget-gb 8] [--dry-run]

rust-cache saves a new entry for each hash of the lock files and the environment, the Gradle caches (`cache-on-main`, setup-java) a new one for each hash of the Gradle
files, and the others a new one for each version, week or hash in their key; none of them deletes the old ones: GitHub removes them only when the repository's caches pass
10 GB, oldest read first, and takes whatever is oldest, not what is of no use. A Cargo.lock that changes twice a day fills the limit with generations nobody reads. A pull
request or a train builds on a merge with today's main, so it restores the newest entry of its kind (its own key, or the newest of the key's prefix); the second one serves only
a run on an older main. For each Rust cache (a key `v0-rust-<job>-<os>-<arch>-<hash>-<hash>`), each Gradle cache (`android-<job>-gradle|wrapper-<os>-<arch>-<hash>[-<hash>]`, the first hash being the generation, the Gradle and plugin versions, that the entries of every generation are one kind of,
`gradle-wrapper-<os>-<arch>-<hash>`, `setup-java-<os>-<arch>-gradle[-wrapper]-<hash>`), and the caches of `apple-package`, `robolectric-sdk`, `playwright-<os>-<hash>`, `kani-build` and the native outputs (`android-native-host|android-<hash>`:
two are kept, they are a megabyte a generation) on each ref, the newest `--keep` entries are kept; the rest are deleted. Other caches are not touched. A cache that is gone
already (404) is not an error.

A Rust cache that no workflow of the checkout saves any more (its name is the `shared-key` of a setup-rust call, or the id of the job that calls it; `saved_rust_names` reads them) goes whole, the newest
entry too, on every ref: nothing restores it, and the newest of a kind is otherwise never deleted. It reads nothing it cannot tell (a key that is an expression, another action that calls setup-rust),
and then retires none.

It never deletes the newest entry of a kind to make room: that is the entry the next run restores. What is left is listed by kind, and the run fails when it is over the budget
(8 GB of the 10 the repository has, so that a generation or two of the big ones fit before the next run of this): a pull request that adds a cache shows up as a red run that
names the biggest kinds, and not as GitHub evicting an entry that no run has read yet. A new Rust toolchain (or a change of Cargo.lock for one of them) saves a new generation
of every Rust cache beside the old one until this run deletes it, so it also prints the peak (what is left plus the newest entry of each Rust cache, once more; and plus the largest one only, which is what
the push run of prune-caches.yml leaves, since it deletes each replaced entry within 20 seconds of its replacement) and says when that is over the 10 GB: GitHub evicts then, whatever it has read least recently (agency#3471). It tells and does not fail: the exit status is the budget's.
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

ROOT = Path(__file__).resolve().parents[2]
KEEP = 1
BUDGET_GB = 8
LIMIT_GB = 10
RUST_KEY = re.compile(r'^(v0-rust-.+)-[0-9a-f]{8}-[0-9a-f]{8}$')
GRADLE_KEY = re.compile(
    r'^((?:android-(?:inbox|protocol)-(?:gradle|wrapper)-[A-Za-z0-9]+-[A-Za-z0-9]+|gradle-wrapper-[A-Za-z0-9]+-[A-Za-z0-9]+|setup-java-[A-Za-z0-9]+-[A-Za-z0-9]+-gradle(?:-wrapper)?))(?:-[0-9a-f]{64}){1,2}$'
)
# The tree of apple/AgencyKit ends the key (a week did before: the entries of the weeks that are left go as the newer ones come).
APPLE_KEY = re.compile(r'^(apple-package-[A-Za-z0-9]+-[A-Za-z0-9]+)-[0-9a-f]{16}-[0-9a-f]{64}-(?:[0-9a-f]{40}|\d{4}-W\d{2})$')
# The browsers of the end-to-end job, under the hash of web/package-lock.json: a new entry for each change of the lock file, read by the runs of that lock file alone.
PLAYWRIGHT_KEY = re.compile(r'^(playwright-[A-Za-z0-9]+)-[0-9a-f]{64}$')
ROBOLECTRIC_KEY = re.compile(r'^(robolectric-sdk)-\d+-robolectric-\d+-i\d+$')
KANI_KEY = re.compile(r'^(kani-build-[A-Za-z0-9]+-[A-Za-z0-9]+)-[0-9][0-9.]*-\d{4}-W\d{2}$')
PLAYWRIGHT_DEBS_KEY = re.compile(r'^(playwright-debs-[A-Za-z0-9]+-[A-Za-z0-9]+-(?:engines|shell))-\d{4}-W\d{2}$')
# Caches that no job saves or restores any more: every entry of them goes, the newest too (agency#3471: the WebView job and the Kotlin client job restore the entry of compose-inbox).
RETIRED_KEYS = tuple(re.compile(rf'^android-{job}-gradle-[A-Za-z0-9]+-[A-Za-z0-9]+-[0-9a-f]{{64}}$') for job in ('mock', 'client'))
NATIVE_KEY = re.compile(r'^(android-native-(?:host|android))-[0-9a-f]{24}$')
# Each kind with the least it keeps: the native outputs are a megabyte a generation, and a pull request on an older main may still read the one before.
KINDS = ((RUST_KEY, 1), (GRADLE_KEY, 1), (APPLE_KEY, 1), (ROBOLECTRIC_KEY, 1), (PLAYWRIGHT_KEY, 1), (KANI_KEY, 1), (PLAYWRIGHT_DEBS_KEY, 1), (NATIVE_KEY, 2))


def kind_of(cache: dict) -> tuple[str, int] | None:
    """The kind of a cache that is pruned (its key without what changes from one generation to the next) and the least of the kind that stays."""
    key = cache.get('key', '')
    return next(((match.group(1), least) for kind, least in KINDS if (match := kind.match(key))), None)


RUST_NAME = re.compile(r'^v0-rust-(.+)-(?:Linux|Darwin|Windows_NT|macOS)-[A-Za-z0-9_]+$')
SETUP_RUST = './.github/actions/setup-rust'


def saved_rust_names(root: Path) -> set[str] | None:
    """The names a Rust cache can have today, read from the workflows of `root`: the `shared-key` of each call of setup-rust, or the id of the job that calls it (what rust-cache names an entry by
    when it is given none). None when that cannot be told: a key that is an expression, another action that calls setup-rust (its job's id is not known from here), a workflow that does not
    parse, or no workflow at all, or no YAML reader: nothing is retired then."""
    try:
        import yaml
    except ImportError:
        return None
    for action in (root / '.github' / 'actions').glob('*/action.yml'):
        if action.parent.name != 'setup-rust' and SETUP_RUST in action.read_text():
            return None
    workflows = sorted((root / '.github' / 'workflows').glob('*.yml'))
    if not workflows:
        return None
    names: set[str] = set()
    for workflow in workflows:
        try:
            jobs = yaml.safe_load(workflow.read_text()).get('jobs') or {}
        except (yaml.YAMLError, AttributeError):
            return None
        for job_id, job in jobs.items():
            for step in job.get('steps') or []:
                if step.get('uses') != SETUP_RUST:
                    continue
                key = (step.get('with') or {}).get('shared-key') or job_id
                if '${{' in str(key):
                    return None
                names.add(str(key))
    return names


def retired_rust(caches: list[dict], saved: set[str] | None) -> list[dict]:
    """The Rust caches no workflow saves any more, the newest of them too: nothing restores them either, and the newest of a kind is never deleted otherwise."""
    if saved is None:
        return []
    found = []
    for cache in caches:
        kind = RUST_KEY.match(cache.get('key', ''))
        name = RUST_NAME.match(kind.group(1)) if kind else None
        if name and name.group(1) not in saved:
            found.append(cache)
    return found


def stale(caches: list[dict], keep: int = KEEP, saved_rust: set[str] | None = None) -> list[dict]:
    """The caches to delete: on each ref, all but the `keep` newest keys of each kind (more for a kind that keeps more at least).

    A generation is a key: two entries of one key (the same key saved for another path or compression, as the Gradle wrapper is by the jobs that keep it in different folders) are
    one generation and stay or go together, so that a job's entry is not deleted for that of another job that shares the key."""
    groups: dict[tuple[str, str], list[dict]] = defaultdict(list)
    least: dict[tuple[str, str], int] = {}
    for cache in caches:
        found = kind_of(cache)
        if found:
            group = (found[0], cache.get('ref', ''))
            groups[group].append(cache)
            least[group] = found[1]
    older = [cache for cache in caches if any(retired.match(cache.get('key', '')) for retired in RETIRED_KEYS)]
    older.extend(retired_rust(caches, saved_rust))
    for group, members in groups.items():
        newest_first = sorted(members, key=lambda one: (one['created_at'], one['id']), reverse=True)
        kept_keys = list(dict.fromkeys(one['key'] for one in newest_first))[:max(keep, least[group])]
        older.extend(one for one in newest_first if one['key'] not in kept_keys)
    return sorted({one['id']: one for one in older}.values(), key=lambda one: one['id'])


def family_of(cache: dict) -> str:
    """The name a cache has in the table of what is left: its kind, or its key with every long hash cut out."""
    found = kind_of(cache)
    return found[0] if found else re.sub(r'[0-9a-f]{16,}', '<hash>', cache.get('key', ''))


def table(caches: list[dict]) -> list[str]:
    """What is left, one line for each kind, the biggest first: its size, how many entries it has, its name."""
    sizes: dict[str, list[int]] = defaultdict(list)
    for cache in caches:
        sizes[family_of(cache)].append(cache['size_in_bytes'])
    rows = sorted(sizes.items(), key=lambda row: -sum(row[1]))
    return [f'{sum(sizes_of) / 1048576:8.0f} MB  {len(sizes_of):2d}  {name}' for name, sizes_of in rows]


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


def newest_rust_entries(left: list[dict]) -> list[dict]:
    """The newest entry of each Rust cache on each ref."""
    newest: dict[tuple[str, str], dict] = {}
    for cache in left:
        match = RUST_KEY.match(cache.get('key', ''))
        group = (match.group(1), cache.get('ref', '')) if match else None
        if group and (group not in newest or (cache['created_at'], cache['id']) > (newest[group]['created_at'], newest[group]['id'])):
            newest[group] = cache
    return list(newest.values())


def rust_generation_bytes(left: list[dict]) -> int:
    """What a new toolchain, which changes the key of every Rust cache, saves while the old ones still exist."""
    return sum(cache['size_in_bytes'] for cache in newest_rust_entries(left))


def largest_rust_generation_bytes(left: list[dict]) -> int:
    """What one Rust cache saves beside the one it replaces: the most that exists twice when the push run deletes each replaced entry within seconds of its replacement."""
    return max((cache['size_in_bytes'] for cache in newest_rust_entries(left)), default=0)


def verdict_of(peak_gb: float) -> str:
    return f'OVER the {LIMIT_GB} GB by {peak_gb - LIMIT_GB:.2f} GB: GitHub then evicts the entries read least recently, whatever they are' if peak_gb > LIMIT_GB else f'under the {LIMIT_GB} GB'


def peak_lines(left: list[dict]) -> list[str]:
    """What the repository holds against the 10 GB at which GitHub evicts the entry read least recently: if every Rust cache has saved its next generation beside the one it replaces (a new
    toolchain, and no prune between the saves), and if only the largest has (the push run of prune-caches.yml deletes each replaced entry within 20 seconds of its replacement)."""
    now = sum(cache['size_in_bytes'] for cache in left)
    together, apart = ((now + extra) / 1073741824 for extra in (rust_generation_bytes(left), largest_rust_generation_bytes(left)))
    return [f'peak at a new toolchain, no prune between the saves: {together:.2f} GB, {verdict_of(together)}',
            f'peak with the saves apart (the push run prunes every 20 s): {apart:.2f} GB, {verdict_of(apart)}']


def over_budget(left: list[dict], budget_gb: float) -> bool:
    """Prints what is left by kind, the peak and the budget; true when it is over the budget."""
    total = sum(cache['size_in_bytes'] for cache in left)
    print('left, by kind (size, entries):')
    print('\n'.join(table(left)))
    print(f'{len(left)} caches left, {total / 1073741824:.2f} GB of a budget of {budget_gb:g} GB')
    print('\n'.join(peak_lines(left)))
    if total <= budget_gb * 1073741824:
        return False
    print(f'over the budget by {total / 1073741824 - budget_gb:.2f} GB: the newest entry of a kind is never deleted, so a cache has to shrink (the biggest kinds are first in the table)')
    return True


def main(argv: list[str], gh: Gh | None = None, root: Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--repo', required=True)
    parser.add_argument('--keep', type=int, default=KEEP)
    parser.add_argument('--budget-gb', type=float, default=BUDGET_GB)
    parser.add_argument('--dry-run', action='store_true')
    arguments = parser.parse_args(argv)
    if arguments.keep < 1:
        parser.error('--keep must be at least 1: a cache that keeps none deletes what the next run needs')
    gh = gh or Gh()
    caches = gh.pages(f'repos/{arguments.repo}/actions/caches?per_page=100', 'actions_caches')
    doomed = stale(caches, arguments.keep, saved_rust_names(root))
    freed = 0
    for cache in doomed:
        print(('would delete ' if arguments.dry_run else 'deleting ') + describe(cache))
        if not arguments.dry_run and delete(gh, arguments.repo, cache):
            freed += cache['size_in_bytes']
    if arguments.dry_run:
        freed = sum(cache['size_in_bytes'] for cache in doomed)
    print(f"{len(doomed)} of {len(caches)} caches {'would go' if arguments.dry_run else 'processed'}, {freed / 1073741824:.2f} GB")
    gone = {cache['id'] for cache in doomed}
    return 1 if over_budget([cache for cache in caches if cache['id'] not in gone], arguments.budget_gb) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
