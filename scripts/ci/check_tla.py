#!/usr/bin/env python3
"""Checks a named TLA+ model with TLC; the default is the held owner change (spec/owner-changes).

1. TLC checks the model with every invariant of HeldOwnerChange.cfg, and must find no error.
2. Each deliberate break of breaks.json (an edit that undoes one rule of the code) is applied to a copy of the model,
   and TLC must find a counterexample to the invariant the break names: an invariant no break can violate would be one
   that checks nothing.
3. The two lists match: a break must name an invariant the configuration checks on the model (else taking that
   invariant out of the configuration would leave it unchecked and every break still red), and every invariant the
   configuration checks but `TypeOK` must have a break.

The TLA+ tools are fetched once, at a pinned release, and checked against their SHA-256 before they run.

    scripts/ci/check_tla.py [--jar PATH] [--workers N] [--spec-dir PATH --module NAME]
"""
import argparse
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import urllib.request

TLA_TOOLS_URL = "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
TLA_TOOLS_SHA256 = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
SPEC_DIR = pathlib.Path(__file__).resolve().parents[2] / "spec" / "owner-changes"
MODULE = "HeldOwnerChange"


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


def config_with(invariants: list[str], directory=None, name=MODULE) -> str:
    """The selected configuration with its INVARIANTS section replaced by `invariants`."""
    text = ((directory or SPEC_DIR) / f"{name}.cfg").read_text()
    head = text.split("INVARIANTS", 1)[0]
    return head + "INVARIANTS\n" + "".join(f"    {name}\n" for name in invariants)


def tlc(jar: pathlib.Path, workers: int, module: str, config: str, name=MODULE) -> str:
    """Runs TLC on `module` (the text of the model) with `config`, in a directory of its own, and gives its output."""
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


def unmatched(invariants: list[str], breaks: list[dict], name=MODULE) -> list[str]:
    """What keeps the configuration's invariants and the breaks' from being the same list, but `TypeOK`."""
    broken = {one["invariant"] for one in breaks}
    unchecked = [f"break '{one['break']}' names {one['invariant']}, which {name}.cfg does not check"
                 for one in breaks if one["invariant"] not in invariants]
    unbroken = [f"{name}.cfg checks {invariant}, which no break shows to be live"
                for invariant in invariants if invariant != "TypeOK" and invariant not in broken]
    return unchecked + unbroken


def module_name(value: str) -> str:
    if not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", value):
        raise argparse.ArgumentTypeError("expected a TLA+ module identifier")
    return value


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jar", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "tla" / "tla2tools-1.7.4.jar")
    parser.add_argument("--workers", type=int, default=4)
    parser.add_argument("--spec-dir", type=pathlib.Path, default=SPEC_DIR)
    parser.add_argument("--module", type=module_name, default=MODULE)
    args = parser.parse_args()
    jar = tools(args.jar)
    module = (args.spec_dir / f"{args.module}.tla").read_text()
    invariants = (args.spec_dir / f"{args.module}.cfg").read_text().split("INVARIANTS", 1)[1].split()
    breaks = json.loads((args.spec_dir / "breaks.json").read_text())
    failed = unmatched(invariants, breaks, args.module)

    print(f"== {args.module}: every invariant ({', '.join(invariants)})", flush=True)
    output = tlc(jar, args.workers, module, config_with(invariants, args.spec_dir, args.module), args.module)
    print(summary(output), flush=True)
    if "Model checking completed. No error has been found." not in output:
        print(output)
        failed.append("the model")

    for one in breaks:
        broken = module
        for before, after in one["edits"]:
            if broken.count(before) != 1:
                failed.append(f"break '{one['break']}': its edit no longer matches the model once")
                break
            broken = broken.replace(before, after)
        else:
            invariant = one["invariant"]
            print(f"== break: {one['break']} -> {invariant} must be violated", flush=True)
            output = tlc(jar, args.workers, broken, config_with([invariant], args.spec_dir, args.module), args.module)
            print(summary(output), flush=True)
            if f"Invariant {invariant} is violated" not in output:
                failed.append(f"break '{one['break']}': TLC found no counterexample to {invariant}")

    for one in failed:
        print(f"FAILED: {one}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
