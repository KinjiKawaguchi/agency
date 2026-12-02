"""Run Gradle, retrying one dependency-resolution failure after ten seconds."""

import os
from pathlib import Path
import re
import subprocess
import sys
import time


def fetch_failure(output: str) -> bool:
    # Only Gradle's failure explanation counts, not output printed by a test.
    failure = output.partition("* What went wrong:")[2].partition("* Try:")[0]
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


def main(command: list[str]) -> int:
    if not command:
        print("usage: gradle_retry.py <gradlew> [arguments...]", file=sys.stderr)
        return 2
    status, output = run(command)
    if status == 0 or status < 0 or not fetch_failure(output):
        return status if status >= 0 else 128 - status
    report("Dependency resolution failed; retrying once after 10 seconds.")
    time.sleep(10)
    # Recheck cached misses as well as transport errors; valid artifacts stay cached.
    status, _ = run([*command, "--refresh-dependencies"])
    report("Recovered on retry." if status == 0 else "Retry failed; failing the check.")
    return status if status >= 0 else 128 - status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
