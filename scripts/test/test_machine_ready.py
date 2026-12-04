"""Tests of scripts/ci/machine_ready.py (what it decides) and machine_ready_run.py (what it writes), with the API stood in by a fake.

    python3 -m unittest discover -s scripts/test -p 'test_machine_ready.py'
"""
import base64
import json
import pathlib
import re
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

    def test_a_leg_that_left_mutants_unjudged_is_green_but_not_a_judged_one(self):
        late = {**ok_run("mutation-rust (0/4)"), "not_judged": "2 of 3"}
        runs = [run for run in RUNS if run["name"] != "mutation-rust (0/4)"] + [late]
        self.assertEqual(failed(decide(runs=runs)), {"mutants"})
        self.assertIn("not judged in time: mutation-rust (0/4) (2 of 3)", decide(runs=runs)[2].detail)
        self.assertNotIn("not green", decide(runs=runs)[2].detail)
        clean = [{**run, "not_judged": None} if run["name"].startswith("mutation") else run for run in RUNS]
        self.assertTrue(mr.eligible(decide(runs=clean)))

    def test_a_leg_that_is_red_and_one_that_left_mutants_are_both_named(self):
        runs = [ok_run("rust"), ok_run("web"), ok_run("mutation-rust (0/4)", "failure"), {**ok_run("mutation-rust (1/4)"), "not_judged": "all"}]
        detail = decide(runs=runs)[2].detail
        self.assertIn("not green: mutation-rust (0/4)", detail)
        self.assertIn("not judged in time: mutation-rust (1/4) (all)", detail)

    def test_the_warning_of_a_leg_says_how_many_mutants_it_left(self):
        title = mr.NOT_JUDGED_TITLE
        self.assertEqual(mr.not_judged([{"title": title, "message": "2 of 3 mutants of shard 0/6 were not judged in 20 minutes"}]), "2 of 3")
        self.assertEqual(mr.not_judged([{"title": title, "message": "none of the mutants of shard 0/6 was judged in 20 minutes"}]), "all")
        self.assertEqual(mr.not_judged([{"title": title}]), "all")
        self.assertEqual(mr.not_judged([{"title": "Process completed", "message": "2 of 3 mutants"}]), None)
        self.assertEqual(mr.not_judged([]), None)
        self.assertEqual(mr.not_judged([{"title": "", "message": "x"}, {"title": title, "message": "1 of 2 mutants"}]), "1 of 2")

    def test_the_title_of_the_warning_is_the_one_the_script_writes(self):
        script = (ROOT / "scripts" / "ci" / "mutants-in-diff.sh").read_text()
        self.assertIn(f"::warning title={mr.NOT_JUDGED_TITLE}::", script)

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
        for line in ["+    assert!(ok);", "-#[test]", "+    panic!(\"no\");", "+#[cfg(test)]"]:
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
                      [entry(INNER, patch=None)], [entry("web/src/a.ts", patch=REFACTOR[0]["patch"])], []):
            with self.subTest(files):
                self.assertEqual(failed(decide(files=files)), {"shape"})

    def test_an_inner_module_is_never_spec_side_or_a_test(self):
        for name in CONFIG["innerModules"]:
            sample = name.replace("**", "model.rs")
            self.assertFalse(mr.matches(sample, CONFIG["specSide"]), name)
            self.assertFalse(mr.matches(sample, CONFIG["testFiles"]), name)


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


class StopsAfter(FakeGh):
    """A run that is cancelled once it has made this many writes."""

    def __init__(self, routes, writes_allowed):
        super().__init__(routes)
        self.writes_allowed = writes_allowed

    def write(self, method, path, fields=None):
        if len(self.writes) >= self.writes_allowed:
            raise KeyboardInterrupt
        super().write(method, path, fields)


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


class LegsThatLeftMutants(unittest.TestCase):
    """A leg that is green with a warning of mutants not judged: its annotations are read, and only for such a leg."""

    @staticmethod
    def leg(name, id_, annotations, conclusion="success"):
        return {"name": name, "id": id_, "status": "completed", "conclusion": conclusion, "output": {"annotations_count": annotations}}

    def go(self, runs, annotated):
        routes = world(runs=runs, extra={f"repos/{REPO}/check-runs/{id_}/annotations?per_page=100": answer for id_, answer in annotated.items()})
        gh = FakeGh(routes)
        return gh, run.evaluate(gh, REPO, 7, HEAD, OWN)

    def test_a_green_leg_with_the_warning_keeps_the_label_off_and_says_how_many(self):
        runs = [ok_run("rust"), ok_run("web"), self.leg("mutation-rust (0/4)", 11, 1), self.leg("mutation-rust (1/4)", 12, 0)]
        warning = [{"title": mr.NOT_JUDGED_TITLE, "message": "2 of 3 mutants of shard 0/4 were not judged in 20 minutes"}]
        gh, report = self.go(runs, {11: warning})
        self.assertIn("not judged in time: mutation-rust (0/4) (2 of 3)", report)
        self.assertEqual(gh.writes, [])
        self.assertNotIn(f"repos/{REPO}/check-runs/12/annotations?per_page=100", gh.asked)

    def test_only_a_green_leg_of_the_mutation_run_that_has_annotations_is_asked_about(self):
        runs = [self.leg("rust", 1, 3), self.leg("mutation-rust (0/4)", 2, 1, "failure"), self.leg("mutation-rust (1/4)", 3, 0),
                self.leg("mutation-rust / plan", 4, 2)]
        gh, _ = self.go(runs, {})
        self.assertEqual([path for path in gh.asked if "annotations" in path], [])

    def test_a_leg_whose_annotations_say_nothing_of_mutants_is_a_judged_one(self):
        runs = [ok_run("rust"), ok_run("web"), self.leg("mutation-rust (0/4)", 21, 1)]
        gh, report = self.go(runs, {21: [{"title": "", "message": "a notice"}]})
        self.assertEqual(report, "label put on")
        self.assertEqual(kinds(gh), [("POST", "comments"), ("POST", "labels")])


class Writes(unittest.TestCase):
    def go(self, routes, sequences=None):
        gh = FakeGh(routes, sequences)
        return gh, run.run(gh, REPO, HEAD, OWN)

    def test_an_eligible_pull_request_gets_the_label_and_one_comment_with_the_head_and_the_results(self):
        gh, report = self.go(world())
        self.assertEqual(kinds(gh), [("POST", "comments"), ("POST", "labels")])
        self.assertEqual(gh.writes[1][2], {"labels[]": "merge-ready"})
        body = gh.writes[0][2]["body"]
        self.assertIn(f"<!-- machine-ready {HEAD} -->", body)
        self.assertIn(HEAD[:8], body)
        for rule in ("candidate", "checks", "mutants", "paths", "shape"):
            self.assertIn(f"- passed - {rule}:", body)
        self.assertEqual(report, ["#7: label put on"])

    def test_the_comment_is_not_repeated_for_the_same_head(self):
        routes = world(extra={f"repos/{REPO}/issues/7/comments?per_page=100": [{"body": f"<!-- machine-ready {HEAD} -->\nearlier"}]})
        gh, _ = self.go(routes)
        self.assertEqual(kinds(gh), [("POST", "labels")])

    def test_a_run_stopped_after_any_write_leaves_no_label_without_the_comment_and_the_next_run_finishes(self):
        for label_on, expected in ((False, [("POST", "comments"), ("POST", "labels")]), (True, [("POST", "comments"), ("DELETE", "labels/merge-ready"), ("POST", "labels")])):
            for stop_after in range(1, len(expected)):
                with self.subTest(label_on=label_on, stopped_after=stop_after):
                    stopped = StopsAfter(world(labels=["merge-ready"] if label_on else [], label_events=[("2026-12-03T09:00:00Z", "alice")] if label_on else []), stop_after)
                    with self.assertRaises(KeyboardInterrupt):
                        run.run(stopped, REPO, HEAD, OWN)
                    label_written = [path for method, path, _ in stopped.writes if path.endswith("/labels") or "/labels/" in path]
                    comment_written = [path for _, path, _ in stopped.writes if path.endswith("/comments")]
                    self.assertTrue(comment_written or not label_written, "a label written before the comment that names the head")
                    leftover = world(labels=["merge-ready"] if label_on else [], label_events=[("2026-12-03T09:00:00Z", "alice")] if label_on else [],
                                     extra={f"repos/{REPO}/issues/7/comments?per_page=100": [{"body": f"<!-- machine-ready {HEAD} -->\nstopped"}]})
                    gh, _ = self.go(leftover)
                    self.assertEqual(kinds(gh)[-1], ("POST", "labels"), "the next run puts the label on")

    def test_a_run_of_an_old_head_leaves_the_label_of_the_new_head_alone(self):
        # The pull request gets a new head between the first read of the run and the read that settles it, and the old head fails a check.
        new = "b" * 40
        routes = world(runs=RUNS + [ok_run("web2", "failure")], labels=["merge-ready"], label_events=[("2026-12-03T11:00:00Z", run.BOT)])
        moved = api_pr(head={"sha": new, "ref": "test/more", "repo": {"full_name": REPO}}, labels=[{"name": "merge-ready"}])
        first = api_pr(labels=[])
        gh = FakeGh(routes, sequences={f"repos/{REPO}/pulls/7": [first, moved]})
        report = run.run(gh, REPO, HEAD, OWN)
        self.assertEqual((gh.writes, report), ([], ["#7: a newer head has its own run"]))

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
        self.assertEqual(kinds(gh), [("POST", "comments"), ("DELETE", "labels/merge-ready"), ("POST", "labels")])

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
        self.assertEqual(kinds(gh)[1:], [("DELETE", "labels/merge-ready"), ("POST", "labels")])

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
        for step in job["steps"]:
            self.assertNotIn("${{", step.get("run", ""), "a value of the event in a script's text")
            if "actions/checkout" in step.get("uses", ""):
                self.assertEqual(step["with"], {"persist-credentials": False})
                self.assertNotIn("ref", step["with"], "the default branch is the code of the decision")
        self.assertEqual(job["steps"][-1]["env"]["HEAD_SHA"], "${{ github.event.workflow_run.head_sha }}")

    def test_only_the_runs_of_a_push_a_merge_group_and_a_schedule_are_left_out_and_any_other_event_is_decided_from_the_api(self):
        # A condition on the event's words skipped a run once (#1722): this one names the three events that have no pull request, and nothing else.
        condition = yaml.safe_load((ROOT / ".github/workflows/machine-ready.yml").read_text())["jobs"]["machine-ready"]["if"]
        match = re.fullmatch(r"\$\{\{ !contains\(fromJSON\('(\[.*\])'\), github\.event\.workflow_run\.event\) \}\}", condition)
        self.assertIsNotNone(match, condition)
        self.assertEqual(sorted(json.loads(match.group(1))), ["merge_group", "push", "schedule"])

    def test_a_later_run_for_a_head_cancels_the_earlier_one_which_is_why_the_comment_is_written_before_the_label(self):
        document = yaml.safe_load((ROOT / ".github/workflows/machine-ready.yml").read_text())
        self.assertEqual(document["concurrency"], {"group": "machine-ready-${{ github.event.workflow_run.head_sha }}", "cancel-in-progress": True})
        source = (ROOT / "scripts/ci/machine_ready_run.py").read_text()
        give = source[source.index("def give("):source.index("def settle(")]
        self.assertLess(give.index("comment(gh,"), give.index('gh.write("POST"'), "the comment names the head before any label write, for a run that is cancelled between them")
        self.assertLess(give.index("comment(gh,"), give.index('gh.write("DELETE"'))

    def test_the_mutation_run_ends_red_on_a_survivor_which_condition_two_reads(self):
        jobs = yaml.safe_load((ROOT / ".github/workflows/mutation-rust.yml").read_text())["jobs"]
        for name in ("mutation-rust", "client-protocol"):
            step = next(step for step in jobs[name]["steps"] if "mutants-in-diff.sh" in step.get("run", ""))
            self.assertEqual(step["env"]["MUTANTS_BLOCKING"], 1, f"the {name} job's run is the one whose red a survivor makes")


if __name__ == "__main__":
    unittest.main()
