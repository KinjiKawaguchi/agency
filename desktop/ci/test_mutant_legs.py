"""The legs of a deciding-line mutants job run every case of its script once, and a case's test runs from the targets that hold it.

    python ci/test_mutant_legs.py
"""
import json
import os
import pathlib
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(here))
import mutant_legs  # noqa: E402

SCRIPTS = ("mutants.py", "client_mutants.py", "inbox_mutants.py", "decide_mutants.py", "talk_mutants.py")


def cases(script, shard=None):
    """The cases a leg of the script runs, in order, from a dry run that changes and builds nothing."""
    environment = {**os.environ, "CI": "true", "MUTANTS_DRY_RUN": "1"}
    environment.pop("MUTANTS_SHARD", None)
    if shard:
        environment["MUTANTS_SHARD"] = shard
    result = subprocess.run([sys.executable, str(here / script)], cwd=here.parent, env=environment,
                            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    assert result.returncode == 0, (script, shard, result.stdout)
    return [line.removeprefix("CASE ") for line in result.stdout.splitlines() if line.startswith("CASE ")]


for script in SCRIPTS:
    every = cases(script)
    assert len(every) > 10, (script, "its cases are said")
    for legs in (2, 3, 4, 6):
        # Leg k runs the k-th case and every legs-th after it: the legs together run every case once, in the script's order.
        for leg in range(1, legs + 1):
            assert cases(script, f"{leg}/{legs}") == every[leg - 1::legs], (script, leg, legs)

for value, expected in [(None, (1, 1)), ("", (1, 1)), ("2/3", (2, 3)), ("3/3", (3, 3))]:
    assert mutant_legs.shard(value) == expected, value
for wrong in ("0/2", "3/2", "1", "a/b", "1/0"):
    try:
        mutant_legs.shard(wrong)
    except AssertionError:
        continue
    raise AssertionError((wrong, "is not a leg"))

# Cargo's JSON messages: the test binary of each target that has tests, by the arguments that pick it; a build script or a plain library
# has no test binary.
def artifact(kind, name, executable, test=True):
    return json.dumps({"reason": "compiler-artifact", "target": {"kind": [kind], "name": name}, "profile": {"test": test},
                       "executable": executable})


messages = "\n".join([
    json.dumps({"reason": "build-script-executed"}),
    artifact("lib", "desktop_inbox", None, test=False),
    artifact("custom-build", "build-script-build", "target/debug/build/x/build-script-build", test=False),
    artifact("lib", "desktop_inbox", "target/debug/deps/desktop_inbox-1"),
    artifact("bin", "agency-desktop", "target/debug/deps/agency_desktop-2"),
    artifact("test", "adapter", "target/debug/deps/adapter-3"),
    "warning: a line that is not a message",
    json.dumps({"reason": "build-finished", "success": True}),
])
assert mutant_legs.test_binaries(messages) == {
    ("--lib",): "target/debug/deps/desktop_inbox-1",
    ("--bin", "agency-desktop"): "target/debug/deps/agency_desktop-2",
    ("--test", "adapter"): "target/debug/deps/adapter-3",
}
assert mutant_legs.test_names("state::tests::one: test\ntwo: test\nbench_three: bench\n\n") == ["state::tests::one", "two"]

# The targets that hold a test the filter picks, and no other.
mutant_legs._listed["listed"] = {
    ("--lib",): ["state::tests::only_the_current_refresh_may_complete_once"],
    ("--test", "adapter"): ["account_identity_is_canonical_and_never_comes_from_labels", "root_changes_validate_org"],
    ("--test", "steps"): ["root_changes_validate_org_again"],
}
assert mutant_legs.targets("listed", "account_identity_is_canonical") == ["--test", "adapter"]
assert mutant_legs.targets("listed", "only_the_current_refresh") == ["--lib"]
assert mutant_legs.targets("listed", "root_changes_validate_org") == ["--test", "adapter", "--test", "steps"]
assert mutant_legs.targets("listed", "root_changes_validate_org", exact=True) == ["--test", "adapter"]
try:
    mutant_legs.targets("listed", "a_test_no_target_has")
except AssertionError:
    pass
else:
    raise AssertionError("a case whose test no target holds stops the run")
print("mutant legs: every case once, and each test from its targets")
