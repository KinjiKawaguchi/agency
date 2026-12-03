"""scripts/ci/check_tla.py: the model check fails when an invariant the breaks show to be live is not checked on the model itself, for each model."""

import importlib.util
import json
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("check_tla", ROOT / "scripts" / "ci" / "check_tla.py")
check_tla = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_tla)


def fake_tlc(_jar, _workers, _name, _module, config):
    """TLC as the script reads it: no error with every invariant on the model, and each break's counterexample."""
    names = config.split("INVARIANTS", 1)[1].split()
    if len(names) == 1:
        return f"Error: Invariant {names[0]} is violated.\n"
    return "Model checking completed. No error has been found.\n"


class AnInvariantLeftOutOfTheConfig(unittest.TestCase):
    def run_with_config(self, directory, module, edit, edit_breaks=lambda breaks: breaks):
        """Runs the script on a copy of every model, with `edit` applied to the configuration of `module` in `directory`."""
        with tempfile.TemporaryDirectory() as work:
            root = pathlib.Path(work)
            for other_directory, other_module in check_tla.MODELS:
                source = check_tla.SPEC_ROOT / other_directory
                place = root / other_directory
                place.mkdir()
                (place / f"{other_module}.tla").write_text((source / f"{other_module}.tla").read_text())
                breaks = json.loads((source / "breaks.json").read_text())
                config = (source / f"{other_module}.cfg").read_text()
                is_edited = (other_directory, other_module) == (directory, module)
                (place / "breaks.json").write_text(json.dumps(edit_breaks(breaks) if is_edited else breaks))
                (place / f"{other_module}.cfg").write_text(edit(config) if is_edited else config)
            with mock.patch.object(check_tla, "SPEC_ROOT", root), \
                 mock.patch.object(check_tla, "tools", lambda path: path), \
                 mock.patch.object(check_tla, "tlc", fake_tlc), \
                 mock.patch.object(sys, "argv", ["check_tla.py"]):
                return check_tla.main()

    def test_the_configs_as_they_are_pass(self):
        self.assertEqual(self.run_with_config("owner-changes", "HeldOwnerChange", lambda text: text), 0)

    def test_an_invariant_a_break_names_but_the_config_does_not_check_fails(self):
        # Every break still finds its counterexample (it is run with its own invariant), so only the script can see that
        # the model itself was checked without AppliedOnce.
        self.assertEqual(
            self.run_with_config("owner-changes", "HeldOwnerChange", lambda text: text.replace("    AppliedOnce\n", "")), 1)

    def test_an_invariant_the_config_checks_but_no_break_shows_to_be_live_fails(self):
        # The model passes and every break left finds its counterexample, so only the script can see that nothing
        # shows RecheckedAtSigning can fail.
        without = lambda breaks: [one for one in breaks if one["invariant"] != "RecheckedAtSigning"]
        self.assertEqual(self.run_with_config("owner-changes", "HeldOwnerChange", lambda text: text, without), 1)

    def test_the_claim_model_is_checked_the_same_way(self):
        self.assertEqual(self.run_with_config("claims", "ClaimLifecycle", lambda text: text), 0)
        self.assertEqual(
            self.run_with_config("claims", "ClaimLifecycle", lambda text: text.replace("    NothingSignedAfterTheEnd\n", "")), 1)
        without = lambda breaks: [one for one in breaks if one["invariant"] != "MemberIsMarked"]
        self.assertEqual(self.run_with_config("claims", "ClaimLifecycle", lambda text: text, without), 1)

    def test_type_ok_needs_no_break(self):
        for directory, module in check_tla.MODELS:
            self.assertIn("TypeOK", (check_tla.SPEC_ROOT / directory / f"{module}.cfg").read_text())
        self.assertEqual(self.run_with_config("owner-changes", "HeldOwnerChange", lambda text: text), 0)


if __name__ == "__main__":
    unittest.main()
