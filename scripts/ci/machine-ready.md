# merge-ready by machine

`machine-ready.yml` puts `merge-ready` on a pull request that needs no reviewer, and takes it off the ones it labelled when that stops
being so (agency#1746). It never runs code of a pull request: it runs from the default branch when a workflow that reports on pull
requests ends, and reads the pull request, its files and its checks through the API.

## When it puts the label on

All five hold, at the head it reads again from the API (`machine_ready.py`):

1. **candidate**: an open pull request, not a draft, from this repository, for `main`, not a `release-please--` or `train/` branch, and
   without the label `hold` (anyone may put `hold` on to keep the machine away).
2. **checks**: every check run of the head has finished and passed, the advisory ones too (`pr-changes`, `mutation-*`, `proto-kani`, ...),
   and each check the ruleset requires is there.
3. **mutants**: a diff with a Rust line has the `mutation-rust` run of its head, every leg green (no survivor, no mutant left unjudged).
4. **paths**: no changed file is on the spec-side list of `.github/machine-ready.json`: keys, signing, admission, the protocol, the node's
   routes, stored data, the glossary, the lint and budget files, and the workflows and scripts of CI. That list is read from `main`, and
   it lists itself.
5. **shape**: either test-only (every file is a test file and the diff only adds to it: no line removed or changed, blank lines and
   comments apart) or an internal refactor (Rust of the inner crates that touches no test, no name of security code, and no line that
   names a test or an assertion).

Anything else is left to a reviewer, as before. Screens keep the rule of the team notes: the author sets the label, captures attached.

## What it leaves

A comment marked `<!-- machine-ready <head> -->`: "`merge-ready` set by machine-ready for head `<8 characters>`, nobody reviewed it", then
the five results. When a later run finds the pull request no longer eligible, it takes the label off only if its own run put it on (the
label's last event is by `github-actions[bot]`; a reviewer's go is never touched) and leaves `<!-- machine-ready-off <head> -->` with the
results. The merge daemon reads the label as for any go: it counts when it is newer than the head's newest commit.

## Changing it

- A new workflow that runs on pull requests is added to the list in `machine-ready.yml`, by name (a test fails when one is missing).
- A new spec-side path, test-file pattern or security name is added to `.github/machine-ready.json`; that file is itself spec-side, so the
  change gets a reviewer.
- `python3 -m unittest discover -s scripts/test -p 'test_machine_ready.py'` runs the tests, with the API stood in by a fake.
