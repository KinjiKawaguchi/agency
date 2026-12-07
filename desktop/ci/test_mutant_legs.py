"""The legs of a deciding-line mutants job run every case of its script once, and a case's test runs from the targets that hold it.

    python ci/test_mutant_legs.py
"""
import os
import pathlib
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(here))
import mutant_legs  # noqa: E402

SCRIPTS = ("mutants.py", "client_mutants.py", "inbox_mutants.py", "decide_mutants.py")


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

assert mutant_legs.target_of("src/lib.rs") == ("--lib",)
assert mutant_legs.target_of("src/main.rs") == ("--bins",)
assert mutant_legs.target_of("tests/adapter.rs") == ("--test", "adapter")
assert mutant_legs.target_of("tests/flows/main.rs") == ("--test", "flows")

# A listing as cargo prints it: the targets that hold a test the filter picks, and no other.
listing = """\
     Running unittests src/lib.rs (target/debug/deps/desktop_inbox-1)
state::tests::only_the_current_refresh_may_complete_once: test
     Running tests/adapter.rs (target/debug/deps/adapter-2)
account_identity_is_canonical_and_never_comes_from_labels: test
root_changes_validate_org: test
     Running tests/steps.rs (target/debug/deps/steps-3)
root_changes_validate_org_again: test
"""
mutant_legs._listed["listed"] = mutant_legs.parse_listing(listing)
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
