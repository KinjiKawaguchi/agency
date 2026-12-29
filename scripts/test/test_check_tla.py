"""scripts/ci/check_tla.py: the model check fails when an invariant the breaks show to be live is not checked on the model itself, for each model."""

import contextlib
import importlib.util
import io
import json
import pathlib
import re
import sys
import tempfile
import threading
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("check_tla", ROOT / "scripts" / "ci" / "check_tla.py")
check_tla = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_tla)


def fake_lower(source, name, _home):
    """The compiler of a model in Quint as the checks see it: a module that holds the source, so that an edited source is another module."""
    return f"---- MODULE {name} ----\n{source}\n====\n"


COUNTED = "12 states generated, 10 distinct states found, 0 states left on queue.\n"


def failures(printed):
    """The lines of what the script printed that say it failed, as a reader of the log finds them."""
    return [line for line in printed.splitlines() if line.startswith("FAILED:")]


def fake_tlc(_jar, _workers, _name, _module, config):
    """TLC as the script reads it: no error with everything checked, and each break's counterexample when one invariant
    or one property is."""
    head, invariants, properties = check_tla.read_config_text(config)
    if len(invariants) + len(properties) != 1:
        return "Model checking completed. No error has been found.\n" + COUNTED
    if properties:
        return "Error: Temporal properties were violated.\n" + COUNTED
    return f"Error: Invariant {invariants[0]} is violated.\n" + COUNTED


class AnInvariantLeftOutOfTheConfig(unittest.TestCase):
    def run_with_config(self, config, edit, edit_breaks=lambda breaks: breaks):
        """Runs the script on a copy of every model, with `edit` applied to the configuration `config` (its name) and
        `edit_breaks` to its breaks; gives what it returned and the lines that say it failed. What it prints is kept here,
        not written to the log of the tests: the counterexamples of the breaks and the failures the tests cause on purpose
        would read there as the cause of a red run."""
        with tempfile.TemporaryDirectory() as work:
            root = pathlib.Path(work)
            for directory, module, other in check_tla.MODELS:
                source = check_tla.SPEC_ROOT / directory
                place = root / directory
                place.mkdir(parents=True, exist_ok=True)
                extension = "qnt" if (source / f"{module}.qnt").exists() else "tla"
                (place / f"{module}.{extension}").write_text((source / f"{module}.{extension}").read_text())
                breaks_file = "breaks.json" if other == module else f"{other}.breaks.json"
                breaks = json.loads((source / breaks_file).read_text())
                text = (source / f"{other}.cfg").read_text()
                is_edited = other == config
                (place / breaks_file).write_text(json.dumps(edit_breaks(breaks) if is_edited else breaks))
                (place / f"{other}.cfg").write_text(edit(text) if is_edited else text)
            with mock.patch.object(check_tla, "SPEC_ROOT", root), \
                 mock.patch.object(check_tla, "tools", lambda path: path), \
                 mock.patch.object(check_tla, "tlc", fake_tlc), \
                 mock.patch.object(check_tla.lowering, "lower", fake_lower), \
                 mock.patch.object(check_tla, "vendored_problems", lambda _home: []), \
                 mock.patch.object(sys, "argv", ["check_tla.py"]), \
                 contextlib.redirect_stdout(io.StringIO()) as printed:
                result = check_tla.main()
            return result, failures(printed.getvalue())

    def test_every_configuration_of_spec_is_checked(self):
        # A model left out of MODELS is never run, and its absence reads as a pass (spec/desktop-deciding was one for months).
        listed = {check_tla.SPEC_ROOT / directory / f"{config}.cfg" for directory, _, config in check_tla.MODELS}
        found = set(check_tla.SPEC_ROOT.glob("**/*.cfg"))
        self.assertEqual(found - listed, set(), "a configuration under spec/ that check_tla.py MODELS does not list")
        self.assertEqual(listed - found, set(), "a line of MODELS that names no configuration under spec/")

    def test_the_configs_as_they_are_pass(self):
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text), (0, []))

    def test_an_invariant_a_break_names_but_the_config_does_not_check_fails(self):
        # Every break still finds its counterexample (it is run with its own invariant), so only the script can see that
        # the model itself was checked without AppliedOnce.
        result, failed = self.run_with_config("HeldOwnerChange", lambda text: text.replace("    AppliedOnce\n", ""))
        self.assertEqual(result, 1)
        self.assertEqual(len(failed), 1, failed)
        self.assertIn("names AppliedOnce, which HeldOwnerChange.cfg does not check", failed[0])

    def test_an_invariant_the_config_checks_but_no_break_shows_to_be_live_fails(self):
        # The model passes and every break left finds its counterexample, so only the script can see that nothing
        # shows RecheckedAtSigning can fail.
        without = lambda breaks: [one for one in breaks if one["invariant"] != "RecheckedAtSigning"]
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text, without),
                         (1, ["FAILED: HeldOwnerChange: HeldOwnerChange.cfg checks RecheckedAtSigning, which no break shows to be live"]))

    def test_the_claim_model_is_checked_the_same_way(self):
        self.assertEqual(self.run_with_config("ClaimLifecycle", lambda text: text), (0, []))
        result, failed = self.run_with_config("ClaimLifecycle", lambda text: text.replace("    NothingSignedAfterTheEnd\n", ""))
        self.assertEqual(result, 1)
        self.assertTrue(failed, "no failure is printed")
        self.assertTrue(all("NothingSignedAfterTheEnd, which ClaimLifecycle.cfg does not check" in line for line in failed), failed)
        without = lambda breaks: [one for one in breaks if one["invariant"] != "MemberIsMarked"]
        self.assertEqual(self.run_with_config("ClaimLifecycle", lambda text: text, without),
                         (1, ["FAILED: ClaimLifecycle: ClaimLifecycle.cfg checks MemberIsMarked, which no break shows to be live"]))

    def test_a_property_is_checked_and_needs_a_break_like_an_invariant(self):
        self.assertEqual(self.run_with_config("ClaimLifecycleLive", lambda text: text), (0, []))
        no_property = lambda text: text.replace("PROPERTY\n    CutMemberIsMarkedInTheEnd\n\n", "")
        result, failed = self.run_with_config("ClaimLifecycleLive", no_property)
        self.assertEqual(result, 1)
        self.assertTrue(failed, "no failure is printed")
        # Each break of the property says the configuration no longer checks it (the model then fails too, with its one invariant left).
        unchecked = [line for line in failed if "names CutMemberIsMarkedInTheEnd, which ClaimLifecycleLive.cfg does not check" in line]
        self.assertTrue(unchecked, failed)
        without = lambda breaks: [one for one in breaks if one.get("property") != "CutMemberIsMarkedInTheEnd"]
        self.assertEqual(
            self.run_with_config("ClaimLifecycleLive", lambda text: text, without),
            (1, ["FAILED: ClaimLifecycleLive: ClaimLifecycleLive.cfg checks CutMemberIsMarkedInTheEnd, which no break shows to be live"]))

    def test_a_break_is_caught_by_the_kind_of_counterexample_it_names(self):
        none = "Model checking completed. No error has been found.\n"
        liveness = "Error: Temporal properties were violated.\n"
        self.assertFalse(check_tla.is_caught({"property": "P"}, none))
        self.assertTrue(check_tla.is_caught({"property": "P"}, liveness))
        self.assertFalse(check_tla.is_caught({"invariant": "I"}, liveness))
        self.assertTrue(check_tla.is_caught({"invariant": "I"}, "Error: Invariant I is violated.\n"))
        action = "Error: Action property P is violated.\n"
        self.assertTrue(check_tla.is_caught({"property": "P"}, action))
        self.assertFalse(check_tla.is_caught({"property": "Q"}, action))
        self.assertFalse(check_tla.is_caught({"invariant": "P"}, action))

    def run_recorded(self, answer, arguments=()):
        """Runs the script (with `arguments`) on the models as they are, with a TLC that records what it was asked and
        answers with `answer(config)`; gives what it returned, what it printed and the configurations it was asked about."""
        asked = []
        lock = threading.Lock()

        def recording_tlc(jar, workers, name, module, config):
            with lock:
                asked.append((name, module, config))
            return answer(config)

        with mock.patch.object(check_tla, "tools", lambda path: path), \
             mock.patch.object(check_tla, "tlc", recording_tlc), \
             mock.patch.object(check_tla.lowering, "lower", fake_lower), \
             mock.patch.object(check_tla, "vendored_problems", lambda _home: []), \
             mock.patch.object(sys, "argv", ["check_tla.py", *arguments]), \
             contextlib.redirect_stdout(io.StringIO()) as printed:
            result = check_tla.main()
        return result, printed.getvalue(), asked

    def test_every_configuration_and_every_break_runs_once(self):
        expected = 0
        for directory, module, config in check_tla.MODELS:
            breaks_file = "breaks.json" if config == module else f"{config}.breaks.json"
            expected += 1 + len(json.loads((check_tla.SPEC_ROOT / directory / breaks_file).read_text()))
        result, _, asked = self.run_recorded(lambda config: fake_tlc(None, 0, "", "", config))
        self.assertEqual(result, 0)
        self.assertEqual(len(asked), expected)
        self.assertEqual(len(set(asked)), expected, "no run is the same as another")

    def test_a_break_that_is_not_caught_fails_however_many_run_at_once(self):
        def answer(config):
            _, invariants, properties = check_tla.read_config_text(config)
            if invariants == ["AppliedOnce"]:
                return "Model checking completed. No error has been found.\n" + COUNTED
            return fake_tlc(None, 0, "", "", config)

        result, printed, _ = self.run_recorded(answer)
        self.assertEqual(result, 1)
        self.assertEqual(printed.count("FAILED:"), 1)
        self.assertIn("TLC found no counterexample to AppliedOnce", printed)

    def test_a_model_with_an_error_fails(self):
        result, printed, _ = self.run_recorded(lambda config: "Error: Invariant TypeOK is violated.\n" + COUNTED)
        self.assertEqual(result, 1)
        self.assertIn("HeldOwnerChange: the model", printed)

    NOT_PARSED = ("Parsing file /tmp/x/ClaimLifecycle.tla\nParsing file /tmp/TLC.tla\nLexical error at line 122, column 64.  Encountered: <EOF> after : \"\"\n\n"
                  "Fatal errors while parsing TLA+ spec in file ClaimLifecycle\n\nError: Parsing or semantic analysis failed.\n")

    def test_a_run_that_checked_nothing_is_no_verdict_on_a_break_or_the_model(self):
        # TLC could not parse its input: it found no state, so it neither found a counterexample nor missed one.
        def break_not_parsed(config):
            _, invariants, _ = check_tla.read_config_text(config)
            return self.NOT_PARSED if invariants == ["AppliedOnce"] else fake_tlc(None, 0, "", "", config)

        result, printed, _ = self.run_recorded(break_not_parsed)
        self.assertEqual(result, 1)
        self.assertEqual(printed.count("FAILED:"), 1)
        self.assertIn("TLC did not run: Lexical error at line 122", printed)
        self.assertNotIn("TLC found no counterexample", printed)

        result, printed, _ = self.run_recorded(lambda config: self.NOT_PARSED)
        self.assertEqual(result, 1)
        self.assertIn("HeldOwnerChange: the model: TLC did not run", printed)
        self.assertNotIn("TLC found no counterexample", printed)

    def test_what_a_run_that_did_not_run_says(self):
        self.assertIsNone(check_tla.did_not_run("Model checking completed.\n" + COUNTED))
        self.assertIsNone(check_tla.did_not_run("Error: Invariant I is violated.\n" + COUNTED))
        self.assertEqual(check_tla.did_not_run(self.NOT_PARSED), "Lexical error at line 122, column 64.  Encountered: <EOF> after : \"\"")
        self.assertEqual(check_tla.did_not_run("Error: Could not find or load main class tlc2.TLC\n"), "Error: Could not find or load main class tlc2.TLC")
        self.assertEqual(check_tla.did_not_run(""), "no output")
        self.assertEqual(check_tla.did_not_run("something odd\n"), "something odd")

    def test_each_run_of_tlc_has_a_temporary_directory_of_its_own(self):
        # TLC writes the standard modules into java.io.tmpdir and reads them back: runs that share it read what another half wrote.
        asked = []

        def recording_run(command, **kwargs):
            asked.append((command, kwargs["cwd"]))
            return mock.Mock(stdout="", stderr="")

        with mock.patch.object(check_tla.subprocess, "run", recording_run):
            for _ in range(2):
                check_tla.tlc(pathlib.Path("tla2tools.jar"), 1, "M", "---- MODULE M ----\n====\n", "SPECIFICATION Spec\n")
        tmpdirs = [next(arg for arg in command if arg.startswith("-Djava.io.tmpdir=")) for command, _ in asked]
        self.assertEqual(len(set(tmpdirs)), 2, "the two runs share a temporary directory")
        for (command, cwd), arg in zip(asked, tmpdirs):
            self.assertEqual(pathlib.Path(arg.split("=", 1)[1]).parent, pathlib.Path(cwd), "inside the directory of the run")

    def test_symmetry_is_only_where_no_property_is_checked(self):
        # TLC's check of a property is not sound with symmetry: a configuration that checks one must not have it.
        for directory, module, config in check_tla.MODELS:
            text = (check_tla.SPEC_ROOT / directory / f"{config}.cfg").read_text()
            _, _, properties = check_tla.read_config_text(text)
            if properties:
                self.assertNotIn("SYMMETRY", text, config)

    def test_type_ok_needs_no_break(self):
        # A model in Quint is typed by Quint, so it has no TypeOK to check.
        for directory, module, config in check_tla.MODELS:
            if not (check_tla.SPEC_ROOT / directory / f"{module}.qnt").exists():
                self.assertIn("TypeOK", (check_tla.SPEC_ROOT / directory / f"{config}.cfg").read_text())
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text), (0, []))

    def test_a_model_in_quint_is_checked_through_its_compiled_module(self):
        _, _, asked = self.run_recorded(lambda config: fake_tlc(None, 0, "", "", config))
        seat_links = [module for name, module, _ in asked if name == "SeatLinks"]
        self.assertTrue(seat_links, "the model in Quint is not run")
        self.assertTrue(all(module.startswith("---- MODULE SeatLinks ----") for module in seat_links))
        # A break edits the Quint, which is compiled again: the module of a break is not the model's.
        self.assertGreater(len(set(seat_links)), 1)

    def test_a_break_of_a_model_in_quint_whose_edit_does_not_match_fails(self):
        stale = lambda breaks: [{**breaks[0], "edits": [["no such text", "other"]]}] + breaks[1:]
        result, failed = self.run_with_config("SeatLinks", lambda text: text, stale)
        self.assertEqual(result, 1)
        self.assertEqual(len(failed), 1, failed)
        self.assertIn("SeatLinks: break", failed[0])
        self.assertIn("its edit no longer matches the model", failed[0])

    def test_a_break_of_a_model_in_quint_that_does_not_compile_fails_and_the_model_still_runs(self):
        def refusing_a_broken_source(source, name, _home):
            if "Gone" in source:
                raise check_tla.lowering.LoweringError("quint compile failed for the broken source")
            return fake_lower(source, name, _home)

        broken = {"invariant": "NoLiveLinkWithoutSeat", "break": "makeLink is gone", "edits": [["action makeLink", "action makeLinkGone"]]}
        with mock.patch.object(check_tla.lowering, "lower", refusing_a_broken_source), \
             mock.patch.object(check_tla, "source_of", lambda _dir, _name: ("action makeLink", True)), \
             mock.patch.object(check_tla.json, "loads", lambda _text: [broken]):
            failed, checks = check_tla.plan_model(check_tla.SPEC_ROOT / "seat-links", "SeatLinks", "SeatLinks", pathlib.Path("home"))
        self.assertIn("SeatLinks: break 'makeLink is gone': quint compile failed for the broken source", failed)
        self.assertEqual(len(checks), 1, "the model itself is still run")
        self.assertIsNone(checks[0].one)

    def test_a_model_in_tla_is_read_as_it_is(self):
        source, is_quint = check_tla.source_of(check_tla.SPEC_ROOT / "key-move", "KeyMove")
        self.assertFalse(is_quint)
        self.assertEqual(source, (check_tla.SPEC_ROOT / "key-move" / "KeyMove.tla").read_text())
        source, is_quint = check_tla.source_of(check_tla.SPEC_ROOT / "seat-links", "SeatLinks")
        self.assertTrue(is_quint)

    def test_the_vendored_modules_are_beside_the_module_of_every_run(self):
        self.assertEqual(check_tla.VENDOR_DIR, check_tla.SPEC_ROOT / "vendor")
        places = []

        def recording_run(command, **kwargs):
            places.append(sorted(path.name for path in pathlib.Path(kwargs["cwd"]).iterdir()))
            return mock.Mock(stdout="", stderr="")

        with mock.patch.object(check_tla.subprocess, "run", recording_run):
            check_tla.tlc(pathlib.Path("tla2tools.jar"), 1, "M", "---- MODULE M ----\n====\n", "SPECIFICATION Spec\n")
        self.assertEqual(places, [["Apalache.tla", "M.tla", "Variants.tla", "check.cfg", "tmp"]])

    def test_the_vendored_modules_are_checked_only_when_a_model_in_quint_needs_them(self):
        with tempfile.TemporaryDirectory() as work:
            empty = pathlib.Path(work)
            with mock.patch.object(check_tla, "SPEC_ROOT", empty), \
                 mock.patch.object(check_tla.lowering, "apalache_dist", side_effect=AssertionError("fetched")):
                self.assertEqual(check_tla.vendored_problems(empty), [])
        with mock.patch.object(check_tla.lowering, "apalache_dist", return_value=pathlib.Path("dist")), \
             mock.patch.object(check_tla.lowering, "check_vendored", return_value=["spec/vendor/Variants.tla is not the one"]):
            self.assertEqual(check_tla.vendored_problems(pathlib.Path("home")), ["spec/vendor/Variants.tla is not the one"])
        refusing = check_tla.lowering.LoweringError("not the pinned hash")
        with mock.patch.object(check_tla.lowering, "apalache_dist", side_effect=refusing):
            self.assertEqual(check_tla.vendored_problems(pathlib.Path("home")), ["not the pinned hash"])

    def test_a_model_in_quint_that_does_not_compile_fails_without_running_tlc(self):
        def refusing(_source, name, _home):
            raise check_tla.lowering.LoweringError(f"quint compile failed for {name}")

        with mock.patch.object(check_tla.lowering, "lower", refusing):
            failed, checks = check_tla.plan_model(check_tla.SPEC_ROOT / "seat-links", "SeatLinks", "SeatLinks", pathlib.Path("home"))
        self.assertEqual(checks, [])
        self.assertEqual(failed, ["SeatLinks: the model: quint compile failed for SeatLinks"])


class TheShardsOfARunInCI(unittest.TestCase):
    """The configurations run in shards on runners of their own (agency#2400). A model that no shard runs would read as a
    pass, so the shards are held to be the configurations of MODELS, each once."""

    def configs(self, shard):
        return [config for _, _, config in check_tla.shard_models(shard)]

    def test_the_shards_are_the_configurations_each_once(self):
        every = self.configs(None)
        self.assertEqual(every, [config for _, _, config in check_tla.MODELS])
        sharded = [config for shard in check_tla.SHARD_NAMES for config in self.configs(shard)]
        self.assertEqual(sorted(sharded), sorted(every), "every configuration is in a shard, and in one only")

    def test_each_of_the_two_large_configurations_has_a_runner_of_its_own(self):
        self.assertEqual(self.configs("rule-breakings"), ["RuleBreakings"])
        self.assertEqual(self.configs("rule-breakings-node"), ["RuleBreakingsNode"])
        for config in ("RuleBreakings", "RuleBreakingsNode"):
            self.assertNotIn(config, self.configs(check_tla.OTHERS))

    def test_the_model_of_the_answer_order_has_a_runner_of_its_own(self):
        self.assertEqual(self.configs("answer-order"), ["AnswerOrder"])
        self.assertNotIn("AnswerOrder", self.configs(check_tla.OTHERS))

    def test_a_configuration_that_is_not_named_is_checked_with_the_others(self):
        with mock.patch.object(check_tla, "MODELS", (*check_tla.MODELS, ("seat-links", "SeatLinks", "AnotherConfig"))):
            self.assertIn("AnotherConfig", self.configs(check_tla.OTHERS))

    def test_the_runs_of_the_shards_are_the_runs_of_all_of_them_at_once(self):
        _, _, all_at_once = AnInvariantLeftOutOfTheConfig.run_recorded(self, lambda config: fake_tlc(None, 0, "", "", config))
        asked = []
        for shard in check_tla.SHARD_NAMES:
            result, _, shard_asked = AnInvariantLeftOutOfTheConfig.run_recorded(self, lambda config: fake_tlc(None, 0, "", "", config), ["--shard", shard])
            self.assertEqual(result, 0)
            asked += shard_asked
        self.assertEqual(sorted(asked), sorted(all_at_once))
        self.assertEqual(len(set(asked)), len(asked), "no run is in two shards")

    def test_a_shard_that_is_not_named_is_refused(self):
        with mock.patch.object(sys, "argv", ["check_tla.py", "--shard", "nothing"]), \
             contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as refused:
            check_tla.main()
        self.assertEqual(refused.exception.code, 2)

    def test_the_workflow_runs_the_shards_the_script_has(self):
        workflow = (ROOT / ".github" / "workflows" / "tla-model.yml").read_text()
        self.assertIn("shard: ${{ fromJSON(inputs.shards) }}", workflow, "the job has a matrix of the shards it is asked for")
        default = re.search(r"^\s+default: '(\[[^']*\])'", workflow, re.MULTILINE)
        self.assertIsNotNone(default, "a call that names no shard runs them all")
        self.assertEqual(json.loads(default.group(1)), list(check_tla.SHARD_NAMES))
        self.assertIn('--shard "$SHARD"', workflow)
        self.assertIn("SHARD: ${{ matrix.shard }}", workflow)

    def test_a_pull_request_runs_each_shard_in_one_job_and_main_runs_them_all(self):
        # agency#3713: pr.yml calls the workflow for the rule model's two legs and for the rest; a shard in neither is never run for a pull request, a shard in both runs twice.
        called = [json.loads(shards) for shards in re.findall(r"^\s+shards: '(\[[^']*\])'", (ROOT / ".github" / "workflows" / "pr.yml").read_text(), re.MULTILINE)]
        self.assertEqual(sorted(shard for shards in called for shard in shards), sorted(check_tla.SHARD_NAMES))
        self.assertEqual(sorted(called), [["answer-order", check_tla.OTHERS], ["rule-breakings", "rule-breakings-node"]])
        main = (ROOT / ".github" / "workflows" / "main.yml").read_text()
        self.assertNotRegex(main, r"shards:", "main runs every shard: the default of the workflow")

    def test_the_two_calls_of_a_run_do_not_cancel_each_other(self):
        # Both calls of pr.yml are in one run of one pull request: a group of the pull request alone would have the second cancel the first.
        group = re.search(r"^\s+group: (.*)$", (ROOT / ".github" / "workflows" / "tla-model.yml").read_text(), re.MULTILINE)
        self.assertIsNotNone(group)
        self.assertIn("inputs.shards", group.group(1))


class TheSizeOfTheLargeRuns(unittest.TestCase):
    """The large runs of TLC are listed in the step summary and warned about above 25 million distinct states, never failed (agency#3692)."""

    def sized(self, distinct, label="RuleBreakings"):
        return check_tla.Size(label, distinct * 7, distinct)

    def test_the_closing_line_of_tlc_is_the_size_and_its_progress_lines_are_not(self):
        output = ("Progress(12) at 2026-12-08 02:05:09: 136,513 states generated (136,513 s/min), 34,532 distinct states found (34,532 ds/min), 20,722 states left on queue.\n"
                  "Model checking completed. No error has been found.\n"
                  "155166730 states generated, 20543026 distinct states found, 0 states left on queue.\n")
        self.assertEqual(check_tla.size_of("RuleBreakings", output), check_tla.Size("RuleBreakings", 155166730, 20543026))
        self.assertIsNone(check_tla.size_of("RuleBreakings", "Error: Parsing or semantic analysis failed.\n"))

    def test_a_run_over_the_limit_is_a_warning_and_a_run_at_the_limit_is_not(self):
        _, at_limit = check_tla.size_report([self.sized(25_000_000)])
        self.assertEqual(at_limit, [])
        _, over = check_tla.size_report([self.sized(25_000_001)])
        self.assertEqual(len(over), 1)
        self.assertIn("RuleBreakings found 25,000,001 distinct states", over[0])

    def test_a_run_is_listed_from_one_million_distinct_states_largest_first(self):
        table, _ = check_tla.size_report([self.sized(999_999, "Small"), self.sized(1_000_000, "Edge"),
                                          self.sized(20_543_026, "Large")])
        rows = [line for line in table.splitlines() if line.startswith("| ") and "---" not in line][1:]
        self.assertEqual([row.split("|")[1].strip() for row in rows], ["Large", "Edge"])
        self.assertIn("| Large | 20,543,026 | 143,801,182 |", table)
        self.assertEqual(check_tla.size_report([self.sized(10)]), ("", []))

    def test_the_summary_gets_the_table_and_a_warning_is_an_annotation(self):
        with tempfile.TemporaryDirectory() as directory:
            summary_file = pathlib.Path(directory) / "summary.md"
            with mock.patch.dict("os.environ", {"GITHUB_STEP_SUMMARY": str(summary_file)}), contextlib.redirect_stdout(io.StringIO()) as printed:
                check_tla.report_sizes([self.sized(26_000_000)])
            self.assertIn("| RuleBreakings | 26,000,000 |", summary_file.read_text())
        self.assertIn("::warning title=TLC model size::RuleBreakings found 26,000,000 distinct states", printed.getvalue())

    def test_a_summary_with_no_large_run_is_left_as_it_is(self):
        with tempfile.TemporaryDirectory() as directory:
            summary_file = pathlib.Path(directory) / "summary.md"
            with mock.patch.dict("os.environ", {"GITHUB_STEP_SUMMARY": str(summary_file)}), contextlib.redirect_stdout(io.StringIO()):
                check_tla.report_sizes([self.sized(10)])
            self.assertFalse(summary_file.exists())

    def test_without_a_summary_file_the_sizes_are_only_printed(self):
        with mock.patch.dict("os.environ", {}, clear=True), contextlib.redirect_stdout(io.StringIO()) as printed:
            check_tla.report_sizes([self.sized(2_000_000)])
        self.assertNotIn("::warning", printed.getvalue())

    def test_a_model_over_the_limit_warns_and_the_run_still_passes(self):
        big = "Model checking completed. No error has been found.\n155166730 states generated, 26000000 distinct states found, 0 states left on queue.\n"

        def answer(config):
            _, invariants, properties = check_tla.read_config_text(config)
            return big if len(invariants) + len(properties) != 1 else fake_tlc(None, 0, "", "", config)

        result, printed, _ = AnInvariantLeftOutOfTheConfig.run_recorded(self, answer)
        self.assertEqual(result, 0)
        self.assertIn("::warning title=TLC model size::", printed)
        self.assertEqual(failures(printed), [])


if __name__ == "__main__":
    unittest.main()
