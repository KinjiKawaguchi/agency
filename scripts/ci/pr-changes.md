# PR change report

`pr-changes.yml` runs for every pull request and for title and label changes. It
writes a step summary; it does not comment, change labels, or block the train.
A reversal makes the `pr-changes` check red in the PR checks list. The job remains
advisory: it is not a required check, and `.github/advisory-checks` lists `pr-changes`.
Rename the job and that line together (`scripts/test/test_advisory_checks.py`
fails on a name no workflow produces). Checkout, test and tool errors are
tolerated; reviewers assess the findings.

The checker uses Python's standard library and Git objects, without checking out
or executing either compared tree. The workflow itself runs the checkout's
checker and tests with read-only permissions and no persisted credentials, like
other PR checks. It is an advisory check, not protection against a PR deliberately
changing the checker or its workflow.

## What it compares

The PR diff is its merge base with the target branch through its head. Being
behind main alone is not a reversal. The window covers the three days before the
target commit's committer timestamp, so a replay has the same window as its
original run. Recent first-parent commits already present in that merge base are
compared to their first parent; this covers squash merges and merge commits.

A changed file is reported when its resulting bytes equal those before a recent
commit, or when its line edits include an exact inverse of an edit block from
that commit. Whole-file comparisons include binary files, creation and deletion.
Renames are treated as deletion plus creation. Text comparisons preserve line
endings. Missing Git objects are an analysis error, never a pass.

This detects likely reversals, not intent or semantic equivalence. A legitimate
replacement can reverse a recent line; modified or combined inverse edit blocks
may not match. The report names the file and source commit for review. A title
starting with Conventional Commits `revert:` (or `revert(scope):`) exempts the
reversal from failure but keeps it in the report. A title merely containing the
word does not exempt it.

Paths map to `area:` labels in `AREA_PREFIXES` in `pr_changes.py`. Each missing
label produces a scope warning. Unmapped paths also ask for scope review; neither
warning makes the checker fail. This cannot infer the intended scope from prose.

The command exits 0 for no unexempted reversal, 1 for a reversal and 2 for an
incomplete analysis. The report step propagates exit 1 and tolerates tool-error
exits, including exit 2, with a warning. The summary keeps the analysis error
distinct from a successful analysis with no findings.

## Run and replay

```sh
python3 -m unittest discover -s scripts/test -p test_pr_changes.py
python3 scripts/ci/pr_changes.py --event "$GITHUB_EVENT_PATH" \
  --summary "$GITHUB_STEP_SUMMARY"
```

With these historical objects available, #1724's first head must exit 1 and name
the nine web files restored to their content before #1698. Its corrected head
`9b20bc963e1190372e9329a2d3fd4dd49470f8d9` must pass. The first head also passes
with `--title 'revert: restore the previous rows'`, while keeping its findings.

```sh
python3 scripts/ci/pr_changes.py \
  --base 5d000c4cd65a9731c18c66d031b6ddbd12255f9a \
  --head 7efb217becf5e844e9ed34b5d07a4e18f587f901 \
  --title 'test(node): cover read marks' \
  --label area:node --label area:proto --label area:docs
```
