"""The TestFlight workflow (apple-testflight.yml, agency#3941): it runs by hand from main only, builds a tag only when the tag is on main, names the environment that holds the secrets,
writes the key outside the checkout and prints no secret."""

from __future__ import annotations

import hashlib
import os
import re
import stat
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / '.github' / 'workflows' / 'apple-testflight.yml'
TEXT = PATH.read_text()
DOCUMENT = yaml.safe_load(TEXT)
JOB = DOCUMENT['jobs']['testflight']
STEPS = JOB['steps']
TAG_JOB = DOCUMENT['jobs']['tag']
CHECK_STEP = 'Check that the tag points at a commit on main'
# The six secrets of the environment, by name (the issue fixes them): the workflow uses exactly these.
SECRETS = {'ASC_API_KEY_P8', 'ASC_API_KEY_ID', 'ASC_API_ISSUER_ID', 'APPLE_TEAM_ID', 'APPLE_BUNDLE_ID', 'APPLE_ASSOCIATED_HOST'}
XCCONFIG_LINE = r"^printf '(DEVELOPMENT_TEAM|PRODUCT_BUNDLE_IDENTIFIER|AGENCY_ASSOCIATED_HOST) = %s\\n' \"\$APPLE_[A-Z_]+\"$"
KEY_STEP = 'Write the signing key and the signing values'
SYMBOLS_STEP = 'Check the symbols for secrets and name their builds'


def install_pin() -> str:
    return step('Install XcodeGen')['env']['XCODEGEN_SHA256']


def step(name: str) -> dict:
    return next(candidate for candidate in STEPS if candidate.get('name') == name)


def triggers() -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return DOCUMENT.get(True) or DOCUMENT['on']


class WhereItRuns(unittest.TestCase):
    def test_it_runs_only_by_hand_with_the_tag_as_an_input_and_on_no_push_or_pull_request(self) -> None:
        on = triggers()
        self.assertEqual(set(on), {'workflow_dispatch'}, 'a tag or a branch pushed starts nothing: the workflow that reads the secrets is always main\'s')
        inputs = on['workflow_dispatch']['inputs']
        self.assertEqual(set(inputs), {'tag', 'platform'})
        self.assertEqual((inputs['tag']['type'], inputs['tag']['required']), ('string', True))
        self.assertEqual(inputs['platform']['options'], ['both', 'ios', 'macos'])

    def test_the_tag_is_checked_by_a_job_with_no_environment_and_the_build_runs_after_it_on_xcode_27_in_the_environment(self) -> None:
        self.assertEqual(list(DOCUMENT['jobs']), ['tag', 'testflight'])
        self.assertEqual(TAG_JOB['if'], "github.ref == 'refs/heads/main'", 'a run started from another branch does nothing')
        self.assertNotIn('environment', TAG_JOB)
        self.assertNotIn('secrets.', str(TAG_JOB))
        self.assertEqual(JOB['needs'], 'tag')
        self.assertEqual(JOB['runs-on'], 'xcode-27')
        self.assertEqual(JOB['environment'], 'apple-release', 'the environment has the required reviewer and allows main only')

    def test_the_token_reads_the_repository_and_nothing_else_and_two_runs_of_one_tag_do_not_run_at_once(self) -> None:
        self.assertEqual(DOCUMENT['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', JOB)
        self.assertNotIn('permissions', TAG_JOB)
        self.assertEqual(DOCUMENT['concurrency'], {'group': 'apple-testflight-${{ inputs.tag }}', 'cancel-in-progress': False})

    def test_the_build_checks_out_the_commit_the_tag_job_found_on_main_with_its_tags_and_no_credentials(self) -> None:
        checkout = STEPS[0]
        self.assertTrue(checkout['uses'].startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'ref': '${{ needs.tag.outputs.commit }}', 'fetch-depth': 0, 'persist-credentials': False})
        self.assertEqual(TAG_JOB['outputs'], {'commit': '${{ steps.check.outputs.commit }}'})
        self.assertNotIn('inputs.tag', str(JOB), 'the build never reads the tag again: a tag moved after the check is not what is built')

    def test_the_tag_job_checks_out_main_and_reads_the_tag_only_through_the_environment(self) -> None:
        checkout = TAG_JOB['steps'][0]
        self.assertTrue(checkout['uses'].startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'fetch-depth': 0, 'persist-credentials': False}, 'the commit of the run, which is main\'s, with every tag')
        check = next(candidate for candidate in TAG_JOB['steps'] if candidate.get('name') == CHECK_STEP)
        self.assertEqual(check['env'], {'TAG': '${{ inputs.tag }}'})
        self.assertNotIn('${{', check['run'], 'no expression is put into the script')

    def test_xcode_27_is_selected_before_anything_is_built(self) -> None:
        names = [candidate.get('name') for candidate in STEPS]
        select = step('Select Xcode 27')
        self.assertEqual((select['uses'], select['with']), ('./.github/actions/select-xcode', {'series': '27'}))
        self.assertLess(names.index('Select Xcode 27'), names.index('Archive and upload the iPhone app'))


def run_install(pin_hash: str, archive: bytes, version: str = '9.9.9') -> tuple[int, str, bool]:
    """Runs the script of the XcodeGen step with a stand-in `curl` that delivers `archive`; returns its status, what it added to the PATH file, and whether the binary was unpacked."""
    script = step('Install XcodeGen')['run']
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / 'bin').mkdir()
        (root / 'temp').mkdir()
        (root / 'archive.zip').write_bytes(archive)
        curl = root / 'bin' / 'curl'
        curl.write_text('#!/bin/bash\nwhile [ "$#" -gt 0 ]; do case "$1" in -o) cp "$ARCHIVE" "$2"; shift 2 ;; *) shift ;; esac; done\n')
        curl.chmod(curl.stat().st_mode | stat.S_IXUSR)
        (root / 'path').write_text('')
        env = {'PATH': f"{root / 'bin'}:{os.environ['PATH']}", 'RUNNER_TEMP': str(root / 'temp'), 'GITHUB_PATH': str(root / 'path'), 'ARCHIVE': str(root / 'archive.zip'),
               'XCODEGEN_VERSION': version, 'XCODEGEN_SHA256': pin_hash}
        status = subprocess.run(['bash', '-c', script], env=env, capture_output=True, text=True).returncode
        return status, (root / 'path').read_text(), (root / 'temp' / f'xcodegen-{version}' / 'xcodegen' / 'bin' / 'xcodegen').exists()


def xcodegen_archive(reported_version: str) -> bytes:
    """A zip with the layout of the release: xcodegen/bin/xcodegen, here a script that reports a version."""
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / 'xcodegen.zip'
        with zipfile.ZipFile(path, 'w') as archive:
            entry = zipfile.ZipInfo('xcodegen/bin/xcodegen')
            entry.external_attr = 0o755 << 16
            archive.writestr(entry, f'#!/bin/bash\necho "Version: {reported_version}"\n')
        return path.read_bytes()


def run_check(tag: str, on_main: bool = True, tagged: bool = True) -> tuple[int, str]:
    """Runs the script of the tag check in a repository whose main has two commits and a side branch with one; returns its status and what it wrote to GITHUB_OUTPUT."""
    script = next(candidate for candidate in TAG_JOB['steps'] if candidate.get('name') == CHECK_STEP)['run']
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        git = ['git', '-C', str(root), '-c', 'user.name=alice', '-c', 'user.email=alice@example.com', '-c', 'commit.gpgsign=false', '-c', 'tag.gpgsign=false']
        subprocess.run([*git, 'init', '-q', '-b', 'main'], check=True)
        subprocess.run([*git, 'commit', '-q', '--allow-empty', '-m', 'one'], check=True)
        subprocess.run([*git, 'commit', '-q', '--allow-empty', '-m', 'two'], check=True)
        head = subprocess.run([*git, 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()
        subprocess.run([*git, 'checkout', '-q', '-b', 'side', 'HEAD~1'], check=True)
        subprocess.run([*git, 'commit', '-q', '--allow-empty', '-m', 'not on main'], check=True)
        if tagged:
            subprocess.run([*git, 'tag', '-a', '-m', tag, tag, 'side' if not on_main else 'main~1'], check=True)
        subprocess.run([*git, 'checkout', '-q', 'main'], check=True)
        (root / 'output').write_text('')
        (root / 'summary').write_text('')
        env = {'PATH': os.environ['PATH'], 'TAG': tag, 'GITHUB_SHA': head, 'GITHUB_OUTPUT': str(root / 'output'), 'GITHUB_STEP_SUMMARY': str(root / 'summary')}
        status = subprocess.run(['bash', '-c', script], cwd=root, env=env, capture_output=True, text=True).returncode
        expected = subprocess.run([*git, 'rev-parse', f'{tag}^{{commit}}'], capture_output=True, text=True).stdout.strip() if tagged else ''
        output = (root / 'output').read_text()
        return status, output.replace(expected, '<tag commit>') if expected else output


class WhatItBuilds(unittest.TestCase):
    def test_a_tag_on_main_gives_its_commit_to_the_build(self) -> None:
        self.assertEqual(run_check('apple-v1.2.3'), (0, 'commit=<tag commit>\n'))

    def test_a_tag_on_a_commit_that_main_does_not_hold_stops_the_run_and_gives_no_commit(self) -> None:
        self.assertEqual(run_check('apple-v1.2.3', on_main=False), (1, ''))

    def test_a_tag_that_does_not_exist_stops_the_run(self) -> None:
        self.assertEqual(run_check('apple-v1.2.3', tagged=False), (1, ''))

    def test_an_input_that_is_not_an_apple_release_tag_stops_the_run_before_git_reads_it(self) -> None:
        for tag in ('v1.2.3', 'apple-v1.2', 'apple-v1.2.3-rc.1', 'android-v1.2.3'):
            with self.subTest(tag, on_main=True):
                self.assertEqual(run_check(tag), (1, ''), 'a tag of another artifact, or a pre-release, on main is not built')
        for tag in ('v1.2.3', 'apple-v1.2', 'apple-v1.2.3-rc.1', 'main', 'apple-v1.2.3; echo x', '--all', ''):
            with self.subTest(tag):
                self.assertEqual(run_check(tag, tagged=False), (1, ''))


class WhatItBuildsWith(unittest.TestCase):
    def test_xcodegen_is_a_release_at_a_pinned_version_and_checksum_and_never_comes_from_a_package_manager(self) -> None:
        install = step('Install XcodeGen')
        self.assertRegex(install['env']['XCODEGEN_VERSION'], r'^\d+\.\d+\.\d+$')
        self.assertRegex(install['env']['XCODEGEN_SHA256'], r'^[0-9a-f]{64}$')
        self.assertNotRegex(TEXT, r'\bbrew\b|\bpip3? install\b|\bnpm (install|i)\b|\bcurl [^\n]*\|\s*(ba)?sh')
        self.assertIn('releases/download/$XCODEGEN_VERSION/xcodegen.zip', install['run'])
        names = [candidate.get('name') for candidate in STEPS]
        self.assertLess(names.index('Install XcodeGen'), names.index(KEY_STEP), 'it is installed before the key is on the disk')

    def test_a_download_that_is_not_the_pinned_one_stops_the_step_before_anything_is_unpacked_or_put_on_the_path(self) -> None:
        genuine = xcodegen_archive('9.9.9')
        status, path, unpacked = run_install(hashlib.sha256(genuine).hexdigest(), genuine)
        self.assertEqual((status, path.strip().endswith('xcodegen-9.9.9/xcodegen/bin'), unpacked), (0, True, True), 'the genuine archive installs')
        status, path, unpacked = run_install(hashlib.sha256(genuine).hexdigest(), xcodegen_archive('9.9.9') + b'tampered')
        self.assertNotEqual(status, 0)
        self.assertEqual((path, unpacked), ('', False))
        status, path, unpacked = run_install(install_pin(), genuine)
        self.assertNotEqual(status, 0, 'the checksum written in the workflow is not the one of this archive')
        self.assertEqual((path, unpacked), ('', False))

    def test_an_archive_of_another_version_than_the_pinned_one_is_not_put_on_the_path(self) -> None:
        other = xcodegen_archive('1.2.3')
        status, path, _ = run_install(hashlib.sha256(other).hexdigest(), other, version='9.9.9')
        self.assertNotEqual(status, 0)
        self.assertEqual(path, '')

    def test_the_xcodegen_that_is_pinned_comes_first_on_the_path(self) -> None:
        self.assertIn('>> "$GITHUB_PATH"', step('Install XcodeGen')['run'], 'GITHUB_PATH puts it before what the image has')


class WhatItUploads(unittest.TestCase):
    def test_it_runs_the_script_for_each_platform_the_run_asks_for(self) -> None:
        iphone, mac = step('Archive and upload the iPhone app'), step('Archive and upload the Mac app')
        self.assertIn('apple/scripts/testflight.sh --platform ios', iphone['run'])
        self.assertIn('apple/scripts/testflight.sh --platform macos', mac['run'])
        # A run asks for one or both; the Mac app is built also when the iPhone app failed.
        self.assertEqual(iphone['if'], "inputs.platform != 'macos'")
        self.assertEqual(mac['if'], "${{ !cancelled() && inputs.platform != 'ios' }}")

    def test_the_summary_says_what_was_recorded_and_runs_also_after_a_failure(self) -> None:
        summary = step('Say what was uploaded')
        self.assertEqual(summary['if'], 'always()')
        self.assertIn('apple/uploads.log', summary['run'])
        self.assertIn('$GITHUB_STEP_SUMMARY', summary['run'])


class WhatItKeeps(unittest.TestCase):
    def test_each_upload_leaves_its_symbols_in_a_folder_of_its_platform(self) -> None:
        for name, platform in (('Archive and upload the iPhone app', 'ios'), ('Archive and upload the Mac app', 'macos')):
            self.assertEqual(step(name)['env']['AGENCY_SYMBOLS_DIR'], '${{ runner.temp }}/symbols/' + platform)

    def test_the_symbols_are_kept_by_platform_and_build_number_for_as_long_as_testflight_keeps_the_build(self) -> None:
        for name, platform in (("Keep the iPhone app's symbols", 'ios'), ("Keep the Mac app's symbols", 'macos')):
            kept = step(name)
            self.assertTrue(kept['uses'].startswith('actions/upload-artifact@'))
            self.assertEqual(kept['if'], "${{ !cancelled() && steps.symbols.outputs." + platform + " != '' }}")
            self.assertEqual(
                kept['with'],
                {'name': 'dsym-' + platform + '-${{ steps.symbols.outputs.' + platform + ' }}', 'path': '${{ runner.temp }}/symbols/' + platform, 'retention-days': 90, 'if-no-files-found': 'error'},
            )

    VALUES = {
        'ASC_API_KEY_P8': '-----BEGIN PRIVATE KEY-----\nkeyline-one\nkeyline-two\n-----END PRIVATE KEY-----',
        'ASC_API_KEY_ID': 'KEYID00001',
        'ASC_API_ISSUER_ID': 'issuer-0001',
        'APPLE_TEAM_ID': 'TEAM000001',
        'APPLE_BUNDLE_ID': 'com.acme.agency',
        'APPLE_ASSOCIATED_HOST': 'agency.acme.example',
    }

    def check_symbols(self, content: str, **values: str) -> tuple[int, str, str]:
        """Runs the step over one kept file of the iPhone app that holds `content`; gives its status, its outputs and what it said."""
        with tempfile.TemporaryDirectory() as folder:
            build = Path(folder, 'symbols', 'ios', '202612250100')
            build.mkdir(parents=True)
            (build / 'Agency').write_bytes(b'\x00\xcf' + content.encode() + b'\x00')
            output = Path(folder, 'output')
            env = {'PATH': os.environ['PATH'], 'HOME': '/home/runner', 'RUNNER_TEMP': folder, 'GITHUB_OUTPUT': str(output), **self.VALUES, **values}
            done = subprocess.run(['bash', '-c', step(SYMBOLS_STEP)['run']], env=env, capture_output=True, text=True)
            return done.returncode, output.read_text() if output.exists() else '', done.stdout + done.stderr

    def test_symbols_with_no_secret_are_named_by_the_folders_the_uploads_left(self) -> None:
        status, output, said = self.check_symbols('a symbol -----BEGIN PRIVATE KEY-----')
        self.assertEqual((status, output), (0, 'ios=202612250100\nmacos=\n'), said)

    def test_symbols_that_hold_any_value_of_the_job_are_not_named_and_only_the_name_is_said(self) -> None:
        held = {name: value for name, value in self.VALUES.items() if name != 'ASC_API_KEY_P8'} | {'ASC_API_KEY_P8': 'keyline-two'}
        for name, value in held.items():
            with self.subTest(name=name):
                status, output, said = self.check_symbols(f'before {value} after')
                self.assertEqual((status != 0, output), (True, ''), said)
                self.assertIn(name, said)
                self.assertNotIn(value, said)

    def test_a_value_is_looked_for_without_the_spaces_around_it(self) -> None:
        status, output, said = self.check_symbols('before TEAM000001 after', APPLE_TEAM_ID='  TEAM000001 \r')
        self.assertEqual((status != 0, output), (True, ''), said)
        self.assertIn('APPLE_TEAM_ID', said)

    def test_a_value_that_is_empty_keeps_nothing(self) -> None:
        status, output, said = self.check_symbols('a symbol', APPLE_TEAM_ID='')
        self.assertEqual((status != 0, output), (True, ''))
        self.assertIn('APPLE_TEAM_ID is empty', said)
        # It stops there: an empty value is not looked for, since it would be found in every file.
        self.assertNotIn('hold the value', said)

    def test_symbols_that_name_the_home_folder_are_not_named(self) -> None:
        status, output, said = self.check_symbols('/home/runner/work/a.swift')
        self.assertEqual((status != 0, output), (True, ''), said)
        self.assertIn("still name the runner's home folder", said)

    def test_the_step_reads_every_value_of_the_environment(self) -> None:
        self.assertEqual(step(SYMBOLS_STEP)['env'], {name: '${{ secrets.' + name + ' }}' for name in SECRETS})


class WhatItKeepsSecret(unittest.TestCase):
    def test_the_secrets_are_exactly_the_six_of_the_environment(self) -> None:
        self.assertEqual(set(re.findall(r'secrets\.([A-Za-z0-9_]+)', TEXT)), SECRETS)

    def test_a_secret_is_read_only_in_the_env_of_a_step_and_never_in_a_script_or_an_input(self) -> None:
        for candidate in STEPS:
            with self.subTest(candidate.get('name', candidate.get('uses'))):
                self.assertNotIn('secrets.', candidate.get('run', ''))
                self.assertNotIn('secrets.', str(candidate.get('with', '')))
        self.assertNotIn('env', JOB, 'no secret is in the environment of the whole job')
        self.assertNotIn('env', DOCUMENT)
        self.assertNotIn('secrets.', str(DOCUMENT['on'] if 'on' in DOCUMENT else DOCUMENT[True]))

    def test_the_steps_that_read_the_secrets_are_the_key_and_the_two_uploads_only(self) -> None:
        readers = [candidate['name'] for candidate in STEPS if 'secrets.' in str(candidate.get('env', ''))]
        self.assertEqual(readers, [KEY_STEP, 'Archive and upload the iPhone app', 'Archive and upload the Mac app', SYMBOLS_STEP])

    def test_each_step_reads_only_the_secrets_it_needs(self) -> None:
        def read(name: str) -> set[str]:
            return set(re.findall(r'secrets\.([A-Za-z0-9_]+)', str(step(name).get('env', ''))))
        self.assertEqual(read(KEY_STEP), {'ASC_API_KEY_P8', 'APPLE_TEAM_ID', 'APPLE_BUNDLE_ID', 'APPLE_ASSOCIATED_HOST'})
        for name in ('Archive and upload the iPhone app', 'Archive and upload the Mac app'):
            self.assertEqual(read(name), {'ASC_API_KEY_ID', 'ASC_API_ISSUER_ID'}, 'the key file is read from disk, and the signing values from the file')

    def test_the_key_goes_to_a_file_outside_the_checkout_that_only_this_user_can_read(self) -> None:
        script = step(KEY_STEP)['run']
        self.assertIn('umask 077', script)
        self.assertIn('> "$RUNNER_TEMP/asc/AuthKey.p8"', script)
        self.assertNotIn('GITHUB_WORKSPACE', script)
        self.assertEqual(re.findall(r'> ([^\n]*AuthKey[^\n]*)', script), ['"$RUNNER_TEMP/asc/AuthKey.p8"'], 'the key is written once, under the runner temp directory')
        for name in ('Archive and upload the iPhone app', 'Archive and upload the Mac app'):
            self.assertIn('ASC_KEY_PATH="$RUNNER_TEMP/asc/AuthKey.p8"', step(name)['run'])
        self.assertIn('printf \'%s\\n\' "$ASC_API_KEY_P8" >', script, 'the key is written by a builtin, not as an argument of a program')

    def test_each_line_of_the_key_is_masked_before_it_is_written(self) -> None:
        script = step(KEY_STEP)['run']
        self.assertLess(script.index('::add-mask::$line'), script.index("printf '%s\\n' \"$ASC_API_KEY_P8\""))

    def test_no_script_prints_a_secret_or_traces_what_it_runs(self) -> None:
        for candidate in STEPS:
            script = candidate.get('run', '')
            with self.subTest(candidate.get('name', candidate.get('uses'))):
                self.assertNotRegex(script, r'set\s+-\w*x|bash\s+-\w*x|\bxtrace\b|showBuildSettings|\benv\b\s*$|\bprintenv\b')
                for name in ('ASC_API_KEY_P8', 'ASC_KEY_ID', 'ASC_ISSUER_ID', 'APPLE_TEAM_ID', 'APPLE_BUNDLE_ID', 'APPLE_ASSOCIATED_HOST'):
                    for line in script.splitlines():
                        if f'${name}' in line or f'${{{name}}}' in line:
                            # Only a line of the xcconfig (the group is redirected to the file, below), the write of the key, or the mask: never an echo or a print to the log.
                            self.assertRegex(line.strip(), XCCONFIG_LINE + r'|^printf \'%s\\n\' "\$ASC_API_KEY_P8" > "\$RUNNER_TEMP/asc/AuthKey.p8"$|^done <<< "\$ASC_API_KEY_P8"$', f'{name} appears in a line that may print it: {line.strip()}')

    def test_the_key_and_the_signing_values_are_deleted_also_after_a_failure_and_before_anything_is_kept(self) -> None:
        delete = step('Delete the signing key and the signing values')
        self.assertEqual(delete['if'], 'always()')
        self.assertIn('$RUNNER_TEMP/asc', delete['run'])
        self.assertIn('apple/Local.xcconfig', delete['run'])
        after = [each['name'] for each in STEPS[STEPS.index(delete) + 1:]]
        self.assertEqual(after, [SYMBOLS_STEP, "Keep the iPhone app's symbols", "Keep the Mac app's symbols"])

    def test_the_signing_values_go_to_the_file_the_script_reads_with_the_names_it_reads(self) -> None:
        script = step(KEY_STEP)['run']
        for name in ('DEVELOPMENT_TEAM', 'PRODUCT_BUNDLE_IDENTIFIER', 'AGENCY_ASSOCIATED_HOST'):
            self.assertIn(f"'{name} = %s\\n'", script)
        example = (ROOT / 'apple' / 'Local.xcconfig.example').read_text()
        for name in ('DEVELOPMENT_TEAM', 'PRODUCT_BUNDLE_IDENTIFIER', 'AGENCY_ASSOCIATED_HOST'):
            self.assertRegex(example, rf'(?m)^{name} =', 'the file the example shows')
        self.assertIn('} > apple/Local.xcconfig', script, 'the three lines go to the file the script reads')
        ignored = [(ROOT / name).read_text() for name in ('.gitignore', 'apple/.gitignore') if (ROOT / name).exists()]
        self.assertTrue(any('Local.xcconfig' in text for text in ignored), 'git ignores the file')


if __name__ == '__main__':
    unittest.main()
