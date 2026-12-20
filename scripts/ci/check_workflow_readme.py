#!/usr/bin/env python3
"""Refuse a workflow that .github/workflows/README.md does not account for (agency#4916).

    check_workflow_readme.py

The README has two tables. The first has a row for every workflow: its triggers and what it decides. The second has a row for every workflow other than `pr.yml`
that listens to `pull_request` (or `pull_request_target`): its reason and its issue. This fails for a workflow with no row in the first table, a row for a file that is not
there, a row whose triggers are not the file's, a word that is none of DECIDES, a `required` row other than `pr.yml` (`pr-result` is the one required check), and for a listener
that has no row in the second table, so that a new listener cannot come in without a reason written down.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
README = WORKFLOWS / 'README.md'

USAGE = 'check_workflow_readme.py'
ENTRY = 'pr.yml'
EVERY_HEADING = '## Every workflow'
LISTENERS_HEADING = '## Listeners to pull requests other than pr.yml'
DECIDES = ('required', 'area', 'daemon', 'advisory', 'release', 'report')
LISTENER_EVENTS = {'pull_request', 'pull_request_target'}
ROW = re.compile(r'^\|\s*`([^`|]+\.yml)`\s*\|(.*)\|\s*$')
EVENT = re.compile(r'`([a-z_]+)`')
WORD = re.compile(r'`([a-z]+)`')


def events_of(path: Path) -> set[str]:
    """The events that start a workflow file, in each form YAML allows (the key `on` is read as true by YAML 1.1)."""
    document = yaml.safe_load(path.read_text())
    triggers = document.get(True, document.get('on'))
    if isinstance(triggers, str):
        return {triggers}
    return set(triggers)


def sections(readme: str) -> dict[str, list[tuple[str, list[str]]]]:
    """The rows of each `## ` section, in order: the workflow file of a row and its other cells, trimmed."""
    found: dict[str, list[tuple[str, list[str]]]] = {}
    heading = ''
    for line in readme.splitlines():
        if line.startswith('## '):
            heading = line.strip()
            found[heading] = []
            continue
        row = ROW.match(line)
        if row and heading:
            found[heading].append((row.group(1), [cell.strip() for cell in row.group(2).split('|')]))
    return found


def duplicates(names: list[str], table: str) -> list[str]:
    return [f'{name} has more than one row in {table}' for name in sorted(set(names)) if names.count(name) > 1]


def every_problems(rows: list[tuple[str, list[str]]], events: dict[str, set[str]]) -> list[str]:
    """What is wrong with the table of every workflow, given the events of each workflow file."""
    found = duplicates([name for name, _ in rows], 'the table of every workflow')
    table = dict(rows)
    found += [f'{name} has no row in the table of every workflow' for name in sorted(events) if name not in table]
    found += [f'the table of every workflow has a row for {name}, which is not a workflow here' for name in sorted(table) if name not in events]
    for name in sorted(events.keys() & table.keys()):
        cells = table[name]
        if len(cells) != 2:
            found.append(f'{name}: its row in the table of every workflow needs a triggers cell and a decides cell')
            continue
        said = set(EVENT.findall(cells[0]))
        if said != events[name]:
            found.append(f'{name}: the README says {sorted(said)}, the file has {sorted(events[name])}')
        word = WORD.fullmatch(cells[1])
        if word is None or word.group(1) not in DECIDES:
            found.append(f'{name}: what it decides is `{cells[1]}`, which is none of {", ".join(DECIDES)}')
        elif word.group(1) == 'required' and name != ENTRY:
            found.append(f'{name} is marked required, and only {ENTRY} is (pr-result)')
    return found


def listener_problems(rows: list[tuple[str, list[str]]], events: dict[str, set[str]]) -> list[str]:
    """What is wrong with the table of listeners to pull requests, given the events of each workflow file."""
    found = duplicates([name for name, _ in rows], 'the table of listeners')
    table = dict(rows)
    listeners = sorted(name for name, own in events.items() if own & LISTENER_EVENTS and name != ENTRY)
    found += [f'{name} listens to pull requests and has no row in the table of listeners' for name in listeners if name not in table]
    found += [f'the table of listeners has a row for {name}, which does not listen to pull requests' for name in sorted(table) if name not in listeners]
    for name in sorted(set(listeners) & table.keys()):
        cells = table[name]
        if len(cells) != 2 or not all(cells):
            found.append(f'{name}: its row in the table of listeners needs a reason and an issue (`—` for none)')
    return found


def problems(readme: str, directory: Path) -> list[str]:
    """Every way the README fails to account for the workflows of the directory."""
    parts = sections(readme)
    missing = [f'the README has no section "{heading}"' for heading in (EVERY_HEADING, LISTENERS_HEADING) if heading not in parts]
    if missing:
        return missing
    events = {path.name: events_of(path) for path in sorted(directory.glob('*.yml'))}
    return every_problems(parts[EVERY_HEADING], events) + listener_problems(parts[LISTENERS_HEADING], events)


def main(argv: list[str]) -> int:
    if argv:
        print(USAGE, file=sys.stderr)
        return 2
    found = problems(README.read_text(), WORKFLOWS)
    if found:
        print('\n'.join(found))
        print('Fix .github/workflows/README.md: every workflow has a row, and a workflow that listens to pull requests has a reason and an issue.')
        return 1
    print('Every workflow has a row, and every listener to pull requests has a reason.')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
