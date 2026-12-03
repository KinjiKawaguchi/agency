# Criteria first

An issue's acceptance criteria are written as tests (or properties) before the code that meets them (agency#1747). The pull request that
adds them is reviewed as *the what*; the implementation pull request that follows changes none of them, and `criteria-held` checks that.

## The two pull requests

- **Criteria pull request**: its body has the line `Criteria for #N` (on its own line). It adds the tests of issue N. A criterion the
  code does not meet yet is merged *ignored*, with the issue as the reason, because a red test cannot merge: `#[ignore = "#N"]` (Rust),
  `it.skip(...)` or `it.todo(...)` (web), `@Ignore("#N")` (Kotlin), `throw XCTSkip("#N")` (Swift).
- **Implementation pull request**: its body has a closing keyword of GitHub (`Closes #N`, `Fixes #N`) or `Implements #N`. It turns the criteria on, takes
  off their ignore marker, and may add tests of its own.

## What the check holds

`criteria.yml` (job `criteria-held`) runs on every pull request. For each issue the pull request closes, it finds the **merged**
criteria pull requests (the issue's timeline lists the pull requests that mention it; the body must have `Criteria for #N` on its own
line) and the test files they **added**. In the implementation's diff, for those files only:

| allowed | flagged |
|---|---|
| lines added; new test files; the ignore marker taken off (alone, or with the line kept); a `.todo` placeholder replaced | a removed or changed line (an assertion, `#[test]`, `#[should_panic]`, ...); a file deleted or renamed; an ignore marker put on (that turns a criterion off) |

The reason an ignored test names in its title (`it.skip('is loading (#1733)', ...)`) may go with the marker when the test is turned on; no other word of the title may.

Blank lines and comments may go. A `#` is a comment only outside Rust (`#[test]` is an attribute); a `*` only as `* text` or `*/`.

An added line is judged only for what can switch a test off: the ignore markers, and `it.only`, `xit`, `xdescribe`, `xtest`, `fit`, `fdescribe`,
`#[cfg(`, `XCTSkipIf`, `XCTSkipUnless`, `assume...(`, `todo!(`, `unimplemented!(`, and a `return` on a line of its own. The list is not complete: the reviewer of the
implementation reads what was added in a held file. Other known limits: whitespace inside a string is not compared, a line removed in one test and added in another
counts as kept (lines are matched as a bag, not by place), and a pull request that does not say `Closes`/`Implements #N` is not checked at all (the keyword is what
ties it to the issue). A file name or line is printed with its control characters replaced, so that it cannot start a workflow command.

A flag fails the check unless the body has a line `Criteria changed: <why>`: that line is the author's answer, and it stays in the body for
the reader of the *what*. The other answer is to move the change to a criteria pull request. A pull request with no `Closes #N`, or whose
issues have no merged criteria pull request, passes.

The script is checked out from the base branch (a pull request cannot change the code that judges it) and reads through the API only.
It is not a required check yet. Tests: `python3 -m unittest discover -s scripts/test -p 'test_criteria_held.py'`.
