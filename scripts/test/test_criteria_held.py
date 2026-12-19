"""Tests of scripts/ci/criteria_held.py, with the API stood in by a fake.

    python3 -m unittest discover -s scripts/test -p 'test_criteria_held.py'
"""
import pathlib
import subprocess
import sys
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import criteria_held as ch  # noqa: E402

REPO = "acme/app"
TEST = "crates/agency-core/tests/units.rs"
OTHER_TEST = "crates/agency-core/tests/other.rs"


def patch(*lines):
    return "@@ -1,9 +1,9 @@\n" + "\n".join(lines) + "\n"


def entry(name, status="modified", body=None, **more):
    return {"filename": name, "status": status, "patch": body, **more}


class Lines(unittest.TestCase):
    def kept(self, *lines, name=TEST):
        return ch.kept_lines(patch(*lines), name)

    def test_taking_the_ignore_marker_off_alone_is_a_criterion_turned_on(self):
        self.assertIsNone(self.kept('-#[ignore = "#5"]', " #[test]", " fn a() {}"))
        self.assertIsNone(self.kept("-#[ignore]", " #[test]"))

    def test_taking_skip_off_a_web_or_kotlin_or_swift_test_keeps_the_line(self):
        self.assertIsNone(self.kept('-  it.skip("shows the failure", () => {', '+  it("shows the failure", () => {'))
        self.assertIsNone(self.kept('-    @Ignore("#5")'))
        self.assertIsNone(self.kept('-        throw XCTSkip("#5")'))

    def test_a_todo_may_be_replaced_by_the_test(self):
        self.assertIsNone(self.kept('-  it.todo("shows the failure");', '+  it("shows the failure", () => {', "+  });"))

    def test_the_reason_in_a_title_may_go_with_the_skip_and_no_other_word_of_it(self):
        self.assertIsNone(self.kept("-  it.skip('is loading until the node answers (#5)', () => {", "+  it('is loading until the node answers', () => {"))
        self.assertIsNone(self.kept('-  it.skip("is loading (#5)", () => {', '+  it("is loading", () => {'))
        self.assertIn("loses or changes", self.kept("-  it.skip('is loading (#5)', () => {", "+  it('is not loading', () => {"))
        self.assertIn("loses or changes", self.kept("-  expect(count (#5)).toBe(1)", "+  expect(count).toBe(1)"))

    def test_an_added_line_that_switches_a_test_off_is_flagged(self):
        for line in ['+  it.only("x", () => {', '+  xit("x", () => {', '+  test.only("x", () => {', '+  fit("x", () => {', '+  xdescribe("x", () => {', '+  xtest("x", () => {', '+  fdescribe("x", () => {', "+#[cfg(any())]", '+#[cfg(feature = "x")]',
                     "+    try XCTSkipIf(true)", "+    try XCTSkipUnless(false)", "+    assumeTrue(false)", "+    Assume.assumeTrue(false)",
                     "+    todo!()", "+    unimplemented!();", "+    return;", "+    return", "+        return  ;"]:
            self.assertIn("switch a test off", self.kept(line) or "", line)

    def test_an_added_line_that_only_looks_like_a_switch_is_not_flagged(self):
        for line in ["+    let rest = items.iter().skip(1);", "+    return value;", "+    return compute(a);", "+  it('only runs once', () => {", "+  expect(only).toBe(1)",
                     "+    let fit = fitness(a);", "+    assert!(later.is_some());", "+  describe('skipping', () => {"]:
            self.assertIsNone(self.kept(line), line)

    def test_a_skip_is_an_ignore_marker_only_of_a_test(self):
        self.assertIn("ignore marker", self.kept('+  it.skip("x", () => {') or "")
        self.assertIn("ignore marker", self.kept('+  describe.skip("x", () => {') or "")
        self.assertIsNone(self.kept("+    let rest = items.iter().skip(1);"))
        self.assertIn("loses or changes", self.kept("-    let rest = items.iter().skip(1);", "+    let rest = items.iter();") or "")

    def test_a_control_character_of_a_name_does_not_start_a_line(self):
        self.assertEqual(ch.printable("a.rs\n::error::x\r\x1b[0m"), "a.rs?::error::x??[0m")

    def test_the_ignore_off_and_new_tests_added_is_fine(self):
        self.assertIsNone(self.kept("-#[ignore]", "+#[test]", "+fn new_one() { assert!(true); }"))

    def test_only_added_lines_are_fine(self):
        self.assertIsNone(self.kept("+#[test]", "+fn extra() {}"))

    def test_a_removed_or_changed_assertion_is_flagged(self):
        self.assertIn("assert_eq!(a, 1)", self.kept("-    assert_eq!(a, 1);"))
        self.assertIn("assert_eq!(a, 1)", self.kept("-    assert_eq!(a, 1);", "+    assert!(true);"))

    def test_an_ignore_marker_put_on_is_flagged_even_when_the_line_comes_back(self):
        self.assertIn("ignore marker", self.kept('-  it("shows", () => {', '+  it.skip("shows", () => {'))
        self.assertIn("ignore marker", self.kept("+#[ignore]"))

    def test_a_removed_attribute_or_dereference_is_not_a_comment(self):
        for line in ["-#[test]", "-#[should_panic]", "-#[tokio::test]", "-#[cfg(test)]", "-*counter += 1;"]:
            with self.subTest(line):
                self.assertIsNotNone(self.kept(line))

    def test_a_hash_is_a_comment_outside_rust_and_a_star_only_in_a_block_comment(self):
        self.assertIsNone(self.kept("-    # the old words", name="scripts/test/test_a.py"))
        self.assertIsNone(self.kept("-    * the old words", "-   */", "-/*"))
        self.assertIsNone(self.kept("-    // the old words"))

    def test_a_removed_blank_line_or_comment_is_not_a_change(self):
        self.assertIsNone(self.kept("-", "-    // the old words", "+#[test]"))

    def test_a_line_that_moves_is_not_lost(self):
        self.assertIsNone(self.kept("-    assert_eq!(a, 1);", "+    assert_eq!(a, 1);"))

    def test_two_removed_copies_need_two_added(self):
        self.assertIsNotNone(self.kept("-    assert!(a);", "-    assert!(a);", "+    assert!(a);"))

    def test_the_test_file_patterns(self):
        for name in [TEST, "crates/agency-core/src/units/tests.rs", "web/src/talk/Talk.test.tsx", "web/e2e-browsers/talk.spec.ts",
                     "apple/AgencyKit/Tests/AgencyModelTests/A.swift", "android/app/src/test/kotlin/A.kt", "scripts/test/test_a.py"]:
            self.assertTrue(ch.is_test_file(name), name)
        for name in ["crates/agency-core/src/units.rs", "docs/protocol.md", "web/src/talk/Talk.tsx"]:
            self.assertFalse(ch.is_test_file(name), name)


class Files(unittest.TestCase):
    HELD = {TEST}

    def test_a_deleted_or_renamed_held_file_is_flagged(self):
        self.assertEqual(len(ch.flags_for([entry(TEST, "removed")], self.HELD)), 1)
        moved = entry("crates/agency-core/tests/moved.rs", "renamed", previous_filename=TEST)
        self.assertEqual(len(ch.flags_for([moved], self.HELD)), 1)

    def test_a_held_file_with_no_patch_to_read_is_flagged(self):
        self.assertEqual(len(ch.flags_for([entry(TEST, "modified", None)], self.HELD)), 1)

    def test_other_files_and_new_files_are_never_flagged(self):
        files = [entry(OTHER_TEST, "modified", patch("-    assert!(a);")), entry("crates/agency-core/tests/new.rs", "added", patch("+fn a() {}")),
                 entry("crates/agency-core/src/units.rs", "modified", patch("-let a = 1;", "+let a = 2;"))]
        self.assertEqual(ch.flags_for(files, self.HELD), [])


class FakeGh:
    def __init__(self, routes):
        self.routes = routes

    def _answer(self, path):
        if path not in self.routes:
            raise subprocess.CalledProcessError(1, ["gh", "api", path])
        return self.routes[path]

    def get(self, path):
        return self._answer(path)

    def pages(self, path, key=None):
        return self._answer(path)


def reference(number):
    return {"event": "cross-referenced", "source": {"issue": {"number": number, "pull_request": {}}}}


def pull(number, body, merged=True):
    return {"number": number, "body": body, "merged_at": "2026-12-03T10:00:00Z" if merged else None}


def world(body="Closes #5", files=None, criteria_body="Criteria for #5", criteria_merged=True, criteria_files=None):
    p = f"repos/{REPO}"
    return {
        f"{p}/pulls/20": pull(20, body, merged=False),
        f"{p}/issues/5/timeline?per_page=100": [reference(10), reference(20), reference(11), {"event": "labeled"}, {"event": "cross-referenced", "source": {"issue": {"number": 30}}}],
        f"{p}/pulls/10": pull(10, criteria_body, criteria_merged),
        f"{p}/pulls/11": pull(11, "Part of #5. See Criteria for #5 in the issue.", True),
        f"{p}/pulls/10/files?per_page=100": criteria_files or [
            entry(TEST, "added", patch("+#[test]")), entry("docs/notes.md", "added", patch("+x")), entry("crates/agency-core/tests/old.rs", "modified", patch("+x"))],
        f"{p}/pulls/20/files?per_page=100": files if files is not None else [entry(TEST, "modified", patch("-    assert_eq!(a, 1);", "+    assert!(true);"))],
    }


def check(routes, number=20):
    return ch.check(FakeGh(routes), REPO, number)


class Whole(unittest.TestCase):
    def test_an_implementation_that_edits_a_criterion_is_flagged(self):
        ok, lines = check(world())
        self.assertFalse(ok)
        self.assertIn(f"{TEST} loses or changes the line", " ".join(lines))
        self.assertIn("Criteria changed", lines[0])

    def test_the_author_answers_a_flag_with_a_line_that_says_why(self):
        ok, lines = check(world(body="Closes #5\n\nCriteria changed: the limit is 10, not 9"))
        self.assertTrue(ok)
        self.assertIn("says why: the limit is 10, not 9", lines[0])
        self.assertIn(TEST, " ".join(lines))

    def test_an_answer_with_no_words_is_no_answer(self):
        self.assertFalse(check(world(body="Closes #5\nCriteria changed:   "))[0])
        self.assertFalse(check(world(body="Closes #5\nCriteria changed:"))[0])

    def test_the_ignore_taken_off_with_tests_of_its_own_passes(self):
        files = [entry(TEST, "modified", patch('-#[ignore = "#5"]', "+#[test]", "+fn mine() {}")), entry(OTHER_TEST, "added", patch("+fn x() {}"))]
        ok, lines = check(world(files=files))
        self.assertTrue(ok)
        self.assertIn("1 criteria test files are held", lines[0])

    def test_a_pull_request_of_another_repository_that_names_the_issue_is_not_read_here(self):
        routes = world()
        other = {"event": "cross-referenced", "source": {"issue": {"number": 77, "pull_request": {}, "repository": {"full_name": "acme/other"}}}}
        routes[f"repos/{REPO}/issues/5/timeline?per_page=100"] = [other, *routes[f"repos/{REPO}/issues/5/timeline?per_page=100"]]
        ok, lines = check(routes)
        self.assertFalse(ok)
        self.assertIn(f"{TEST} loses or changes the line", " ".join(lines))

    def test_other_files_pass(self):
        files = [entry("crates/agency-core/src/units.rs", "modified", patch("-let a = 1;", "+let a = 2;")), entry("docs/x.md", "modified", patch("-a", "+b"))]
        self.assertTrue(check(world(files=files))[0])

    def test_a_non_test_file_of_the_criteria_pull_request_is_not_held(self):
        files = [entry("docs/notes.md", "modified", patch("-x", "+y"))]
        self.assertTrue(check(world(files=files))[0])

    def test_a_criteria_pull_request_that_is_not_merged_holds_nothing(self):
        ok, lines = check(world(criteria_merged=False))
        self.assertTrue(ok)
        self.assertIn("nothing is held", lines[0])

    def test_a_reference_that_is_not_a_cross_reference_is_no_criteria_pull_request(self):
        routes = world()
        routes[f"repos/{REPO}/issues/5/timeline?per_page=100"] = [{"event": "referenced", "source": {"issue": {"number": 10, "pull_request": {}}}}]
        ok, lines = check(routes)
        self.assertTrue(ok)
        self.assertIn("nothing is held", lines[0])

    def test_a_pull_request_that_only_mentions_the_marker_in_prose_is_not_a_criteria_pull_request(self):
        routes = world(criteria_body="Part of #5. Criteria for #5 is in the issue's words.")
        self.assertTrue(check(routes)[0])

    def test_a_criteria_pull_request_for_another_issue_holds_nothing_of_this_one(self):
        self.assertTrue(check(world(criteria_body="Criteria for #6"))[0])

    def test_a_pull_request_that_closes_nothing_is_not_checked(self):
        ok, lines = check(world(body="Part of #5"))
        self.assertTrue(ok)
        self.assertIn("closes no issue", lines[0])

    def test_the_closing_keywords_count_where_they_stand_as_on_github(self):
        for body in ("Implements #5", "fixes #5", "Closes #5\nCloses #9", "It resolves #5 and more words.", "Fixed #5"):
            with self.subTest(body):
                routes = world(body=body)
                routes[f"repos/{REPO}/issues/9/timeline?per_page=100"] = []
                self.assertFalse(check(routes)[0])

    def test_a_pull_request_that_closes_two_issues_holds_the_criteria_of_both(self):
        routes = world(body="Closes #6\nCloses #5")
        routes[f"repos/{REPO}/issues/6/timeline?per_page=100"] = []
        self.assertFalse(check(routes)[0])

    def test_a_criteria_pull_request_does_not_hold_itself(self):
        ok, lines = check(world(body="Criteria for #5\nCloses #5"))
        self.assertTrue(ok)
        self.assertIn("closes no issue", lines[0])

    def test_an_answer_that_cannot_be_read_is_an_error_not_a_pass(self):
        routes = world()
        del routes[f"repos/{REPO}/pulls/20/files?per_page=100"]
        with self.assertRaises(subprocess.CalledProcessError):
            check(routes)


class Main(unittest.TestCase):
    def run_main(self, routes):
        real_gh, real_argv = ch.Gh, sys.argv
        ch.Gh, sys.argv = (lambda: FakeGh(routes)), ["criteria_held.py", "--repo", REPO, "--pr", "20"]
        try:
            return ch.main()
        finally:
            ch.Gh, sys.argv = real_gh, real_argv

    def test_the_exit_status_is_1_for_a_flag_0_for_a_pass_and_1_for_an_answer_that_cannot_be_read(self):
        self.assertEqual(self.run_main(world()), 1)
        self.assertEqual(self.run_main(world(body="Closes #5\nCriteria changed: it was wrong")), 0)
        self.assertEqual(self.run_main(world(body="Part of #5")), 0)
        broken = world()
        del broken[f"repos/{REPO}/pulls/20/files?per_page=100"]
        self.assertEqual(self.run_main(broken), 1)


class Workflow(unittest.TestCase):
    def test_the_workflow_reads_only_and_runs_the_script_of_the_base_branch(self):
        document = yaml.safe_load((ROOT / ".github/workflows/criteria.yml").read_text())
        self.assertEqual(set(document[True]), {"pull_request"})
        self.assertIn("edited", document[True]["pull_request"]["types"])
        self.assertEqual(document["permissions"], {"contents": "read"})
        job = document["jobs"]["criteria-held"]
        self.assertEqual(job["permissions"], {"contents": "read", "pull-requests": "read", "issues": "read"})
        self.assertEqual(job["if"], "${{ !startsWith(github.head_ref, 'train/') }}")
        checkout = job["steps"][0]
        # By name, so that the tip of the default branch is read now: the base commit a pull request recorded may lack the script.
        self.assertEqual(checkout["with"]["ref"], "${{ github.event.repository.default_branch }}")
        self.assertNotIn("pull_request.head", checkout["with"]["ref"])
        self.assertNotIn(".sha", checkout["with"]["ref"])
        self.assertIs(checkout["with"]["persist-credentials"], False)
        for step in job["steps"]:
            self.assertNotIn("${{", step.get("run", ""), "a value of the event in a script's text")


if __name__ == "__main__":
    unittest.main()
