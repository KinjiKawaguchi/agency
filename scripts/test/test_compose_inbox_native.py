"""compose-inbox restores the native outputs that native-protocol-16k saves, and only restores them (agency#2400).

The library for this machine and the Kotlin made from it are the same for the same inputs (android/tools/native_key.py). native-protocol-16k saves them on main under
`android-native-host-<key>`, with a file `host/complete` as the last thing it writes; compose-inbox restores the entry with the restore step itself, so that it can never save one
(a save from this job would be an entry that holds whatever it had built at the end, with no `complete`), and reads it as a hit only when that file is there.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
INBOX = yaml.safe_load((WORKFLOWS / 'android-inbox.yml').read_text())['jobs']['compose-inbox']['steps']
PROTOCOL = yaml.safe_load((WORKFLOWS / 'android-protocol.yml').read_text())['jobs']['native-protocol-16k']['steps']
RESTORE = 'actions/cache/restore@'


def step(steps: list[dict], text: str) -> dict:
    found = [one for one in steps if text in one.get('run', '') or text in one.get('name', '')]
    if len(found) != 1:
        raise AssertionError(f'{len(found)} steps match {text!r}')
    return found[0]


def at(steps: list[dict], one: dict) -> int:
    return next(index for index, other in enumerate(steps) if other is one)


def native_output_dir(steps: list[dict]) -> str:
    return re.search(r"printf 'NATIVE_OUTPUT_DIR=%s(/[^\\]+)\\n' \"\$HOME\"", step(steps, "printf 'NATIVE_OUTPUT_DIR=")['run']).group(1)


class TheRestore(unittest.TestCase):
    def test_the_job_only_restores_and_with_the_restore_step_pinned_to_the_commit_cache_on_main_restores_with(self) -> None:
        restoring = [one for one in INBOX if one.get('uses', '').startswith(RESTORE)]
        self.assertEqual(len(restoring), 1)
        pin = yaml.safe_load((ROOT / '.github/actions/cache-on-main/action.yml').read_text())['runs']['steps'][1]['uses']
        self.assertEqual(restoring[0]['uses'].split(' ')[0], pin)
        text = (WORKFLOWS / 'android-inbox.yml').read_text().split('  compose-previews:')[0]
        self.assertNotRegex(text, r'actions/cache(/save)?@')
        self.assertNotIn('native-outputs-host', text)

    def test_it_restores_the_entry_native_protocol_saves_from_the_same_path_under_the_same_key(self) -> None:
        mine = step(INBOX, 'Restore the native outputs for this machine')['with']
        theirs = step(PROTOCOL, 'Cache the native outputs for this machine')['with']
        self.assertEqual(mine, theirs)
        self.assertEqual(mine['path'], '${{ env.NATIVE_OUTPUT_DIR }}/host')
        self.assertEqual(native_output_dir(INBOX), native_output_dir(PROTOCOL), 'a cache is found by its path')

    def test_the_key_is_named_by_the_one_script_after_the_toolchain_is_installed_and_before_the_restore(self) -> None:
        naming = step(INBOX, 'native_key.py')
        self.assertEqual(naming['run'].split('>>')[0].strip(), 'python3 android/tools/native_key.py')
        toolchain = next(one for one in INBOX if one.get('uses') == './.github/actions/setup-rust')
        self.assertEqual(toolchain['with'], {'cache': 'false'})
        restore = step(INBOX, 'Restore the native outputs for this machine')
        self.assertLess(at(INBOX, toolchain), at(INBOX, naming))
        self.assertLess(at(INBOX, naming), at(INBOX, restore))
        self.assertIn('steps.native.outputs.key', restore['with']['key'])


class TheHit(unittest.TestCase):
    HIT = step(INBOX, 'cp -a')

    def test_a_hit_is_an_entry_with_the_file_that_says_it_is_whole_and_nothing_else(self) -> None:
        script = self.HIT['run']
        self.assertTrue(script.lstrip().startswith('if [ -e "$NATIVE_OUTPUT_DIR/host/complete" ]; then'))
        self.assertLess(script.index('host/complete'), script.index('cp -a'))
        self.assertLess(script.index('cp -a'), script.index("echo 'hit=true'"))
        self.assertLess(script.index("echo 'hit=true'"), script.index('else'))
        self.assertIn("echo 'hit=false' >> \"$GITHUB_OUTPUT\"", script.split('else')[1])

    def test_gradle_is_told_the_outputs_are_there_only_on_a_hit_and_the_protocol_module_reads_that_name(self) -> None:
        script = self.HIT['run']
        told = "ORG_GRADLE_PROJECT_protocolNativePrebuilt=true' >> \"$GITHUB_ENV\""
        self.assertIn(told, script.split('else')[0])
        self.assertNotIn(told, script.split('else')[1])
        build = (ROOT / 'android/protocol/build.gradle.kts').read_text()
        self.assertIn('providers.gradleProperty("protocolNativePrebuilt").isPresent', build)
        self.assertRegex(build, r'buildsProtocol\("host"\)\s+onlyIf \{ !protocolNativePrebuilt \}')

    def test_the_files_go_where_gradle_reads_them_and_are_the_ones_the_saving_job_keeps(self) -> None:
        script = self.HIT['run']
        self.assertIn('"$ANDROID_OUTPUT_DIR/gradle/protocol-native"', script)
        self.assertIn('val nativeOutput = rootProject.layout.buildDirectory.dir("../protocol-native")', (ROOT / 'android/protocol/build.gradle.kts').read_text())
        self.assertIn('layout.buildDirectory.set(file("$output/gradle/$name"))', (ROOT / 'android/build.gradle.kts').read_text())
        kept = step(PROTOCOL, 'Keep the native outputs')['run']
        self.assertIn('cp -a "$PROBE_OUTPUT_DIR/host-libs" "$PROBE_OUTPUT_DIR/generated" "$NATIVE_OUTPUT_DIR/host/"', kept)
        self.assertIn('"$NATIVE_OUTPUT_DIR/host/host-libs" "$NATIVE_OUTPUT_DIR/host/generated"', script)
        self.assertTrue(kept.rstrip().splitlines()[-1].startswith('touch '), 'the marker is the last thing the saving job writes')
        self.assertIn('"$NATIVE_OUTPUT_DIR/host/complete"', kept.rstrip().splitlines()[-1])

    def test_what_the_probe_writes_beside_the_generated_kotlin_is_not_compiled_by_this_job(self) -> None:
        # The entry holds the whole `generated` directory because the probe of native-protocol-16k reads its own vectors from it; the protocol module of this job
        # compiles every file in it, and a file of the probe there does not compile without the probe's classes.
        fixtures = (ROOT / 'android/protocol-probe/tools/fixtures.py').read_text()
        written = re.search(r'output / "generated/(org/example/protocolprobe)/PublicVectors\.kt"', fixtures).group(1)
        script = self.HIT['run']
        removal = 'rm -rf "$ANDROID_OUTPUT_DIR/gradle/protocol-native/generated/%s"' % written
        self.assertIn(removal, script)
        self.assertLess(script.index('cp -a'), script.index(removal))
        self.assertLess(script.index(removal), script.index("echo 'hit=true'"))

    def test_the_rust_cache_is_restored_only_on_a_miss_and_never_saved_by_this_job(self) -> None:
        build = next(one for one in INBOX if one.get('uses') == './.github/actions/setup-rust' and 'shared-key' in one['with'])
        self.assertEqual(build['if'], "steps.cached.outputs.hit != 'true'")
        self.assertEqual(build['with']['save-cache'], 'never')


if __name__ == '__main__':
    unittest.main()
