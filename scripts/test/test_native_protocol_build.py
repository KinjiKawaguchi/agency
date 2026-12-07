"""The host build and the Android build of the native protocol libraries run side by side (agency#2400)."""
from __future__ import annotations

import importlib.util
import threading
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]


def load():
    spec = importlib.util.spec_from_file_location('native_protocol_under_test', ROOT / 'android' / 'tools' / 'native_protocol.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class BuildNative(unittest.TestCase):
    def test_both_builds_are_running_at_the_same_time_and_their_metrics_are_joined(self) -> None:
        native = load()
        meeting = threading.Barrier(2, timeout=10)

        def host(output, env):
            meeting.wait()
            return {'host_and_generator_seconds': 1.0}

        def android(output, env):
            meeting.wait()
            return {'android_targets_seconds': 2.0}

        with mock.patch.object(native, 'build_host', host), mock.patch.object(native, 'build_android_libraries', android):
            self.assertEqual(native.build_native(Path('out'), {}), {'host_and_generator_seconds': 1.0, 'android_targets_seconds': 2.0})

    def test_a_failed_build_is_raised_after_the_other_one_ended(self) -> None:
        native = load()
        ended = threading.Event()

        def host(output, env):
            raise RuntimeError('host failed')

        def android(output, env):
            ended.wait(0.2)
            ended.set()
            return {}

        with mock.patch.object(native, 'build_host', host), mock.patch.object(native, 'build_android_libraries', android):
            with self.assertRaisesRegex(RuntimeError, 'host failed'):
                native.build_native(Path('out'), {})
        self.assertTrue(ended.is_set(), 'the other build was left running')


if __name__ == '__main__':
    unittest.main()
