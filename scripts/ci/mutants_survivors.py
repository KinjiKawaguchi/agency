#!/usr/bin/env python3
"""The survivors of the nightly mutants as issues, one for each merged pull request that changed their lines (agency#3083).

    mutants_survivors.py issues --repo OWNER/NAME --head SHA [--rust DIR...] [--web FILE]

`--rust` is the folders of the shards' outcomes (`outcomes.json`), `--web` is Stryker's `mutation.json`. A survivor is a mutant that no test noticed; a timeout and
a mutant that was not confirmed by the tests of the whole workspace are named with them. Each is traced to the commit that last changed its line (git blame at
HEAD), to the pull request of that commit, and to the person on the pull request's first line, `Owner of this change: <name>`; a line with no pull request is
the commit author's. The issue is the pull request's: a second night adds a comment to the issue that is open, not a second issue.

An issue states what is not pinned (the line and the change made to it that no test noticed) and nothing about what that lets someone do.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Callable, NamedTuple

OWNER_LINE = re.compile(r'^Owner of this change:\s*(.+?)\s*$', re.MULTILINE)
MUTANT_NAME = re.compile(r'^(?P<file>[^:]+):(?P<line>\d+):(?P<column>\d+): (?P<change>.*)$')
KINDS = {'MissedMutant': 'survived', 'Timeout': 'timed out', 'Unconfirmed': 'not confirmed by the tests of the whole workspace'}
WEB_KINDS = {'Survived': 'survived', 'Timeout': 'timed out'}


class Survivor(NamedTuple):
    file: str
    line: int
    change: str
    kind: str


class Change(NamedTuple):
    """Who a line is owed to: the pull request (None for a commit pushed to main), the commit, and the name on the Owner line, else the author's login."""
    pull: int | None
    commit: str
    owner: str


def rust_survivors(outcomes: dict) -> list[Survivor]:
    found = []
    for outcome in outcomes.get('outcomes', []):
        scenario = outcome.get('scenario')
        if not isinstance(scenario, dict) or outcome.get('summary') not in KINDS:
            continue
        match = MUTANT_NAME.match(scenario['Mutant']['name'])
        if match:
            found.append(Survivor(match['file'], int(match['line']), match['change'], KINDS[outcome['summary']]))
    return found


def web_survivors(report: dict) -> list[Survivor]:
    """The mutants of Stryker's report that survived or timed out, by file and line (the report names files from the web folder)."""
    found = []
    for name, file in (report.get('files') or {}).items():
        for mutant in file.get('mutants', []):
            if mutant.get('status') in WEB_KINDS:
                found.append(Survivor(f'web/{name}', mutant['location']['start']['line'], f"{mutant.get('mutatorName', 'mutation')} to {mutant.get('replacement', '?')}", WEB_KINDS[mutant['status']]))
    return found


def owner_of(body: str | None, login: str | None) -> str:
    """The name on the pull request's Owner line, else the login of its author, else that nobody is known."""
    match = OWNER_LINE.search(body or '')
    return match.group(1) if match else (login or 'not known')


def group_by_change(survivors: list[Survivor], lookup: Callable[[str, int], Change]) -> dict[Change, list[Survivor]]:
    """The survivors of each change, in the order they were found; the key is the pull request when there is one, else the commit."""
    groups: dict[Change, list[Survivor]] = {}
    for survivor in sorted(survivors, key=lambda item: (item.file, item.line, item.change)):
        groups.setdefault(lookup(survivor.file, survivor.line), []).append(survivor)
    return groups


def title_of(change: Change) -> str:
    return f'mutants: lines of #{change.pull} that no test pins' if change.pull else f'mutants: lines of commit {change.commit[:9]} that no test pins'


def body_of(change: Change, survivors: list[Survivor]) -> str:
    lines = [f'Owner of this change: {change.owner}', '', 'The nightly run of the mutants put these lines of `main` wrong, one at a time, and no test failed. '
             'A test is missing, or the line decides nothing (then name the mutant in `.cargo/mutants.toml` with the reason, or write the Stryker comment above it).', '']
    lines += [f'- `{item.file}:{item.line}`: {item.change} ({item.kind})' for item in survivors]
    return '\n'.join(lines) + '\n'


class Gh:
    """The few calls to GitHub and to git that the issues need; a test gives `run` its own answers."""

    def __init__(self, repo: str, head: str, run: Callable[[list[str]], str]) -> None:
        self.repo, self.head, self.run = repo, head, run

    def change_of(self, file: str, line: int) -> Change:
        blame = self.run(['git', 'blame', '--porcelain', '-L', f'{line},{line}', self.head, '--', file])
        commit = blame.partition(' ')[0]
        pulls = json.loads(self.run(['gh', 'api', f'repos/{self.repo}/commits/{commit}/pulls']) or '[]')
        if pulls:
            return Change(pulls[0]['number'], commit, owner_of(pulls[0].get('body'), (pulls[0].get('user') or {}).get('login')))
        author = json.loads(self.run(['gh', 'api', f'repos/{self.repo}/commits/{commit}']) or '{}')
        return Change(None, commit, owner_of(None, (author.get('author') or {}).get('login')))

    def open_issue(self, title: str) -> int | None:
        found = json.loads(self.run(['gh', 'issue', 'list', '--repo', self.repo, '--state', 'open', '--search', f'"{title}" in:title', '--json', 'number,title']) or '[]')
        return next((issue['number'] for issue in found if issue['title'] == title), None)

    def file(self, change: Change, survivors: list[Survivor]) -> str:
        title, body = title_of(change), body_of(change, survivors)
        number = self.open_issue(title)
        if number is not None:
            self.run(['gh', 'issue', 'comment', str(number), '--repo', self.repo, '--body', body])
            return f'commented on #{number}: {title}'
        self.run(['gh', 'issue', 'create', '--repo', self.repo, '--title', title, '--body', body])
        return f'opened: {title}'


def shell(arguments: list[str]) -> str:
    return subprocess.run(arguments, check=True, capture_output=True, text=True).stdout


def collect(rust: list[str], web: str | None) -> list[Survivor]:
    found: list[Survivor] = []
    for folder in rust:
        outcomes = Path(folder) / 'outcomes.json'
        if outcomes.is_file():
            found += rust_survivors(json.loads(outcomes.read_text(encoding='utf-8')))
    if web and Path(web).is_file():
        found += web_survivors(json.loads(Path(web).read_text(encoding='utf-8')))
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('command', choices=['issues'])
    parser.add_argument('--repo', required=True)
    parser.add_argument('--head', required=True)
    parser.add_argument('--rust', nargs='*', default=[])
    parser.add_argument('--web')
    arguments = parser.parse_args(argv)
    survivors = collect(arguments.rust, arguments.web)
    gh = Gh(arguments.repo, arguments.head, shell)
    for change, items in group_by_change(survivors, gh.change_of).items():
        print(gh.file(change, items))
    print(f'{len(survivors)} survivors')
    return 0


if __name__ == '__main__':
    sys.exit(main())
