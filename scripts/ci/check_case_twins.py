#!/usr/bin/env python3
"""Refuse two script files in one folder whose names differ only by case (agency#1793).

    check_case_twins.py <commit>

A bundler on a case-insensitive file system (macOS) cannot tell which of `allocation.ts` and `Allocation.tsx` an import of `./allocation` names, so
the web build fails there while it passes on Linux, where each import finds its file by its exact name. This reads the names of the files in
`<commit>` (`git ls-tree`, nothing else of the tree) and fails when one folder has two script files whose names, without the extension, are the
same once lower-cased and are spelled differently. The same name with another extension (`budget.ts`, `budget.test.ts`) is no twin, and nor
is a file that is not a script (`Face.tsx` beside `face.css`): no import names those without their extension.

`pr-result` (pr.yml) runs it on every pull request with the default branch's copy of this file, on the names of the merge commit. The names
are anyone's text: they are printed quoted, so that no line this writes can begin a workflow command.
"""

from __future__ import annotations

import json
import subprocess
import sys
from collections import defaultdict
from pathlib import PurePosixPath

# The extensions an import may leave out: TypeScript's and JavaScript's, in their module flavours.
SCRIPT_EXTENSIONS = ('.ts', '.tsx', '.js', '.jsx', '.mjs', '.cjs', '.mts', '.cts')


def import_name(file_name: str) -> str | None:
    """The name an import gives a script file, without the extension (`targetChanges.test` for `targetChanges.test.ts`); None for another file."""
    path = PurePosixPath(file_name)
    return path.stem if path.suffix in SCRIPT_EXTENSIONS else None


def twins(paths: list[str]) -> list[tuple[str, list[str]]]:
    """Each folder with script files whose import names differ only by case, and those files, sorted."""
    groups: dict[tuple[str, str], dict[str, list[str]]] = defaultdict(lambda: defaultdict(list))
    for path in paths:
        pure = PurePosixPath(path)
        name = import_name(pure.name)
        if name is not None:
            groups[(str(pure.parent), name.lower())][name].append(pure.name)
    return sorted((folder, sorted(file for files in spellings.values() for file in files)) for (folder, _), spellings in groups.items() if len(spellings) > 1)


def tracked(commit: str) -> list[str]:
    listing = subprocess.run(['git', 'ls-tree', '-r', '-z', '--name-only', commit], check=True, capture_output=True).stdout
    return [name.decode('utf-8', 'replace') for name in listing.split(b'\0') if name]


def report(found: list[tuple[str, list[str]]]) -> str:
    lines = [f'Two script files of one folder differ only by case, which a case-insensitive file system cannot tell apart: {json.dumps(folder)} has '
             + ', '.join(json.dumps(file) for file in files) + '.' for folder, files in found]
    return '\n'.join(lines + ['Rename one of each, so that no import can name both.'])


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    found = twins(tracked(argv[0]))
    if found:
        print(report(found))
        return 1
    print('No two script files of one folder differ only by case.')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
