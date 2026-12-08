"""Build, for the cache of main, what each deciding-line mutant of the desktop runs.

A mutant runs `cargo test --locked -p <package> <test>`. That builds the package's dependencies with the features that package alone
asks for, which are not the features of the workspace build (`cargo test --workspace`): the first mutant of a package would build them
again (up to 170 crates for desktop-components, 56 s). This builds them once, a package at a time, as the mutants do, in the `warm-mutants` job of
desktop-prototype.yml on main, whose cache (desktop-mutants) only desktop-mutants.yml restores.

    python ci/warm_mutants.py

The packages are those the mutant scripts name (ci/test_warm_mutants.py holds that none is missing).
"""
import subprocess
import sys
import time

PACKAGES = (
    "inbox-model",
    "inbox-prototype",
    "desktop-words",
    "agency-desktop",
    "desktop-components",
    "desktop-inbox",
    "desktop-client",
    "desktop-decide",
    "desktop-talk",
)


def command(package):
    return ["cargo", "test", "--no-run", "--locked", "-p", package]


def main():
    for package in PACKAGES:
        began = time.monotonic()
        result = subprocess.run(command(package))
        print(f"{package}: {time.monotonic() - began:.0f} s", flush=True)
        if result.returncode != 0:
            return result.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
