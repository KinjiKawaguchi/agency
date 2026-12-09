"""The TestFlight workflow (apple-testflight.yml, agency#3941): it runs on no pull request, names the environment that holds the secrets, writes the key outside the checkout and prints no secret."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
PATH = ROOT / '.github' / 'workflows' / 'apple-testflight.yml'
TEXT = PATH.read_text()
DOCUMENT = yaml.safe_load(TEXT)
JOB = DOCUMENT['jobs']['testflight']
STEPS = JOB['steps']
# The six secrets of the environment, by name (the issue fixes them): the workflow uses exactly these.
SECRETS = {'ASC_API_KEY_P8', 'ASC_API_KEY_ID', 'ASC_API_ISSUER_ID', 'APPLE_TEAM_ID', 'APPLE_BUNDLE_ID', 'APPLE_ASSOCIATED_HOST'}
XCCONFIG_LINE = r"^printf '(DEVELOPMENT_TEAM|PRODUCT_BUNDLE_IDENTIFIER|AGENCY_ASSOCIATED_HOST) = %s\\n' \"\$APPLE_[A-Z_]+\"$"
KEY_STEP = 'Write the signing key and the signing values'


def step(name: str) -> dict:
    return next(candidate for candidate in STEPS if candidate.get('name') == name)


def triggers() -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return DOCUMENT.get(True) or DOCUMENT['on']


class WhereItRuns(unittest.TestCase):
    def test_it_runs_by_hand_and_on_an_apple_tag_and_on_no_pull_request_or_branch(self) -> None:
        on = triggers()
        self.assertEqual(set(on), {'workflow_dispatch', 'push'})
        self.assertEqual(on['push'], {'tags': ['apple-v*']}, 'a push of a branch does not start it')
        self.assertEqual(on['workflow_dispatch']['inputs']['platform']['options'], ['both', 'ios', 'macos'])

    def test_one_job_runs_on_the_image_of_xcode_27_in_the_environment_that_holds_the_secrets(self) -> None:
        self.assertEqual(list(DOCUMENT['jobs']), ['testflight'])
        self.assertEqual(JOB['runs-on'], 'xcode-27')
        self.assertEqual(JOB['environment'], 'apple-release', 'the environment has the required reviewer and limits the refs to main and the tags')

    def test_the_token_reads_the_repository_and_nothing_else_and_two_releases_do_not_run_at_once(self) -> None:
        self.assertEqual(DOCUMENT['permissions'], {'contents': 'read'})
        self.assertNotIn('permissions', JOB)
        self.assertEqual(DOCUMENT['concurrency'], {'group': 'apple-testflight-${{ github.sha }}', 'cancel-in-progress': False})

    def test_the_checkout_has_its_tags_and_keeps_no_credentials(self) -> None:
        checkout = STEPS[0]
        self.assertTrue(checkout['uses'].startswith('actions/checkout@'))
        self.assertEqual(checkout['with'], {'fetch-depth': 0, 'persist-credentials': False})

    def test_xcode_27_is_selected_and_xcodegen_is_there_before_anything_is_built(self) -> None:
        names = [candidate.get('name') for candidate in STEPS]
        select = step('Select Xcode 27')
        self.assertEqual((select['uses'], select['with']), ('./.github/actions/select-xcode', {'series': '27'}))
        self.assertLess(names.index('Select Xcode 27'), names.index('Archive and upload the iPhone app'))
        self.assertIn('xcodegen', step('Install XcodeGen')['run'])


class WhatItUploads(unittest.TestCase):
    def test_it_runs_the_script_for_each_platform_the_run_asks_for(self) -> None:
        iphone, mac = step('Archive and upload the iPhone app'), step('Archive and upload the Mac app')
        self.assertIn('apple/scripts/testflight.sh --platform ios', iphone['run'])
        self.assertIn('apple/scripts/testflight.sh --platform macos', mac['run'])
        # A tag has no input: both are built. A run by hand asks for one or both; the Mac app is built also when the iPhone app failed.
        self.assertEqual(iphone['if'], "inputs.platform != 'macos'")
        self.assertEqual(mac['if'], "${{ !cancelled() && inputs.platform != 'ios' }}")

    def test_the_summary_says_what_was_recorded_and_runs_also_after_a_failure(self) -> None:
        summary = step('Say what was uploaded')
        self.assertEqual(summary['if'], 'always()')
        self.assertIn('apple/uploads.log', summary['run'])
        self.assertIn('$GITHUB_STEP_SUMMARY', summary['run'])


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
        self.assertEqual(readers, [KEY_STEP, 'Archive and upload the iPhone app', 'Archive and upload the Mac app'])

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

    def test_the_key_and_the_signing_values_are_deleted_at_the_end_also_after_a_failure(self) -> None:
        last = STEPS[-1]
        self.assertEqual(last['if'], 'always()')
        self.assertIn('$RUNNER_TEMP/asc', last['run'])
        self.assertIn('apple/Local.xcconfig', last['run'])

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
