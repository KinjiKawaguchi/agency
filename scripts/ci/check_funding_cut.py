#!/usr/bin/env python3
"""No client holds the funding cut (agency#2194).

The node says where a usage window is going: `forecast.status` (`unused`, `onPace` or `willRunOut`) on each window of `Me.funding`, from a cut it
holds (`UNUSED_BELOW_PERCENT` and `MIN_ELAPSED_SHARE` in crates/agency-core/src/funding_window.rs). A client draws that status and works none out:
a number on screen, and a verdict, are ones the node gave. This reads the clients' funding code (the source files of web/src, apple, android and
desktop whose path names funding, a forecast, a subscription or a usage window; no test, no mock node, no catalog of words) and fails when

1. a line holds the cut: the number 85, 0.85 or 0.02, or a name of it (`wasteBelowPercent`, `minimumElapsedShare`, ...); or
2. a file that is not one of READERS spells a status of the node (`onPace`, `willRunOut`, the quoted `unused`): a client that names the statuses
   from numbers of its own does it in some file, and a file that only decodes or draws the node's is named in READERS in the pull request that adds it; or
3. a file of EXCEPTIONS no longer holds the cut, or its date has passed: an exception is a debt with an issue and an end, not a place to keep a cut.

    scripts/ci/check_funding_cut.py [--today YYYY-MM-DD]
"""
import argparse
import datetime
import pathlib
import re
import subprocess
import sys
from typing import NamedTuple

ROOT = pathlib.Path(__file__).resolve().parents[2]
CLIENTS = ("web/src/", "apple/", "android/", "desktop/")
CODE = (".ts", ".tsx", ".swift", ".kt", ".rs")
FUNDING = re.compile(r"funding|forecast|subscription|usagewindow", re.IGNORECASE)
NOT_A_CLIENT_CODE = re.compile(r"\.test\.|(^|/)tests?/|Tests?/|Test\.kt$|/mock/|/i18n/")

CUT_NUMBER = re.compile(r"(?<![\w.])(?:85(?:\.0+)?|0\.85|0?\.02)(?![\w.])")
CUT_NAME = re.compile(r"wasteBelowPercent|minimumElapsedShare|UNUSED_BELOW|MIN_ELAPSED|unusedBelow|minElapsed|hasEnoughElapsed")
STATUS_NAME = re.compile(r"onPace|willRunOut|ON_PACE|WILL_RUN_OUT|['\"]unused['\"]")

# The files that name the node's statuses because they read them: the web decodes the answer's status, Android's enum has the wire names.
READERS = (
    "web/src/pages/org-chart/ui/tabs/budget/fundingAnswers.ts",
    "android/client/src/main/kotlin/agency/android/client/organization/budget/Funding.kt",
    "apple/AgencyKit/Sources/AgencyModel/Funding/WindowForecast.swift",
)
# A client that holds the cut still: its file, the issue that takes it out, and the last day it may stay (a pull request that removes the cut removes the line).
EXCEPTIONS: dict[str, tuple[str, datetime.date]] = {}


class Finding(NamedTuple):
    path: str
    line: int
    kind: str
    text: str


def is_checked(path: str) -> bool:
    return path.startswith(CLIENTS) and path.endswith(CODE) and bool(FUNDING.search(path)) and not NOT_A_CLIENT_CODE.search(path)


def code_of(line: str) -> str:
    """The line without its comment: a comment may say what the cut was."""
    return "" if line.lstrip().startswith(("*", "/*")) else line.split("//")[0]


def findings_in(texts: dict[str, str]) -> list[Finding]:
    found = []
    for path, text in sorted(texts.items()):
        if not is_checked(path):
            continue
        for number, line in enumerate(text.splitlines(), 1):
            code = code_of(line)
            for kind, patterns in (("cut", (CUT_NUMBER, CUT_NAME)), ("status", (STATUS_NAME,))):
                if any(pattern.search(code) for pattern in patterns):
                    found.append(Finding(path, number, kind, line.strip()[:120]))
    return found


def problems_of(found: list[Finding], today: datetime.date) -> list[str]:
    problems = []
    for one in found:
        if one.path in EXCEPTIONS or (one.kind == "status" and one.path in READERS):
            continue
        what = "holds the funding cut" if one.kind == "cut" else "names a status of the node outside READERS"
        problems.append(f"{one.path}:{one.line}: {what}: {one.text}")
    holding = {one.path for one in found if one.kind == "cut"}
    for path, (issue, last_day) in sorted(EXCEPTIONS.items()):
        if path not in holding:
            problems.append(f"{path}: no longer holds the cut: remove it from EXCEPTIONS ({issue})")
        elif today > last_day:
            problems.append(f"{path}: still holds the cut after {last_day}, the end of its exception ({issue}): read the node's forecast")
    return problems


def tracked_texts() -> dict[str, str]:
    paths = subprocess.run(["git", "ls-files", *CLIENTS], cwd=ROOT, capture_output=True, text=True, check=True).stdout.splitlines()
    return {path: (ROOT / path).read_text(errors="replace") for path in paths if is_checked(path)}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--today", type=datetime.date.fromisoformat, default=datetime.date.today())
    args = parser.parse_args()
    texts = tracked_texts()
    problems = problems_of(findings_in(texts), args.today) if texts else ["no client file was read: the check would pass on nothing"]
    for problem in problems:
        print(f"FAILED: {problem}")
    if problems:
        print("The node answers the status of each window (agency#2194): draw it, and work none out from numbers of your own.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
