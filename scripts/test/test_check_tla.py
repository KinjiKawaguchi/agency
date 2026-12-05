"""scripts/ci/check_tla.py: the model check fails when an invariant the breaks show to be live is not checked on the model itself, for each model."""

import contextlib
import importlib.util
import io
import json
import pathlib
import sys
import tempfile
import threading
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("check_tla", ROOT / "scripts" / "ci" / "check_tla.py")
check_tla = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_tla)


def fake_tlc(_jar, _workers, _name, _module, config):
    """TLC as the script reads it: no error with everything checked, and each break's counterexample when one invariant
    or one property is."""
    head, invariants, properties = check_tla.read_config_text(config)
    if len(invariants) + len(properties) != 1:
        return "Model checking completed. No error has been found.\n"
    if properties:
        return "Error: Temporal properties were violated.\n"
    return f"Error: Invariant {invariants[0]} is violated.\n"


class AnInvariantLeftOutOfTheConfig(unittest.TestCase):
    def run_with_config(self, config, edit, edit_breaks=lambda breaks: breaks):
        """Runs the script on a copy of every model, with `edit` applied to the configuration `config` (its name) and
        `edit_breaks` to its breaks."""
        with tempfile.TemporaryDirectory() as work:
            root = pathlib.Path(work)
            for directory, module, other in check_tla.MODELS:
                source = check_tla.SPEC_ROOT / directory
                place = root / directory
                place.mkdir(exist_ok=True)
                (place / f"{module}.tla").write_text((source / f"{module}.tla").read_text())
                breaks_file = "breaks.json" if other == module else f"{other}.breaks.json"
                breaks = json.loads((source / breaks_file).read_text())
                text = (source / f"{other}.cfg").read_text()
                is_edited = other == config
                (place / breaks_file).write_text(json.dumps(edit_breaks(breaks) if is_edited else breaks))
                (place / f"{other}.cfg").write_text(edit(text) if is_edited else text)
            with mock.patch.object(check_tla, "SPEC_ROOT", root), \
                 mock.patch.object(check_tla, "tools", lambda path: path), \
                 mock.patch.object(check_tla, "tlc", fake_tlc), \
                 mock.patch.object(sys, "argv", ["check_tla.py"]):
                return check_tla.main()

    def test_the_configs_as_they_are_pass(self):
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text), 0)

    def test_an_invariant_a_break_names_but_the_config_does_not_check_fails(self):
        # Every break still finds its counterexample (it is run with its own invariant), so only the script can see that
        # the model itself was checked without AppliedOnce.
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text.replace("    AppliedOnce\n", "")), 1)

    def test_an_invariant_the_config_checks_but_no_break_shows_to_be_live_fails(self):
        # The model passes and every break left finds its counterexample, so only the script can see that nothing
        # shows RecheckedAtSigning can fail.
        without = lambda breaks: [one for one in breaks if one["invariant"] != "RecheckedAtSigning"]
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text, without), 1)

    def test_the_claim_model_is_checked_the_same_way(self):
        self.assertEqual(self.run_with_config("ClaimLifecycle", lambda text: text), 0)
        self.assertEqual(
            self.run_with_config("ClaimLifecycle", lambda text: text.replace("    NothingSignedAfterTheEnd\n", "")), 1)
        without = lambda breaks: [one for one in breaks if one["invariant"] != "MemberIsMarked"]
        self.assertEqual(self.run_with_config("ClaimLifecycle", lambda text: text, without), 1)

    def test_a_property_is_checked_and_needs_a_break_like_an_invariant(self):
        self.assertEqual(self.run_with_config("ClaimLifecycleLive", lambda text: text), 0)
        no_property = lambda text: text.replace("PROPERTY\n    CutMemberIsMarkedInTheEnd\n\n", "")
        self.assertEqual(self.run_with_config("ClaimLifecycleLive", no_property), 1)
        without = lambda breaks: [one for one in breaks if one.get("property") != "CutMemberIsMarkedInTheEnd"]
        self.assertEqual(self.run_with_config("ClaimLifecycleLive", lambda text: text, without), 1)

    def test_a_break_is_caught_by_the_kind_of_counterexample_it_names(self):
        none = "Model checking completed. No error has been found.\n"
        liveness = "Error: Temporal properties were violated.\n"
        self.assertFalse(check_tla.is_caught({"property": "P"}, none))
        self.assertTrue(check_tla.is_caught({"property": "P"}, liveness))
        self.assertFalse(check_tla.is_caught({"invariant": "I"}, liveness))
        self.assertTrue(check_tla.is_caught({"invariant": "I"}, "Error: Invariant I is violated.\n"))

    def run_recorded(self, answer):
        """Runs the script on the models as they are, with a TLC that records what it was asked and answers with
        `answer(config)`; gives what it returned, what it printed and the configurations it was asked about."""
        asked = []
        lock = threading.Lock()

        def recording_tlc(jar, workers, name, module, config):
            with lock:
                asked.append((name, module, config))
            return answer(config)

        with mock.patch.object(check_tla, "tools", lambda path: path), \
             mock.patch.object(check_tla, "tlc", recording_tlc), \
             mock.patch.object(sys, "argv", ["check_tla.py"]), \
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
                return "Model checking completed. No error has been found.\n"
            return fake_tlc(None, 0, "", "", config)

        result, printed, _ = self.run_recorded(answer)
        self.assertEqual(result, 1)
        self.assertEqual(printed.count("FAILED:"), 1)
        self.assertIn("TLC found no counterexample to AppliedOnce", printed)

    def test_a_model_with_an_error_fails(self):
        result, printed, _ = self.run_recorded(lambda config: "Error: Invariant TypeOK is violated.\n")
        self.assertEqual(result, 1)
        self.assertIn("HeldOwnerChange: the model", printed)

    def test_symmetry_is_only_where_no_property_is_checked(self):
        # TLC's check of a property is not sound with symmetry: a configuration that checks one must not have it.
        for directory, module, config in check_tla.MODELS:
            text = (check_tla.SPEC_ROOT / directory / f"{config}.cfg").read_text()
            _, _, properties = check_tla.read_config_text(text)
            if properties:
                self.assertNotIn("SYMMETRY", text, config)

    def test_type_ok_needs_no_break(self):
        for directory, module, config in check_tla.MODELS:
            self.assertIn("TypeOK", (check_tla.SPEC_ROOT / directory / f"{config}.cfg").read_text())
        self.assertEqual(self.run_with_config("HeldOwnerChange", lambda text: text), 0)


if __name__ == "__main__":
    unittest.main()
