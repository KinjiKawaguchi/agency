"""Run Gradle, retrying a failure to fetch what the build needs.

A plugin that could not be fetched is retried three times, after 30, 60 and 120 seconds, as it was asked: the plugin repositories fail for minutes at a
time (most often right after a plugin's version moves and every job asks for the new one), Gradle reports a 503 there as a plugin that was "not found",
and a plugin it could not fetch is asked again on the next attempt anyway. `--refresh-dependencies` would ask the repositories again for every plugin
and library already in the cache, in the same minutes. A repository that answers 429 (Too Many Requests) is waited for the same way: the address of the
runner asked too often, and asking again at once, and for everything the cache holds, only keeps it throttled. The first retry asks Google's mirror of Central
in Central's place, at once (`-PcentralMirror=google`, which android/settings.gradle.kts reads: the mirror does not limit a runner's address, and what it serves is
checked against the build's verification metadata as Central's is). A failure on the mirror is retried three more times on it, each after the `Retry-After` the
repository gives for the address that was refused (a HEAD request for that one address), at most three minutes, or 60, 120 and 180 seconds when it gives none.
A build of another project ignores the property and asks Central again, with the same waits. Any other dependency-resolution failure is retried once after ten seconds with `--refresh-dependencies`, which also rechecks a
module the cache remembers as missing.
"""

import email.utils
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request


PLUGIN_WAITS = (30, 60, 120)
RATE_LIMIT_WAITS = (60, 120, 180)
CENTRAL_MIRROR = "-PcentralMirror=google"
MAX_RETRY_AFTER = 180
# The repositories the build reads: the address a failure names is asked about only when it is one of these (the log is the build's own output).
REPOSITORY_HOSTS = frozenset({"repo.maven.apache.org", "repo1.maven.org", "maven-central.storage-download.googleapis.com", "dl.google.com", "maven.google.com", "plugins.gradle.org", "services.gradle.org"})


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


def rate_limited(output: str) -> bool:
    return fetch_failure(output) and re.search(r"status code 429", failure_of(output)) is not None


def throttled_address(output: str) -> str | None:
    """The address of a repository that answered 429, when the failure names one."""
    found = re.search(r"Could not GET '([^']+)'[^\n]*status code 429", failure_of(output))
    if not found:
        return None
    parts = urllib.parse.urlparse(found.group(1))
    return found.group(1) if parts.scheme == "https" and parts.hostname in REPOSITORY_HOSTS else None


def seconds_of(retry_after: str | None) -> int | None:
    """A `Retry-After` header: a number of seconds, or a date."""
    if not retry_after:
        return None
    if retry_after.strip().isdigit():
        return int(retry_after.strip())
    try:
        date = email.utils.parsedate_to_datetime(retry_after)
    except (TypeError, ValueError):
        return None
    return max(0, int(date.timestamp() - time.time()))


def wait_for(address: str | None, fallback: int) -> int:
    """How long to wait before asking again: what the repository says for the address that was refused (nothing when it answers now), at most MAX_RETRY_AFTER."""
    if address is None:
        return fallback
    try:
        with urllib.request.urlopen(urllib.request.Request(address, method="HEAD"), timeout=20):
            return 0
    except urllib.error.HTTPError as error:
        if error.code != 429:
            return 0
        given = seconds_of(error.headers.get("Retry-After"))
        return fallback if given is None else min(max(given, 1), MAX_RETRY_AFTER)
    except OSError:
        return fallback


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


def retry_rate_limited(command: list[str]) -> int:
    mirrored = [*command, CENTRAL_MIRROR]
    report("A repository answered 429 (Too Many Requests); trying again at once on Google's mirror of Maven Central, without asking again for what the cache holds.")
    status, output = run(mirrored)
    for fallback in RATE_LIMIT_WAITS:
        if status <= 0 or not fetch_failure(output):
            break
        wait = wait_for(throttled_address(output), fallback)
        report(f"The retry failed to fetch; trying again in {wait} seconds.")
        if wait:
            time.sleep(wait)
        status, output = run(mirrored)
    report("Recovered on retry." if status == 0 else "Retry failed; failing the check.")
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
    if rate_limited(output):
        return retry_rate_limited(command)
    report("Dependency resolution failed; retrying once after 10 seconds.")
    time.sleep(10)
    # Recheck cached misses as well as transport errors; valid artifacts stay cached.
    status, _ = run([*command, "--refresh-dependencies"])
    report("Recovered on retry." if status == 0 else "Retry failed; failing the check.")
    return exit_code(status)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
