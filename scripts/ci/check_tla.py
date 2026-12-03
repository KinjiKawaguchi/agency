#!/usr/bin/env python3
"""Checks the TLA+ models of the held owner change (spec/owner-changes) and of the claim of a seat (spec/claims) with TLC.

For each model:

1. TLC checks the model with every invariant of its configuration, and must find no error.
2. Each deliberate break of breaks.json (an edit that undoes one rule of the code) is applied to a copy of the model,
   and TLC must find a counterexample to the invariant the break names: an invariant no break can violate would be one
   that checks nothing.
3. The two lists match: a break must name an invariant the configuration checks on the model (else taking that
   invariant out of the configuration would leave it unchecked and every break still red), and every invariant the
   configuration checks but `TypeOK` must have a break.

The TLA+ tools are fetched once, at a pinned release, and checked against their SHA-256 before they run.

    scripts/ci/check_tla.py [--jar PATH] [--workers N]
"""
import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
import urllib.request

TLA_TOOLS_URL = "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
TLA_TOOLS_SHA256 = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
SPEC_ROOT = pathlib.Path(__file__).resolve().parents[2] / "spec"
# Each model: its directory under spec/, which holds MODULE.tla, MODULE.cfg and breaks.json, and its module.
MODELS = (("owner-changes", "HeldOwnerChange"), ("claims", "ClaimLifecycle"))


def tools(path: pathlib.Path) -> pathlib.Path:
    """The pinned tla2tools.jar at `path`, fetched when it is not there; refused when its hash is another."""
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(TLA_TOOLS_URL) as answer:
            path.write_bytes(answer.read())
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != TLA_TOOLS_SHA256:
        sys.exit(f"{path} has SHA-256 {digest}, not the pinned {TLA_TOOLS_SHA256}")
    return path


def config_with(spec_dir: pathlib.Path, module: str, invariants: list[str]) -> str:
    """The configuration of `module` with its INVARIANTS section replaced by `invariants`."""
    text = (spec_dir / f"{module}.cfg").read_text()
    head = text.split("INVARIANTS", 1)[0]
    return head + "INVARIANTS\n" + "".join(f"    {name}\n" for name in invariants)


def tlc(jar: pathlib.Path, workers: int, name: str, module: str, config: str) -> str:
    """Runs TLC on the model `name` (`module` is its text) with `config`, in a directory of its own, and gives its output."""
    with tempfile.TemporaryDirectory() as work:
        place = pathlib.Path(work)
        (place / f"{name}.tla").write_text(module)
        (place / f"{name}.cfg").write_text(config)
        run = subprocess.run(
            ["java", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", str(workers), "-deadlock",
             "-cleanup", "-metadir", str(place / "states"), "-config", f"{name}.cfg", f"{name}.tla"],
            cwd=place, capture_output=True, text=True, check=False,
        )
        return run.stdout + run.stderr


def summary(output: str) -> str:
    """The lines of TLC's output that say what it found."""
    wanted = ("Model checking completed", "is violated", "distinct states found", "Error:", "Finished in")
    return "\n".join(line for line in output.splitlines() if any(word in line for word in wanted))


def unmatched(module: str, invariants: list[str], breaks: list[dict]) -> list[str]:
    """What keeps the configuration's invariants and the breaks' from being the same list, but `TypeOK`."""
    broken = {one["invariant"] for one in breaks}
    unchecked = [f"break '{one['break']}' names {one['invariant']}, which {module}.cfg does not check"
                 for one in breaks if one["invariant"] not in invariants]
    unbroken = [f"{module}.cfg checks {name}, which no break shows to be live"
                for name in invariants if name != "TypeOK" and name not in broken]
    return unchecked + unbroken


def check_model(jar: pathlib.Path, workers: int, spec_dir: pathlib.Path, module_name: str) -> list[str]:
    """What is wrong with one model: the model itself, a break that is not caught, or lists that do not match."""
    module = (spec_dir / f"{module_name}.tla").read_text()
    invariants = (spec_dir / f"{module_name}.cfg").read_text().split("INVARIANTS", 1)[1].split()
    breaks = json.loads((spec_dir / "breaks.json").read_text())
    failed = [f"{module_name}: {one}" for one in unmatched(module_name, invariants, breaks)]

    print(f"== {module_name}: every invariant ({', '.join(invariants)})", flush=True)
    output = tlc(jar, workers, module_name, module, config_with(spec_dir, module_name, invariants))
    print(summary(output), flush=True)
    if "Model checking completed. No error has been found." not in output:
        print(output)
        failed.append(f"{module_name}: the model")

    for one in breaks:
        broken = module
        for before, after in one["edits"]:
            if broken.count(before) != 1:
                failed.append(f"{module_name}: break '{one['break']}': its edit no longer matches the model once")
                break
            broken = broken.replace(before, after)
        else:
            invariant = one["invariant"]
            print(f"== {module_name} break: {one['break']} -> {invariant} must be violated", flush=True)
            output = tlc(jar, workers, module_name, broken, config_with(spec_dir, module_name, [invariant]))
            print(summary(output), flush=True)
            if f"Invariant {invariant} is violated" not in output:
                failed.append(f"{module_name}: break '{one['break']}': TLC found no counterexample to {invariant}")
    return failed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jar", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "tla" / "tla2tools-1.7.4.jar")
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    jar = tools(args.jar)
    failed = [problem for directory, module in MODELS for problem in check_model(jar, args.workers, SPEC_ROOT / directory, module)]
    for one in failed:
        print(f"FAILED: {one}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
