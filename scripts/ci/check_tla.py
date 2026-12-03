#!/usr/bin/env python3
"""Checks the TLA+ models of the held owner change (spec/owner-changes) and of the claim of a seat (spec/claims) with TLC.

For each configuration of a model (`<Config>.cfg`, with its breaks in `breaks.json`, or in `<Config>.breaks.json` when
the configuration is not the module's own):

1. TLC checks the model with every invariant and every property of the configuration, and must find no error.
2. Each deliberate break (an edit that undoes one rule of the code) is applied to a copy of the model, and TLC must find
   a counterexample to the invariant or the property the break names: one that no break can violate would check
   nothing.
3. The two lists match: a break must name an invariant or a property the configuration checks on the model (else taking
   it out of the configuration would leave it unchecked and every break still red), and every invariant and property
   the configuration checks but `TypeOK` must have a break.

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
# Each configuration checked: its directory under spec/, its module (MODULE.tla) and its configuration (CONFIG.cfg).
# The claim's liveness property is checked in a configuration of its own, of one seat: the check follows every
# behaviour, which the two seats of the other configuration make about a hundred times as many.
MODELS = (
    ("owner-changes", "HeldOwnerChange", "HeldOwnerChange"),
    ("claims", "ClaimLifecycle", "ClaimLifecycle"),
    ("claims", "ClaimLifecycle", "ClaimLifecycleLive"),
)
SECTIONS = ("INVARIANTS", "PROPERTY")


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


def read_config(path: pathlib.Path) -> tuple[str, list[str], list[str]]:
    """A configuration file, as `read_config_text` reads it."""
    return read_config_text(path.read_text())


def read_config_text(text: str) -> tuple[str, list[str], list[str]]:
    """A configuration as its text before the INVARIANTS and PROPERTY sections, its invariants and its properties."""
    head: list[str] = []
    names: dict[str, list[str]] = {"INVARIANTS": [], "PROPERTY": []}
    section = None
    for line in text.splitlines():
        word = line.strip()
        if word in SECTIONS:
            section = word
        elif section is None:
            head.append(line)
        elif word:
            names[section].append(word)
    return "\n".join(head).rstrip("\n") + "\n\n", names["INVARIANTS"], names["PROPERTY"]


def config_with(head: str, invariants: list[str], properties: list[str]) -> str:
    """A configuration with `head` and these invariants and properties."""
    invariant_text = "INVARIANTS\n" + "".join(f"    {name}\n" for name in invariants) if invariants else ""
    property_text = "PROPERTY\n" + "".join(f"    {name}\n" for name in properties) if properties else ""
    return head + property_text + invariant_text


def tlc(jar: pathlib.Path, workers: int, name: str, module: str, config: str) -> str:
    """Runs TLC on the model `name` (`module` is its text) with `config`, in a directory of its own, and gives its output."""
    with tempfile.TemporaryDirectory() as work:
        place = pathlib.Path(work)
        (place / f"{name}.tla").write_text(module)
        (place / "check.cfg").write_text(config)
        run = subprocess.run(
            ["java", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", str(workers), "-deadlock",
             "-cleanup", "-metadir", str(place / "states"), "-config", "check.cfg", f"{name}.tla"],
            cwd=place, capture_output=True, text=True, check=False,
        )
        return run.stdout + run.stderr


def summary(output: str) -> str:
    """The lines of TLC's output that say what it found."""
    wanted = ("Model checking completed", "is violated", "were violated", "distinct states found", "Error:", "Finished in")
    return "\n".join(line for line in output.splitlines() if any(word in line for word in wanted))


def named(one: dict) -> str:
    """The invariant or the property a break names."""
    return one.get("invariant") or one["property"]


def unmatched(config: str, checked: list[str], breaks: list[dict]) -> list[str]:
    """What keeps the invariants and properties a configuration checks and the breaks' from being the same list, but
    `TypeOK`."""
    broken = {named(one) for one in breaks}
    unchecked = [f"break '{one['break']}' names {named(one)}, which {config}.cfg does not check"
                 for one in breaks if named(one) not in checked]
    unbroken = [f"{config}.cfg checks {name}, which no break shows to be live"
                for name in checked if name != "TypeOK" and name not in broken]
    return unchecked + unbroken


def is_caught(one: dict, output: str) -> bool:
    """Whether TLC's output holds the counterexample to what the break names."""
    if "invariant" in one:
        return f"Invariant {one['invariant']} is violated" in output
    return "Temporal properties were violated" in output


def check_model(jar: pathlib.Path, workers: int, spec_dir: pathlib.Path, module_name: str, config: str) -> list[str]:
    """What is wrong with one configuration of a model: the model itself, a break that is not caught, or lists that do
    not match."""
    module = (spec_dir / f"{module_name}.tla").read_text()
    head, invariants, properties = read_config(spec_dir / f"{config}.cfg")
    breaks_file = "breaks.json" if config == module_name else f"{config}.breaks.json"
    breaks = json.loads((spec_dir / breaks_file).read_text())
    failed = [f"{config}: {one}" for one in unmatched(config, invariants + properties, breaks)]

    print(f"== {config}: every invariant ({', '.join(invariants)}) and property ({', '.join(properties) or 'none'})",
          flush=True)
    output = tlc(jar, workers, module_name, module, config_with(head, invariants, properties))
    print(summary(output), flush=True)
    if "Model checking completed. No error has been found." not in output:
        print(output)
        failed.append(f"{config}: the model")

    for one in breaks:
        broken = module
        for before, after in one["edits"]:
            if broken.count(before) != 1:
                failed.append(f"{config}: break '{one['break']}': its edit no longer matches the model once")
                break
            broken = broken.replace(before, after)
        else:
            what = named(one)
            print(f"== {config} break: {one['break']} -> {what} must be violated", flush=True)
            alone = config_with(head, [what] if "invariant" in one else [], [what] if "property" in one else [])
            output = tlc(jar, workers, module_name, broken, alone)
            print(summary(output), flush=True)
            if not is_caught(one, output):
                failed.append(f"{config}: break '{one['break']}': TLC found no counterexample to {what}")
    return failed


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jar", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "tla" / "tla2tools-1.7.4.jar")
    parser.add_argument("--workers", type=int, default=4)
    args = parser.parse_args()
    jar = tools(args.jar)
    failed = [problem for directory, module, config in MODELS
              for problem in check_model(jar, args.workers, SPEC_ROOT / directory, module, config)]
    for one in failed:
        print(f"FAILED: {one}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
