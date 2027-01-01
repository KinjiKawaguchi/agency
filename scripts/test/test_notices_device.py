"""The notices check must see the unlocked app before typing, retain evidence when the screen cannot be read, and ask again when adb stands still."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, call, patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'android' / 'app' / 'tools'))

import notices_node  # noqa: E402
from notices_adb import AppTime, Failed, StoodStill, wait  # noqa: E402
from notices_device import ACTIVITY, PACKAGE, SCREEN_TREE, Device  # noqa: E402
from notices_emulator import main, report  # noqa: E402

CLOCK = {"package": "com.android.systemui", "resource-id": "com.android.systemui:id/lockscreen_clock_view_large"}
SHADE = "mCurrentFocus=Window{123 u0 NotificationShade}"
LOCKED = f"isKeyguardShowing=true\n{SHADE}\nmFocusedApp=ActivityRecord{{abc u0 {ACTIVITY}}}"
OPEN = f"isKeyguardShowing=false\nmCurrentFocus=Window{{456 u0 {ACTIVITY}}}"
FIELD = {"text": "Home node address", "package": PACKAGE, "enabled": "true", "bounds": "[10,20][30,40]"}
FOCUSED = {"package": PACKAGE, "class": "android.widget.EditText", "focused": "true", "enabled": "true"}
TREE = '<hierarchy><node text="Clock" /></hierarchy>'
TIMED_OUT = "Screen dump reached its device timeout\n"


class EmulatorTest(unittest.TestCase):
    def setUp(self):
        output = tempfile.TemporaryDirectory()
        self.addCleanup(output.cleanup)
        self.device = Device(["unused"], Path(output.name))
        self.device.shell = Mock()
        self.device.run = Mock()
        # What only reads is asked apart from what changes the device; here one stand-in answers both.
        self.device.ask = self.device.shell
        self.device.read = self.device.run
        self.device.capture = Mock()
        self.device.lock = Mock()
        self.device.tap_the_pin = Mock(return_value=True)
        self.enterContext(patch("notices_device.time.sleep"))

    def test_verified_pin_can_leave_the_clock_over_the_app(self):
        self.device.shell.side_effect = [LOCKED, OPEN]
        self.device.screen = Mock(return_value=[CLOCK])
        self.device.unlock()
        self.device.lock.assert_called_once_with()
        self.assertEqual(self.device.tap_the_pin.call_count, 2)
        self.assertEqual(self.device.shell.call_args_list, [call("dumpsys window")] * 2)

    def test_a_normal_unlock_needs_one_pin(self):
        self.device.shell.return_value = OPEN
        self.device.unlock()
        self.device.lock.assert_not_called()
        self.device.tap_the_pin.assert_called_once_with()
        self.device.shell.assert_called_once_with("dumpsys window")

    def test_a_stuck_clock_cannot_restart_the_unlock_loop(self):
        self.device.shell.return_value = LOCKED
        self.device.screen = Mock(return_value=[CLOCK])
        with patch("notices_device.time.monotonic", side_effect=range(100)):
            with self.assertRaisesRegex(Failed, "not within 60 s"):
                self.device.unlock()
        self.device.lock.assert_called_once_with()
        self.assertEqual(self.device.tap_the_pin.call_count, 2)

    def test_an_unrelated_system_window_does_not_trigger_a_new_pin(self):
        self.device.shell.side_effect = [LOCKED, OPEN]
        self.device.screen = Mock(return_value=[{"package": "com.android.systemui", "text": "Some notification"}])
        self.device.unlock()
        self.device.lock.assert_not_called()
        self.device.tap_the_pin.assert_called_once_with()
        self.assertEqual(self.device.shell.call_count, 2)

    def test_input_waits_for_the_address_editor_and_focused_app_window(self):
        self.device.start_afresh = Mock()
        self.device.press = Mock()
        self.device.screen = Mock(side_effect=[
            [{**FIELD, "package": "com.android.systemui"}],
            [{**FIELD, "enabled": "false"}],
            [FIELD],
            [{**FOCUSED, "package": "com.android.systemui"}],
            [{**FOCUSED, "focused": "false"}],
            [FOCUSED],
            [FOCUSED],
        ])
        self.device.shell.side_effect = lambda command: LOCKED if self.device.screen.call_count == 6 else OPEN
        self.device.connect()
        self.assertEqual(self.device.screen.call_count, 7)
        self.device.start_afresh.assert_called_once_with()
        actions = [item.args[0] for item in self.device.shell.call_args_list if item.args[0].startswith("input ")]
        self.assertEqual(actions, ["input tap 20 30", f"input text '{notices_node.ADDRESS}'"])
        self.device.press.assert_called_once()

    def test_a_field_behind_the_shade_or_a_foreign_window_cannot_take_input(self):
        self.device.start_afresh = Mock()
        self.device.screen = Mock(return_value=[FIELD, FOCUSED])
        foreign = OPEN.replace(ACTIVITY, "another.package/OtherActivity")
        for windows in (LOCKED, foreign, OPEN.replace("isKeyguardShowing=false", "")):
            with self.subTest(windows=windows), patch("notices_device.time.monotonic", side_effect=range(100)):
                self.device.shell.return_value = windows
                with self.assertRaisesRegex(Failed, "not within 60 s"):
                    self.device.connect()
                self.assertTrue(all(item.args[0] == "dumpsys window" for item in self.device.shell.call_args_list))

    def test_capture_failures_do_not_erase_the_last_tree_or_other_diagnostics(self):
        tree = '<hierarchy><node package="com.android.systemui"><node text="Clock" /></node></hierarchy>'
        self.device.shell.return_value = "kept"
        self.device.run.side_effect = [tree, "<broken", Failed("dump missing")]
        self.assertEqual(len(self.device.screen()), 2)
        self.assertEqual(self.device.screen(), [])
        self.device.capture.side_effect = StoodStill("screencap")
        report(self.device)
        self.assertEqual((self.device.output / "screen.txt").read_text(), tree)
        self.assertIn("dump missing", (self.device.output / "screen-error.txt").read_text())
        self.assertEqual((self.device.output / "windows.txt").read_text(), "kept")
        self.assertEqual((self.device.output / "events.txt").read_text(), "kept")

    def test_a_zero_exit_with_no_root_reports_the_dump_error_before_reading_the_file(self):
        self.device.shell.return_value = "ERROR: null root node returned"
        report(self.device)
        self.device.run.assert_not_called()
        self.assertIn("2>&1", self.device.shell.call_args_list[0].args[0])
        self.assertIn("null root node", (self.device.output / "screen-error.txt").read_text())

    def test_a_normal_dump_reads_the_tree_without_a_timeout(self):
        self.device.shell.return_value = "UI hierarchy dumped\n"
        self.device.run.return_value = TREE
        self.assertEqual(self.device.screen(), [{"text": "Clock"}])
        self.assertEqual(self.device.dump_failures, 0)
        self.assertEqual(self.device.dump_timeouts, 0)

    @patch("builtins.print")
    def test_a_device_timeout_can_leave_a_whole_tree(self, log):
        self.device.shell.return_value = "UI hierarchy dumped\n" + TIMED_OUT
        self.device.run.return_value = TREE
        self.assertEqual(self.device.screen(), [{"text": "Clock"}])
        command = self.device.shell.call_args.args[0]
        self.assertIn("rm -f /data/local/tmp/ui.xml && { timeout -k 2s 15s uiautomator dump", command)
        self.device.run.assert_called_once_with("exec-out", "cat", "/data/local/tmp/ui.xml", timeout=40)
        self.assertEqual(self.device.last_tree, TREE)
        self.assertEqual(self.device.dump_failures, 0)
        log.assert_called_once_with("Screen dump reached its device timeout (1 so far)", flush=True)

    @patch("builtins.print")
    def test_a_device_timeout_without_a_whole_tree_is_a_failed_read(self, log):
        self.device.shell.return_value = TIMED_OUT
        self.device.last_tree = TREE
        self.device.run.side_effect = ["<hierarchy><node", "", Failed("No such file")]
        for count in (1, 2, 3):
            with self.subTest(count=count):
                self.assertEqual(self.device.screen(), [])
                self.assertEqual(self.device.dump_failures, count)
                self.assertEqual(self.device.dump_timeouts, count)
                self.assertEqual(self.device.last_tree, TREE)
        self.assertIn("No such file", self.device.last_dump_error)
        log.assert_called_with("Screen dump reached its device timeout (3 so far)", flush=True)

    def test_a_dump_that_stood_still_keeps_the_device_log_and_the_dump_failure(self):
        self.device.shell.return_value = "events"
        self.device.run.side_effect = StoodStill("the dump stood still")
        with self.assertRaises(StoodStill):
            self.device.screen()
        report(self.device)
        self.device.capture.assert_called_once_with("failed")
        self.assertFalse((self.device.output / "screen.txt").exists())
        self.assertIn("the dump stood still", (self.device.output / "screen-error.txt").read_text())
        self.assertEqual((self.device.output / "events.txt").read_text(), "events")


class StandIn:
    """In the place of adb, with a clock of its own: a call that `stuck` names does not come back the first `times` times, and takes its whole limit for it.

    The device answers a short call (`shell true`) unless it is `silent`; with `heals`, a new connection ends that.
    """

    def __init__(self, stuck: str = "", times: int = 1, silent: bool = False, heals: bool = False, refuses: bool = False) -> None:
        self.stuck, self.times, self.silent, self.heals, self.refuses = stuck, times, silent, heals, refuses
        self.now = 1000.0
        self.made: list[tuple[str, int]] = []

    def calls(self, part: str = "") -> list[str]:
        return [call for call, _ in self.made if part in call]

    def sleep(self, seconds: float) -> None:
        self.now += seconds

    def run(self, command, timeout, stdout=None, **options):
        # What a call says is read as text, and a picture goes to its file whatever the call's exit says.
        assert options == ({"capture_output": True, "text": True} if stdout is None else {"check": False}), options
        said = " ".join(command[1:])
        self.made.append((said, timeout))
        if said == "reconnect" and self.heals:
            self.silent = False
        is_stuck = self.stuck and self.stuck in said and len(self.calls(self.stuck)) <= self.times
        if is_stuck or said == "shell true" and self.silent:
            if stdout is not None:
                stdout.write(b"half")
            self.now += timeout
            raise subprocess.TimeoutExpired(command, timeout)
        if stdout is not None:
            stdout.write(b"a picture")
        answer = {"shell id -u": "0", "shell getprop sys.boot_completed": "1", f"exec-out cat {SCREEN_TREE}": TREE}.get(said, "answered")
        return subprocess.CompletedProcess(command, int(self.refuses), answer, "")


class StandstillTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.device = Device(["adb"], self.folder)
        self.log = self.enterContext(patch("builtins.print"))
        self.enterContext(patch("notices_adb.APP_TIME", AppTime()))

    def adb(self, *arguments, **options) -> StandIn:
        adb = StandIn(*arguments, **options)
        self.enterContext(patch("notices_adb.subprocess.run", adb.run))
        self.enterContext(patch("notices_adb.time.monotonic", lambda: adb.now))
        self.enterContext(patch("notices_adb.time.sleep", adb.sleep))
        return adb

    def said(self) -> str:
        return "\n".join(str(item.args[0]) for item in self.log.call_args_list)

    def test_a_dump_that_stands_still_once_is_asked_again_over_the_same_connection(self):
        adb = self.adb("uiautomator dump")
        self.assertEqual(self.device.screen(), [{"text": "Clock"}])
        self.assertEqual([timeout for call, timeout in adb.made], [40, 10, 40, 40])
        self.assertEqual(len(adb.calls("uiautomator dump")), 2)
        self.assertEqual(adb.calls("reconnect"), [])
        self.assertEqual(self.device.dump_failures, 0)
        self.assertEqual(self.said(), "A call of adb did not come back within 40 s, and the device answers another one: only that call stood still. Asking once more.")

    def test_a_silent_device_is_connected_to_again_and_gets_its_way_to_the_node_back(self):
        adb = self.adb("dumpsys window", silent=True, heals=True)
        self.device.reverse("tcp:443", "tcp:4443")
        self.assertEqual(self.device.ask("dumpsys window"), "answered")
        self.assertEqual(adb.calls(), ["reverse tcp:443 tcp:4443", "shell dumpsys window", "shell true", "reconnect", "shell true",
                                       "reverse tcp:443 tcp:4443", "shell dumpsys window"])
        self.assertEqual({timeout for call, timeout in adb.made if call in ("reverse tcp:443 tcp:4443", "shell dumpsys window")}, {90, 10})
        self.assertEqual([timeout for call, timeout in adb.made if call == "shell dumpsys window"], [90, 90])
        said = "A call of adb did not come back within 90 s, and the device answers over a new connection: the connection stood still. Asking once more."
        self.log.assert_called_once_with(said, flush=True)
        self.assertFalse(self.device.is_gone)

    def test_a_boot_is_read_until_it_has_ended(self):
        adb = self.adb("getprop")
        self.device.booted()
        self.assertEqual(adb.calls(), ["wait-for-device", "shell getprop sys.boot_completed", "shell true", "shell getprop sys.boot_completed"])

    def test_the_way_the_app_takes_to_the_node_is_the_one_that_comes_back(self):
        adb = self.adb("dumpsys window", silent=False)
        self.device.reach_the_node(Path("authority.pem"), "authority.0")
        adb.silent = adb.heals = True
        self.device.ask("dumpsys window")
        self.assertEqual(adb.calls("reverse"), ["reverse tcp:443 tcp:4443"] * 2)

    def test_a_way_to_the_node_that_does_not_come_back_is_no_answer(self):
        adb = self.adb("dumpsys window")
        self.device.reverse("tcp:443", "tcp:4443")
        adb.refuses = True
        with self.assertRaisesRegex(StoodStill, "the emulator stood still"):
            self.device.ask("dumpsys window")
        self.assertTrue(self.device.is_gone)
        self.assertEqual(adb.now, 1000 + 90 + 30, "a refusal comes at once, so what is left is the time a new connection has")
        self.assertEqual(len(adb.calls("shell true")), 1 + 30, "asked each second")

    def test_a_device_that_never_answers_ends_the_check_in_words_of_its_own(self):
        adb = self.adb("dumpsys window", times=9, silent=True)
        with self.assertRaisesRegex(StoodStill, "does not answer over a new connection either: the emulator stood still"):
            self.device.ask("dumpsys window")
        self.assertTrue(self.device.is_gone)
        self.assertEqual(len(adb.calls("dumpsys window")), 1)
        self.assertEqual(len(adb.calls("reconnect")), 1)
        self.assertLess(adb.now, 1000 + 150, "the longest a call and the look for what stood still may take")
        before = adb.calls()
        self.device.last_tree = TREE
        report(self.device)
        self.assertEqual(adb.calls(), before, "the report asks a device that is gone")
        self.log.assert_called_once_with("the device does not answer: no more is asked of it", flush=True)
        self.assertEqual((self.folder / "screen.txt").read_text(), TREE)

    def test_a_read_that_stands_still_twice_is_not_asked_a_third_time(self):
        adb = self.adb("uiautomator dump", times=9)
        with self.assertRaisesRegex(StoodStill, "only that call stood still. It was the second time in a row"):
            self.device.screen()
        self.assertEqual(len(adb.calls("uiautomator dump")), 2)
        self.assertFalse(self.device.is_gone)
        self.assertEqual(self.device.dump_failures, 1)
        self.assertIn("second time", self.device.last_dump_error)

    def test_a_call_that_changes_the_device_is_made_once(self):
        changes = [("input tap 20 30", lambda: self.device.tap({"bounds": "[10,20][30,40]"})),
                   ("install -r app.apk", lambda: self.device.run("install", "-r", "app.apk")),
                   ("am start", lambda: self.device.open_app())]
        for stuck, change in changes:
            with self.subTest(call=stuck):
                adb = self.adb(stuck)
                with self.assertRaisesRegex(StoodStill, f"only that call stood still. .*not made again: adb .*{stuck}"):
                    change()
                self.assertEqual([timeout for call, timeout in adb.made if stuck in call], [90])

    def test_an_answer_that_says_no_is_not_asked_again_and_is_no_standstill(self):
        adb = self.adb(refuses=True)
        with self.assertRaisesRegex(Failed, "adb shell dumpsys window failed: answered"):
            self.device.ask("dumpsys window")
        self.assertEqual(adb.calls(), ["shell dumpsys window"])

    def test_a_reading_call_has_a_limit_of_its_own_unless_it_is_given_one(self):
        adb = self.adb()
        self.device.read("exec-out", "cat", "file")
        self.device.read("exec-out", "cat", "file", timeout=5)
        self.assertEqual([timeout for _, timeout in adb.made], [90, 5])

    def test_a_picture_that_stands_still_is_taken_again_whole(self):
        adb = self.adb("exec-out screencap")
        self.device.capture("told")
        self.assertEqual((self.folder / "told.png").read_bytes(), b"a picture")
        self.assertEqual(adb.made, [("exec-out screencap -p", 60), ("shell true", 10), ("exec-out screencap -p", 60)])

    def test_the_time_of_a_standstill_is_not_taken_from_the_app(self):
        adb = self.adb("dumpsys window")
        looks = []

        def look() -> bool:
            looks.append(self.device.ask("dumpsys window"))
            return False

        with self.assertRaisesRegex(Failed, "the window: not within 60 s"):
            wait("the window", look)
        self.assertEqual(adb.now, 1000 + 90 + 60)
        self.assertEqual(len(looks), 61)


class EndOfTheCheckTest(unittest.TestCase):
    """What the check says last, and what its exit says."""

    def ends_with(self, failure: Exception) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as folder, patch("notices_emulator.Device"), patch("notices_emulator.notices_node") as node, \
                patch("notices_emulator.prepare", side_effect=failure), patch("notices_emulator.report") as told, patch("builtins.print") as log:
            node.make_certificates.return_value = ("ca", "certificate", "key", "name")
            node.State.return_value.reads = []
            code = main(Path("app"), Path("tests"), Path(folder), ["unused"])
            told.assert_called_once()
            self.assertEqual(log.call_args.kwargs, {"flush": True})
            return code, log.call_args.args[0]

    def test_a_standstill_is_an_error_of_its_own_and_a_wrong_answer_is_the_apps(self):
        code, said = self.ends_with(StoodStill("The emulator stood still."))
        self.assertEqual((code, said), (1, "::error::The notices were not checked to the end, and nothing here says that the app is wrong. The emulator stood still."))
        self.assertEqual(self.ends_with(Failed("no notice")), (1, "failed: no notice"))


if __name__ == "__main__":
    unittest.main()
