"""warm_mutants.py builds the package of every mutant, as the mutants run it.

    python ci/test_warm_mutants.py
"""
import pathlib
import re
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(here))
import warm_mutants  # noqa: E402

SCRIPTS = ("mutants.py", "client_mutants.py", "inbox_mutants.py", "decide_mutants.py", "talk_mutants.py")


def crates():
    """The packages of the desktop's workspace."""
    names = set()
    for manifest in (here.parent / "crates").glob("*/Cargo.toml"):
        names |= set(re.findall(r'^name = "([a-z-]+)"', manifest.read_text(), re.MULTILINE))
    return names


def packages_of(text, known):
    """The packages a mutant script runs tests of: every string in it that is the name of a package of the workspace (the scripts name a package
    in `-p <package>` and as the package of a case, and name no other crate in a string)."""
    return set(re.findall(r'"([a-z][a-z-]*)"', text)) & known


known = crates()
assert {"agency-desktop", "desktop-components", "inbox-model"} <= known, "the manifests are read"
named = set()
for script in SCRIPTS:
    named |= packages_of((here / script).read_text(), known)
assert named, "the mutant scripts name packages"
assert set(warm_mutants.PACKAGES) == named, (sorted(set(warm_mutants.PACKAGES) ^ named), "the packages warmed are the packages the mutants run")
assert len(set(warm_mutants.PACKAGES)) == len(warm_mutants.PACKAGES), "each package once"

# The command is the one a mutant runs, but for the test that is not run.
for package in warm_mutants.PACKAGES:
    assert warm_mutants.command(package) == ["cargo", "test", "--no-run", "--locked", "-p", package]

# main runs each package in turn and stops at the first that fails, with its status.
asked = []


def fake_run(command, **_):
    asked.append(command[-1])
    return subprocess.CompletedProcess(command, 3 if command[-1] == "desktop-words" else 0)


subprocess.run = fake_run
assert warm_mutants.main() == 3
assert asked == list(warm_mutants.PACKAGES[: warm_mutants.PACKAGES.index("desktop-words") + 1]), asked
asked.clear()
subprocess.run = lambda command, **_: (asked.append(command[-1]), subprocess.CompletedProcess(command, 0))[1]
assert warm_mutants.main() == 0
assert asked == list(warm_mutants.PACKAGES), asked
print("warm_mutants.py builds the package of each mutant script, one at a time")
