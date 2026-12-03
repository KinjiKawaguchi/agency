"""Tests of scripts/ci/machine_ready.py (what it decides) and machine_ready_run.py (what it writes), with the API stood in by a fake.

    python3 -m unittest discover -s scripts/test -p 'test_machine_ready.py'
"""
import base64
import json
import pathlib
import subprocess
import sys
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "ci"))

import machine_ready as mr  # noqa: E402
import machine_ready_run as run  # noqa: E402

CONFIG = json.loads((ROOT / ".github" / "machine-ready.json").read_text())
REPO, HEAD, OWN = "acme/app", "a" * 40, "machine-ready"
PATCH_ADD = "@@ -1,2 +1,3 @@\n context\n+#[test]\n+fn it_works() {}\n"


def pr(**over):
    base = {"state": "open", "draft": False, "base": "main", "head_sha": HEAD, "head_ref": "test/more", "head_repo": REPO, "labels": []}
    return {**base, **over}


def entry(name, status="modified", patch=PATCH_ADD, **more):
    return {"filename": name, "status": status, "patch": patch, **more}


def ok_run(name, conclusion="success"):
    return {"name": name, "status": "completed", "conclusion": conclusion}


RUNS = [ok_run("rust"), ok_run("web"), ok_run("pr-title"), ok_run("mutation-rust (0/4)"), ok_run("mutation-rust (1/4)")]
REQUIRED = ["rust", "web"]
TEST_ONLY = [entry("crates/agency-core/tests/units.rs", status="added")]
INNER = "crates/agency-core/src/funding_pick.rs"
REFACTOR = [entry(INNER, patch="@@ -1 +1 @@\n-let a = 1;\n+let a = one();\n")]


def decide(**over):
    args = {"pr": pr(), "files": TEST_ONLY, "runs": RUNS, "required": REQUIRED}
    args.update(over)
    return mr.decide(args["pr"], args["files"], args["runs"], args["required"], CONFIG, REPO, args.get("default", "main"), OWN)


def failed(results):
    return {result.rule for result in results if not result.ok}


class Decision(unittest.TestCase):
    def test_a_test_only_pull_request_with_green_checks_is_eligible(self):
        self.assertTrue(mr.eligible(decide()))

    def test_an_internal_refactor_is_eligible(self):
        self.assertTrue(mr.eligible(decide(files=REFACTOR)))

    def test_candidate_refuses_a_draft_a_fork_another_base_a_release_branch_and_a_hold(self):
        for name, change in [
            ("draft", {"draft": True}),
            ("closed", {"state": "closed"}),
            ("fork", {"head_repo": "someone/app"}),
            ("base", {"base": "release"}),
            ("release", {"head_ref": "release-please--branches--main"}),
            ("train", {"head_ref": "train/12"}),
            ("hold", {"labels": ["hold"]}),
        ]:
            with self.subTest(name):
                self.assertEqual(failed(decide(pr=pr(**change))), {"candidate"})

    def test_checks_refuse_a_check_not_finished_failed_or_missing(self):
        pending = RUNS + [{"name": "e2e", "status": "in_progress", "conclusion": None}]
        self.assertEqual(failed(decide(runs=pending)), {"checks"})
        for conclusion in ("failure", "cancelled", "timed_out", "action_required"):
            with self.subTest(conclusion):
                self.assertEqual(failed(decide(runs=RUNS + [ok_run("pr-changes", conclusion)])), {"checks"})
        self.assertEqual(failed(decide(runs=[run for run in RUNS if run["name"] != "web"])), {"checks"})

    def test_checks_count_the_advisory_ones_and_leave_out_the_job_itself(self):
        self.assertEqual(failed(decide(runs=RUNS + [ok_run("proto-kani", "failure")])), {"checks"})
        self.assertTrue(mr.eligible(decide(runs=RUNS + [{"name": OWN, "status": "in_progress", "conclusion": None}])))
        self.assertTrue(mr.eligible(decide(runs=RUNS + [ok_run("sbom", "skipped")])))

    def test_a_required_check_may_be_a_matrix_of_that_name(self):
        legs = [ok_run("rust (a)"), ok_run("rust (b)"), ok_run("web")] + RUNS[3:]
        self.assertTrue(mr.eligible(decide(runs=legs)))

    def test_mutants_are_asked_for_when_the_diff_has_a_rust_line(self):
        no_mutation = [run for run in RUNS if not run["name"].startswith("mutation")]
        self.assertEqual(failed(decide(runs=no_mutation)), {"mutants"})
        self.assertEqual(failed(decide(runs=no_mutation + [ok_run("mutation-rust (0/4)", "failure")])), {"mutants", "checks"})
        running = no_mutation + [{"name": "mutation-rust (0/4)", "status": "queued", "conclusion": None}]
        self.assertEqual(failed(decide(runs=running)), {"mutants", "checks"})
        self.assertEqual(failed(decide(runs=no_mutation + [ok_run("mutation-rust (0/4)", "skipped")])), {"mutants"})

    def test_a_diff_with_no_rust_line_needs_no_mutation_run(self):
        no_mutation = [run for run in RUNS if not run["name"].startswith("mutation")]
        files = [entry("web/src/a.test.ts", status="added")]
        self.assertTrue(mr.eligible(decide(files=files, runs=no_mutation)))

    def test_a_spec_side_path_keeps_its_reviewers_whatever_else_holds(self):
        for name in [
            ".github/workflows/ci.yml", ".github/machine-ready.json", "scripts/ci/machine_ready.py", "crates/agency-proto/src/envelope.rs",
            "crates/agency-adapters/src/client_api/owners.rs", "docs/protocol.md", "docs/glossary.md", "web/budget.json", "testdata/vectors.json",
            "spec/owner-changes/HeldOwnerChange.tla", "Cargo.toml", "scripts/check-words.sh",
        ]:
            with self.subTest(name):
                self.assertIn("paths", failed(decide(files=TEST_ONLY + [entry(name)])))

    def test_a_rename_out_of_a_spec_side_path_is_caught_by_its_old_name(self):
        moved = entry("crates/agency-core/tests/keys.rs", status="renamed", previous_filename="crates/agency-proto/tests/vectors.rs")
        self.assertIn("paths", failed(decide(files=[moved])))

    def test_a_diff_the_list_of_files_may_cut_is_not_eligible(self):
        many = [entry(f"crates/agency-core/tests/t{n}.rs") for n in range(mr.MOST_FILES)]
        self.assertIn("paths", failed(decide(files=many)))

    def test_the_spec_side_list_covers_the_config_and_the_scripts_that_decide(self):
        for name in [".github/machine-ready.json", "scripts/ci/machine_ready.py", "scripts/ci/machine_ready_run.py", ".github/workflows/machine-ready.yml"]:
            self.assertTrue(mr.matches(name, CONFIG["specSide"]), name)

    def test_the_spec_side_list_covers_both_protocol_crates(self):
        for name in ["crates/agency-proto/src/lib.rs", "crates/agency-client-protocol/src/lib.rs", "crates/agency-client-protocol/Cargo.toml"]:
            self.assertFalse(mr.eligible(decide(files=[entry(name, status="added", patch="+x")])), name)
            self.assertTrue(mr.matches(name, CONFIG["specSide"]), name)


class Shape(unittest.TestCase):
    def test_a_new_file_under_src_bin_is_a_program_cargo_builds_not_a_test(self):
        # Cargo makes every src/bin/*.rs of a package a binary (no package turns autobins off), and `cargo build --release -p agency-node` builds it
        # into the release, so a file there named like a test is code that runs, not a test (found by AgencyRed).
        for path in ("crates/agency-node/src/bin/tests.rs", "crates/agency-node/src/bin/load_tests.rs", "crates/agency-core/src/bin/tests.rs", "crates/agency-core/src/bin/deep/tests.rs"):
            with self.subTest(path=path):
                self.assertFalse(mr.eligible(decide(files=[entry(path, status="added", patch="+fn main() {}")])))

    def test_the_test_files_that_stay_test_files_are_still_test_only(self):
        for path in ("crates/agency-core/tests/new.rs", "crates/agency-core/src/units/tests.rs", "crates/agency-core/src/units/more_tests.rs", "web/src/talk/New.test.tsx"):
            with self.subTest(path=path):
                self.assertTrue(mr.eligible(decide(files=[entry(path, status="added", patch="+#[test]")])))

    def test_only_a_new_test_file_is_test_only(self):
        self.assertTrue(mr.eligible(decide(files=[entry("crates/agency-core/tests/new.rs", status="added", patch="+#[test]")])))

    def test_a_line_added_to_an_existing_test_can_turn_it_off_so_that_goes_to_a_reviewer(self):
        for name, line in [("ignore", "+#[ignore]"), ("cfg", "+#[cfg(any())]"), ("return", "+    return;"), ("skip", '+  it.skip("a", () => {')]:
            with self.subTest(name):
                files = [entry("crates/agency-core/tests/units.rs", patch=f"@@ -1 +1,2 @@\n context\n{line}\n")]
                self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_a_line_removed_from_an_existing_test_goes_to_a_reviewer_whatever_its_first_character(self):
        for line in ["-#[test]", "-#[should_panic]", "-#[ignore]", "-*counter += 1;", "-    assert_eq!(a, 1);", "-    # a python assert", "-//"]:
            with self.subTest(line):
                files = [entry("crates/agency-core/tests/units.rs", patch=f"@@ -1,2 +1 @@\n context\n{line}\n")]
                self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_a_test_that_is_removed_or_renamed_is_not_test_only(self):
        for status in ("removed", "renamed", "modified"):
            with self.subTest(status):
                self.assertEqual(failed(decide(files=[entry("crates/agency-core/tests/units.rs", status=status)])), {"shape"})

    def test_a_new_file_that_is_not_a_test_is_not_test_only(self):
        files = [entry("crates/agency-core/src/new.rs", status="added", patch="+fn a() {}")]
        self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_code_with_tests_is_neither_test_only_nor_a_refactor(self):
        self.assertEqual(failed(decide(files=REFACTOR + TEST_ONLY)), {"shape"})

    def test_a_test_file_inside_the_source_folders_is_a_test_file_for_a_refactor_too(self):
        files = [entry("crates/agency-core/src/funding_forecast/tests.rs", patch=REFACTOR[0]["patch"])]
        self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_a_refactor_that_names_a_test_or_an_assertion_goes_to_a_reviewer(self):
        for line in ["+    assert!(ok);", "-#[test]", "+    panic!(\"no\");"]:
            with self.subTest(line):
                files = [entry(INNER, patch=f"@@ -1 +1 @@\n{line}\n")]
                self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_a_refactor_is_only_for_the_listed_inner_modules(self):
        for name in [INNER, "crates/agency-core/src/funding_forecast.rs"]:
            with self.subTest(name):
                self.assertTrue(mr.eligible(decide(files=[entry(name, patch=REFACTOR[0]["patch"])])))

    def test_code_that_decides_who_may_do_what_is_not_an_inner_module_whatever_its_name(self):
        for name in ["crates/agency-core/src/decisions.rs", "crates/agency-adapters/src/server.rs", "crates/agency-core/src/unseen.rs",
                     "crates/agency-core/src/claims.rs", "crates/agency-core/src/seats.rs", "crates/agency-core/src/orgs/receive.rs",
                     "crates/agency-adapters/src/files.rs", "crates/agency-core/src/units.rs", "crates/agency-core/src/signed_decisions.rs",
                     "crates/agency-core/src/label_look.rs", "crates/agency-core/src/data_format.rs"]:
            with self.subTest(name):
                self.assertEqual(failed(decide(files=[entry(name, patch=REFACTOR[0]["patch"])])), {"shape"})

    def test_a_diff_that_only_deletes_lines_cannot_be_judged_by_a_mutant_so_it_goes_to_a_reviewer(self):
        only_deleted = entry(INNER, patch="@@ -1,3 +1 @@\n context\n-    if lookalike(a) { warn(a); }\n-    let b = 2;\n")
        self.assertEqual(failed(decide(files=[only_deleted])), {"shape"})
        with_added = entry(INNER, patch="@@ -1,2 +1,2 @@\n context\n-    let b = 2;\n+    let b = two();\n")
        self.assertTrue(mr.eligible(decide(files=[with_added])))

    def test_a_refactor_that_removes_renames_or_has_no_patch_to_read_goes_to_a_reviewer(self):
        for files in ([entry(INNER, status="removed", patch=REFACTOR[0]["patch"])], [entry(INNER, status="renamed", patch=REFACTOR[0]["patch"])],
                      [entry("web/src/a.ts", patch=REFACTOR[0]["patch"])], []):
            with self.subTest(files):
                self.assertEqual(failed(decide(files=files)), {"shape"})
        # Rust that cannot be read is also a change the mutation rule cannot see the lines of.
        self.assertEqual(failed(decide(files=[entry(INNER, patch=None)])), {"mutants", "shape"})

    def test_an_inner_module_is_never_spec_side_or_a_test(self):
        for name in CONFIG["innerModules"]:
            sample = name.replace("**", "model.rs")
            self.assertFalse(mr.matches(sample, CONFIG["specSide"]), name)
            self.assertFalse(mr.matches(sample, CONFIG["testFiles"]), name)


def added(*lines, first=1, before=()):
    """A patch that adds `lines` at line `first`, below the unchanged lines `before`."""
    body = "".join(f" {line}\n" for line in before) + "".join(f"+{line}\n" for line in lines)
    return f"@@ -{first},{len(before)} +{first},{len(before) + len(lines)} @@\n{body}"


def rust(patch, name=INNER, **more):
    return [entry(name, patch=patch, **more)]


def mutants_result(files):
    return mr.mutants(RUNS, files, CONFIG)


class LinesNoMutantIsMadeOf(unittest.TestCase):
    """The mutation run puts wrong only the lines cargo-mutants makes mutants of; a line it never mutates is a line no test is held to."""

    def test_a_line_added_with_no_such_mark_is_judged_by_the_mutation_run_alone(self):
        self.assertTrue(mr.eligible(decide(files=rust(added("let a = one();")))))

    def test_an_added_mark_that_skips_a_function_goes_to_a_reviewer(self):
        for mark in ["#[mutants::skip]", "#[::mutants::skip]", "#[mutants :: skip]", "#[cfg_attr(test, mutants::skip)]",
                     "#[cfg_attr(not(test), mutants::skip)]"]:
            with self.subTest(mark):
                self.assertEqual(failed(decide(files=rust(added(mark, "fn decide() {}")))), {"mutants"})

    def test_an_added_cfg_that_names_test_anywhere_goes_to_a_reviewer(self):
        for mark in ["#[cfg(any(test, not(test)))]", "#[cfg(all(test, unix))]", "#[cfg(not(test))]", "#![cfg(any(unix, test))]",
                     "#[ cfg ( any ( unix , test ) ) ]", "#[cfg(any(\n    unix,\n    test,\n))]"]:
            with self.subTest(mark):
                self.assertEqual(failed(decide(files=rust(added(*mark.split("\n"), "fn decide() {}")))), {"mutants"})

    def test_a_cfg_test_that_a_refactor_may_not_name_fails_both_rules(self):
        self.assertEqual(failed(decide(files=rust(added("#[cfg(test)]", "mod tests {}")))), {"mutants", "shape"})

    def test_a_cfg_that_does_not_name_test_is_left_to_the_mutation_run(self):
        for line in ['#[cfg(feature = "test-utils")]', "#[cfg(unix)]", "#[cfg_attr(test, derive(Debug))]", "#[cfg(any(unix, windows))]",
                     "#[cfg(testing)]", "#[cfg(not(attest))]", "let skipped = mutants::skipped(1);", "let contest = 1;", "let testing = cfg!(test);", "// the mutants run skips nothing here", "#[derive(Debug)]"]:
            with self.subTest(line):
                self.assertTrue(mr.eligible(decide(files=rust(added(line)))))

    def test_the_mark_is_read_in_the_lines_a_change_adds_to_an_attribute_that_was_there(self):
        patch = "@@ -7,3 +7,4 @@\n #[cfg(any(\n     unix,\n+    test,\n ))]\n"
        self.assertEqual(failed(decide(files=rust(patch))), {"mutants"})

    def test_only_added_lines_count_not_context_and_not_removed_lines(self):
        unchanged = " #[mutants::skip]\n #[cfg(any(test, unix))]\n"
        patch = f"@@ -1,4 +1,4 @@\n{unchanged}-    let b = 2;\n+    let b = two();\n"
        self.assertTrue(mr.eligible(decide(files=rust(patch))))
        self.assertTrue(mr.eligible(decide(files=rust("@@ -1,2 +1,1 @@\n-#[mutants::skip]\n-#[cfg(any(test, unix))]\n+let b = 3;\n"))))

    def test_a_mention_in_a_comment_or_a_string_is_read_as_the_mark_so_that_it_errs_to_the_reviewer(self):
        for line in ["// not #[mutants::skip], which would hide this", 'let hint = "mutants::skip";']:
            with self.subTest(line):
                self.assertEqual(failed(decide(files=rust(added(line, "let a = 1;")))), {"mutants"})

    def test_an_attribute_over_several_lines_is_named_on_one(self):
        result = mutants_result(rust(added("#[cfg(any(", "    unix,", "    test,", "))]")))
        self.assertIn("cfg(any( unix, test, ))", result.detail)

    def test_the_mark_is_read_in_every_hunk_of_a_patch(self):
        patch = added("let a = 1;") + added("#[mutants::skip]", first=40)
        self.assertEqual(failed(decide(files=rust(patch))), {"mutants"})

    def test_a_test_file_may_carry_them(self):
        patch = added("#[cfg(test)]", "#[mutants::skip]", "mod m {}")
        for name in ["crates/agency-core/tests/units.rs", "crates/agency-core/src/funding_forecast/tests.rs"]:
            with self.subTest(name):
                self.assertTrue(mr.eligible(decide(files=[entry(name, status="added", patch=patch)])))
        self.assertEqual(failed(decide(files=[entry("crates/agency-core/src/bin/tool.rs", status="added", patch=patch)])), {"mutants", "shape"})

    def test_a_file_that_is_not_rust_is_not_read_for_them(self):
        files = [entry("docs/mutants.md", patch=added("Put #[mutants::skip] on a function the tests cannot reach."))]
        self.assertEqual(mutants_result(files), mr.Result("mutants", True, "no Rust line in the diff"))

    def test_the_answer_names_the_file_and_the_line_of_each(self):
        patch = added("let a = 1;", "#[mutants::skip]", "fn b() {}", "#[cfg(test)]", first=10, before=["fn a() {"])
        result = mutants_result(rust(patch, name="crates/agency-core/src/a.rs"))
        self.assertFalse(result.ok)
        self.assertIn("crates/agency-core/src/a.rs:12 mutants::skip", result.detail)
        self.assertIn("crates/agency-core/src/a.rs:14 cfg(test)", result.detail)

    def test_a_removed_line_takes_no_number_in_the_new_file(self):
        patch = "@@ -3,3 +3,2 @@\n keep\n-removed\n+#[mutants::skip]\n"
        self.assertIn("crates/agency-core/src/funding_pick.rs:4 mutants::skip", mutants_result(rust(patch)).detail)

    def test_the_answer_names_at_most_three_and_says_how_many_more(self):
        detail = mutants_result(rust(added(*["#[mutants::skip]"] * 5))).detail
        self.assertIn("2 more", detail)
        self.assertIn(":3 mutants::skip", detail)
        self.assertNotIn(":4 mutants::skip", detail)

    def test_a_change_to_rust_with_no_patch_to_read_goes_to_a_reviewer(self):
        for status in ("added", "modified", "changed", "copied"):
            with self.subTest(status):
                self.assertFalse(mutants_result(rust(None, status=status)).ok)
        for status in ("removed", "renamed"):
            with self.subTest(status):
                self.assertTrue(mutants_result(rust(None, status=status)).ok)

    def test_the_mutation_legs_are_still_asked_for(self):
        no_mutation = [run for run in RUNS if not run["name"].startswith("mutation")]
        self.assertEqual(failed(decide(files=rust(added("let a = 1;")), runs=no_mutation)), {"mutants"})
        result = mr.mutants(no_mutation, rust(added("#[mutants::skip]")), CONFIG)
        self.assertIn("mutants::skip", result.detail)
        self.assertIn("the mutation run is not there", result.detail)


class FakeGh:
    def __init__(self, routes, sequences=None):
        self.routes, self.sequences, self.writes, self.asked = routes, sequences or {}, [], []

    def _answer(self, path):
        self.asked.append(path)
        if path in self.sequences and len(self.sequences[path]) > 1:
            return self.sequences[path].pop(0)
        if path in self.sequences:
            return self.sequences[path][0]
        if path not in self.routes:
            raise subprocess.CalledProcessError(1, ["gh", "api", path])
        return self.routes[path]

    def get(self, path):
        return self._answer(path)

    def pages(self, path, key=None):
        return self._answer(path)

    def write(self, method, path, fields=None):
        self.writes.append((method, path, fields))


def api_pr(**over):
    base = {"state": "open", "draft": False, "base": {"ref": "main"}, "head": {"sha": HEAD, "ref": "test/more", "repo": {"full_name": REPO}}, "labels": []}
    return {**base, **over}


def world(files=TEST_ONLY, runs=RUNS, labels=(), label_events=(), commit_at="2026-12-03T10:00:00Z", extra=None, default="main"):
    p = f"repos/{REPO}"
    routes = {
        p: {"default_branch": default},
        f"{p}/commits/{HEAD}/pulls?per_page=100": [{"number": 7, "state": "open", "head": {"sha": HEAD}}],
        f"{p}/pulls/7": api_pr(labels=[{"name": name} for name in labels]),
        f"{p}/contents/.github/machine-ready.json?ref={default}": {"content": base64.b64encode(json.dumps(CONFIG).encode()).decode()},
        f"{p}/pulls/7/files?per_page=100": files,
        f"{p}/commits/{HEAD}/check-runs?per_page=100": runs,
        f"{p}/rules/branches/{default}": [{"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": name} for name in REQUIRED]}}],
        f"{p}/issues/7/events?per_page=100": [
            {"event": "labeled", "label": {"name": "merge-ready"}, "created_at": at, "actor": {"login": by}} for at, by in label_events
        ],
        f"{p}/issues/7/comments?per_page=100": [],
        f"{p}/commits/{HEAD}": {"commit": {"committer": {"date": commit_at}}},
    }
    routes.update(extra or {})
    return routes


def kinds(gh):
    return [(method, path.split("/issues/7/")[-1]) for method, path, _ in gh.writes]


class Writes(unittest.TestCase):
    def go(self, routes, sequences=None):
        gh = FakeGh(routes, sequences)
        return gh, run.run(gh, REPO, HEAD, OWN)

    def test_an_eligible_pull_request_gets_the_label_and_one_comment_with_the_head_and_the_results(self):
        gh, report = self.go(world())
        self.assertEqual(kinds(gh), [("POST", "labels"), ("POST", "comments")])
        self.assertEqual(gh.writes[0][2], {"labels[]": "merge-ready"})
        body = gh.writes[1][2]["body"]
        self.assertIn(f"<!-- machine-ready {HEAD} -->", body)
        self.assertIn(HEAD[:8], body)
        for rule in ("candidate", "checks", "mutants", "paths", "shape"):
            self.assertIn(f"- passed - {rule}:", body)
        self.assertEqual(report, ["#7: label put on"])

    def test_the_comment_is_not_repeated_for_the_same_head(self):
        routes = world(extra={f"repos/{REPO}/issues/7/comments?per_page=100": [{"body": f"<!-- machine-ready {HEAD} -->\nearlier"}]})
        gh, _ = self.go(routes)
        self.assertEqual(kinds(gh), [("POST", "labels")])

    def test_a_pull_request_that_fails_one_rule_gets_nothing(self):
        for name, routes in [
            ("a failed check", world(runs=RUNS + [ok_run("web2", "failure")])),
            ("a spec-side file", world(files=TEST_ONLY + [entry(".github/workflows/ci.yml")])),
            ("a removed assertion", world(files=[entry("crates/agency-core/tests/units.rs", patch="@@ -1 +1 @@\n-assert!(a);\n")])),
            ("a fork", world(extra={f"repos/{REPO}/pulls/7": api_pr(head={"sha": HEAD, "ref": "x", "repo": {"full_name": "other/app"}})})),
            ("a draft", world(extra={f"repos/{REPO}/pulls/7": api_pr(draft=True)})),
            ("a hold", world(labels=["hold"])),
        ]:
            with self.subTest(name):
                gh, report = self.go(routes)
                self.assertEqual(gh.writes, [])
                self.assertIn("not eligible", report[0])

    def test_a_go_of_a_reviewer_on_this_head_is_left_alone(self):
        gh, report = self.go(world(labels=["merge-ready"], label_events=[("2026-12-03T10:05:00Z", "alice")]))
        self.assertEqual(gh.writes, [])
        self.assertEqual(report, ["#7: it already has a go on this head"])

    def test_a_label_older_than_the_head_is_put_on_again_so_that_it_is_newer(self):
        gh, _ = self.go(world(labels=["merge-ready"], label_events=[("2026-12-03T09:00:00Z", "alice")]))
        self.assertEqual(kinds(gh), [("DELETE", "labels/merge-ready"), ("POST", "labels"), ("POST", "comments")])

    def test_the_label_the_machine_put_on_is_taken_off_when_the_pull_request_stops_being_eligible(self):
        routes = world(labels=["merge-ready"], label_events=[("2026-12-03T10:05:00Z", "github-actions[bot]")],
                       files=TEST_ONLY + [entry("docs/protocol.md")])
        gh, report = self.go(routes)
        self.assertEqual(kinds(gh), [("DELETE", "labels/merge-ready"), ("POST", "comments")])
        self.assertIn(f"<!-- machine-ready-off {HEAD} -->", gh.writes[1][2]["body"])
        self.assertIn("- NOT passed - paths:", gh.writes[1][2]["body"])
        self.assertEqual(report, ["#7: label taken off"])

    def test_the_label_of_a_reviewer_is_never_taken_off_by_the_machine(self):
        routes = world(labels=["merge-ready"], label_events=[("2026-12-03T10:05:00Z", "alice")], files=TEST_ONLY + [entry("docs/protocol.md")])
        gh, _ = self.go(routes)
        self.assertEqual(gh.writes, [])

    def test_a_head_that_moved_while_it_was_read_gets_nothing(self):
        pr_path = f"repos/{REPO}/pulls/7"
        moved = api_pr(head={"sha": "b" * 40, "ref": "test/more", "repo": {"full_name": REPO}})
        gh, _ = self.go(world(), sequences={pr_path: [api_pr(), api_pr(), moved]})
        self.assertEqual(gh.writes, [])

    def test_a_hold_put_on_while_it_was_read_gets_nothing(self):
        pr_path = f"repos/{REPO}/pulls/7"
        gh, _ = self.go(world(), sequences={pr_path: [api_pr(), api_pr(), api_pr(labels=[{"name": "hold"}])]})
        self.assertEqual(gh.writes, [])

    def test_a_run_of_another_head_than_the_pull_requests_does_nothing(self):
        stale = world(extra={f"repos/{REPO}/pulls/7": api_pr(head={"sha": "b" * 40, "ref": "x", "repo": {"full_name": REPO}})})
        gh, report = self.go(stale)
        self.assertEqual(gh.writes, [])
        self.assertEqual(report, ["#7: a newer head has its own run"])

    def test_an_answer_that_cannot_be_read_puts_nothing_on(self):
        routes = world()
        del routes[f"repos/{REPO}/commits/{HEAD}/check-runs?per_page=100"]
        gh = FakeGh(routes)
        with self.assertRaises(subprocess.CalledProcessError):
            run.run(gh, REPO, HEAD, OWN)
        self.assertEqual(gh.writes, [])

    def test_a_pull_request_that_only_holds_this_commit_in_its_history_is_not_this_runs(self):
        other = {"number": 7, "state": "open", "head": {"sha": "b" * 40}}
        gh, report = self.go(world(extra={f"repos/{REPO}/commits/{HEAD}/pulls?per_page=100": [other]}))
        self.assertEqual((gh.writes, report), ([], ["no open pull request has this head"]))

    def test_only_the_events_of_the_merge_ready_label_say_when_it_was_put_on(self):
        events = [("2026-12-03T09:00:00Z", "alice")]
        other = {"event": "labeled", "label": {"name": "area:ci"}, "created_at": "2026-12-03T10:30:00Z", "actor": {"login": "alice"}}
        routes = world(labels=["merge-ready"], label_events=events)
        routes[f"repos/{REPO}/issues/7/events?per_page=100"].append(other)
        gh, _ = self.go(routes)
        self.assertEqual(kinds(gh)[:2], [("DELETE", "labels/merge-ready"), ("POST", "labels")])

    def test_the_configuration_and_the_ruleset_are_read_at_the_default_branch_never_at_the_pull_requests_base(self):
        gh, report = self.go(world(extra={f"repos/{REPO}/pulls/7": api_pr(base={"ref": "feature"})}))
        self.assertEqual(gh.writes, [])
        self.assertIn("candidate: it is not for main", report[0])
        for path in gh.asked:
            if "/contents/" in path or "/rules/" in path:
                self.assertNotIn("feature", path)
                self.assertTrue(path.endswith("main"), path)

    def test_a_default_branch_with_another_name_is_where_the_configuration_is_read(self):
        gh, report = self.go(world(default="trunk", extra={f"repos/{REPO}/pulls/7": api_pr(base={"ref": "trunk"})}))
        self.assertEqual(report, ["#7: label put on"])
        self.assertIn(f"repos/{REPO}/contents/.github/machine-ready.json?ref=trunk", gh.asked)
        self.assertIn(f"repos/{REPO}/rules/branches/trunk", gh.asked)

    def test_a_head_with_no_open_pull_request_does_nothing(self):
        routes = world(extra={f"repos/{REPO}/commits/{HEAD}/pulls?per_page=100": [{"number": 7, "state": "closed", "head": {"sha": HEAD}}]})
        gh, report = self.go(routes)
        self.assertEqual((gh.writes, report), ([], ["no open pull request has this head"]))


class Workflow(unittest.TestCase):
    @staticmethod
    def workflows():
        for path in sorted((ROOT / ".github" / "workflows").glob("*.yml")):
            document = yaml.safe_load(path.read_text())
            yield path, document, document.get(True, document.get("on"))

    def test_every_workflow_that_runs_on_pull_requests_is_listened_to(self):
        listened = set(yaml.safe_load((ROOT / ".github/workflows/machine-ready.yml").read_text())[True]["workflow_run"]["workflows"])
        wanted = set()
        for _, document, triggers in self.workflows():
            names = triggers if isinstance(triggers, (dict, list)) else [triggers]
            if "pull_request" in names and document["name"] != "machine-ready":
                wanted.add(document["name"])
        self.assertEqual(wanted - listened, set(), "a workflow on pull requests is not in machine-ready.yml's list")
        self.assertEqual(listened - wanted, set(), "machine-ready.yml listens to a workflow that does not run on pull requests, or to itself")

    def test_the_workflow_reads_through_the_api_and_has_the_permissions_it_needs_and_no_more(self):
        document = yaml.safe_load((ROOT / ".github/workflows/machine-ready.yml").read_text())
        triggers = document[True]
        self.assertEqual(set(triggers), {"workflow_run"})
        self.assertEqual(triggers["workflow_run"]["types"], ["completed"])
        self.assertEqual(document["permissions"], {})
        job = document["jobs"]["machine-ready"]
        self.assertEqual(job["permissions"], {"contents": "read", "checks": "read", "pull-requests": "write"})
        self.assertNotIn("if", job, "a condition on the event's words skipped a run once (#1722)")
        for step in job["steps"]:
            self.assertNotIn("${{", step.get("run", ""), "a value of the event in a script's text")
            if "actions/checkout" in step.get("uses", ""):
                self.assertEqual(step["with"], {"persist-credentials": False})
                self.assertNotIn("ref", step["with"], "the default branch is the code of the decision")
        self.assertEqual(job["steps"][-1]["env"]["HEAD_SHA"], "${{ github.event.workflow_run.head_sha }}")

    def test_the_mutation_run_ends_red_on_a_survivor_which_condition_two_reads(self):
        text = (ROOT / ".github/workflows/mutation-rust.yml").read_text()
        self.assertIn("MUTANTS_BLOCKING: 1", text)


if __name__ == "__main__":
    unittest.main()
