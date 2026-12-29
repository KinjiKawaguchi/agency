"""Run the Android SDK manager, retrying a download that came down damaged or was cut off.

    python3 android/tools/sdkmanager_retry.py <the arguments of sdkmanager>

`$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager` is run with those arguments. A failure whose output names a transient fault of the download (a zip that
cannot be read, a checksum that does not match, a connection that was reset or timed out, a body cut short) is run again, at most three runs in all, after 10
and 30 seconds; any other failure ends the step at once with the exit code of sdkmanager, so a package that does not exist or a licence that was not
accepted is not asked for again. The output is printed as it comes, and each retry says which fault caused it.
"""

import os
from pathlib import Path
import re
import subprocess
import sys
import time

WAITS = (10, 30)
TRANSIENT = re.compile(
    r"Error reading Zip content|checksum failed for|Connection reset|Read timed out|Connect timed out|Premature end of|Unexpected end of (?:ZLIB|file)|"
    r"Premature EOF\b|Remote host terminated the handshake|SSLException",
    re.IGNORECASE,
)


def transient_fault(output: str) -> str | None:
    """The text of the first transient fault in the output of a failed run, or None."""
    found = TRANSIENT.search(output)
    return found.group(0) if found else None


def run_once(command: list[str]) -> tuple[int, str]:
    lines = []
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace") as process:
        for line in process.stdout:
            print(line, end="", flush=True)
            lines.append(line)
    return process.returncode, "".join(lines)


def main(arguments: list[str], sleep=time.sleep) -> int:
    command = [str(Path(os.environ["ANDROID_HOME"]) / "cmdline-tools" / "latest" / "bin" / "sdkmanager"), *arguments]
    for attempt, wait in enumerate((*WAITS, None), start=1):
        status, output = run_once(command)
        if status == 0:
            return 0
        fault = transient_fault(output)
        if fault is None or wait is None:
            if fault is not None:
                print(f"::error title=sdkmanager::still failing after {attempt} runs: {fault}", flush=True)
            return status
        print(f"::warning title=sdkmanager::run {attempt} failed with a transient fault ({fault}); running it again in {wait} s", flush=True)
        sleep(wait)
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
