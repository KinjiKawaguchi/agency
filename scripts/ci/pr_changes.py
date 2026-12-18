#!/usr/bin/env python3
"""Report likely recent reversals and changes outside a PR's labelled areas.

A reversal fails the report unless the pull request says it is on purpose: a `revert` title, or the label `reversal:intended`, which the
report names with who added it (`--marked-by`, read by the workflow). The workflow runs again on that label, as it does on an `area:` label.
"""

import argparse
from dataclasses import dataclass
from difflib import SequenceMatcher
import html
import json
import os
from pathlib import Path
import re
import subprocess
import sys

INTENDED_LABEL = 'reversal:intended'

@dataclass(frozen=True)
class Reversal:
    path: str
    commit: str
    reason: str


@dataclass(frozen=True)
class Report:
    base: str
    head: str
    ancestor: str
    reversals: tuple[Reversal, ...]
    warnings: tuple[str, ...]
    is_revert: bool
    is_marked: bool
    marked_by: str = ''

    @property
    def intentional(self):
        return self.is_revert or self.is_marked

    @property
    def failed(self):
        return bool(self.reversals) and not self.intentional


def git(repo, *args):
    return subprocess.run(
        ['git', '-C', str(repo), '--no-pager', *args], check=True,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        env={**os.environ, 'GIT_NO_REPLACE_OBJECTS': '1', 'GIT_LITERAL_PATHSPECS': '1'},
    ).stdout


def commit_id(repo, ref):
    if not re.fullmatch(r'[0-9a-fA-F]{40,64}', ref):
        raise ValueError('base and head must be full commit object IDs')
    return git(repo, 'rev-parse', '--verify', f'{ref}^{{commit}}').decode().strip()


def changed_paths(repo, before, after):
    raw = git(repo, 'diff', '--no-ext-diff', '--no-renames', '--name-only', '-z', before, after, '--')
    return tuple(p.decode('utf-8', 'surrogateescape') for p in raw.split(b'\0') if p)


def blob(repo, commit, path):
    # ls-tree distinguishes absence from a failed read; missing objects are errors.
    entry = git(repo, 'ls-tree', '-z', commit, '--', path)
    if not entry:
        return None
    metadata = entry.split(b'\t', 1)[0].split()
    if metadata[1] != b'blob':
        return metadata[2]  # A submodule is compared by its object ID only.
    return git(repo, 'cat-file', 'blob', metadata[2].decode())


def edits(before, after):
    old = (before or b'').splitlines(keepends=True)
    new = (after or b'').splitlines(keepends=True)
    return frozenset(
        (tuple(old[i:j]), tuple(new[k:l]))
        for tag, i, j, k, l in SequenceMatcher(None, old, new, autojunk=False).get_opcodes()
        if tag != 'equal'
    )


def reversal_reason(old, new, start, end):
    if old == new or start == end:
        return None
    if end == old:
        return 'restores the file before this commit'
    if any(b'\0' in (value or b'') for value in (old, new, start, end)):
        return None
    inverse = frozenset((added, removed) for removed, added in edits(old, new))
    if inverse.intersection(edits(start, end)):
        return 'reverses a line edit from this commit'
    return None


# A line shorter than this says nothing about where a file went: a brace, `end`, `})`.
MOVED_LINE_LENGTH = 4
# How much of what a pull request takes out of a file must turn up in the other files it changes for the file to count as moved.
MOVED_SHARE = 0.8


def text_lines(value):
    """The lines of a text blob that say something, stripped; none for a binary blob or an absent file."""
    if value is None or b'\0' in value:
        return frozenset()
    return frozenset(line for line in (raw.strip() for raw in value.decode('utf-8', 'replace').splitlines()) if len(line) >= MOVED_LINE_LENGTH)


def moved_elsewhere(path, current):
    """Whether what the pull request took out of `path` is, for the most part, what it added to its other files: a file split, merged or moved is not undone."""
    start, end = current[path]
    lost = text_lines(start) - text_lines(end)
    if not lost:
        return False
    added = frozenset().union(*(text_lines(after) - text_lines(before) for other, (before, after) in current.items() if other != path))
    return len(lost & added) >= MOVED_SHARE * len(lost)


def recent_reversals(repo, base, ancestor, head, paths, days):
    cutoff = int(git(repo, 'show', '-s', '--format=%ct', base)) - days * 86400
    history = git(repo, 'log', '--first-parent', f'--since-as-filter=@{cutoff}',
                  '--format=%H %P', ancestor, '--').decode().splitlines()
    current = {path: (blob(repo, ancestor, path), blob(repo, head, path)) for path in paths}
    found = []
    for line in history:
        commit, *parents = line.split()
        if not parents:
            continue
        touched = set(changed_paths(repo, parents[0], commit)).intersection(paths)
        for path in sorted(touched):
            reason = reversal_reason(blob(repo, parents[0], path), blob(repo, commit, path), *current[path])
            if reason and not moved_elsewhere(path, current):
                found.append(Reversal(path, commit, reason))
    return tuple(found)


AREA_PREFIXES = (
    ('.github/', 'ci'), ('scripts/', 'ci'), ('web/', 'web'),
    ('android/', 'android'), ('apple/', 'apple'), ('desktop/', 'desktop'),
    ('docs/', 'docs'), ('crates/agency-core/', 'core'),
    ('crates/agency-node/', 'node'), ('crates/agency-page-check/', 'node'), ('crates/agency-proto/', 'proto'),
    ('crates/agency-adapters/', 'adapters'), ('testdata/', 'proto'),
)


def scope_warnings(paths, labels):
    warnings = []
    for path in paths:
        area = next((area for prefix, area in AREA_PREFIXES if path.startswith(prefix)), None)
        if area is None:
            warnings.append(f'{path}: no area mapping; review its scope')
        elif f'area:{area}' not in labels:
            warnings.append(f'{path}: missing area:{area} label')
    return tuple(warnings)


def analyse(repo, base, head, title, labels, days=3, marked_by=''):
    if not 1 <= days <= 30:
        raise ValueError('days must be between 1 and 30')
    base, head = commit_id(repo, base), commit_id(repo, head)
    ancestor = git(repo, 'merge-base', base, head).decode().strip()
    paths = changed_paths(repo, ancestor, head)
    is_revert = bool(re.match(r'^revert(?:\([^\r\n)]+\))?!?:\s+\S', title, re.IGNORECASE))
    return Report(base, head, ancestor,
                  recent_reversals(repo, base, ancestor, head, paths, days),
                  scope_warnings(paths, labels), is_revert, INTENDED_LABEL in labels, marked_by)


def quoted(value):
    # Neither filenames nor metadata may inject Markdown/HTML or workflow commands.
    return '<code>' + html.escape(json.dumps(value, ensure_ascii=True)) + '</code>'


def render(report):
    result = 'FAIL' if report.failed else 'PASS'
    lines = [f'## PR change report: {result}', '',
             'Advisory only: this job does not block merging.', '',
             f'Base: {quoted(report.base)}; head: {quoted(report.head)}.', '',
             '### Recent reversals', '']
    lines += exemption_lines(report)
    lines += [f'- {quoted(r.path)}: {r.reason} ({r.commit}).' for r in report.reversals]
    if not report.reversals:
        lines.append('No recent reversal detected.')
    if report.failed:
        lines += ['', f'If a line is brought back on purpose, add the label {quoted(INTENDED_LABEL)} to the pull request: this report runs again, '
                      'says the reversals are intended, and names who added the label.']
    lines += ['', '### Scope warnings', '']
    lines += [f'- {quoted(warning)}' for warning in report.warnings] or ['No scope warnings.']
    return '\n'.join(lines) + '\n'


def exemption_lines(report):
    if report.is_revert:
        return ['The revert title exempts these findings from failure.', '']
    if report.is_marked:
        who = quoted(report.marked_by) if report.marked_by else 'someone this report could not name'
        return [f'Intended: the label {quoted(INTENDED_LABEL)}, added by {who}, exempts these findings from failure.', '']
    return []


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', default='.')
    parser.add_argument('--base')
    parser.add_argument('--head')
    parser.add_argument('--title', default='')
    parser.add_argument('--label', action='append', default=[])
    parser.add_argument('--event', type=Path)
    parser.add_argument('--days', type=int, default=3)
    parser.add_argument('--marked-by', default='', help=f'who added the label {INTENDED_LABEL}')
    parser.add_argument('--summary', type=Path)
    args = parser.parse_args()
    try:
        if args.event:
            pr = json.loads(args.event.read_text())['pull_request']
            args.base, args.head, args.title = pr['base']['sha'], pr['head']['sha'], pr['title']
            args.label = [label['name'] for label in pr['labels']]
        report = analyse(args.repo, args.base or '', args.head or '', args.title, args.label, args.days, args.marked_by)
        output, code = render(report), int(report.failed)
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        output, code = f'## PR change report: ERROR\n\nAnalysis incomplete: {quoted(str(error))}\n', 2
    print(output)
    if args.summary:
        with args.summary.open('a') as summary:
            summary.write(output)
    return code


if __name__ == '__main__':
    sys.exit(main())
