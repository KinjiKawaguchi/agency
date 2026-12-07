#!/usr/bin/env python3
"""Stop a pull request that puts back an older version of a file that main changed after the pull request's base (agency#3592).

    check_put_back.py <merge-commit>

A pull request can carry the tree of a stale checkout (a reset or a squash made on a main that had moved): its diff then removes work that is
already on main, and every check can pass, since that older tree was green when it was main. This lists each file the pull request changes whose
new content is a content the same file had on main's history before the version it has on the pull request's base, and names the merged pull
requests that changed the file since. Only the git history is read: no call to the API, and no file content (a blob is compared by its id, so
the history is fetched without any blob).

`<merge-commit>` is the merge commit of the pull request run (`GITHUB_SHA`): its first parent is main as it is now, its second the head. The
base of the pull request is their merge base, and main's history is the first-parent history of that base (main is squash-merged).

- A file that the pull request adds, whose content main had and has since deleted, is listed: the pull request puts it back.
- A file that the pull request deletes is never listed: every file was absent before it was made, so a deletion would match any file, and a
  deletion is the normal way to remove one. A stale tree is seen by the files it changes back, which a deletion of work comes with.
- A pull request whose title starts with `revert` (GitHub's button writes `Revert "..."`) puts files back on purpose: the list is printed and
  the check passes.
- A body line `Puts back on purpose: <file>, <file> (why)` lets through the files it names, and only those: a file that is put back and not
  named still fails, and a line that names another file does not cover this one. The list still says every file. The reason in the
  parentheses is required.

The title and the body are read from the API as they are now (`PR_REPO`, `PR_NUMBER`, `GH_TOKEN`), only when the list is not empty.

`pr-result` (pr.yml) runs it on every pull request with the default branch's copy of this file. A file name is anyone's text: it is printed
quoted, so that no line this writes can begin a workflow command.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent))

from github_api import Gh  # noqa: E402

MOST_PRS_NAMED = 5
FETCH_ATTEMPTS = 3
FETCH_PAUSE_SECONDS = 5


@dataclass(frozen=True)
class Change:
    """A file the pull request changes: its blob on the base and on the head (None: the file is not there)."""
    path: str
    old: str | None
    new: str | None


@dataclass(frozen=True)
class Commit:
    sha: str
    subject: str
    blobs: tuple[tuple[str, str | None], ...]  # (path, the blob the file has after this commit, None when it deletes it)


@dataclass(frozen=True)
class PutBack:
    path: str
    is_added: bool  # the base has no such file: main deleted it, and the pull request adds it again
    since: tuple[Commit, ...]  # the commits that changed the file after the version put back, oldest first


def blob_or_none(blob_id: str) -> str | None:
    return None if set(blob_id) == {'0'} else blob_id


def git(repo: str, *args: str) -> bytes:
    return subprocess.run(['git', '-C', repo, *args], check=True, capture_output=True).stdout


def parse_changes(raw: bytes) -> list[Change]:
    """The files of `git diff-tree -r -z --no-renames --raw`: `:modes old new status NUL path NUL` for each."""
    tokens = raw.split(b'\0')
    changes = []
    for meta, path in zip(tokens[0::2], tokens[1::2]):
        fields = meta.lstrip(b'\n').decode('ascii').split()
        changes.append(Change(path.decode('utf-8', 'replace'), blob_or_none(fields[2]), blob_or_none(fields[3])))
    return changes


def parse_history(raw: bytes) -> list[Commit]:
    """The commits of `git log --raw -z --format=%x1e%H%x1f%s`, newest first, with the blob each file has after it."""
    commits: list[Commit] = []
    sha = subject = ''
    blobs: list[tuple[str, str | None]] = []
    tokens = raw.split(b'\0')
    index = 0
    while index < len(tokens):
        token = tokens[index]
        if token.startswith(b'\x1e'):
            if sha:
                commits.append(Commit(sha, subject, tuple(blobs)))
            sha, _, subject = token[1:].decode('utf-8', 'replace').partition('\x1f')
            blobs = []
            index += 1
        elif token.lstrip(b'\n').startswith(b':'):
            fields = token.lstrip(b'\n').decode('ascii').split()
            path = tokens[index + 1].decode('utf-8', 'replace')
            blobs.append((path, blob_or_none(fields[3])))
            index += 2
        else:
            index += 1
    if sha:
        commits.append(Commit(sha, subject, tuple(blobs)))
    return commits


def put_back(changes: list[Change], history: list[Commit]) -> list[PutBack]:
    """Each change whose new content is one the file had before the version it has on the base, in the order of the paths."""
    versions: dict[str, list[tuple[Commit, str | None]]] = {}
    for commit in history:
        for path, blob in commit.blobs:
            versions.setdefault(path, []).append((commit, blob))
    found = []
    for change in sorted(changes, key=lambda each: each.path):
        if change.new is None:
            continue
        seen = versions.get(change.path, [])
        for position, (_, blob) in enumerate(seen):
            if blob == change.new:
                if position > 0:
                    found.append(PutBack(change.path, change.old is None, tuple(commit for commit, _ in reversed(seen[:position]))))
                break
    return found


def pull_request_of(commit: Commit) -> str:
    """`#123` for a squash commit whose title ends in the number of its pull request, the short id of the commit otherwise."""
    match = re.search(r'\(#(\d+)\)$', commit.subject)
    return f'#{match.group(1)}' if match else commit.sha[:9]


def report(found: list[PutBack]) -> str:
    lines = []
    for each in found:
        named = [pull_request_of(commit) for commit in each.since]
        shown = ', '.join(named[:MOST_PRS_NAMED]) + (f' and {len(named) - MOST_PRS_NAMED} more' if len(named) > MOST_PRS_NAMED else '')
        what = 'adds again a file that main deleted' if each.is_added else 'puts back an older content of a file'
        lines.append(f'{json.dumps(each.path)}: this pull request {what}; main changed it since in {shown}.')
    return '\n'.join(lines)


def is_revert(title: str) -> bool:
    return re.match(r'revert\b', title.strip(), re.IGNORECASE) is not None


PUTS_BACK_LINE = re.compile(r'^Puts back on purpose:[ \t]*(?P<files>.+?)[ \t]+\((?P<why>[^\n]*\S[^\n]*)\)[ \t]*$', re.MULTILINE)


def named_files(body: str) -> set[str]:
    """The files that lines `Puts back on purpose: <file>, <file> (why)` of the body name (a name may be in backticks or quotes)."""
    names = set()
    for line in PUTS_BACK_LINE.finditer(body.replace('\r', '')):
        names.update(name.strip().strip('`"\'') for name in line.group('files').split(','))
    return names - {''}


def read_pull_request(environ: dict[str, str]) -> tuple[str, str] | None:
    """The title and the body of the pull request as the API has them now (a rerun replays the event of an earlier run, whose text is an older one)."""
    try:
        pull_request = Gh().get(f"repos/{environ['PR_REPO']}/pulls/{environ['PR_NUMBER']}")
        return str(pull_request['title']), str(pull_request.get('body') or '')
    except (KeyError, subprocess.CalledProcessError, ValueError, TypeError):
        return None


def deepen(repo: str, merge: str) -> None:
    """The run's checkout holds two commits: the history of the merge commit is fetched without any blob, as many times as it takes."""
    if git(repo, 'rev-parse', '--is-shallow-repository').strip() != b'true':
        return
    for attempt in range(FETCH_ATTEMPTS):
        try:
            git(repo, 'fetch', '--quiet', '--no-tags', '--filter=blob:none', '--unshallow', 'origin', merge)
            return
        except subprocess.CalledProcessError:
            if attempt == FETCH_ATTEMPTS - 1:
                raise
            time.sleep(FETCH_PAUSE_SECONDS)


def found_in(repo: str, merge: str) -> list[PutBack]:
    main_tip = git(repo, 'rev-parse', f'{merge}^1').decode().strip()
    head = git(repo, 'rev-parse', f'{merge}^2').decode().strip()
    base = git(repo, 'merge-base', main_tip, head).decode().strip()
    changes = parse_changes(git(repo, 'diff-tree', '-r', '-z', '--no-renames', '--raw', base, head))
    history = parse_history(git(repo, 'log', '--first-parent', '--no-renames', '--raw', '-z', '--no-abbrev', '--format=%x1e%H%x1f%s', base))
    return put_back(changes, history)


def verdict(found: list[PutBack], pull_request: Callable[[], tuple[str, str] | None]) -> tuple[bool, str]:
    """Whether the pull request may go on, and what to say."""
    if not found:
        return True, 'No file is put back to an older content of main.'
    text = report(found)
    read = pull_request()
    if read is None:
        return False, text + '\nThe title and the body of the pull request could not be read from the API, so it could not be seen whether it puts files back on purpose.'
    title, body = read
    if is_revert(title):
        return True, text + '\nThe title starts with "revert": the files are put back on purpose.'
    named = named_files(body)
    unnamed = [each.path for each in found if each.path not in named]
    if not unnamed:
        return True, text + '\nThe body names each of these files in a "Puts back on purpose:" line: they are put back on purpose.'
    return False, text + ('\nThis is what a pull request made on a stale checkout does: main\'s newer work is removed. Merge the default branch in or rebase,'
                          ' and make the change again on it. To put files back on purpose, start the title with "revert", or name each file in a body line'
                          ' "Puts back on purpose: <file>, <file> (why)". Not named: ' + ', '.join(json.dumps(path) for path in unnamed) + '.')


def main(argv: list[str], environ: dict[str, str] | None = None, repo: str = '.') -> int:
    if len(argv) != 1:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    environ = dict(os.environ) if environ is None else environ
    deepen(repo, argv[0])
    ok, text = verdict(found_in(repo, argv[0]), lambda: read_pull_request(environ))
    print(text)
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
