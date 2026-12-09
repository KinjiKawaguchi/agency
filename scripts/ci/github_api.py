"""`gh api` as a small object, so that a script reads and writes through one place and a test stands in a fake for it."""
from __future__ import annotations

import json
import subprocess
import time

# GitHub answers a read now and then with a server error that the same read does not meet a moment later. A read is asked again, three times in all, after 2 and then 4 seconds; a write is
# never asked again, since it may have been done.
READ_ATTEMPTS = 3
READ_PAUSE_SECONDS = 2
SERVER_ERRORS = ('HTTP 500', 'HTTP 502', 'HTTP 503', 'HTTP 504')


class CallsExhausted(Exception):
    """The next call would pass the number of calls a script was allowed to make."""


class Calls:
    """A bound on the calls a script makes: `spend` is asked before each call and refuses the one that would pass `most`."""

    def __init__(self, most: int) -> None:
        self.most, self.made = most, 0

    def spend(self) -> None:
        if self.made >= self.most:
            raise CallsExhausted(f'{self.made} calls made, {self.most} allowed')
        self.made += 1


class Gh:
    """GitHub's API through `gh api`, with the token of the environment. Given `calls`, every read it asks for, a read asked again included, is spent from it first
    (a `--paginate` read counts as one: a script that bounds its calls asks for no list that pages)."""

    def __init__(self, calls: Calls | None = None) -> None:
        # Not `calls`: a test double of a script subclasses this class and keeps the paths it was asked in an attribute of that name.
        self.bound = calls

    def get(self, path: str):
        return json.loads(self._read(["gh", "api", path]))

    def text(self, path: str) -> str:
        """What an endpoint answers that is not JSON (the log of a job)."""
        try:
            return self._read(["gh", "api", "--allow-escape-sequences", path])
        except subprocess.CalledProcessError as failed:
            # A gh that does not know the flag does not refuse the colors of a log either.
            if "unknown flag" not in (failed.stderr or ""):
                raise
            return self._read(["gh", "api", path])

    def pages(self, path: str, key: str | None = None) -> list:
        """Every item of a list the API pages (`key` names the list inside an object, as `check_runs` does)."""
        out = self._read(["gh", "api", "--paginate", path, "--jq", f".{key}[]" if key else ".[]"])
        return [json.loads(line) for line in out.splitlines() if line.strip()]

    def write(self, method: str, path: str, fields: dict | None = None) -> None:
        command = ["gh", "api", "-X", method, path]
        for name, value in (fields or {}).items():
            command += ["-f", f"{name}={value}"]
        self._run(command)

    def _read(self, command: list[str]) -> str:
        """A read of the API, asked again when GitHub answers it with a server error."""
        for attempt in range(READ_ATTEMPTS):
            if self.bound is not None:
                self.bound.spend()
            try:
                return self._run(command)
            except subprocess.CalledProcessError as failed:
                is_server_error = any(code in (failed.stderr or '') for code in SERVER_ERRORS)
                if not is_server_error or attempt == READ_ATTEMPTS - 1:
                    raise
                time.sleep(READ_PAUSE_SECONDS * 2**attempt)
        raise AssertionError('unreachable: the last attempt returns or raises')

    @staticmethod
    def _run(command: list[str]) -> str:
        return subprocess.run(command, capture_output=True, text=True, check=True).stdout
