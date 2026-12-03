"""Whether a pull request may be given `merge-ready` by machine (agency#1746). It decides from facts and runs nothing of the branch.

The facts come from GitHub's API (machine_ready_run.py reads them): the pull request, the files of its diff with their patches, the
check runs of its head, the checks the ruleset requires, and the configuration `.github/machine-ready.json`, read from the base
branch (the repository's default branch, never the pull request's own base) so that a pull request cannot change what is asked of it. Each rule gives a Result, and the pull request is eligible only
when every one holds.
"""
from __future__ import annotations

import re
from typing import NamedTuple

GOOD_CONCLUSIONS = {"success", "skipped", "neutral"}
MOST_FILES = 3000
# A line of a diff that names a test or an assertion: code does not move together with the test that pins it.
TESTISH = re.compile(r"#\[(tokio::)?test|#\[cfg\(test\)|#\[should_panic|#\[ignore|\bassert|\bpanic!|\bunreachable!")


class Result(NamedTuple):
    rule: str
    ok: bool
    detail: str


def glob_regex(pattern: str) -> re.Pattern[str]:
    """`*` is a part of one name, `**` any number of folders (`**/` may be none)."""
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


def candidate(pr: dict, repo: str, default_branch: str, config: dict) -> Result:
    """A pull request of this repository, open, not a draft, for the default branch, not a release or train branch, with no hold."""
    reasons = []
    if pr["state"] != "open" or pr["draft"]:
        reasons.append("it is not open, or a draft")
    if pr["head_repo"] != repo:
        reasons.append("it comes from a fork")
    if pr["base"] != default_branch:
        reasons.append(f"it is not for {default_branch}")
    if any(pr["head_ref"].startswith(prefix) for prefix in config["excludedBranchPrefixes"]):
        reasons.append("it is a release or train branch")
    if config["hold"] in pr["labels"]:
        reasons.append(f"it has the label {config['hold']}")
    return Result("candidate", not reasons, "; ".join(reasons) or "a pull request of this repository")


def checks(runs: list[dict], required: list[str], own: str) -> Result:
    """Every check run of the head has finished and passed (advisory ones too), and every check the ruleset requires is there."""
    others = [run for run in runs if run["name"] != own]
    names = [run["name"] for run in others]
    unfinished = [run["name"] for run in others if run["status"] != "completed"]
    failed = [run["name"] for run in others if run["status"] == "completed" and run["conclusion"] not in GOOD_CONCLUSIONS]
    missing = [name for name in required if not any(seen == name or seen.startswith(name + " (") for seen in names)]
    problems = [f"{label}: {', '.join(found)}" for label, found in (("not finished", unfinished), ("not passed", failed), ("required, not there", missing)) if found]
    return Result("checks", not problems, "; ".join(problems) or f"{len(others)} check runs, all passed")


def is_leg(name: str) -> bool:
    return name == "mutation-rust" or name.startswith("mutation-rust (")


# The title of the warning that scripts/ci/mutants-in-diff.sh puts on a leg that reached its time limit with mutants not judged: the leg is green
# then (nothing it judged was wrong), and this warning is how it is told from a leg that judged all of its mutants.
NOT_JUDGED_TITLE = "Mutants not judged in time"
LEFT_COUNT = re.compile(r"^(\d+) of (\d+) mutants")


def not_judged(annotations: list[dict]) -> str | None:
    """What the annotations of a leg say of the mutants it left: "N of M" (or "all" when it knew no count), None when it says nothing of any."""
    for annotation in annotations:
        if annotation.get("title") == NOT_JUDGED_TITLE:
            found = LEFT_COUNT.match(annotation.get("message") or "")
            return f"{found.group(1)} of {found.group(2)}" if found else "all"
    return None


def mutants(runs: list[dict], files: list[dict]) -> Result:
    """A diff with a Rust line has the mutation run of its head, every leg green: no mutant survived, none was left unjudged."""
    if not any(entry["filename"].endswith(".rs") for entry in files):
        return Result("mutants", True, "no Rust line in the diff")
    legs = [run for run in runs if is_leg(run["name"])]
    if not legs:
        return Result("mutants", False, "the mutation run is not there")
    bad = [run["name"] for run in legs if run["status"] != "completed" or run["conclusion"] != "success"]
    late = [f"{run['name']} ({run['not_judged']})" for run in legs if run.get("not_judged")]
    problems = [f"{label}: {', '.join(found)}" for label, found in (("not green", bad), ("not judged in time", late)) if found]
    return Result("mutants", not problems, "; ".join(problems) or f"{len(legs)} legs, no survivor, none left a mutant")


def paths(files: list[dict], config: dict) -> Result:
    """No changed file (or the old name of a renamed one) is on the spec-side list: those keep a reviewer."""
    if len(files) >= MOST_FILES:
        return Result("paths", False, f"{len(files)} files: the list of files may be cut")
    named = [name for entry in files for name in (entry["filename"], entry.get("previous_filename")) if name]
    hit = [name for name in named if matches(name, config["specSide"])]
    return Result("paths", not hit, f"spec-side: {', '.join(hit[:3])}" if hit else f"{len(files)} files, none spec-side")


def test_only(files: list[dict], config: dict) -> str | None:
    """None when every file is a test file that the pull request adds; else why not.

    Only a new file is test-only. A line added to an existing test can turn it off (`#[ignore]`, `return;`, `#[cfg(any())]`), and
    a line removed from one weakens it, so a change to an existing test goes to a reviewer.
    """
    for entry in files:
        name = entry["filename"]
        if not is_test_file(name, config):
            return f"{name} is not a test file"
        if entry["status"] != "added":
            return f"{name} is {entry['status']}, not added: only a new test file is test-only"
    return None


def changed_lines(patch: str, sign: str) -> list[str]:
    return [line for line in patch.splitlines() if line.startswith(sign) and not line.startswith(sign * 3)]


def internal_refactor(files: list[dict], config: dict) -> str | None:
    """None when the diff is only in the listed inner modules and touches no test; else why not.

    The modules are an allowlist (`innerModules`): code that keeps keys, signing, admission, membership, stored data or a route is
    never on it, whatever its name, nor is code that a reader relies on to see what they sign (the lookalike warnings), and a new
    module is added to the list by a reviewer. A diff that only deletes lines is refused: the mutation run mutates the lines
    that are there, so a weakening by deletion is a change no mutant can judge.
    """
    for entry in files:
        name = entry["filename"]
        if is_test_file(name, config) or not matches(name, config["innerModules"]):
            return f"{name} is not in the list of inner modules, or is a test file"
        patch = entry.get("patch")
        if entry["status"] not in ("added", "modified") or patch is None:
            return f"{name} is {entry['status']} or has no patch to read"
        if any(TESTISH.search(line) for line in changed_lines(patch, "+") + changed_lines(patch, "-")):
            return f"{name} changes a line that names a test or an assertion"
        if not changed_lines(patch, "+"):
            return f"{name} only deletes lines: no mutant can judge a deletion"
    return None


def shape(files: list[dict], config: dict) -> Result:
    """The first set of pull requests the machine passes: test-only (A), or an internal refactor that no test moves with (B)."""
    if not files:
        return Result("shape", False, "the diff is empty")
    why_not_a = test_only(files, config)
    if why_not_a is None:
        return Result("shape", True, "test-only (A): new test files only")
    why_not_b = internal_refactor(files, config)
    if why_not_b is None:
        return Result("shape", True, "internal refactor (B): no test moves with the code")
    return Result("shape", False, f"not test-only ({why_not_a}); not an internal refactor ({why_not_b})")


def decide(pr: dict, files: list[dict], runs: list[dict], required: list[str], config: dict, repo: str, default_branch: str, own: str) -> list[Result]:
    return [
        candidate(pr, repo, default_branch, config),
        checks(runs, required, own),
        mutants(runs, files),
        paths(files, config),
        shape(files, config),
    ]


def eligible(results: list[Result]) -> bool:
    return all(result.ok for result in results)
