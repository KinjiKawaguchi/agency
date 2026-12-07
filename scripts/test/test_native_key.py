"""The key of the native outputs (android/tools/native_key.py): what changes it, and that every change of it has a run of main that saves the outputs."""
from __future__ import annotations

import importlib.util
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'android' / 'tools'))
import native_key as KEY  # noqa: E402

_SPEC = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = PICK
_SPEC.loader.exec_module(PICK)

WORKFLOW = yaml.safe_load((ROOT / '.github' / 'workflows' / 'android-protocol.yml').read_text())
MAIN = yaml.safe_load((ROOT / '.github' / 'workflows' / 'main.yml').read_text())
INBOX = (ROOT / '.github' / 'workflows' / 'android-inbox.yml').read_text()
FILES = {'crates/agency-proto/src/lib.rs': b'a', 'Cargo.lock': b'lock', 'android/tools/native_protocol.py': b'build'}


class TheDigest(unittest.TestCase):
    def test_a_changed_byte_of_a_file_a_changed_toolchain_or_a_changed_ndk_changes_it(self) -> None:
        base = KEY.digest(FILES, 'rustc 1.90.0', '28.2')
        self.assertEqual(base, KEY.digest(dict(reversed(list(FILES.items()))), 'rustc 1.90.0', '28.2'), 'the order the files come in does not count')
        for name in FILES:
            with self.subTest(name):
                self.assertNotEqual(base, KEY.digest({**FILES, name: FILES[name] + b'x'}, 'rustc 1.90.0', '28.2'))
        self.assertNotEqual(base, KEY.digest(FILES, 'rustc 1.91.0', '28.2'))
        self.assertNotEqual(base, KEY.digest(FILES, 'rustc 1.90.0', '29.0'))

    def test_a_file_that_moves_or_a_content_that_moves_to_another_file_changes_it(self) -> None:
        self.assertNotEqual(KEY.digest({'a': b'bc'}, 't', 'n'), KEY.digest({'ab': b'c'}, 't', 'n'))
        self.assertNotEqual(KEY.digest({'a': b'x', 'b': b'y'}, 't', 'n'), KEY.digest({'a': b'y', 'b': b'x'}, 't', 'n'))
        self.assertNotEqual(KEY.digest({}, 'ab', 'c'), KEY.digest({}, 'a', 'bc'))

    def test_the_key_of_a_tree_reads_the_files_git_tracks_under_the_inputs_and_no_other(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            repository = Path(folder)
            subprocess.run(['git', 'init', '-q', str(repository)], check=True)
            for name in ('crates/agency-proto/a.rs', 'android/inbox/b.kt', 'Cargo.lock'):
                (repository / name).parent.mkdir(parents=True, exist_ok=True)
                (repository / name).write_text(name)
            (repository / 'crates/agency-proto/untracked.rs').write_text('x')
            subprocess.run(['git', '-C', folder, 'add', 'crates/agency-proto/a.rs', 'android/inbox/b.kt', 'Cargo.lock'], check=True)
            self.assertEqual(KEY.tracked_files(repository), ['Cargo.lock', 'crates/agency-proto/a.rs'])


class TheInputsAndTheRunsOfMain(unittest.TestCase):
    def test_every_push_to_main_runs_android_protocol_so_that_a_change_of_the_key_has_a_run_that_saves_it(self) -> None:
        read = KEY.tracked_files(ROOT)
        self.assertGreater(len(read), 5)
        for name in KEY.INPUTS:
            self.assertTrue(any(file == name or file.startswith(name + '/') for file in read), f'{name} is a tracked file or folder')
        calls = [job for job in MAIN['jobs'].values() if job.get('uses') == './.github/workflows/android-protocol.yml']
        self.assertEqual(len(calls), 1, 'main.yml calls the native protocol workflow once')
        self.assertNotIn('if', calls[0], 'a condition on the call leaves a change of the key without a run of main that saves it')
        self.assertNotIn('push', WORKFLOW.get(True) or WORKFLOW.get('on'), 'a push of its own is a second run of the commit')

    def test_the_picker_picks_the_native_protocol_check_for_each_file_the_key_reads(self) -> None:
        for name in KEY.tracked_files(ROOT):
            with self.subTest(name):
                self.assertIn('android-protocol', PICK.areas_of(name)[0])

    def test_a_change_of_the_workflow_that_runs_the_build_changes_the_key(self) -> None:
        # Its environment (CARGO_PROFILE_*, RUSTFLAGS, the number of jobs) and the arguments of its steps decide how the outputs are built: outputs built
        # the old way are not reused after an edit of it.
        workflow = '.github/workflows/android-protocol.yml'
        self.assertIn(workflow, KEY.INPUTS)
        self.assertIn(workflow, KEY.tracked_files(ROOT))
        text = (ROOT / workflow).read_bytes()
        files = {**FILES, workflow: text}
        self.assertNotEqual(KEY.digest(files, 't', 'n'), KEY.digest({**files, workflow: text.replace(b'CARGO_BUILD_JOBS: 4', b'CARGO_BUILD_JOBS: 2')}, 't', 'n'))
        self.assertIn(b'CARGO_BUILD_JOBS: 4', text, 'the edit this test makes is one of the file')

    def test_the_key_names_the_builder_the_ndk_the_toolchain_and_itself(self) -> None:
        self.assertIn('android/tools/native_protocol.py', KEY.INPUTS)
        self.assertIn('android/tools/native_key.py', KEY.INPUTS)
        source = (ROOT / 'android' / 'tools' / 'native_key.py').read_text()
        self.assertIn('from native_protocol import NDK', source)
        self.assertIn('"rustc", "--version", "--verbose"', source)


class TheEntries(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.steps = WORKFLOW['jobs']['native-protocol-16k']['steps']

    def named(self, name: str) -> dict:
        return next(step for step in self.steps if step.get('name') == name)

    def test_the_two_entries_are_named_by_the_key_and_saved_by_the_run_of_main(self) -> None:
        host, android = self.named('Cache the native outputs for this machine'), self.named('Cache the Android native libraries')
        self.assertEqual(host['uses'], './.github/actions/cache-on-main')
        self.assertEqual(host['with']['key'], 'android-native-host-${{ steps.native.outputs.key }}')
        self.assertEqual(android['with']['key'], 'android-native-android-${{ steps.native.outputs.key }}')
        self.assertEqual(host['with']['path'], '${{ env.NATIVE_OUTPUT_DIR }}/host')
        self.assertEqual(android['with']['path'], '${{ env.NATIVE_OUTPUT_DIR }}/android')
        self.assertEqual(self.named('Name the native outputs')['run'], 'python3 ../tools/native_key.py >> "$GITHUB_OUTPUT"')

    def test_the_checks_and_the_build_are_skipped_only_when_both_entries_were_found(self) -> None:
        cached = self.named('Use the native outputs that were cached')
        self.assertEqual(cached['id'], 'cached')
        self.assertIn('host/complete', cached['run'])
        self.assertIn('android/complete', cached['run'])
        for name in ('Build the native libraries', 'Keep the native outputs for the cache'):
            self.assertEqual(self.named(name)['if'], "steps.cached.outputs.hit != 'true'")
        restoring = [step for step in self.steps if step.get('uses') == './.github/actions/setup-rust' and 'shared-key' in step.get('with', {})]
        self.assertEqual([step['if'] for step in restoring], ["steps.cached.outputs.hit != 'true'"])
        keep = self.named('Keep the native outputs for the cache')['run']
        self.assertLess(keep.index('mkdir'), keep.index('touch'), 'the marker is written after the files')
        self.assertTrue(keep.rstrip().splitlines()[-1].lstrip().startswith('touch'))

    def test_the_toolchain_is_installed_before_the_key_is_named(self) -> None:
        names = [step.get('name') or step.get('uses') for step in self.steps]
        first = next(index for index, step in enumerate(self.steps) if step.get('uses') == './.github/actions/setup-rust')
        self.assertEqual(self.steps[first]['with']['cache'], 'false')
        self.assertLess(first, names.index('Name the native outputs'))

    def test_the_workflow_runs_each_night_on_main_for_a_new_toolchain(self) -> None:
        triggers = WORKFLOW.get(True) or WORKFLOW.get('on')
        self.assertEqual(len(triggers['schedule']), 1)
        self.assertRegex(triggers['schedule'][0]['cron'], r'^\d+ \d+ \* \* \*$')


if __name__ == '__main__':
    unittest.main()
