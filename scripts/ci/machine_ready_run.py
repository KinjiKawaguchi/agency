#!/usr/bin/env python3
"""Gives `merge-ready` to a pull request that passes machine_ready.decide, and takes back the one it gave (agency#1746).

Runs from the default branch (workflow_run), reads the pull request only through GitHub's API and never runs anything of its
branch. Everything it decides on is read again from the API for the head the run is about; a value of the event is only that
head's id. An answer it cannot read ends the run in an error with no label put on.

    machine_ready_run.py --repo OWNER/NAME --sha HEAD_SHA [--own NAME_OF_THIS_JOB]
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import subprocess
import sys

from machine_ready import Result, decide, eligible, is_leg, not_judged

BOT = "github-actions[bot]"
CONFIG_PATH = ".github/machine-ready.json"


class Gh:
    """`gh api`, with the token of the environment."""

    def get(self, path: str):
        return json.loads(self._run(["gh", "api", path]))

    def pages(self, path: str, key: str | None = None) -> list:
        """Every item of a list the API pages (`key` names the list inside an object, as `check_runs` does)."""
        out = self._run(["gh", "api", "--paginate", path, "--jq", f".{key}[]" if key else ".[]"])
        return [json.loads(line) for line in out.splitlines() if line.strip()]

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        command = ["gh", "api", "-X", method, path]
        for name, value in (fields or {}).items():
            command += ["-f", f"{name}={value}"]
        self._run(command)

    @staticmethod
    def _run(command: list[str]) -> str:
        return subprocess.run(command, capture_output=True, text=True, check=True).stdout


def read_config(gh, repo: str, ref: str) -> dict:
    answer = gh.get(f"repos/{repo}/contents/{CONFIG_PATH}?ref={ref}")
    return json.loads(base64.b64decode(answer["content"]))


def read_pr(gh, repo: str, number: int) -> dict:
    pr = gh.get(f"repos/{repo}/pulls/{number}")
    return {
        "state": pr["state"],
        "draft": pr["draft"],
        "base": pr["base"]["ref"],
        "head_sha": pr["head"]["sha"],
        "head_ref": pr["head"]["ref"],
        "head_repo": (pr["head"].get("repo") or {}).get("full_name", ""),
        "labels": [label["name"] for label in pr["labels"]],
    }


def default_branch(gh, repo: str) -> str:
    """The branch the configuration and the ruleset are read at: the repository's own, never the pull request's base."""
    return gh.get(f"repos/{repo}")["default_branch"]


def required_checks(gh, repo: str, branch: str) -> list[str]:
    rules = gh.get(f"repos/{repo}/rules/branches/{branch}")
    return [check["context"] for rule in rules if rule["type"] == "required_status_checks" for check in rule["parameters"]["required_status_checks"]]


def label_facts(gh, repo: str, number: int, label: str) -> dict:
    """When the label was last put on and by whom: a go is the label put on after the head's commit."""
    events = [event for event in gh.pages(f"repos/{repo}/issues/{number}/events?per_page=100") if event["event"] == "labeled" and event["label"]["name"] == label]
    last = max(events, key=lambda event: event["created_at"], default=None)
    return {"at": last["created_at"] if last else "", "by": ((last or {}).get("actor") or {}).get("login", "")}


def has_marker(gh, repo: str, number: int, marker: str) -> bool:
    return any(marker in (comment.get("body") or "") for comment in gh.pages(f"repos/{repo}/issues/{number}/comments?per_page=100"))


def comment(gh, repo: str, number: int, marker: str, text: str) -> None:
    if not has_marker(gh, repo, number, marker):
        gh.write("POST", f"repos/{repo}/issues/{number}/comments", {"body": f"<!-- {marker} -->\n{text}"})


def lines(results: list[Result]) -> str:
    return "\n".join(f"- {'passed' if result.ok else 'NOT passed'} - {result.rule}: {result.detail}" for result in results)


def give(gh, repo: str, number: int, head: str, results: list[Result], config: dict) -> str:
    """Says so once for this head, then puts the label on after the checks; the daemon reads the label's time against the commit's.

    The comment comes first because a run can be cancelled between two writes (machine-ready.yml cancels the earlier run of a head): a comment with no
    label is finished by the next run, and a label with no comment naming the head would be left as a go that the merge daemon does not take.

    The label is taken off and put on again when it is already there but older than the head's newest commit, so that its time is new. A reviewer
    who gives a go on a head while this label is on must do the same (remove it, then add it): adding a label that is already on changes nothing,
    and the daemon would read the machine's time, not the go's. A label whose last event is a person's is never touched by this workflow.
    """
    current = read_pr(gh, repo, number)
    if current["head_sha"] != head or config["hold"] in current["labels"]:
        return "the pull request changed while it was read: nothing done"
    comment(gh, repo, number, f"machine-ready {head}", f"`{config['label']}` set by machine-ready for head `{head[:8]}`, nobody reviewed it:\n\n{lines(results)}")
    if config["label"] in current["labels"]:
        gh.write("DELETE", f"repos/{repo}/issues/{number}/labels/{config['label']}")
    gh.write("POST", f"repos/{repo}/issues/{number}/labels", {"labels[]": config["label"]})
    return "label put on"


def settle(gh, repo: str, number: int, head: str, results: list[Result], config: dict) -> str:
    pr = read_pr(gh, repo, number)
    if pr["head_sha"] != head:
        return "a newer head has its own run"
    label = config["label"]
    on = label in pr["labels"]
    facts = label_facts(gh, repo, number, label) if on else {"at": "", "by": ""}
    if eligible(results):
        commit_at = gh.get(f"repos/{repo}/commits/{head}")["commit"]["committer"]["date"]
        if on and facts["at"] > commit_at:
            return "it already has a go on this head"
        return give(gh, repo, number, head, results, config)
    if on and facts["by"] == BOT:
        gh.write("DELETE", f"repos/{repo}/issues/{number}/labels/{label}")
        comment(gh, repo, number, f"machine-ready-off {head}", f"`{label}` taken off by machine-ready for head `{head[:8]}`:\n\n{lines(results)}")
        return "label taken off"
    return "not eligible: " + "; ".join(f"{result.rule}: {result.detail}" for result in results if not result.ok)


def with_not_judged(gh, repo: str, run: dict) -> dict:
    """A leg of the mutation run that finished green, with what its warnings say of the mutants it left (`not_judged`): such a leg is green because
    nothing it judged was wrong, not because it judged all it was given. Only a leg that has annotations is asked about, and one call each."""
    annotated = (run.get("output") or {}).get("annotations_count") or 0
    if not is_leg(run["name"]) or run.get("conclusion") != "success" or not annotated:
        return run
    annotations = gh.pages(f"repos/{repo}/check-runs/{int(run['id'])}/annotations?per_page=100")
    return {**run, "not_judged": not_judged(annotations)}


def evaluate(gh, repo: str, number: int, head: str, own: str) -> str:
    pr = read_pr(gh, repo, number)
    if pr["head_sha"] != head:
        return "a newer head has its own run"
    branch = default_branch(gh, repo)
    config = read_config(gh, repo, branch)
    files = gh.pages(f"repos/{repo}/pulls/{number}/files?per_page=100")
    runs = [with_not_judged(gh, repo, run) for run in gh.pages(f"repos/{repo}/commits/{head}/check-runs?per_page=100", "check_runs")]
    results = decide(pr, files, runs, required_checks(gh, repo, branch), config, repo, branch, own)
    return settle(gh, repo, number, head, results, config)


def pull_requests_of(gh, repo: str, head: str) -> list[int]:
    return [pr["number"] for pr in gh.pages(f"repos/{repo}/commits/{head}/pulls?per_page=100") if pr["state"] == "open" and pr["head"]["sha"] == head]


def run(gh, repo: str, head: str, own: str) -> list[str]:
    """One line for each open pull request of this head. A read that fails raises, before anything is written for that one."""
    numbers = pull_requests_of(gh, repo, head)
    return [f"#{number}: {evaluate(gh, repo, number, head, own)}" for number in numbers] or ["no open pull request has this head"]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--own", default="machine-ready")
    args = parser.parse_args()
    gh = Gh()
    try:
        report = run(gh, args.repo, args.sha, args.own)
    except (subprocess.CalledProcessError, KeyError, ValueError) as error:
        print(f"machine-ready could not read what it decides on, and put nothing on: {type(error).__name__}", file=sys.stderr)
        return 1
    text = "\n".join(report)
    print(text)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write(f"### machine-ready\n\n{text}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
