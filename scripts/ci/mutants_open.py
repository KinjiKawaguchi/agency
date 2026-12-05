#!/usr/bin/env python3
"""The `--re` options that select exactly the mutants a cargo-mutants run left open.

    mutants_open.py <outcomes.json>

The second pass of scripts/ci/mutants-in-diff.sh judges again, by the tests of the whole workspace, the mutants that the tests of their own crate let
through (a survivor, or a timeout). cargo-mutants has `--iterate`, but it takes away what an earlier run caught before it cuts the list into its
shards, so the slice of a shard is made again from a shorter list and starts on mutants of the shards beside it. A name is exact: this prints, one
per line, `--re` and then the name written as a regular expression that matches that one name from its first character to its last (the name is
what `cargo mutants --list` writes: the file, the line and column, and the change). Nothing is printed when no mutant was left open.
"""
import json
import re
import sys

OPEN = ('MissedMutant', 'Timeout')


def open_names(outcomes: dict) -> list[str]:
    """The names of the mutants that were missed or timed out, once each, in the order the run judged them."""
    names = []
    for outcome in outcomes.get('outcomes', []):
        scenario = outcome.get('scenario')
        if isinstance(scenario, dict) and outcome.get('summary') in OPEN:
            name = scenario['Mutant']['name']
            if name not in names:
                names.append(name)
    return names


def option_lines(names: list[str]) -> list[str]:
    return [line for name in names for line in ('--re', '^' + re.escape(name) + '$')]


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print('usage: mutants_open.py <outcomes.json>', file=sys.stderr)
        return 2
    with open(argv[1], encoding='utf-8') as outcomes_file:
        outcomes = json.load(outcomes_file)
    for line in option_lines(open_names(outcomes)):
        print(line)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
