#!/usr/bin/env python3
"""Compares what pr.yml picked for pull requests with what their old checks needed (agency#1836, a condition of agency#1823).

    compare-picks.py --repo OWNER/NAME [--git-dir DIR] [--remote NAME] [--branch NAME] (--last N | NUMBER...)

For each head of each pull request that pr.yml ran on it prints one row of a Markdown table:

  picked      the areas whose `area-<job>` jobs pr.yml ran (a skipped `area-<job>` is an area `changes` did not select). A run made before pr.yml
              called the android, desktop, mutation, proofs and macos workflows reports six areas, and only those six are compared for it
  recomputed  the areas pick-checks.py selects today for the same change (all of them)
  needed      the areas an old check says the change needed: a failing check of the old ci.yml jobs (`repo / ...`, `rust / ...`, ...), or a run
              of an old workflow that a path filter starts (android, desktop, mutation, proofs)

A needed area that the recomputed pick does not hold is a wrong skip: the rule in pick-checks.py lets a change through without a check
that the change needed. A picked area that differs from the recomputed one is drift: pr.yml ran another version of the rules, or on another
base. The reading of GitHub is `Gh` (scripts/ci/github_api.py) and the change is read from local git, so the script writes nothing anywhere.
"""
from __future__ import annotations

import argparse
import importlib.util
import subprocess
import sys
from pathlib import Path
from typing import Callable, NamedTuple

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402

_SPEC = importlib.util.spec_from_file_location("pick_checks", HERE / "pick-checks.py")
PICK = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = PICK
_SPEC.loader.exec_module(PICK)

# The jobs of pr.yml (`area-<job>`) of each area of the picker, in the order of the picker. Every run of pr.yml has the first six areas; the others
# were added to it later, so a run made before has none of their jobs. A run of the desktop also had `area-desktop-installer` until the Windows
# checks left pull requests; it is not read, so that a run before and one after both say whether the desktop was picked.
AREA_JOBS = {
    "repo": ("repo",), "rust": ("rust",), "apple": ("apple",), "web": ("web",), "e2e": ("e2e",), "workflows": ("workflows",),
    "android": ("android-client", "android-inbox"), "android-protocol": ("android-protocol",),
    "desktop": ("desktop-prototype",),
    "desktop-words": ("desktop-words",),
    "desktop-mutants": ("desktop-mutants",),
    "mutation": ("mutation-rust", "mutation-web"),
    "mutation-python": ("mutation-python",),
    "proofs": ("proofs-tla",),
    "kani": ("proofs-kani",),
    "macos": ("macos",),
    "apple-build": ("apple-build",),
}
PR_AREAS = ("repo", "rust", "apple", "web", "e2e", "workflows")  # the areas of the old ci.yml, and those every run of pr.yml has
# The old workflows that a path filter starts, by the area the picker has for them.
FILTERED_WORKFLOWS = {
    "android-client.yml": "android", "android-inbox.yml": "android", "android-protocol.yml": "android-protocol", "release-android.yml": "android",
    "desktop-prototype.yml": "desktop", "release-desktop.yml": "desktop", "desktop-windows-installer.yml": "desktop",
    "mutation-rust.yml": "mutation", "mutation-web.yml": "mutation",
    "proto-kani.yml": "kani", "tla-model.yml": "proofs",
}
FAILED = {"failure", "timed_out", "startup_failure"}  # a cancelled run is a push that replaced the head, not a failed check
PAGES = 5


class Head(NamedTuple):
    sha: str
    check_runs: list[dict]
    workflow_files: list[str]


class Base(NamedTuple):
    fetch: str  # what to fetch from the remote so that `revision` exists locally
    revision: str


class Repo:
    """The API of one repository: `Gh` with the repository's path in front."""

    def __init__(self, gh: Gh, name: str):
        self.gh, self.name = gh, name

    def get(self, path: str):
        return self.gh.get(f"repos/{self.name}/{path}")

    def pages(self, path: str, key: str | None = None) -> list:
        return self.gh.pages(f"repos/{self.name}/{path}", key)


class Row(NamedTuple):
    number: int
    sha: str
    picked: list[str] | None  # None: pr.yml had not finished or did not run, so nothing to compare
    recomputed: list[str] | None  # None: the change could not be read from git
    needed: dict[str, list[str]]  # area -> the failed checks or the workflows that say so
    read: tuple[str, ...] = PR_AREAS  # the areas this run of pr.yml reported on: drift is read only for these


def job_state(job: str, conclusions: dict) -> str:
    """One `area-<job>` of pr.yml: "picked" (it has jobs under it, or its own run was not skipped), "skipped", or "missing" (neither is there)."""
    parent = f"area-{job}"
    if any(name.startswith(f"{parent} / ") for name in conclusions):
        return "picked"
    if parent not in conclusions:
        return "missing"
    return "skipped" if conclusions[parent] == "skipped" else "picked"


def reported_by_pr_yml(check_runs: list[dict]) -> dict[str, bool] | None:
    """For each area this run of pr.yml reports on, whether it picked it; None when `changes` did not pass or a job of an area is not there yet.

    An area whose jobs are all missing is one the run predates, and is left out when it is one of those added later. The areas skipped under a
    `changes` that failed or was cancelled are no pick: they say nothing of what the change needed."""
    conclusions = {run["name"]: run.get("conclusion") for run in check_runs}
    if conclusions.get("changes") != "success":
        return None
    reported: dict[str, bool] = {}
    for area, jobs in AREA_JOBS.items():
        states = [job_state(job, conclusions) for job in jobs]
        if "missing" in states and (area in PR_AREAS or set(states) != {"missing"}):
            return None
        if "missing" not in states:
            reported[area] = "picked" in states
    return reported


def picked_by_pr_yml(check_runs: list[dict]) -> list[str] | None:
    """The areas that pr.yml ran, among those it reports on, or None when the run is not done or `changes` did not pass."""
    reported = reported_by_pr_yml(check_runs)
    return None if reported is None else [area for area, picked in reported.items() if picked]


def needed_areas(check_runs: list[dict], workflow_files: list[str]) -> dict[str, list[str]]:
    """For each area an old check says the change needed, the names that say so."""
    needed: dict[str, list[str]] = {}
    for run in check_runs:
        area, separator, _ = run["name"].partition(" / ")
        if separator and area in PR_AREAS and run.get("conclusion") in FAILED:
            needed.setdefault(area, []).append(run["name"])
    for name in workflow_files:
        if name in FILTERED_WORKFLOWS:
            needed.setdefault(FILTERED_WORKFLOWS[name], []).append(name)
    return needed


def wrong_skips(row: Row) -> list[str]:
    """The areas the change needed that the picker today does not select."""
    return [] if row.recomputed is None else sorted(area for area in row.needed if area not in row.recomputed)


def drift(row: Row) -> list[str]:
    """The areas pr.yml reported on where what ran is not what the picker selects today."""
    if row.picked is None or row.recomputed is None:
        return []
    return sorted(set(row.picked) ^ {area for area in row.recomputed if area in row.read})


def verdict(row: Row) -> str:
    if not row.sha:
        return "not compared: pr.yml never ran on it"
    if row.picked is None:
        return "not compared: pr.yml not finished or `changes` did not pass"
    if row.recomputed is None:
        return "not compared: change not readable"
    parts = [f"WRONG SKIP {area} ({'; '.join(row.needed[area])})" for area in wrong_skips(row)]
    if drift(row):
        parts.append(f"drift {', '.join(drift(row))}")
    return "; ".join(parts) or "ok"


def names(areas: list[str] | None) -> str:
    return "?" if areas is None else (", ".join(areas) or "-")


def table(rows: list[Row]) -> str:
    lines = ["| PR | head | picked by pr.yml | picks today | needed | verdict |", "| --- | --- | --- | --- | --- | --- |"]
    for row in rows:
        recomputed = None if row.recomputed is None else [area for area in PICK.AREAS if area in row.recomputed]
        lines.append(f"| #{row.number} | {f'`{row.sha[:8]}`' if row.sha else '-'} | {names(row.picked)} | {names(recomputed)} | {names(sorted(row.needed))} | {verdict(row)} |")
    return "\n".join(lines)


def pull_requests_of(gh: Repo, run: dict) -> list[int]:
    """The numbers of the pull requests a run belongs to. GitHub empties `pull_requests` of a run once its pull request is merged, so those are
    asked from the commit: the pull requests it is in whose branch is the one the run was started for."""
    if run.get("pull_requests"):
        return [pull["number"] for pull in run["pull_requests"]]
    pulls = gh.get(f"commits/{run['head_sha']}/pulls")
    return [pull["number"] for pull in pulls if pull["head"]["ref"] == run.get("head_branch")]


def pr_yml_heads(gh: Repo, wanted: list[int] | None, last: int | None) -> dict[int, list[str]]:
    """The heads pr.yml ran on, per pull request number, oldest first; the newest `last` pull requests, or the wanted ones."""
    found: dict[int, list[str]] = {}
    for page in range(1, PAGES + 1):
        runs = gh.get(f"actions/workflows/pr.yml/runs?event=pull_request&per_page=100&page={page}")["workflow_runs"]
        if not runs:
            break
        for run in sorted(runs, key=lambda each: each["created_at"]):
            for number in pull_requests_of(gh, run):
                heads = found.setdefault(number, [])
                if run["head_sha"] not in heads:
                    heads.append(run["head_sha"])
    numbers = wanted if wanted is not None else sorted(found, reverse=True)[: last or 0]
    return {number: found.get(number, []) for number in sorted(numbers)}


def read_head(gh: Repo, sha: str) -> Head:
    runs = gh.pages(f"commits/{sha}/check-runs?per_page=100", "check_runs")
    workflows = gh.pages(f"actions/runs?head_sha={sha}&per_page=100", "workflow_runs")
    return Head(sha, runs, [Path(run["path"].split("@")[0]).name for run in workflows])


def base_of(gh: Repo, number: int, remote: str, branch: str) -> Base:
    """Where the picker's base was: the tip of the default branch for an open pull request, the parent of the merge for a merged one."""
    pull = gh.get(f"pulls/{number}")
    merge = pull.get("merge_commit_sha") if pull.get("merged_at") else None
    return Base(merge, f"{merge}^1") if merge else Base(branch, f"{remote}/{branch}")


def pick_from_git(repo: str, remote: str, base: Base, sha: str) -> list[str] | None:
    """The areas pick-checks.py selects for the change from `base` to `sha`, or None when git cannot give the change."""
    try:
        for wanted in (base.fetch, sha):
            subprocess.run(["git", "-C", repo, "fetch", "-q", remote, wanted], check=True, capture_output=True)
        selected, _ = PICK.pick(PICK.changed_paths(repo, base.revision, sha))
    except (subprocess.CalledProcessError, ValueError):
        return None
    return [area for area in PICK.AREAS if selected[area]]


def compare(gh: Repo, heads: dict[int, list[str]], pick: Callable[[Base, str], list[str] | None], base: Callable[[int], Base]) -> list[Row]:
    rows = []
    for number, shas in heads.items():
        if not shas:  # asked for by number, and pr.yml never ran on it: a row, so that an empty table cannot read as "no wrong skip"
            rows.append(Row(number, "", None, None, {}))
        for sha in shas:
            head = read_head(gh, sha)
            reported = reported_by_pr_yml(head.check_runs)
            picked = None if reported is None else [area for area, was_picked in reported.items() if was_picked]
            rows.append(Row(number, sha, picked, pick(base(number), sha), needed_areas(head.check_runs, head.workflow_files),
                            tuple(reported or PR_AREAS)))
    return rows


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Compare what pr.yml picked with what the old checks needed.")
    parser.add_argument("numbers", nargs="*", type=int)
    parser.add_argument("--last", type=int, help="the newest N pull requests that pr.yml ran on")
    parser.add_argument("--repo", required=True, help="OWNER/NAME of the repository the GitHub API is asked about")
    parser.add_argument("--git-dir", default=".")
    parser.add_argument("--remote", default="origin")
    parser.add_argument("--branch", default="main")
    args = parser.parse_args(argv)
    if bool(args.numbers) == bool(args.last):
        parser.error("give pull request numbers or --last N, not both and not neither")
    gh = Repo(Gh(), args.repo)
    heads = pr_yml_heads(gh, args.numbers or None, args.last)
    bases: dict[int, Base] = {}
    print(table(compare(
        gh, heads,
        lambda base, sha: pick_from_git(args.git_dir, args.remote, base, sha),
        lambda number: bases.setdefault(number, base_of(gh, number, args.remote, args.branch)),
    )))
    return 0


if __name__ == "__main__":
    sys.exit(main())
