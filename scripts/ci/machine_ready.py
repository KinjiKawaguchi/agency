"""Whether a pull request may be given `merge-ready` by machine (agency#1746). It decides from facts and runs nothing of the branch.

The facts come from GitHub's API (machine_ready_run.py reads them): the pull request, the files of its diff with their patches, the
check runs of its head, the checks the ruleset requires, and the configuration `.github/machine-ready.json`, read from the base
branch so that a pull request cannot change what is asked of it. Each rule gives a Result, and the pull request is eligible only
when every one holds.
"""
from __future__ import annotations

import re
from typing import NamedTuple

GOOD_CONCLUSIONS = {"success", "skipped", "neutral"}
MOST_FILES = 3000
# A line of a diff that names a test or an assertion: code does not move together with the test that pins it.
TESTISH = re.compile(r"#\[(tokio::)?test|#\[cfg\(test\)|#\[should_panic|#\[ignore|\bassert|\bpanic!|\bunreachable!")
COMMENT_STARTS = ("//", "#", "/*", "*", "--")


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


def candidate(pr: dict, repo: str, config: dict) -> Result:
    """A pull request of this repository, open, not a draft, for the base branch, not a release or train branch, with no hold."""
    reasons = []
    if pr["state"] != "open" or pr["draft"]:
        reasons.append("it is not open, or a draft")
    if pr["head_repo"] != repo:
        reasons.append("it comes from a fork")
    if pr["base"] != config["baseBranch"]:
        reasons.append(f"it is not for {config['baseBranch']}")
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


def mutants(runs: list[dict], files: list[dict]) -> Result:
    """A diff with a Rust line has the mutation run of its head, every leg green: no mutant survived, none was left unjudged."""
    if not any(entry["filename"].endswith(".rs") for entry in files):
        return Result("mutants", True, "no Rust line in the diff")
    legs = [run for run in runs if is_leg(run["name"])]
    if not legs:
        return Result("mutants", False, "the mutation run is not there")
    bad = [run["name"] for run in legs if run["status"] != "completed" or run["conclusion"] != "success"]
    return Result("mutants", not bad, f"not green: {', '.join(bad)}" if bad else f"{len(legs)} legs, no survivor")


def paths(files: list[dict], config: dict) -> Result:
    """No changed file (or the old name of a renamed one) is on the spec-side list: those keep a reviewer."""
    if len(files) >= MOST_FILES:
        return Result("paths", False, f"{len(files)} files: the list of files may be cut")
    named = [name for entry in files for name in (entry["filename"], entry.get("previous_filename")) if name]
    hit = [name for name in named if matches(name, config["specSide"])]
    return Result("paths", not hit, f"spec-side: {', '.join(hit[:3])}" if hit else f"{len(files)} files, none spec-side")


def substantive(line: str) -> bool:
    body = line[1:].strip()
    return bool(body) and not body.startswith(COMMENT_STARTS)


def changed_lines(patch: str, sign: str) -> list[str]:
    return [line for line in patch.splitlines() if line.startswith(sign) and not line.startswith(sign * 3)]


def test_only(files: list[dict], config: dict) -> str | None:
    """None when every file is a test file and the diff only adds to it; else why not."""
    for entry in files:
        name = entry["filename"]
        if not matches(name, config["testFiles"]):
            return f"{name} is not a test file"
        if entry["status"] not in ("added", "modified"):
            return f"{name} is {entry['status']}"
        patch = entry.get("patch")
        if entry["status"] == "modified" and patch is None:
            return f"{name} has no patch to read"
        if any(substantive(line) for line in changed_lines(patch or "", "-")):
            return f"{name} loses or changes a line"
    return None


def internal_refactor(files: list[dict], config: dict) -> str | None:
    """None when the diff is Rust of the node's inner crates, touches no test and no name of security code; else why not."""
    for entry in files:
        name = entry["filename"]
        if matches(name, config["testFiles"]) or not matches(name, config["refactorFiles"]):
            return f"{name} is not code of the inner crates, or is a test file"
        if any(word in name.lower() for word in config["securityNames"]):
            return f"{name} is named like code that keeps keys, signing, admission or stored data"
        patch = entry.get("patch")
        if entry["status"] not in ("added", "modified") or patch is None:
            return f"{name} is {entry['status']} or has no patch to read"
        if any(TESTISH.search(line) for line in changed_lines(patch, "+") + changed_lines(patch, "-")):
            return f"{name} changes a line that names a test or an assertion"
    return None


def shape(files: list[dict], config: dict) -> Result:
    """The first set of pull requests the machine passes: test-only (A), or an internal refactor that no test moves with (B)."""
    if not files:
        return Result("shape", False, "the diff is empty")
    why_not_a = test_only(files, config)
    if why_not_a is None:
        return Result("shape", True, "test-only (A): tests are added, none is removed or changed")
    why_not_b = internal_refactor(files, config)
    if why_not_b is None:
        return Result("shape", True, "internal refactor (B): no test moves with the code")
    return Result("shape", False, f"not test-only ({why_not_a}); not an internal refactor ({why_not_b})")


def decide(pr: dict, files: list[dict], runs: list[dict], required: list[str], config: dict, repo: str, own: str) -> list[Result]:
    return [
        candidate(pr, repo, config),
        checks(runs, required, own),
        mutants(runs, files),
        paths(files, config),
        shape(files, config),
    ]


def eligible(results: list[Result]) -> bool:
    return all(result.ok for result in results)
