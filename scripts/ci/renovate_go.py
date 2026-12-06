#!/usr/bin/env python3
"""Gives a pull request of Renovate the go that an author gives at green, so that the merge queue merges it (agency#2588).

Renovate does not merge its pull requests: with `automergeType: label` (renovate.json) it puts the label `merge-by-queue` on one when it would have, and
the pull requests are merged in groups tested together, as every other one is. This is run after `pr-result` of a pull request of Renovate has passed
(pr.yml, job `renovate-go`) and when Renovate puts that label on (renovate-go.yml), and it writes what an author writes: a comment that names the head,
then the label `merge-ready`. A pull request is given the go only when all of these hold:

  - it is open, not a draft, and a branch `renovate/...` of this repository opened by Renovate;
  - it does not have the label `hold` or `stop-updating`;
  - every commit of it is by Renovate and signed by GitHub (a commit of a person on the branch means a person looks at it);
  - it has the label `merge-by-queue`, which Renovate puts on the updates it would merge (the rules of renovate.json decide which: a major update, a
    crate before 1.0 and the rest that a person reads never get it);
  - `pr-result` has passed at its head;
  - no go has been given for this head already (a new push needs a new one).

A head that had the label from an earlier go loses it first, so that the label that goes on is newer than the comment that names the head.

    REPO=owner/name PR=<number> renovate_go.py
"""
from __future__ import annotations

import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402

RENOVATE = 'renovate[bot]'
GITHUB = 'github-actions[bot]'
GO_LABEL = 'merge-ready'
HELD_LABELS = ('hold', 'stop-updating')
# The label Renovate puts on a pull request it would merge (`automergeLabel` of renovate.json).
MERGE_LABEL = 'merge-by-queue'
RESULT_CHECK = 'pr-result'
BRANCH_PREFIX = 'renovate/'


def marker(sha: str) -> str:
    return f'<!-- renovate-go {sha} -->'


def commit_problems(commits: list[dict]) -> list[str]:
    if not commits:
        return ['it has no commits to read']
    problems = []
    for commit in commits:
        who = (commit.get('author') or {}).get('login')
        signed = ((commit.get('commit') or {}).get('verification') or {}).get('verified') is True
        if who != RENOVATE or not signed:
            problems.append(f"commit {str(commit.get('sha'))[:8]} is not Renovate's, signed by GitHub (author {who})")
    return problems


def result_passed(check_runs: list[dict]) -> bool:
    """The newest `pr-result` of the head (an edit of the title or body writes another) has finished and passed."""
    own = [run for run in check_runs if run.get('name') == RESULT_CHECK and (run.get('app') or {}).get('slug') == 'github-actions']
    newest = max(own, key=lambda run: run.get('started_at') or '', default=None)
    return newest is not None and newest.get('status') == 'completed' and newest.get('conclusion') == 'success'


def problems(pull: dict, repo: str, commits: list[dict], check_runs: list[dict], comments: list[dict]) -> list[str]:
    """Why the pull request is not given the go now; none when it is."""
    found = []
    head = pull.get('head') or {}
    if pull.get('state') != 'open' or pull.get('draft'):
        found.append('it is not open, or it is a draft')
    if (pull.get('user') or {}).get('login') != RENOVATE or not str(head.get('ref', '')).startswith(BRANCH_PREFIX):
        found.append('it is not a branch of Renovate')
    if ((head.get('repo') or {}).get('full_name')) != repo:
        found.append('its branch is not in this repository')
    labels = {label['name'] for label in pull.get('labels', [])}
    found += [f'it has the label {name}' for name in HELD_LABELS if name in labels]
    found += commit_problems(commits)
    if MERGE_LABEL not in labels:
        found.append(f'it does not have the label {MERGE_LABEL}: Renovate has not said that it would merge it')
    if not result_passed(check_runs):
        found.append(f'{RESULT_CHECK} has not passed at its head')
    given = any((comment.get('user') or {}).get('login') == GITHUB and marker(head.get('sha', '')) in comment.get('body', '') for comment in comments)
    if given and GO_LABEL in labels:
        found.append('the go for this head is given already')
    return found


def go_comment(sha: str) -> str:
    return f'go at {sha[:8]}: Renovate\'s update, checked at green by renovate-go (scripts/ci/renovate_go.py). It is merged by the merge queue, as every pull request is.\n\n{marker(sha)}'


def run(gh: Gh, repo: str, number: str) -> str:
    if not re.fullmatch(r'[1-9][0-9]*', number):
        return f'{number!r} is not a pull request number'
    pull = gh.get(f'repos/{repo}/pulls/{number}')
    sha = pull['head']['sha']
    commits = gh.pages(f'repos/{repo}/pulls/{number}/commits?per_page=100')
    check_runs = gh.pages(f'repos/{repo}/commits/{sha}/check-runs?per_page=100', 'check_runs')
    comments = gh.pages(f'repos/{repo}/issues/{number}/comments?per_page=100')
    found = problems(pull, repo, commits, check_runs, comments)
    if found:
        return 'no go: ' + '; '.join(found)
    if gh.get(f'repos/{repo}/pulls/{number}')['head']['sha'] != sha:
        return 'no go: the head moved while it was read'
    if GO_LABEL in {label['name'] for label in pull.get('labels', [])}:
        gh.write('DELETE', f'repos/{repo}/issues/{number}/labels/{GO_LABEL}')
    gh.write('POST', f'repos/{repo}/issues/{number}/comments', {'body': go_comment(sha)})
    gh.write('POST', f'repos/{repo}/issues/{number}/labels', {'labels[]': GO_LABEL})
    return f'go given at {sha[:8]}'


def main() -> int:
    try:
        repo, number = os.environ['REPO'], os.environ['PR']
    except KeyError as missing:
        print(f'renovate_go: {missing} is not set')
        return 1
    print(run(Gh(), repo, number))
    return 0


if __name__ == '__main__':
    sys.exit(main())
