"""Which files only tests read (agency#1910), by the lists of `.github/test-files.json`.

The one definition: mutants_unjudged.py asks it for the lines it leaves out of the mutants' reach (a line of a test is no line that a mutant can be put on).
A pattern is a path glob: `*` is a part of one name, `**` any number of folders (`**/` may be none).
"""
from __future__ import annotations

import re


def glob_regex(pattern: str) -> re.Pattern[str]:
    out, index = "", 0
    while index < len(pattern):
        if pattern.startswith("**/", index):
            out, index = out + "(?:.*/)?", index + 3
        elif pattern.startswith("**", index):
            out, index = out + ".*", index + 2
        elif pattern[index] == "*":
            out, index = out + "[^/]*", index + 1
        else:
            out, index = out + re.escape(pattern[index]), index + 1
    return re.compile(out + "$")


def matches(path: str, patterns: list[str]) -> bool:
    return any(glob_regex(pattern).match(path) for pattern in patterns)


def is_test_file(name: str, config: dict) -> bool:
    """A file that only tests read: on `testFiles` and not on `notTestFiles` (a `src/bin` file is a program Cargo builds into the package)."""
    return matches(name, config["testFiles"]) and not matches(name, config["notTestFiles"])
