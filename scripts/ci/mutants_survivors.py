#!/usr/bin/env python3
"""The survivors of the nightly mutants, kept in one open issue per area (agency#3083, agency#4922).

    mutants_survivors.py issues --repo OWNER/NAME --head SHA --selection FILE [--rust DIR...] [--web FILE]

`--rust` is the folders of the shards, each with its outcomes (`outcomes.json`) and the list of the mutants cargo-mutants made (`mutants.json`); `--web` is
Stryker's `mutation.json`. A survivor is a mutant that no test noticed; a timeout and a mutant that was not confirmed by the tests of the whole workspace are named
with them. A mutant a test caught, or one that does not build, is judged too. The mutants made are all those of the lines the night changed, the ones a shard had
no time to run included: a run that is stopped at its limit writes the outcomes of those that ran, and its list still has the rest.

`--selection` is the night's plan (`selection.json` of `mutants_nightly.py`): the files it took and how many mutants each makes. A shard that left no list
(its job was lost, or stopped before cargo-mutants listed) may hold any mutant of any of them, so a file whose lists name fewer mutants than the plan counted is
short, and no line of it is ticked that night: not on the ground that the run made no such mutant, and not on the ground that the one it caught was the line's
only one. A survivor is still added, and a line whose mutant survived again is still unticked, since the shard that ran them said so. The summary names each
short file. The files the night did not list in full are judged again the next night from their old base (`mutants_nightly.py state`).

An area is a crate of `crates/` (agency-core, agency-proto, ...), the web client (`web/`), or else the first folder of the file's path. An area has one open issue,
`test(<scope>): pin or name the surviving mutants of <area>`, with the label `mutants-area`, that lists its lines under their file as a task list. Only an issue
with that label is the area's (a label is put on by the run or by a member, never by anyone who can only open an issue); of two, the oldest. A run edits that
issue and files no other:

- a survivor that is not listed is added under its file;
- a listed line is ticked when its file is gone at the head, when the run caught that line's own mutant, or when the run made mutants of that line and that
  mutant is not one of them (the line has no such mutant any more), the last two only for a file of which every planned mutant was listed (see
  `--selection`); a ticked line whose mutant survives again is unticked;
- a listed line whose mutant the run could not confirm by the tests of the whole workspace is left as it is, ticked or not, unless that mutant also survived
  or timed out: the run ran out of time, which says nothing of the tests;
- a line the run made no mutant of is left as it is: a night makes mutants only of the lines `main` changed.

An area with no open issue gets one, with the label, when it has a survivor. A night that judged nothing touches no issue.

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

MUTANT_NAME = re.compile(r'^(?P<file>[^:]+):(?P<line>\d+):(?P<column>\d+): (?P<change>.*)$')
UNCONFIRMED = 'not confirmed by the tests of the whole workspace'
KINDS = {'MissedMutant': 'survived', 'Timeout': 'timed out', 'Unconfirmed': UNCONFIRMED}
CAUGHT = ('CaughtMutant', 'Unviable')
WEB_KINDS = {'Survived': 'survived', 'Timeout': 'timed out'}
WEB_CAUGHT = ('Killed', 'CompileError', 'RuntimeError', 'Ignored')
WEB_AREA = 'the web client'
TITLE_WORDS = 'pin or name the surviving mutants of'
LABEL = 'mutants-area'
TITLE = re.compile(r'^test\([^)]+\): ' + TITLE_WORDS + r' (?P<area>.+)$')
LINES_HEADING = re.compile(r'^## Lines\b')
FILE_HEADING = re.compile(r'^### `(?P<file>[^`]+)`\s*$')
ITEM = re.compile(r'^- \[(?P<mark>[ xX])\] (?P<line>\d+): (?P<text>.*)$')
INTRO = ('## Why\n\nThe nightly mutants run changed each of these lines of `main` on its own, and no test failed.\n\n'
         '## What\n\nFor each line, either add a test that fails on the mutant, or, if the line decides nothing, name the mutant in `.cargo/mutants.toml` (Rust) '
         'or with a Stryker comment (web), with the reason. Tick the line when it is done. Work one file per pull request. The nightly run adds the lines that '
         'survive under their file and ticks the ones it finds caught.')
DONE = '## Done when\n\n- Every line above is ticked, and the next nightly run files nothing new for these files.'


class Mutant(NamedTuple):
    """A mutant of the run; `kind` says how it survived, and is empty when a test caught it (or, in the list of the mutants made, for every one)."""
    file: str
    line: int
    change: str
    kind: str


class Item(NamedTuple):
    """A line of an issue: `- [ ] 12: replace == with != (survived)`."""
    ticked: bool
    line: int
    text: str

    def names(self, mutant: Mutant) -> bool:
        return self.line == mutant.line and self.text.startswith(f'{mutant.change} (')

    def render(self) -> str:
        return f"- [{'x' if self.ticked else ' '}] {self.line}: {self.text}"


class Issue(NamedTuple):
    """An area issue's body: the text before its `## Lines` section, the lines of each file, and the text after the section."""
    before: str
    files: dict[str, tuple[Item, ...]]
    after: str


def rust_mutants(outcomes: dict) -> list[Mutant]:
    found = []
    for outcome in outcomes.get('outcomes', []):
        scenario, summary = outcome.get('scenario'), outcome.get('summary')
        if not isinstance(scenario, dict) or (summary not in KINDS and summary not in CAUGHT):
            continue
        match = MUTANT_NAME.match(scenario['Mutant']['name'])
        if match:
            found.append(Mutant(match['file'], int(match['line']), match['change'], KINDS.get(summary, '')))
    return found


def web_mutants(report: dict) -> list[Mutant]:
    """The mutants of Stryker's report that it judged, by file and line (the report names files from the web folder); one no test covers is not judged."""
    found = []
    for name, file in (report.get('files') or {}).items():
        for mutant in file.get('mutants', []):
            status = mutant.get('status')
            if status in WEB_KINDS or status in WEB_CAUGHT:
                change = f"{mutant.get('mutatorName', 'mutation')} to {mutant.get('replacement', '?')}"
                found.append(Mutant(f'web/{name}', mutant['location']['start']['line'], change, WEB_KINDS.get(status, '')))
    return found


def rust_made(listed: list) -> list[Mutant]:
    """Every mutant cargo-mutants made, from its `mutants.json`, whether it ran or not."""
    found = []
    for mutant in listed:
        match = MUTANT_NAME.match(mutant.get('name') or '') if isinstance(mutant, dict) else None
        if match:
            found.append(Mutant(match['file'], int(match['line']), match['change'], ''))
    return found


def web_made(report: dict) -> list[Mutant]:
    """Every mutant of Stryker's report, whatever its status."""
    return [Mutant(f'web/{name}', mutant['location']['start']['line'], f"{mutant.get('mutatorName', 'mutation')} to {mutant.get('replacement', '?')}", '')
            for name, file in (report.get('files') or {}).items() for mutant in file.get('mutants', [])]


def area_of(file: str) -> str:
    parts = file.split('/')
    return parts[1] if parts[0] == 'crates' and len(parts) > 2 else parts[0]


def title_of(area: str) -> str:
    return f"test({area.removeprefix('agency-')}): {TITLE_WORDS} {WEB_AREA if area == 'web' else area}"


def area_of_title(title: str) -> str | None:
    match = TITLE.match(title)
    if match is None:
        return None
    area = 'web' if match['area'] == WEB_AREA else match['area']
    return area if title_of(area) == title else None


def files_of(lines: list[str]) -> dict[str, tuple[Item, ...]]:
    files: dict[str, tuple[Item, ...]] = {}
    current = None
    for text in lines:
        heading, item = FILE_HEADING.match(text), ITEM.match(text)
        if heading:
            current = heading['file']
            files[current] = files.get(current, ())
        elif item and current is not None:
            files[current] = files[current] + (Item(item['mark'] != ' ', int(item['line']), item['text'].rstrip()),)
    return files


def parse_body(body: str) -> Issue:
    lines = body.replace('\r\n', '\n').split('\n')
    start = next((index for index, text in enumerate(lines) if LINES_HEADING.match(text)), None)
    if start is None:
        return Issue('\n'.join(lines).strip('\n'), {}, '')
    end = next((index for index in range(start + 1, len(lines)) if lines[index].startswith('## ')), len(lines))
    return Issue('\n'.join(lines[:start]).strip('\n'), files_of(lines[start + 1:end]), '\n'.join(lines[end:]).strip('\n'))


def render(issue: Issue) -> str:
    count = sum(len(items) for items in issue.files.values())
    parts = [issue.before, f'## Lines ({count} in {len(issue.files)} files)']
    for file in sorted(issue.files):
        parts += [f'### `{file}`', '\n'.join(item.render() for item in issue.files[file])]
    return '\n\n'.join(part for part in parts + [issue.after] if part) + '\n'


def judged_item(item: Item, judged: list[Mutant], made: list[Mutant], can_tick: bool) -> Item:
    """A listed line after the run: open when its own mutant survived, ticked when it was caught or when the run made mutants of the line and not that one,
    and as it was when its mutant was not confirmed. Where `can_tick` is false (a shard left no list of the file's mutants), only a survivor changes it."""
    own = [mutant for mutant in judged if item.names(mutant)]
    if any(mutant.kind not in ('', UNCONFIRMED) for mutant in own):
        return item._replace(ticked=False)
    if not can_tick or any(mutant.kind == UNCONFIRMED for mutant in own):
        return item
    if own:
        return item._replace(ticked=True)
    made_here = [mutant for mutant in made if mutant.line == item.line]
    if made_here and not any(item.names(mutant) for mutant in made_here):
        return item._replace(ticked=True)
    return item


def judge(items: tuple[Item, ...], judged: list[Mutant], made: list[Mutant], can_tick: bool) -> tuple[Item, ...]:
    """The listed lines of one file after a run that judged and made these of its mutants, with its new survivors added."""
    survivors = [mutant for mutant in judged if mutant.kind]
    kept = tuple(judged_item(item, judged, made, can_tick) for item in items)
    new = dict.fromkeys(Item(False, mutant.line, f'{mutant.change} ({mutant.kind})') for mutant in sorted(survivors)
                        if not any(item.names(mutant) for item in items))
    return tuple(sorted(kept + tuple(new), key=lambda item: item.line))


def by_file(mutants: list[Mutant]) -> dict[str, list[Mutant]]:
    found: dict[str, list[Mutant]] = {}
    for mutant in mutants:
        found.setdefault(mutant.file, []).append(mutant)
    return found


def updated(issue: Issue, mutants: list[Mutant], is_gone: Callable[[str], bool], made: list[Mutant] = (), short: frozenset[str] = frozenset()) -> Issue:
    """The issue after a run that judged and made these mutants of its area; a listed file that is gone has all its lines ticked, and a file in `short` none."""
    judged, listed = by_file(mutants), by_file(list(made))
    files = {}
    for file in set(issue.files) | {mutant.file for mutant in mutants if mutant.kind}:
        items = issue.files.get(file, ())
        if file in issue.files and is_gone(file):
            files[file] = tuple(item._replace(ticked=True) for item in items)
        else:
            files[file] = judge(items, judged.get(file, []), listed.get(file, []), file not in short)
    return issue._replace(files=files)


def changes(before: Issue, after: Issue) -> str:
    old = {(file, item.line, item.text): item.ticked for file, items in before.files.items() for item in items}
    new = {(file, item.line, item.text): item.ticked for file, items in after.files.items() for item in items}
    added = sum(1 for key in new if key not in old)
    ticked = sum(1 for key, mark in new.items() if mark and old.get(key) is False)
    unticked = sum(1 for key, mark in new.items() if not mark and old.get(key) is True)
    return f'{added} added, {ticked} ticked, {unticked} unticked'


class Gh:
    """The few calls to GitHub and to git that the issues need; a test gives `run` its own answers."""

    def __init__(self, repo: str, head: str, run: Callable[[list[str]], str]) -> None:
        self.repo, self.head, self.run = repo, head, run

    def open_issues(self) -> dict[str, tuple[int, str]]:
        """The open issue of each area: one with the label and the area's title, the oldest of two; its number and body."""
        found = json.loads(self.run(['gh', 'issue', 'list', '--repo', self.repo, '--state', 'open', '--label', LABEL,
                                     '--limit', '200', '--json', 'number,title,body,labels,createdAt']) or '[]')
        issues: dict[str, tuple[int, str]] = {}
        for issue in sorted(found, key=lambda issue: (issue.get('createdAt') or '', issue['number'])):
            area = area_of_title(issue['title'])
            if area is not None and area not in issues and LABEL in [label.get('name') for label in issue.get('labels') or []]:
                issues[area] = (issue['number'], issue.get('body') or '')
        return issues

    def is_gone(self, file: str) -> bool:
        return not self.run(['git', 'ls-tree', '--name-only', self.head, '--', file]).strip()

    def keep(self, area: str, mutants: list[Mutant], issue: tuple[int, str] | None, made: list[Mutant] = (), short: frozenset[str] = frozenset()) -> str | None:
        """Edits the area's open issue for this run's mutants, or opens one when there is none and a mutant survived; says what it did."""
        title = title_of(area)
        if issue is None:
            if not any(mutant.kind for mutant in mutants):
                return None
            body = render(updated(Issue(INTRO, {}, DONE), mutants, self.is_gone, made, short))
            self.run(['gh', 'issue', 'create', '--repo', self.repo, '--title', title, '--label', LABEL, '--body', body])
            return f'opened: {title}'
        number, body = issue
        before = parse_body(body)
        after = updated(before, mutants, self.is_gone, made, short)
        if render(after) == render(before):
            return f'unchanged #{number}: {title}'
        self.run(['gh', 'issue', 'edit', str(number), '--repo', self.repo, '--body', render(after)])
        return f'edited #{number}: {title} ({changes(before, after)})'


def shell(arguments: list[str]) -> str:
    return subprocess.run(arguments, check=True, capture_output=True, text=True).stdout


def collect(rust: list[str], web: str | None) -> tuple[list[Mutant], list[Mutant]]:
    """The mutants the run judged and those it made."""
    judged: list[Mutant] = []
    made: list[Mutant] = []
    for folder in rust:
        outcomes, listed = Path(folder) / 'outcomes.json', Path(folder) / 'mutants.json'
        if outcomes.is_file():
            judged += rust_mutants(json.loads(outcomes.read_text(encoding='utf-8')))
        if listed.is_file():
            made += rust_made(json.loads(listed.read_text(encoding='utf-8')))
    if web and Path(web).is_file():
        report = json.loads(Path(web).read_text(encoding='utf-8'))
        judged += web_mutants(report)
        made += web_made(report)
    return judged, made


def planned_counts(selection: dict) -> dict[str, int]:
    """How many mutants the night planned for each file it took."""
    return {path: selection['counts'][path] for path in selection['taken']}


def short_files(planned: dict[str, int], made: list[Mutant]) -> dict[str, tuple[int, int]]:
    """The planned files whose lists name fewer mutants than the plan counted, with the two numbers: a shard that left no list may hold the rest."""
    listed: dict[str, int] = {}
    for mutant in made:
        listed[mutant.file] = listed.get(mutant.file, 0) + 1
    return {path: (listed.get(path, 0), count) for path, count in sorted(planned.items()) if listed.get(path, 0) < count}


def short_note(short: dict[str, tuple[int, int]]) -> str:
    """The line of the summary that says no line of these files was ticked, and why."""
    files = ', '.join(f'`{path}` ({listed} of {planned})' for path, (listed, planned) in short.items())
    return ('No line is ticked in the files below, since the lists of the shards name fewer mutants than the night planned (a shard left no list): '
            f'{files}. They are judged again the next night.')


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('command', choices=['issues'])
    parser.add_argument('--repo', required=True)
    parser.add_argument('--head', required=True)
    parser.add_argument('--selection', required=True)
    parser.add_argument('--rust', nargs='*', default=[])
    parser.add_argument('--web')
    arguments = parser.parse_args(argv)
    mutants, made = collect(arguments.rust, arguments.web)
    short = short_files(planned_counts(json.loads(Path(arguments.selection).read_text(encoding='utf-8'))), made)
    if mutants:
        gh = Gh(arguments.repo, arguments.head, shell)
        issues = gh.open_issues()
        by_area: dict[str, list[Mutant]] = {}
        made_by_area: dict[str, list[Mutant]] = {}
        for mutant in mutants:
            by_area.setdefault(area_of(mutant.file), []).append(mutant)
        for mutant in made:
            made_by_area.setdefault(area_of(mutant.file), []).append(mutant)
        for area in sorted(set(by_area) | set(issues)):
            said = gh.keep(area, by_area.get(area, []), issues.get(area), made_by_area.get(area, []), frozenset(short))
            if said:
                print(said)
    if short:
        print(short_note(short))
    print(f'{sum(1 for mutant in mutants if mutant.kind)} survivors of {len(mutants)} judged')
    return 0


if __name__ == '__main__':
    sys.exit(main())
