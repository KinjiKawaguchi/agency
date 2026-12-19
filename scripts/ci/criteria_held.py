#!/usr/bin/env python3
"""Flags an implementation pull request that edits the tests its issue's criteria pull request added (agency#1747).

The criteria of an issue are written as tests first, in a pull request whose body has `Criteria for #N` on its own line, merged with
the tests that the code does not meet yet marked ignored. The implementation pull request (a closing keyword of GitHub, or `Implements`,
with #N) may add lines to those test files and take the ignore marker off; it changes no other line of them, and deletes or renames none.
A flag fails the check unless the body has a line `Criteria changed: <why>`.

    criteria_held.py --repo OWNER/NAME --pr NUMBER

It reads the pull requests through the API only and runs from the base branch, so a pull request cannot change the code that judges it.
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from collections import Counter

from github_api import Gh

# Where a test lives. One list for every language of the repository; a file of the criteria pull request that matches none of these
# is not a criterion the check holds.
TEST_FILES = [
    r"crates/[^/]+/tests/.+",
    r".*/tests?\.rs",
    r".*_tests?\.rs",
    r"web/.*\.test\.tsx?",
    r"web/e2e[^/]*/.+",
    r"apple/.*Tests?/.+",
    r"android/.*/src/(test|androidTest)/.+",
    r"scripts/test/.+",
]
# What turns a test off. Taking it off is how an implementation turns a criterion on, so it is not a change of the criterion.
IGNORE_MARKERS = re.compile(r'#\[ignore(?:\s*=\s*"[^"]*")?\]|\b(?P<word>it|test|describe)\.skip\b|@Ignore(?:\([^)]*\))?|@Disabled(?:\([^)]*\))?|throw XCTSkip\([^)]*\)')
# What else an added line can do to switch a test off: run only some tests, rename a test to one that is not run, compile it out, skip it on a
# condition, or end it before its first assertion. The list is not complete: an added line is judged by these and no further.
SWITCHES_OFF = re.compile(
    r"\b(?:it|test|describe)\.only\b|\b(?:xit|xdescribe|xtest|fit|fdescribe)\(|#\[cfg\(|\bXCTSkip(?:If|Unless)\b|\b[aA]ssume\w*\(|\b(?:todo|unimplemented)!\(|^\s*return\s*;?\s*$"
)
# The reason an ignored test names in its title (`it.skip("is loading (#1733)", ...)`) goes with the marker when the test is turned on.
TITLE_REASON = re.compile(r"[ \t]*\(#\d+\)(?=['\"`])")
CONTROL = re.compile(r"[\x00-\x1f\x7f-\x9f\u2028\u2029]")
TODO = re.compile(r"\b(?:it|test|describe)\.todo\b")
CLOSES = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|implements)[ \t]+#(\d+)", re.IGNORECASE)
ANSWER = re.compile(r"^[ \t]*Criteria changed:[ \t]*(\S.*)$", re.IGNORECASE | re.MULTILINE)


def printable(text: str) -> str:
    """The text with its control characters replaced, so that a file name cannot start a line of its own (`::error::` is a command)."""
    return CONTROL.sub("?", text)


def is_test_file(path: str) -> bool:
    return any(re.fullmatch(pattern, path) for pattern in TEST_FILES)


def criteria_marker(number: int) -> re.Pattern[str]:
    return re.compile(rf"^[ \t]*Criteria for #{number}[ \t]*$", re.IGNORECASE | re.MULTILINE)


def normal(line: str) -> str:
    return " ".join(TITLE_REASON.sub("", IGNORE_MARKERS.sub(lambda marker: marker.group("word") or "", line)).split())


def changed(patch: str, sign: str) -> list[str]:
    return [line[1:] for line in patch.splitlines() if line.startswith(sign) and not line.startswith(sign * 3)]


def is_comment(text: str, name: str) -> bool:
    """A line that says nothing to the compiler. `#` starts a comment only outside Rust, where `#[test]` is an attribute; `*` only
    in a block comment (`* text`, `*/`), since `*counter += 1;` is code."""
    if text.startswith(("//", "/*", "*/")) or text == "*" or text.startswith("* "):
        return True
    return text.startswith("#") and not name.endswith(".rs")


def kept_lines(patch: str, name: str) -> str | None:
    """Why a diff of a held test file is more than a criterion turned on (the first such line), or None.

    A removed line is allowed when it is blank or a comment, when taking the ignore marker out of it leaves nothing, when it is a
    `.todo` placeholder, or when it comes back among the added lines once the marker is out (the ignore taken off, the line kept).
    An ignore marker put on is never allowed: that turns a criterion off.
    """
    for line in changed(patch, "+"):
        if IGNORE_MARKERS.search(line):
            return f"adds the ignore marker in `{line.strip()[:70]}`"
        if SWITCHES_OFF.search(line):
            return f"adds a line that can switch a test off: `{line.strip()[:70]}`"
    added = Counter(normal(line) for line in changed(patch, "+"))
    for line in changed(patch, "-"):
        text = line.strip()
        if not text or is_comment(text, name) or TODO.search(text):
            continue
        key = normal(line)
        if not key:
            continue
        if added[key] > 0:
            added[key] -= 1
            continue
        return f"loses or changes the line `{text[:70]}`"
    return None


def flags_for(files: list[dict], held: set[str]) -> list[str]:
    """One line for each file of the held set that the diff deletes, renames, or changes more than the ignore marker."""
    flags = []
    for entry in files:
        name, previous = entry["filename"], entry.get("previous_filename")
        if previous in held and name != previous:
            flags.append(f"{previous} is renamed to {name}")
        elif name in held and entry["status"] == "removed":
            flags.append(f"{name} is deleted")
        elif name in held:
            patch = entry.get("patch")
            why = "has no patch to read" if patch is None else kept_lines(patch, name)
            if why is not None:
                flags.append(f"{name} {why}")
    return flags


def criteria_files(gh, repo: str, issue: int) -> set[str]:
    """The test files added by the merged criteria pull requests of an issue."""
    held: set[str] = set()
    marker = criteria_marker(issue)
    for event in gh.pages(f"repos/{repo}/issues/{issue}/timeline?per_page=100"):
        source = (event.get("source") or {}).get("issue") or {}
        if event.get("event") != "cross-referenced" or "pull_request" not in source:
            continue
        source_repo = (source.get("repository") or {}).get("full_name")
        if source_repo and source_repo != repo:
            continue
        pr = gh.get(f"repos/{repo}/pulls/{source['number']}")
        if pr.get("merged_at") and marker.search(pr.get("body") or ""):
            held |= {entry["filename"] for entry in gh.pages(f"repos/{repo}/pulls/{pr['number']}/files?per_page=100") if entry["status"] == "added" and is_test_file(entry["filename"])}
    return held


def check(gh, repo: str, number: int) -> tuple[bool, list[str]]:
    """Whether the pull request passes, and the lines that say why."""
    pr = gh.get(f"repos/{repo}/pulls/{number}")
    body = pr.get("body") or ""
    issues = sorted({int(found) for found in CLOSES.findall(body)})
    issues = [issue for issue in issues if not criteria_marker(issue).search(body)]
    if not issues:
        return True, ["it closes no issue that has a criteria pull request to hold"]
    held: set[str] = set()
    for issue in issues:
        held |= criteria_files(gh, repo, issue)
    if not held:
        return True, [f"no merged criteria pull request for {', '.join('#' + str(issue) for issue in issues)}: nothing is held"]
    flags = flags_for(gh.pages(f"repos/{repo}/pulls/{number}/files?per_page=100"), held)
    if not flags:
        return True, [f"{len(held)} criteria test files are held and this pull request keeps them"]
    answer = ANSWER.search(body)
    if answer:
        return True, [f"changes the criteria, and says why: {answer.group(1)}"] + flags
    return False, ["it changes the tests that its issue's criteria pull request added; answer with a line `Criteria changed: <why>` in the body, or move the change to a criteria pull request"] + flags


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr", required=True, type=int)
    args = parser.parse_args()
    try:
        ok, lines = check(Gh(), args.repo, args.pr)
    except (subprocess.CalledProcessError, KeyError, ValueError) as error:
        print(f"criteria-held could not read the pull request: {type(error).__name__}", file=sys.stderr)
        return 1
    text = "\n".join(f"- {printable(line)}" for line in lines)
    print(f"{'ok' if ok else 'FLAGGED'}\n{text}")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write(f"### criteria-held: {'ok' if ok else 'flagged'}\n\n{text}\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
