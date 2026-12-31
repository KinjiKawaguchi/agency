"""The notices check must see the unlocked app before typing and retain evidence when the screen cannot be read."""
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, call, patch

import notices_node
from notices_device import ACTIVITY, PACKAGE, Device, Failed
from notices_emulator import report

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
        self.device.capture.side_effect = subprocess.TimeoutExpired("screencap", 60)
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
        self.device.run.assert_called_once_with("exec-out", "cat", "/data/local/tmp/ui.xml")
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

    def test_timed_out_dumps_keep_the_device_log_and_the_dump_failure(self):
        self.device.shell.return_value = "events"
        self.device.run.side_effect = subprocess.TimeoutExpired("dump", 90)
        with self.assertRaises(subprocess.TimeoutExpired):
            self.device.screen()
        report(self.device)
        self.device.capture.assert_called_once_with("failed")
        self.assertFalse((self.device.output / "screen.txt").exists())
        self.assertIn("timed out", (self.device.output / "screen-error.txt").read_text())
        self.assertEqual((self.device.output / "events.txt").read_text(), "events")


if __name__ == "__main__":
    unittest.main()
