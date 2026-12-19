#!/usr/bin/env python3
"""Mutants of the Kotlin lines a change adds in the JVM modules of the Android build (agency#3673), judged by PIT.

    mutants_kotlin.py classes <diff>                     the classes PIT is given for each changed source file, comma-separated: `<package>.<File>*` and one pattern for each name of a
                                                         class, object or interface the file declares (and its `@file:JvmName`), read from the source
    mutants_kotlin.py report <diff> <mutations.xml>      the summary of the mutants on the added lines; exits 0 (1 with MUTANTS_BLOCKING=1 and a survivor, a mutant on a line no test runs, a mutant that
                                                         did not run, or a changed file with added lines of code and no mutant of its own back)

<diff> is `git diff -U0` of the change. Only the main sources of the modules in JVM_MODULES are judged: the Android modules' Compose and Robolectric tests
do not run under PIT, so their lines stay with the tests and the hand-written mutation tables of their pull requests.

PIT mutates the classes of a changed file, all of their lines; the report keeps the mutants of the lines the change adds (a mutant of code inlined from
another function carries a line past the end of the file, so it is on none of them). It leaves out:
- a line under `// mutants: skip next line: <why>` (a comment with no reason leaves nothing out), so that the exclusion and its reason are lines of the diff;
- the mutants of code the Kotlin compiler writes and nobody wrote (COMPILER_WRITTEN): each kind is named, with the reason, and has a test.

A run is blocked (MUTANTS_BLOCKING=1) when a mutant of an added line was not caught or was not judged: a survivor; a mutant on a line no test runs (NO_COVERAGE: no test names the line, so no test could catch it; a test is
to be added, or a skip comment above a line that decides nothing); a mutant that did not run (RUN_ERROR, NON_VIABLE and the other
statuses that are no verdict: a NON_VIABLE mutant is bytecode the JVM rejects, no test can kill it, and only a skip comment above its line passes it); and a changed file whose
added lines hold code (not a blank, a comment, an import, a bracket, an annotation, or a line under a skip comment) while PIT gave back no mutant of that file at all. A file
whose added lines have no mutant but whose other lines have some is judged and passes: the lines are a declaration, or a line PIT has no mutator for. A file made only of declarations
and given a new line of code stops a blocking run until a skip comment stands above that line.
"""
from __future__ import annotations

import os
import re
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The JVM modules of the Android build (`org.jetbrains.kotlin.jvm`) and where their main sources are. scripts/test/test_mutants_kotlin.py fails when a
# module of android/settings.gradle.kts applies that plugin and is not here.
JVM_MODULES = {'android/client': ':client'}
SOURCES = 'src/main/kotlin/'

NEW_FILE = re.compile(r'^\+\+\+ (?:b/)?(.+?)\t?$')
HUNK = re.compile(r'^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@')
SKIP_NEXT_LINE = re.compile(r'\s*//\s*mutants:\s*skip next line:\s*\S')
# A `when` with a subject on its own line: the conditionals PIT finds on that line are the dispatch the compiler writes for it (for a string subject, a
# switch on its hash code and an equals). The conditions somebody wrote are on the lines of the branches.
WHEN_SUBJECT = re.compile(r'\bwhen\s*\(.*\)\s*\{\s*$')
# Standard-library functions that are inlined into the line that calls them, with their own comparison: a boundary changed in it changes the library.
INLINED_COMPARISONS = ('.isFinite()',)

CAUGHT = {'KILLED', 'TIMED_OUT', 'MEMORY_ERROR'}
# The statuses of a mutant that was judged: a test failed on it, none did, or no test runs its line. Any other status (RUN_ERROR, NON_VIABLE, STARTED, NOT_STARTED) is a mutant that did not run.
UNCAUGHT = {'SURVIVED', 'NO_COVERAGE'}
JUDGED = CAUGHT | UNCAUGHT


@dataclass(frozen=True)
class Mutant:
    path: str
    line: int
    status: str
    mutator: str
    description: str


def added_lines(diff: str) -> dict[str, set[int]]:
    """The lines a `git diff -U0` adds to each Kotlin main source of a JVM module, by number in the new file."""
    found: dict[str, set[int]] = {}
    path: str | None = None
    for row in diff.split('\n'):
        header = NEW_FILE.match(row)
        if header:
            path = header.group(1)
            continue
        hunk = HUNK.match(row)
        if hunk and path and module_of(path) and path.endswith('.kt'):
            first, count = int(hunk.group(1)), int(hunk.group(2) or '1')
            if count:
                found.setdefault(path, set()).update(range(first, first + count))
    return found


def module_of(path: str) -> str | None:
    return next((module for module in JVM_MODULES if path.startswith(f'{module}/{SOURCES}')), None)


# Every name a class, object or interface is declared with, wherever it stands: an annotation with a bracket in its argument, a modifier or a line break before it cannot hide one. A name that is no
# declaration (a word in a comment or a string, a nested class) does no harm: PIT is given one more pattern, and `judged` keeps only the mutants of the changed file.
TOP_LEVEL_TYPE = re.compile(r'\b(?:class|object|interface)\s+(?:`([^`\n]+)`|(\w+))')
FILE_JVM_NAME = re.compile(r'^@file:JvmName\("(\w+)"\)', re.MULTILINE)
# What a class name given to PIT may not hold: PIT reads a comma as the end of a pattern and `*` and `?` as wildcards (a name with one would become several patterns, one of which
# can match the whole module), and the JVM allows none of `. ; [ ] / < > : \` in the name of a class. A backtick word of a comment is read as a name too, so each is checked.
INVALID_IN_CLASS_NAME = re.compile(r'[,*?.;\[\]/<>:\\]')


def is_class_name(name: str) -> bool:
    return INVALID_IN_CLASS_NAME.search(name) is None


def class_patterns(path: str) -> set[str]:
    """`android/client/src/main/kotlin/a/b/File.kt` gives `a.b.File*` (the file's `FileKt` and a class named like the file), and `a.b.<Name>*` for each class, object or interface the file
    declares and for its `@file:JvmName`: a class that is not named after its file is a class of the file all the same, and PIT mutates only the classes it is given."""
    module = module_of(path)
    relative = Path(path[len(f'{module}/{SOURCES}'):])
    package = '.'.join(relative.parent.parts)
    prefix = f'{package}.' if package else ''
    names = {relative.stem}
    source = ROOT / path
    if source.is_file():
        text = source.read_text(encoding='utf-8')
        names |= {name for name in ({quoted or plain for quoted, plain in TOP_LEVEL_TYPE.findall(text)} | set(FILE_JVM_NAME.findall(text))) if is_class_name(name)}
    return {f'{prefix}{name}*' for name in names}


def classes(diff: str) -> str:
    return ','.join(sorted({pattern for path in added_lines(diff) for pattern in class_patterns(path)}))


def source_path(mutated_class: str, source_file: str) -> str | None:
    """The changed file a mutant is in: its package's directory under a module's sources, and its source file's name."""
    package = mutated_class.rsplit('.', 1)[0].replace('.', '/') if '.' in mutated_class else ''
    for module in JVM_MODULES:
        path = f'{module}/{SOURCES}{package}/{source_file}' if package else f'{module}/{SOURCES}{source_file}'
        if (ROOT / path).is_file():
            return path
    return None


def read_mutants(report: str) -> list[Mutant]:
    found = []
    for element in ET.fromstring(report):
        path = source_path(element.findtext('mutatedClass') or '', element.findtext('sourceFile') or '')
        if path is None:
            continue
        found.append(Mutant(path, int(element.findtext('lineNumber')), element.get('status') or '',
                            (element.findtext('mutator') or '').split('.')[-1], element.findtext('description') or ''))
    return found


def skipped_lines(source: list[str]) -> set[int]:
    """The numbers of the lines right below a `// mutants: skip next line: <why>`."""
    return {number + 1 for number, text in enumerate(source, start=1) if SKIP_NEXT_LINE.match(text)}


# A line that is no code: blank, a line comment, a block comment that is the whole line or is opened and not closed on it, a line inside one (`* text`, `*/`), an import or a package,
# only brackets, or only an annotation. A `*` that starts an element (`*checks,`, a spread) and a comment before code (`/* x */ val y = 1`) are code.
NOT_CODE = re.compile(r'\s*($|//|/\*(?!.*\*/)|(?:/\*(?:(?!\*/).)*\*/\s*)+$|\*(\s|/|$)|import\s|package\s|[)}\]]+[,;]?$|@\w+(\([^)]*\))?$)')


def files_without_mutants(diff: str, mutants: list[Mutant]) -> list[str]:
    """The changed files that have added lines of code and no mutant at all in the report: PIT judged nothing of them. A line under a skip comment is not counted, and a file that
    cannot be read counts as having code, so that a failure to look is never a pass."""
    judged_files = {mutant.path for mutant in mutants}
    missing = []
    for path, numbers in added_lines(diff).items():
        if path in judged_files:
            continue
        file = ROOT / path
        if not file.is_file():
            missing.append(path)
            continue
        source = file.read_text(encoding='utf-8').split('\n')
        skipped = skipped_lines(source)
        if any(number <= len(source) and number not in skipped and not NOT_CODE.match(source[number - 1]) for number in numbers):
            missing.append(path)
    return sorted(missing)


def compiler_written(mutant: Mutant, text: str) -> str | None:
    """Why a mutant is of code the compiler wrote, or None for one of the source."""
    if 'Conditional' in mutant.mutator and WHEN_SUBJECT.search(text):
        return 'the dispatch of a `when` on its subject'
    if mutant.mutator == 'ConditionalsBoundaryMutator' and any(call in text for call in INLINED_COMPARISONS):
        return 'a comparison of an inlined standard-library function'
    return None


def judged(mutants: list[Mutant], diff: str) -> tuple[list[Mutant], int]:
    """The mutants of the added lines that are of the source, and how many of those lines' mutants were the compiler's."""
    lines = added_lines(diff)
    sources: dict[str, list[str]] = {}
    kept, left_out = [], 0
    for mutant in mutants:
        if mutant.line not in lines.get(mutant.path, set()):
            continue
        source = sources.setdefault(mutant.path, (ROOT / mutant.path).read_text(encoding='utf-8').split('\n'))
        if mutant.line in skipped_lines(source):
            continue
        # The line is one the diff of this checkout adds, so it is in the file.
        if compiler_written(mutant, source[mutant.line - 1]):
            left_out += 1
            continue
        kept.append(mutant)
    return kept, left_out


def not_run(kept: list[Mutant]) -> list[Mutant]:
    return [mutant for mutant in kept if mutant.status not in JUDGED]


def summary(kept: list[Mutant], left_out: int, none_back_for: list[str] | None = None) -> str:
    """The summary of the judged mutants; [none_back_for] is the changed files with added lines of code that PIT gave back no mutant of."""
    caught = sum(1 for mutant in kept if mutant.status in CAUGHT)
    survived = [mutant for mutant in kept if mutant.status == 'SURVIVED']
    untested = [mutant for mutant in kept if mutant.status == 'NO_COVERAGE']
    unrun = not_run(kept)
    lines = ['### Mutation testing of the Kotlin lines changed (report only)', '',
             f'{len(kept)} mutants ({caught} caught, {len(survived)} survived, {len(untested)} on a line no test runs, {len(unrun)} that did not run);'
             f' {left_out} of code the compiler writes left out.']
    if survived:
        lines += ['', '**Survived** (no test of the module failed):', ''] + [f'- `{m.path}:{m.line}`: {m.description}' for m in survived]
    if untested:
        lines += ['', '**On a line no test runs:**', ''] + [f'- `{m.path}:{m.line}`: {m.description}' for m in untested]
    if unrun:
        lines += ['', '**Did not run** (PIT could not judge them):', ''] + [f'- `{m.path}:{m.line}`: {m.description} ({m.status})' for m in unrun]
    if none_back_for:
        lines += ['', '**No mutant came back** for these changed files, which have added lines of code (nothing of them was judged):', ''] + [f'- `{path}`' for path in none_back_for]
    return '\n'.join(lines)


def main(argv: list[str]) -> int:
    if len(argv) == 3 and argv[1] == 'classes':
        print(classes(Path(argv[2]).read_text(encoding='utf-8')))
        return 0
    if len(argv) == 4 and argv[1] == 'report':
        diff = Path(argv[2]).read_text(encoding='utf-8')
        mutants = read_mutants(Path(argv[3]).read_text(encoding='utf-8'))
        kept, left_out = judged(mutants, diff)
        # A file whose added lines hold code and that has no mutant at all: PIT was not given its classes, or crashed, or filtered everything out. A file whose added lines have none
        # (a declaration, a comment, a skipped line) but whose other lines have some is judged.
        none_back_for = files_without_mutants(diff, mutants)
        print(summary(kept, left_out, none_back_for))
        has_uncaught = any(mutant.status in UNCAUGHT for mutant in kept)
        is_blocked = has_uncaught or bool(not_run(kept)) or bool(none_back_for)
        return 1 if is_blocked and os.environ.get('MUTANTS_BLOCKING') == '1' else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))
