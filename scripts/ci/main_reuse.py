#!/usr/bin/env python3
"""Which areas a run of main can leave out because a merge train already passed them on the same tree (agency#3425).

    main_reuse.py            # reads EVENT_NAME, REPO, SHA and the token of the environment; writes `skip=[...]` to $GITHUB_OUTPUT and a table to $GITHUB_STEP_SUMMARY

A train puts the pull requests on `main` as new commits with the same tree as its own head, so the push to main has the tree of a train that `pr.yml` ran. An area is
left out only when every one of these holds, and anything else runs everything:
  - the event is a push (a run by hand, the nightly run and a merge group run every area: the nightly run is the one that saves the caches main saves);
  - a run of `pr.yml` on a branch `train/...` of this repository, a pull request event, has a head with exactly the tree of the pushed commit, and finished with success;
  - every job of the area in that run (`area-<area> / ...`) succeeded, and none of them failed or was cancelled in another run of the same tree; no run of that tree is still going;
  - the area is in SKIPPABLE: the others are run because main has a reason of its own (NEVER_SKIPPED).
  - an area whose cache has a key for each week (WEEKLY_CACHES) is run while main has no entry of the current week, so that this run saves it, and `apple`, whose key ends with the tree
    of apple/AgencyKit (TREE_CACHES), while main has no entry of the pushed commit's tree.
An API error, a run that cannot be read, or no match leaves nothing out.
"""
from __future__ import annotations

import json
import os
import sys
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Callable

sys.path.insert(0, str(Path(__file__).resolve().parent))

import main_areas  # noqa: E402
from github_api import Gh  # noqa: E402

# The areas of main.yml that may be left out, and the ones that never are, are read from main.yml (main_areas.py); what stays here is the reason each of the others runs
# whatever a train passed. A test holds that every area of main.yml that is not left out has a reason below and no reason is left over. The jobs of pr.yml an area of main
# stands for are read from pr.yml too (the models of main are two of them).
AREAS = main_areas.read_main_areas()
SKIPPABLE = AREAS.skippable
NEVER_SKIPPED_REASONS = {
    'android-protocol': 'it saves the native outputs under a key for each change of the crates, and only a run of main saves them',
    'apple-build': 'the Xcode jobs it runs on a push are not the ones it runs on a pull request',
    'apple-page-tests': 'the Mac run of the page folder is of the commit pushed, and no pull request run is a reason to leave it out',
    'desktop-prototype': 'it saves the build of the workspace that every pull request and the deciding-line mutants restore, and only a run of main saves it',
    'repo': 'release-snapshot runs only on main',
    'workflows': 'the build of the linters is a cache that only a run of main saves',
}
NEVER_SKIPPED = {area: NEVER_SKIPPED_REASONS[area] for area in AREAS.always if area in NEVER_SKIPPED_REASONS}
PR_JOBS_OF = AREAS.pr_jobs

# The areas whose cache has a key for each week, saved by the first run of main in that week: with no entry of the current week the area runs, whatever a train passed, so that
# the run saves it and a pull request does not build from nothing until the nightly run (the prefixes of the keys, one for each entry the area saves, and the area). An area
# that saves two entries runs until both are there: a run that saved one of them (the other job was cancelled) is not the week's.
# The key of the Apple package's build ends with the tree of apple/AgencyKit instead (TREE_CACHES), so that each change of the package is saved and a pull request restores a build
# that is a few commits old, not the week's first (agency#2400); the area runs on main until the entry of the pushed commit's tree is there.
WEEKLY_CACHES = {
    'proofs-kani': ('kani-build-',),
    'apple': ('apple-package-',),
    'e2e': ('playwright-debs-Linux-X64-engines-', 'playwright-debs-Linux-X64-shell-'),
}
TREE_CACHES = {'apple-package-': 'apple/AgencyKit'}
TRAIN_PREFIX = 'train/'
LOOKBACK_HOURS = 6
MAX_CANDIDATES = 30
FAILED = frozenset({'failure', 'cancelled', 'timed_out', 'startup_failure', 'action_required', 'stale'})


@dataclass(frozen=True)
class Decision:
    skip: tuple[str, ...] = ()
    runs: tuple[int, ...] = ()
    notes: tuple[str, ...] = field(default_factory=tuple)


def nothing(note: str) -> Decision:
    return Decision(notes=(note,))


def is_train_run(run: dict, repo: str) -> bool:
    """A run of pr.yml for a pull request event on a branch `train/...` that this repository holds (a fork's run is another repository's)."""
    head = run.get('head_repository') or {}
    return run.get('event') == 'pull_request' and str(run.get('head_branch') or '').startswith(TRAIN_PREFIX) and head.get('full_name') == repo


def area_state(jobs: list[dict], area: str) -> str:
    """`success` when the area has jobs and every one succeeded, `failed` when one failed or was cancelled, `none` otherwise (not run, skipped, or not ended)."""
    parts = [[job for job in jobs if str(job.get('name', '')).startswith(f'{pr_job} / ')] for pr_job in PR_JOBS_OF[area]]
    mine = [job for part in parts for job in part]
    if any(job.get('conclusion') in FAILED for job in mine):
        return 'failed'
    return 'success' if all(parts) and all(job.get('conclusion') == 'success' for job in mine) else 'none'


def decide(tree: str, candidates: list[dict], tree_of: Callable[[str], str], jobs_of: Callable[[int], list[dict]], week_is_cached: Callable[[str], bool] = lambda prefix: True) -> Decision:
    """The areas of SKIPPABLE that the train runs of `tree` passed, and the runs it rests on; an area with a cache for each week is left in while the week's entry is missing."""
    same = [run for run in candidates if tree_of(run['head_sha']) == tree]
    if not same:
        return nothing('no run of a merge train has this tree')
    if any(run.get('status') != 'completed' for run in same):
        return nothing('a run of this tree has not ended')
    if not any(run.get('conclusion') == 'success' for run in same):
        return nothing('no run of this tree succeeded')
    states = {run['id']: [(area, area_state(jobs_of(run['id']), area)) for area in SKIPPABLE] for run in same if run.get('conclusion') in ('success', 'failure')}
    skip = tuple(area for area in SKIPPABLE if any(dict(s)[area] == 'success' for s in states.values()) and not any(dict(s)[area] == 'failed' for s in states.values()))
    weekly = tuple(area for area in skip if area in WEEKLY_CACHES and not all(week_is_cached(prefix) for prefix in WEEKLY_CACHES[area]))
    skip = tuple(area for area in skip if area not in weekly)
    proof = tuple(run['id'] for run in same if run.get('conclusion') == 'success' and any(dict(states[run['id']])[area] == 'success' for area in skip))
    return Decision(skip=skip, runs=proof, notes=tuple(f'{area} runs: its cache of this week or of this tree is not saved yet' for area in weekly))


def candidates_of(gh: Gh, repo: str, now: datetime) -> list[dict]:
    since = (now - timedelta(hours=LOOKBACK_HOURS)).strftime('%Y-%m-%dT%H:%M:%SZ')
    runs = gh.get(f'repos/{repo}/actions/workflows/pr.yml/runs?event=pull_request&per_page=100&created=%3E%3D{since}')['workflow_runs']
    trains = [run for run in runs if is_train_run(run, repo)]
    return sorted(trains, key=lambda run: run['created_at'], reverse=True)[:MAX_CANDIDATES]


def run(gh: Gh, environment: dict[str, str], now: datetime | None = None) -> Decision:
    """The decision for the run in `environment`; never raises, since a run that cannot decide runs everything."""
    if environment.get('EVENT_NAME') != 'push':
        return nothing(f'the event is {environment.get("EVENT_NAME") or "unknown"}, not a push: every area runs')
    repo, sha = environment['REPO'], environment['SHA']
    trees: dict[str, str] = {}

    def tree_of(commit: str) -> str:
        if commit not in trees:
            trees[commit] = gh.get(f'repos/{repo}/git/commits/{commit}')['tree']['sha']
        return trees[commit]

    moment = now or datetime.now(timezone.utc)

    def package_tree(path: str) -> str:
        """The tree of a directory of the pushed commit: the entry of its parent's listing (`git rev-parse <commit>:<path>`)."""
        parent, name = path.rsplit('/', 1)
        return next(entry['sha'] for entry in gh.get(f'repos/{repo}/contents/{parent}?ref={sha}') if entry['name'] == name)

    def week_is_cached(prefix: str) -> bool:
        """Whether main has the entry of the current week, or for a cache that has the tree of a directory in its key, of the pushed commit's tree."""
        ending = package_tree(TREE_CACHES[prefix]) if prefix in TREE_CACHES else moment.astimezone(timezone.utc).strftime('%G-W%V')
        keys = [cache['key'] for cache in gh.pages(f'repos/{repo}/actions/caches?key={prefix}&ref=refs/heads/main&per_page=100', 'actions_caches')]
        return any(key.endswith(f'-{ending}') for key in keys)

    try:
        return decide(tree_of(sha), candidates_of(gh, repo, moment), tree_of,
                      lambda run_id: gh.pages(f'repos/{repo}/actions/runs/{run_id}/jobs?per_page=100', 'jobs'), week_is_cached)
    except Exception as problem:  # noqa: BLE001 - whatever the reason, the safe answer is to run everything
        return nothing(f'could not decide ({type(problem).__name__}): every area runs')


def summary(decision: Decision, repo: str, sha: str) -> str:
    lines = ['### Areas left out because a merge train passed them on the same tree', '']
    if decision.skip:
        lines += [f'Commit `{sha[:9]}`: left out {", ".join(decision.skip)}.', '']
        lines += [f'- train run: https://github.com/{repo}/actions/runs/{run_id}' for run_id in decision.runs]
    else:
        lines.append('Nothing is left out: ' + '; '.join(decision.notes or ('no area of a train run of this tree passed',)) + '.')
    ran = [area for area in SKIPPABLE if area not in decision.skip]
    lines += ['', f'Run, because the train did not pass them: {", ".join(ran) or "none"}.', '', 'Run, because main has a reason of its own:']
    lines += [f'- `{area}`: {reason}' for area, reason in NEVER_SKIPPED.items()]
    return '\n'.join(lines) + '\n'


def main() -> int:
    environment = {name: os.environ.get(name, '') for name in ('EVENT_NAME', 'REPO', 'SHA')}
    decision = run(Gh(), environment)
    text = summary(decision, environment['REPO'], environment['SHA'])
    print(text)
    for variable, content in (('GITHUB_STEP_SUMMARY', text), ('GITHUB_OUTPUT', f'skip={json.dumps(list(decision.skip))}\n')):
        if os.environ.get(variable):
            with open(os.environ[variable], 'a', encoding='utf-8') as file:
                file.write(content)
    return 0


if __name__ == '__main__':
    sys.exit(main())
