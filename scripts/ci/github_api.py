"""`gh api` as a small object, so that a script reads and writes through one place and a test stands in a fake for it."""
from __future__ import annotations

import json
import subprocess


class Gh:
    """GitHub's API through `gh api`, with the token of the environment."""

    def get(self, path: str):
        return json.loads(self._run(["gh", "api", path]))

    def text(self, path: str) -> str:
        """What an endpoint answers that is not JSON (the log of a job)."""
        try:
            return self._run(["gh", "api", "--allow-escape-sequences", path])
        except subprocess.CalledProcessError as failed:
            # A gh that does not know the flag does not refuse the colors of a log either.
            if "unknown flag" not in (failed.stderr or ""):
                raise
            return self._run(["gh", "api", path])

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
