"""scripts/ci/check_tla.py: the model check fails when an invariant the breaks show to be live is not checked on the model itself."""

import argparse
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


def fake_tlc(_jar, _workers, _module, config, _name="HeldOwnerChange"):
    """TLC as the script reads it: no error with every invariant on the model, and each break's counterexample."""
    names = config.split("INVARIANTS", 1)[1].split()
    if len(names) == 1:
        return f"Error: Invariant {names[0]} is violated.\n"
    return "Model checking completed. No error has been found.\n"


class AnInvariantLeftOutOfTheConfig(unittest.TestCase):
    def run_with_config(self, edit, edit_breaks=lambda breaks: breaks):
        with tempfile.TemporaryDirectory() as work:
            spec_dir = pathlib.Path(work)
            (spec_dir / "HeldOwnerChange.tla").write_text((check_tla.SPEC_DIR / "HeldOwnerChange.tla").read_text())
            breaks = json.loads((check_tla.SPEC_DIR / "breaks.json").read_text())
            (spec_dir / "breaks.json").write_text(json.dumps(edit_breaks(breaks)))
            (spec_dir / "HeldOwnerChange.cfg").write_text(edit((check_tla.SPEC_DIR / "HeldOwnerChange.cfg").read_text()))
            with mock.patch.object(check_tla, "SPEC_DIR", spec_dir), \
                 mock.patch.object(check_tla, "tools", lambda path: path), \
                 mock.patch.object(check_tla, "tlc", fake_tlc), \
                 mock.patch.object(sys, "argv", ["check_tla.py"]):
                return check_tla.main()

    def test_the_config_as_it_is_passes(self):
        self.assertEqual(self.run_with_config(lambda text: text), 0)

    def test_an_invariant_a_break_names_but_the_config_does_not_check_fails(self):
        # Every break still finds its counterexample (it is run with its own invariant), so only the script can see that
        # the model itself was checked without AppliedOnce.
        self.assertEqual(self.run_with_config(lambda text: text.replace("    AppliedOnce\n", "")), 1)

    def test_an_invariant_the_config_checks_but_no_break_shows_to_be_live_fails(self):
        # The model passes and every break left finds its counterexample, so only the script can see that nothing
        # shows RecheckedAtSigning can fail.
        without = lambda breaks: [one for one in breaks if one["invariant"] != "RecheckedAtSigning"]
        self.assertEqual(self.run_with_config(lambda text: text, without), 1)

    def test_named_model_uses_its_own_module_and_config(self):
        with tempfile.TemporaryDirectory() as work:
            directory = pathlib.Path(work)
            (directory / "Drafts.tla").write_text("MODEL RULE")
            (directory / "Drafts.cfg").write_text("INVARIANTS\nTypeOK\nSafe\n")
            (directory / "breaks.json").write_text(json.dumps([
                {"break": "rule", "invariant": "Safe", "edits": [["RULE", "BROKEN"]]}]))
            with mock.patch.object(check_tla, "tools", lambda path: path), \
                 mock.patch.object(check_tla, "tlc", side_effect=fake_tlc) as tlc, \
                 mock.patch.object(sys, "argv", ["check_tla.py", "--spec-dir", work, "--module", "Drafts"]):
                self.assertEqual(check_tla.main(), 0)
                self.assertEqual([call.args[4] for call in tlc.call_args_list], ["Drafts", "Drafts"])
                self.assertEqual(tlc.call_args_list[1].args[2], "MODEL BROKEN")

    def test_tlc_runs_the_selected_module_from_its_own_files(self):
        def run(command, **options):
            directory = pathlib.Path(options["cwd"])
            self.assertEqual(command[-3:], ["-config", "Drafts.cfg", "Drafts.tla"])
            self.assertEqual((directory / "Drafts.tla").read_text(), "MODEL")
            self.assertEqual((directory / "Drafts.cfg").read_text(), "CONFIG")
            return mock.Mock(stdout="output", stderr="")
        with mock.patch.object(check_tla.subprocess, "run", side_effect=run):
            self.assertEqual(check_tla.tlc(pathlib.Path("tools.jar"), 1, "MODEL", "CONFIG", "Drafts"), "output")

    def test_named_model_errors_name_the_module_and_missing_invariant(self):
        self.assertEqual(check_tla.unmatched(["TypeOK", "Safe"], [], "Drafts"),
                         ["Drafts.cfg checks Safe, which no break shows to be live"])

    def test_module_names_cannot_escape_the_temporary_directory(self):
        self.assertEqual(check_tla.module_name("MessageDrafts"), "MessageDrafts")
        for value in ["../Drafts", "/Drafts", "a/b", "a.b", ""]:
            with self.assertRaises(argparse.ArgumentTypeError):
                check_tla.module_name(value)

    def test_type_ok_needs_no_break(self):
        self.assertIn("TypeOK", (check_tla.SPEC_DIR / "HeldOwnerChange.cfg").read_text())
        self.assertEqual(self.run_with_config(lambda text: text), 0)


if __name__ == "__main__":
    unittest.main()
