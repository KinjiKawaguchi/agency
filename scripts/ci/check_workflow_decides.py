#!/usr/bin/env python3
"""Refuse a table of docs/ci-workflows.md that leaves out what a workflow decides or why a workflow listens to pull requests (agency#4916).

    check_workflow_decides.py

The doc has two tables. The first has a row for every workflow, and its last cell says what the workflow decides (one of DECIDES). The second has a row for every workflow
other than `pr.yml` that listens to `pull_request` (or `pull_request_target`): its reason and its issue. This fails for a word that is none of DECIDES, a `required` row
other than `pr.yml` (`pr-result` is the one required check), and for a listener that has no row in the second table, so that a new listener cannot come in without a reason
written down. That every workflow has a row of the first table with its triggers is `scripts/test/test_workflows_table.py`'s.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
DOC = ROOT / 'docs' / 'ci-workflows.md'

USAGE = 'check_workflow_decides.py'
ENTRY = 'pr.yml'
EVERY_HEADING = '## Every workflow'
LISTENERS_HEADING = '## Listeners to pull requests other than pr.yml'
DECIDES = ('required', 'area', 'daemon', 'advisory', 'release', 'report')
LISTENER_EVENTS = {'pull_request', 'pull_request_target'}
ROW = re.compile(r'^\|\s*`([^`|]+\.yml)`\s*\|(.*)\|\s*$')
WORD = re.compile(r'`([a-z]+)`')


def events_of(path: Path) -> set[str]:
    """The events that start a workflow file, in each form YAML allows (the key `on` is read as true by YAML 1.1)."""
    document = yaml.safe_load(path.read_text())
    triggers = document.get(True, document.get('on'))
    if isinstance(triggers, str):
        return {triggers}
    return set(triggers)


def sections(doc: str) -> dict[str, list[tuple[str, list[str]]]]:
    """The rows of each `## ` section, in order: the workflow file of a row and its other cells, trimmed."""
    found: dict[str, list[tuple[str, list[str]]]] = {}
    heading = ''
    for line in doc.splitlines():
        if line.startswith('## '):
            heading = line.strip()
            found[heading] = []
            continue
        row = ROW.match(line)
        if row and heading:
            found[heading].append((row.group(1), [cell.strip() for cell in row.group(2).split('|')]))
    return found


def decides_problems(rows: list[tuple[str, list[str]]]) -> list[str]:
    """What is wrong with the last cell of each row of the table of every workflow."""
    found = []
    for name, cells in rows:
        word = WORD.fullmatch(cells[-1])
        if len(cells) != 3 or word is None or word.group(1) not in DECIDES:
            found.append(f'{name}: the last cell of its row must be one of {", ".join(DECIDES)}, in backticks, after its triggers and what it does')
        elif word.group(1) == 'required' and name != ENTRY:
            found.append(f'{name} is marked required, and only {ENTRY} is (pr-result)')
    return found


def listener_problems(rows: list[tuple[str, list[str]]], events: dict[str, set[str]]) -> list[str]:
    """What is wrong with the table of listeners to pull requests, given the events of each workflow file."""
    names = [name for name, _ in rows]
    found = [f'{name} has more than one row in the table of listeners' for name in sorted(set(names)) if names.count(name) > 1]
    table = dict(rows)
    listeners = sorted(name for name, own in events.items() if own & LISTENER_EVENTS and name != ENTRY)
    found += [f'{name} listens to pull requests and has no row in the table of listeners' for name in listeners if name not in table]
    found += [f'the table of listeners has a row for {name}, which does not listen to pull requests' for name in sorted(table) if name not in listeners]
    for name in sorted(set(listeners) & table.keys()):
        cells = table[name]
        if len(cells) != 2 or not all(cells):
            found.append(f'{name}: its row in the table of listeners needs a reason and an issue (`—` for none)')
    return found


def problems(doc: str, directory: Path) -> list[str]:
    """Every way the doc fails to say what the workflows of the directory decide and why the listeners listen."""
    parts = sections(doc)
    missing = [f'the doc has no section "{heading}"' for heading in (EVERY_HEADING, LISTENERS_HEADING) if heading not in parts]
    if missing:
        return missing
    events = {path.name: events_of(path) for path in sorted(directory.glob('*.yml'))}
    return decides_problems(parts[EVERY_HEADING]) + listener_problems(parts[LISTENERS_HEADING], events)


def main(argv: list[str]) -> int:
    if argv:
        print(USAGE, file=sys.stderr)
        return 2
    found = problems(DOC.read_text(), WORKFLOWS)
    if found:
        print('\n'.join(found))
        print('Fix docs/ci-workflows.md: every workflow says what it decides, and a workflow that listens to pull requests has a reason and an issue.')
        return 1
    print('Every workflow says what it decides, and every listener to pull requests has a reason.')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
