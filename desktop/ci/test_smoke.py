"""smoke.py's limit on stand-in runs: it ends a run whose children keep the output open, and leaves none of them behind.

    python ci/test_smoke.py
"""
import os
import pathlib
import subprocess
import sys
import time

os.environ.setdefault("CARGO_TARGET_DIR", str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import smoke  # noqa: E402

MARK = "agency-smoke-test-child"


def children():
    # Anchored: the child's command line starts with the mark, a shell that only names it does not.
    return subprocess.run(["pgrep", "-f", f"^{MARK}"], text=True, stdout=subprocess.PIPE).stdout.split()


# As xvfb-run and the app do: a child that outlives the first process and holds its output.
smoke.command = lambda: ["bash", "-c", f"echo started; (exec -a {MARK} sleep 60) & sleep 60"]
began = time.monotonic()
status, said = smoke.start(1)
took = time.monotonic() - began
assert status == "timeout", status
assert said == "started\n", said
assert took < 8, f"the limit of 1 second took {took:.1f} seconds"
time.sleep(0.5)
assert not children(), f"left running: {children()}"

smoke.command = lambda: ["bash", "-c", "echo frame; exit 0"]
assert smoke.start(10) == (0, "frame\n")
smoke.command = lambda: ["bash", "-c", "echo failed; exit 1"]
assert smoke.start(10) == (1, "failed\n")
print("smoke.py stops a run at its limit with everything it started")
