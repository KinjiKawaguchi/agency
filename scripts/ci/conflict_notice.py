#!/usr/bin/env python3
"""Tells the owner of a pull request that conflicts with main, since no check runs on it then (agency#3258).

GitHub starts no `pull_request` run for a pull request that cannot be merged into its base: no merge commit can be made, so no check starts and none
fails, and nothing tells the author. This is run by conflict-notice.yml after each push to main (and on a timer, as a backstop): every open pull
request into main is merged with main's commit by `git merge-tree`, and one that conflicts gets a comment that names its owner (the owner line of its
body, read by scripts/ci/pr-owner.sh as the check of the pull request and the merge daemon read it) and the files in conflict. The comment carries a
marker of the head it was written for, so a head is told once: a new push that still conflicts is told again, the same head never.

Left out, by who opened it and what it is, never by its body:
  - a draft (its author has not asked for checks yet);
  - a pull request of a bot (a login that ends in [bot]: release-please, the release snapshot, Renovate, which rebases its own branches);
  - a train of the merge daemon or the lead (`train/` branches), which is made from main and has no owner line;
  - a pull request into another branch than main.

    REPO=owner/name MAIN_SHA=<main's commit, checked out with its history> conflict_notice.py
"""
from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# mutants: skip next line: where in the path the folder goes decides nothing, since no other module of the path is called github_api
sys.path.insert(0, str(HERE))

from github_api import Gh  # noqa: E402

GITHUB = 'github-actions[bot]'
BASE = 'main'
TRAIN_PREFIX = 'train/'
SHOWN_FILES = 20
TREE = re.compile(r'[0-9a-f]{40}|[0-9a-f]{64}')
# What a file name may hold in the comment: a name is text anyone can write, and a backtick would end its code span (outside one, `@name` notifies).
UNSAFE = re.compile(r'[^A-Za-z0-9._/+-]')


def marker(sha: str) -> str:
    return f'<!-- conflict-notice {sha} -->'


def left_out(pull: dict) -> str | None:
    """Why the pull request is not looked at; None when it is."""
    if pull.get('draft'):
        return 'a draft'
    if str((pull.get('user') or {}).get('login', '')).endswith('[bot]'):
        return "a bot's"
    if str((pull.get('head') or {}).get('ref', '')).startswith(TRAIN_PREFIX):
        return 'a train'
    if (pull.get('base') or {}).get('ref') != BASE:
        return f'not into {BASE}'
    return None


def told(comments: list[dict], sha: str) -> bool:
    """A notice for this head is there already. Only the workflow's own comments count: anyone can write the marker."""
    return any((comment.get('user') or {}).get('login') == GITHUB and marker(sha) in (comment.get('body') or '') for comment in comments)


def owner_of(body: str) -> str | None:
    """The owner line of the body, read by the same script as the check of the pull request and the merge daemon."""
    read = subprocess.run([str(HERE / 'pr-owner.sh')], env={**os.environ, 'PR_BODY': body}, capture_output=True, text=True, check=False)
    return read.stdout.strip() if read.returncode == 0 else None


def shown(name: str) -> str:
    return '`' + UNSAFE.sub('?', name) + '`'


def notice(pull: dict, owner: str | None, files: list[str], main_sha: str) -> str:
    sha = pull['head']['sha']
    who = f'{owner}, the owner of this pull request' if owner else f'The body names no owner (no `Owner:` line), so this is for its author, {pull["user"]["login"]}'
    lines = [
        f'{who}: its head {sha[:8]} conflicts with main at {main_sha[:8]}. GitHub runs no check on a pull request that cannot be merged, so none will '
        'start or fail until main is merged into the branch and the conflict is resolved.',
        '',
        'Files in conflict:',
        *[f'- {shown(name)}' for name in files[:SHOWN_FILES]],
    ]
    if len(files) > SHOWN_FILES:
        lines.append(f'- and {len(files) - SHOWN_FILES} more')
    return '\n'.join([*lines, '', marker(sha)])


class Git:
    """The clone of the workflow: main's history, and the head of each pull request fetched into it."""

    def __init__(self, directory: str = '.') -> None:
        self.directory = directory

    def fetch(self, number: int) -> str:
        """The head of the pull request as its ref is now."""
        ref = f'refs/remotes/pull/{number}'
        self._git('fetch', '--quiet', '--no-tags', 'origin', f'+refs/pull/{number}/head:{ref}')
        return self._git('rev-parse', '--verify', f'{ref}^{{commit}}').strip()

    def conflicts(self, base: str, head: str) -> list[str]:
        """The files that conflict when head is merged into base; none when it merges."""
        merged = subprocess.run(['git', 'merge-tree', '-z', '--write-tree', '--name-only', '--no-messages', base, head],
                                cwd=self.directory, capture_output=True, text=True, check=False)
        # The tree that was written, then (status 1) one conflicted file a field. A merge git cannot make is status 1 too, with no tree: it is not taken
        # for a merge without conflict.
        tree, *rest = merged.stdout.split('\0')
        files = [name for name in rest if name]
        if not TREE.fullmatch(tree) or (merged.returncode == 1) != bool(files):
            raise RuntimeError(f'git merge-tree failed ({merged.returncode}): {merged.stderr.strip()}')
        return files

    def _git(self, *args: str) -> str:
        return subprocess.run(['git', *args], cwd=self.directory, capture_output=True, text=True, check=True).stdout


def check(gh: Gh, git: Git, repo: str, main_sha: str, pull: dict) -> str:
    """Looks at one pull request: what was done, as one line of the log."""
    number, sha = pull['number'], pull['head']['sha']
    reason = left_out(pull)
    if reason:
        return f'#{number}: left out, {reason}'
    if git.fetch(number) != sha:
        return f'#{number}: left for the next run, its head moved while it was read'
    files = git.conflicts(main_sha, sha)
    if not files:
        return f'#{number}: merges with main'
    if told(gh.pages(f'repos/{repo}/issues/{number}/comments?per_page=100'), sha):
        return f'#{number}: conflicts, told already at {sha[:8]}'
    owner = owner_of(pull.get('body') or '')
    gh.write('POST', f'repos/{repo}/issues/{number}/comments', {'body': notice(pull, owner, files, main_sha)})
    return f'#{number}: conflicts in {len(files)} files, told {owner or pull["user"]["login"]} at {sha[:8]}'


def run(gh: Gh, git: Git, repo: str, main_sha: str) -> tuple[list[str], bool]:
    """Every open pull request looked at: the log, and whether each could be."""
    log, failed = [], False
    for pull in gh.pages(f'repos/{repo}/pulls?state=open&base={BASE}&per_page=100'):
        try:
            log.append(check(gh, git, repo, main_sha, pull))
        except (subprocess.CalledProcessError, RuntimeError) as error:
            # One pull request that cannot be read (a head that moved off its ref, a fetch that failed) does not keep the others from being told.
            log.append(f'#{pull["number"]}: not checked: {error}')
            failed = True
    return log, failed


def main() -> int:
    try:
        repo, main_sha = os.environ['REPO'], os.environ['MAIN_SHA']
    except KeyError as missing:
        print(f'conflict_notice: {missing} is not set')
        return 1
    log, failed = run(Gh(), Git(), repo, main_sha)
    print('\n'.join(log))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
