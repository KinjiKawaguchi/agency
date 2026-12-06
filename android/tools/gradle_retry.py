"""Run Gradle, retrying a failure to fetch what the build needs.

A plugin that could not be fetched is retried three times, after 30, 60 and 120 seconds, as it was asked: the plugin repositories fail for minutes at a
time (most often right after a plugin's version moves and every job asks for the new one), Gradle reports a 503 there as a plugin that was "not found",
and a plugin it could not fetch is asked again on the next attempt anyway. `--refresh-dependencies` would ask the repositories again for every plugin
and library already in the cache, in the same minutes. Any other dependency-resolution failure is retried once after ten seconds with
`--refresh-dependencies`, which also rechecks a module the cache remembers as missing.
"""

import os
from pathlib import Path
import re
import subprocess
import sys
import time


PLUGIN_WAITS = (30, 60, 120)


def failure_of(output: str) -> str:
    # Only Gradle's failure explanation counts, not output printed by a test.
    return output.partition("* What went wrong:")[2].partition("* Try:")[0]


def plugin_failure(output: str) -> bool:
    return fetch_failure(output) and "could not resolve plugin artifact" in failure_of(output)


def fetch_failure(output: str) -> bool:
    failure = failure_of(output)
    if re.search(r"There were failing tests|Compilation (?:error|failed)|"
                 r"OutOfMemoryError|Java heap space", failure, re.IGNORECASE):
        return False
    return bool(re.search(
        r"could not resolve plugin artifact|"
        r"Could not (?:resolve all (?:files|artifacts|dependencies)|"
        r"download |GET |HEAD |get resource |"
        r"(?:find|resolve) [\w.-]+:[\w.-]+:)", failure))


def run(command: list[str]) -> tuple[int, str]:
    lines = []
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, errors="replace") as process:
        for line in process.stdout:
            print(line, end="", flush=True)
            lines.append(line)
        return process.wait(), "".join(lines)


def report(message: str) -> None:
    print(message, flush=True)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with Path(summary).open("a") as stream:
            stream.write(f"- Gradle dependency fetch: {message}\n")


def exit_code(status: int) -> int:
    return status if status >= 0 else 128 - status


def retry_plugins(command: list[str]) -> int:
    for wait in PLUGIN_WAITS:
        report(f"A plugin could not be fetched; trying again in {wait} seconds.")
        time.sleep(wait)
        status, output = run(command)
        if status == 0:
            report("Recovered on retry.")
            return 0
        if status < 0 or not fetch_failure(output):
            break
    report("Retry failed; failing the check.")
    return exit_code(status)


def main(command: list[str]) -> int:
    if not command:
        print("usage: gradle_retry.py <gradlew> [arguments...]", file=sys.stderr)
        return 2
    status, output = run(command)
    if status == 0 or status < 0 or not fetch_failure(output):
        return exit_code(status)
    if plugin_failure(output):
        return retry_plugins(command)
    report("Dependency resolution failed; retrying once after 10 seconds.")
    time.sleep(10)
    # Recheck cached misses as well as transport errors; valid artifacts stay cached.
    status, _ = run([*command, "--refresh-dependencies"])
    report("Recovered on retry." if status == 0 else "Retry failed; failing the check.")
    return exit_code(status)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
