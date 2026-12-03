# merge-ready by machine

`machine-ready.yml` puts `merge-ready` on a pull request that needs no reviewer, and takes it off the ones it labelled when that stops
being so (agency#1746). It never runs code of a pull request: it runs from the default branch when a workflow that reports on pull
requests ends, and reads the pull request, its files and its checks through the API.

## When it puts the label on

All five hold, at the head it reads again from the API (`machine_ready.py`):

1. **candidate**: an open pull request, not a draft, from this repository, for the default branch, not a `release-please--` or `train/` branch, and
   without the label `hold` (anyone may put `hold` on to keep the machine away).
2. **checks**: every check run of the head has finished and passed, the advisory ones too (`pr-changes`, `mutation-*`, `proto-kani`, ...),
   and each check the ruleset requires is there.
3. **mutants**: a diff with a Rust line has the `mutation-rust` run of its head, every leg green (no survivor, no mutant left unjudged, and
   no added line outside the test files that no mutant is made of). A leg that reaches its time limit with no survivor is green and carries a
   warning, "Mutants not judged in time", that counts the mutants it left (`scripts/ci/mutants-in-diff.sh`); that leg does not pass this rule
   (the reason names it and the count), so a reviewer reads what the mutants left would decide, and the check itself is not red for it. The last is the first leg's to say (`scripts/ci/mutants_unjudged.py`): it
   asks cargo-mutants itself for the mutants of the change and goes red when an added line is in no mutant's span nor in the span of the
   function of one. cargo-mutants makes no mutant of a function under `mutants::skip` however that is spelled (`cfg_attr(miri, mutants/**/::skip)`,
   an `impl` that carries it further up than a hunk shows), so a decision written there passes every leg with nothing having judged it; asking
   the tool needs no list of spellings. A line in an item written inside the body of a function (a function, an `impl`, a `macro_rules!`)
   counts only when that item has mutants of its own: the body's mutant spans it, yet a nested function under the mark, or a macro's body, has
   none. Where those items are comes from `scripts/ci/rust-items`, which reads the source with `syn`, the parser cargo-mutants uses, so that
   no reading of Rust is written in Python. The same helper reports every node of any kind (item, statement, expression, `let`, match arm, field)
   that carries an attribute cargo-mutants reads as an exclusion (`#[cfg(test)]`, an attribute whose path ends with `test`, `mutants::skip`, copied from
   its `attrs_excluded`, whose version `scripts/test/mutants-unjudged/cargo-mutants-version` pins) or naming `mutants`, `cfg_attr` and any spelling included: an added line inside one, and an added attribute naming
   `mutants` wherever it is, goes to a reviewer, because cargo-mutants makes no mutant of what such an attribute is on, whichever kind of node
   that is, while the function around it keeps its mutants. A line outside every function (a `use`, a `struct`, an `impl` header) is in no span either, so such a
   pull request goes to a reviewer too: the safe side. Code compiled for tests only (`#[cfg(test)]` or `#[test]` on an item, `rust-items` says where) is
   different: no mutant can be made of it and it holds no decision of the program, so its added lines are shown in the summary (`path:first-last`) and
   the run is not red for them; a test attribute on a statement, a field or a generic parameter does not count, since the span around it may be wider. The listing the check reads is pinned
   by `scripts/test/test_mutants_unjudged_live.py`, which lists the probes of `scripts/test/mutants-unjudged/` with the installed cargo-mutants and
   reads them with `rust-items`. A Rust file in no member of the root Cargo workspace (`desktop/` is a workspace of its own) is out of cargo-mutants'
   reach: the run leaves it out of what it judges and names it in its summary, and is not red for it (`mutants_unjudged.py --inside` and
   `--outside` split the diff by the members read from the `Cargo.toml` of the base and of the change); such a file is no inner module of the node, so rule 5 (shape) sends it to a reviewer.
4. **paths**: no changed file is on the spec-side list of `.github/machine-ready.json`: keys, signing, admission, the protocol, the node's
   routes, stored data, the glossary, the lint and budget files, and the workflows and scripts of CI. That list (and the ruleset) is
   read at the repository's default branch, never at the pull request's own base, and it lists itself.
5. **shape**: either test-only (every file is a **new** test file: a line added to an existing test can turn it off, a line removed
   weakens it, so a change to an existing test goes to a reviewer; a file under `src/bin` is never one, since Cargo builds it as a program
   of the package, whatever its name: `notTestFiles` in the config) or an internal refactor (Rust in the modules listed under
   `innerModules`, which touches no test and has no line that names a test or an assertion). `innerModules` is an allowlist: code that
   keeps keys, signing, admission, membership, stored data or a route is never on it, whatever its name, and a reviewer adds a module.

Anything else is left to a reviewer, as before. Screens keep the rule of the team notes: the author sets the label, captures attached.

**What the test-only shape leans on, and where it stops.** A new test file is read by nobody, and it runs in the job of the checks. So each job that
runs tests ends with `scripts/ci/check-clean-tree.sh` (#1864): it fails when the tests changed a tracked file or left a file no `.gitignore` names, so
a test cannot rewrite `testdata/` or a spec file and then agree with itself. The job runs it from the commit it checked out, with git and bash by
their path, and compares the tree with that commit, so a plain rewrite of the check, a commit made by the tests, a file marked assume-unchanged or
skip-worktree, a line in `.git/info/exclude`, an added `.gitignore`, a configured excludes file and a git on the PATH do not turn it off. It does not
stop an author who means to get round it from inside the same job (`BASH_ENV` or another change of the environment of the steps after the tests, or a
crafted git configuration, set of objects or attributes of the checked-out repository: a replaced object, a filter, a `core.worktree`, a monitor, and whatever
else of that kind is found next): a test is code that runs with the job's rights, and the check closes the ones tried, not the kind. The check is a guard against accidents and plain rewrites; what
a test-only pull request can still do on purpose is the limit of this shape, and the review of the check and the workflow files (spec-side) is where it
is held. It does not cover `apple-package`, `apple-scripts`, the Android and desktop jobs and the mutation runs.

## What it leaves

A comment marked `<!-- machine-ready <head> -->`: "`merge-ready` set by machine-ready for head `<8 characters>`, nobody reviewed it", then
the five results. When a later run finds the pull request no longer eligible, it takes the label off only if its own run put it on (the
label's last event is by `github-actions[bot]`; a reviewer's go is never touched) and leaves `<!-- machine-ready-off <head> -->` with the
results. The merge daemon reads the label as for any go: it counts when it is newer than the head's newest commit.

A reviewer who gives a go while this label is on **removes it and adds it again**: adding a label that is already there changes nothing, and
the daemon would read the time of the machine's label against the head's newest commit, not that of the go. After that the label's last event is
the reviewer's, and the workflow leaves it alone.

## Changing it

- A new workflow that runs on pull requests is added to the list in `machine-ready.yml`, by name (a test fails when one is missing).
- A new spec-side path, test-file pattern or security name is added to `.github/machine-ready.json`; that file is itself spec-side, so the
  change gets a reviewer.
- `python3 -m unittest discover -s scripts/test -p 'test_machine_ready.py'` runs the tests, with the API stood in by a fake.
