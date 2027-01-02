#!/usr/bin/env python3
"""Checks the TLA+ models of the held owner change (spec/owner-changes), of the claim of a seat (spec/claims), of the
plugin runner's slots (spec/plugin-slots) and of the place of a plugin built into the node
(spec/plugin-slots/built-in), of the reads of a plugin attachment (spec/plugin-reads), of what a broken rule does
(spec/rule-breakings), of its request's attempt with the runtime (spec/rule-requests) and of the let-go of its filed
requests (spec/request-let-go), of the move of a device key (spec/key-move), of the Android app's organization reads
(spec/android-organization-reads) and of its talk host (spec/android-*: drafts and their editor, signing,
signed-message retention, delivery, admitted conversation calls, disconnect and voice capture) and of the desktop app's
decisions and messages (spec/desktop-deciding, spec/desktop-sending), of the order in which the web, iPhone and Android apps
send the answers to one request (spec/answer-order), of the order the node's outbox sends answers in
(spec/node-outbox) and of the hand-over of a decision to the team's runtime (spec/decision-hand-over) with TLC. A model is
written in TLA+ (`<Module>.tla`) or, when it checks safety only, in Quint (`<Module>.qnt`, made into TLA+ by
scripts/ci/check_tla_lower.py); a model that needs liveness, fairness or ENABLED stays in TLA+.

For each configuration of a model (`<Config>.cfg`, with its breaks in `breaks.json`, or in `<Config>.breaks.json` when
the configuration is not the module's own):

1. TLC checks the model with every invariant and every property of the configuration, and must find no error.
2. Each deliberate break (an edit that undoes one rule of the code) is applied to a copy of the model's source (its Quint, for
   a model in Quint, which is then made into TLA+ again), and TLC must find
   a counterexample to the invariant or the property the break names: one that no break can violate would check
   nothing.
3. The two lists match: a break must name an invariant or a property the configuration checks on the model (else taking
   it out of the configuration would leave it unchecked and every break still red), and every invariant and property
   the configuration checks but `TypeOK` must have a break.

The TLA+ tools are fetched once, at a pinned release, and checked against their SHA-256 before they run.

The size of each large run of TLC (one million distinct states or more) goes to the step summary of the job, and a run that finds more than 25 million
distinct states is a warning, never a failure: the model has grown towards the minutes a shard may take.

    scripts/ci/check_tla.py [--jar PATH] [--workers N] [--jobs N] [--shard NAME]
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from typing import NamedTuple

sys.path.append(str(pathlib.Path(__file__).resolve().parent))

import check_tla_lower as lowering  # noqa: E402

TLA_TOOLS_URL = "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
TLA_TOOLS_SHA256 = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
SPEC_ROOT = pathlib.Path(__file__).resolve().parents[2] / "spec"
# The modules a model made from Quint EXTENDS (Apalache.tla, Variants.tla): in the directory of every run of TLC.
VENDOR_DIR = pathlib.Path(__file__).resolve().parents[2] / "spec" / "vendor"
# Each configuration checked: its directory under spec/, its module (MODULE.tla) and its configuration (CONFIG.cfg).
# The claim's liveness property is checked in a configuration of its own, of one seat: the check follows every
# behaviour, which the two seats of the other configuration make about a hundred times as many.
MODELS = (
    ("owner-changes", "HeldOwnerChange", "HeldOwnerChange"),
    ("owner-changes", "HeldOwnerChange", "HeldOwnerApproval"),
    ("owner-changes", "HeldOwnerChange", "HeldOwnerDraft"),
    ("owner-changes", "HeldOwnerChange", "HeldOwnerDraftPresence"),
    ("claims", "ClaimLifecycle", "ClaimLifecycle"),
    ("claims", "ClaimLifecycle", "ClaimLifecycleLive"),
    ("key-move", "KeyMove", "KeyMove"),
    ("plugin-slots", "PluginSlots", "PluginSlots"),
    ("plugin-slots/built-in", "BuiltInSlot", "BuiltInSlot"),
    ("plugin-reads", "PluginReads", "PluginReads"),
    ("rule-breakings", "RuleBreakings", "RuleBreakings"),
    ("rule-breakings", "RuleBreakings", "RuleBreakingsNode"),
    ("rule-requests", "RuleRequestWrite", "RuleRequestWrite"),
    ("request-let-go", "RequestLetGo", "RequestLetGo"),
    ("android-organization-reads", "OrganizationReads", "OrganizationReads"),
    ("android-drafts", "MessageDrafts", "MessageDrafts"),
    ("android-drafts/editor", "DraftEditor", "DraftEditor"),
    ("android-signing", "MessageSigning", "MessageSigning"),
    ("android-message-store", "MessageRetention", "MessageRetention"),
    ("android-message-delivery", "Delivery", "Delivery"),
    ("android-talk-admission", "TalkAdmission", "TalkAdmission"),
    ("android-disconnect", "Disconnect", "Disconnect"),
    ("android-voice", "VoiceCapture", "VoiceCapture"),
    ("seat-links", "SeatLinks", "SeatLinks"),
    ("served-teams", "ServedTeams", "ServedTeams"),
    ("desktop-deciding", "Deciding", "Deciding"),
    ("desktop-sending", "Sending", "Sending"),
    ("answer-order", "AnswerOrder", "AnswerOrder"),
    ("node-outbox", "Outbox", "Outbox"),
    ("decision-hand-over", "HandOver", "HandOver"),
)
SECTIONS = ("INVARIANTS", "PROPERTY")

# The shards of a run in CI (`--shard`): each has a runner of its own. The two configurations of the rule model are 94 and 108 million
# states, and took 11 minutes each on the four CPUs they shared with each other and with every other run; each has a shard of its own,
# and every other configuration is in `others`, so that a model added to MODELS is checked without being named here (agency#2400).
# AnswerOrder checks a liveness property: with 466 thousand states it took 13 minutes beside the other models, of the 20 a job has, so it has a shard too (agency#5530).
SEPARATE = {"rule-breakings": "RuleBreakings", "rule-breakings-node": "RuleBreakingsNode", "answer-order": "AnswerOrder"}
OTHERS = "others"
SHARD_NAMES = (*SEPARATE, OTHERS)

# The runs of TLC worth a line in the summary, and the size from which a run is a warning. A shard stays under ten minutes while its large run stays under about 33 million
# distinct states (about 3.3 million a minute on the four CPUs of a hosted runner, agency#3692).
LISTED_DISTINCT_STATES = 1_000_000
WARNED_DISTINCT_STATES = 25_000_000
# TLC's closing line; its progress lines carry thousands separators and a rate, so they do not match.
STATES_FOUND = re.compile(r"^(\d+) states generated, (\d+) distinct states found", re.MULTILINE)


def shard_models(shard: str | None) -> tuple[tuple[str, str, str], ...]:
    """The configurations of `MODELS` that `shard` checks: all of them when there is none."""
    if shard is None:
        return MODELS
    if shard == OTHERS:
        return tuple(model for model in MODELS if model[2] not in SEPARATE.values())
    return tuple(model for model in MODELS if model[2] == SEPARATE[shard])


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
    """Runs TLC on the model `name` (`module` is its text) with `config`, in a directory of its own (the temporary files of the JVM
    included), and gives its output."""
    with tempfile.TemporaryDirectory() as work:
        place = pathlib.Path(work)
        for vendored in VENDOR_DIR.glob("*.tla"):
            shutil.copy(vendored, place / vendored.name)
        (place / f"{name}.tla").write_text(module)
        (place / "check.cfg").write_text(config)
        # TLC writes the standard modules (Naturals.tla, TLC.tla, ...) into java.io.tmpdir and reads them from there: runs that go on at the
        # same time must not share it, or one reads what another has half written.
        (place / "tmp").mkdir()
        run = subprocess.run(
            ["java", f"-Djava.io.tmpdir={place / 'tmp'}", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", str(workers), "-deadlock",
             "-cleanup", "-metadir", str(place / "states"), "-config", "check.cfg", f"{name}.tla"],
            cwd=place, capture_output=True, text=True, check=False,
        )
        return run.stdout + run.stderr


def summary(output: str) -> str:
    """The lines of TLC's output that say what it found."""
    wanted = ("Model checking completed", "is violated", "were violated", "distinct states found", "Error:", "Finished in")
    return "\n".join(line for line in output.splitlines() if any(word in line for word in wanted))


class Size(NamedTuple):
    label: str
    generated: int
    distinct: int


def size_of(label: str, output: str) -> Size | None:
    """The states TLC counted in a run (its closing line), or None when it counted none."""
    found = STATES_FOUND.search(output)
    return Size(label, int(found.group(1)), int(found.group(2))) if found else None


def size_report(sizes: list[Size]) -> tuple[str, list[str]]:
    """The table of the large runs, the largest first, and a warning for each run over the limit."""
    listed = sorted((size for size in sizes if size.distinct >= LISTED_DISTINCT_STATES), key=lambda size: size.distinct, reverse=True)
    table = "\n".join(["| run | distinct states | states generated |", "| --- | ---: | ---: |"]
                      + [f"| {size.label} | {size.distinct:,} | {size.generated:,} |" for size in listed])
    warnings = [f"{size.label} found {size.distinct:,} distinct states, more than {WARNED_DISTINCT_STATES:,}: the model is growing towards the minutes its shard may take"
                for size in listed if size.distinct > WARNED_DISTINCT_STATES]
    return (table if listed else ""), warnings


def report_sizes(sizes: list[Size]) -> None:
    """Prints the warnings as annotations and adds the table to the step summary of the job, when there is one."""
    table, warnings = size_report(sizes)
    for warning in warnings:
        print(f"::warning title=TLC model size::{warning}")
    if table and os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary_file:
            summary_file.write(f"### Size of the large runs of TLC\n\n{table}\n")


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
    """Whether TLC's output holds the counterexample to what the break names: an invariant's, a temporal property's, or
    an action property's (`[][A]_vars`, which TLC names)."""
    if "invariant" in one:
        return f"Invariant {one['invariant']} is violated" in output
    return "Temporal properties were violated" in output or f"Action property {one['property']} is violated" in output


class Check(NamedTuple):
    """One run of TLC: the model itself (`one` is None), or one deliberate break of it."""
    config: str
    label: str
    module_name: str
    module: str
    config_text: str
    one: dict | None


def source_of(spec_dir: pathlib.Path, module_name: str) -> tuple[str, bool]:
    """The text of the model `module_name` in `spec_dir`, and whether it is written in Quint (else in TLA+)."""
    quint = spec_dir / f"{module_name}.qnt"
    if quint.exists():
        return quint.read_text(), True
    return (spec_dir / f"{module_name}.tla").read_text(), False


def edited(source: str, one: dict) -> str | None:
    """`source` with the edits of the break `one`, or None when one of them no longer matches it exactly once."""
    broken = source
    for before, after in one["edits"]:
        if broken.count(before) != 1:
            return None
        broken = broken.replace(before, after)
    return broken


def plan_model(spec_dir: pathlib.Path, module_name: str, config: str, home: pathlib.Path) -> tuple[list[str], list[Check]]:
    """What is wrong with the lists of one configuration of a model without running TLC (or a break whose edit no longer
    matches, or whose Quint does not compile), and the runs of TLC it needs: the model with every invariant and property,
    then each break with the one it names. `home` is the `QUINT_HOME` of a model in Quint."""
    source, is_quint = source_of(spec_dir, module_name)
    lowered = (lambda text: lowering.lower(text, module_name, home)) if is_quint else (lambda text: text)
    head, invariants, properties = read_config(spec_dir / f"{config}.cfg")
    breaks_file = "breaks.json" if config == module_name else f"{config}.breaks.json"
    breaks = json.loads((spec_dir / breaks_file).read_text())
    failed = [f"{config}: {one}" for one in unmatched(config, invariants + properties, breaks)]
    label = f"{config}: every invariant ({', '.join(invariants)}) and property ({', '.join(properties) or 'none'})"
    try:
        checks = [Check(config, label, module_name, lowered(source), config_with(head, invariants, properties), None)]
    except lowering.LoweringError as why:
        return failed + [f"{config}: the model: {why}"], []
    for one in breaks:
        problem, run = plan_break(config, module_name, source, lowered, head, one)
        failed += problem
        checks += run
    return failed, checks


def plan_break(config: str, module_name: str, source: str, lowered, head: str, one: dict) -> tuple[list[str], list[Check]]:
    """What is wrong with one break (its edit no longer matches the source once, or the edited Quint does not compile), or its run of TLC."""
    broken = edited(source, one)
    if broken is None:
        return [f"{config}: break '{one['break']}': its edit no longer matches the model once"], []
    try:
        module = lowered(broken)
    except lowering.LoweringError as why:
        return [f"{config}: break '{one['break']}': {why}"], []
    what = named(one)
    alone = config_with(head, [what] if "invariant" in one else [], [what] if "property" in one else [])
    label = f"{config} break: {one['break']} -> {what} must be violated"
    return [], [Check(config, label, module_name, module, alone, one)]


def did_not_run(output: str) -> str | None:
    """Why TLC checked nothing, or None when it did: TLC counts the states it found whatever it found, so a run without that line
    stopped before the first state (the model did not parse, the JVM did not start), and says nothing of the model or the break."""
    if "distinct states found" in output:
        return None
    lines = [line.strip() for line in output.splitlines() if line.strip()]
    return next((line for line in lines if any(word in line for word in ("rror", "ailure", "xception"))), lines[0] if lines else "no output")


def verdict(check: Check, output: str) -> list[str]:
    """What is wrong with the output of one run of TLC: it did not run, the model found an error, or a break was not caught."""
    print(f"== {check.label}", flush=True)
    print(summary(output), flush=True)
    reason = did_not_run(output)
    if reason is not None:
        print(output)
        what = "the model" if check.one is None else f"break '{check.one['break']}'"
        return [f"{check.config}: {what}: TLC did not run: {reason}"]
    if check.one is None:
        if "Model checking completed. No error has been found." in output:
            return []
        print(output)
        return [f"{check.config}: the model"]
    if is_caught(check.one, output):
        return []
    return [f"{check.config}: break '{check.one['break']}': TLC found no counterexample to {named(check.one)}"]


def run_checks(jar: pathlib.Path, workers: int, jobs: int, checks: list[Check]) -> list[tuple[list[str], Size | None]]:
    """The verdict and the size of each run, in the order of `checks`, with `jobs` runs of TLC at a time. The models go first: they are
    the longest, and the breaks fill in what is left of the cores."""
    order = sorted(range(len(checks)), key=lambda index: checks[index].one is not None)
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = {index: pool.submit(tlc, jar, workers, checks[index].module_name, checks[index].module,
                                      checks[index].config_text) for index in order}
        results = []
        for index, check in enumerate(checks):
            output = futures[index].result()
            results.append((verdict(check, output), size_of(check.label, output)))
        return results


def vendored_problems(home: pathlib.Path) -> list[str]:
    """What is wrong with the modules kept in spec/vendor, when a model in Quint needs them (else nothing is fetched to say)."""
    if not any((SPEC_ROOT / directory / f"{module}.qnt").exists() for directory, module, _ in MODELS):
        return []
    try:
        return lowering.check_vendored(lowering.apalache_dist(home))
    except lowering.LoweringError as why:
        return [str(why)]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--jar", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "tla" / "tla2tools-1.7.4.jar")
    parser.add_argument("--workers", type=int, default=4, help="the threads of each run of TLC")
    parser.add_argument("--jobs", type=int, default=4, help="the runs of TLC that go on at the same time")
    parser.add_argument("--shard", choices=SHARD_NAMES, help="only the configurations of this shard (all of them without it)")
    parser.add_argument("--quint-home", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "quint",
                        help="where the pinned Apalache distribution is kept for Quint (its QUINT_HOME)")
    args = parser.parse_args()
    jar = tools(args.jar)
    planned = [plan_model(SPEC_ROOT / directory, module, config, args.quint_home) for directory, module, config in shard_models(args.shard)]
    failed = [problem for problems, _ in planned for problem in problems]
    failed += vendored_problems(args.quint_home)
    checks = [check for _, runs in planned for check in runs]
    results = run_checks(jar, args.workers, args.jobs, checks)
    failed += [problem for problems, _ in results for problem in problems]
    report_sizes([size for _, size in results if size is not None])
    for one in failed:
        print(f"FAILED: {one}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
