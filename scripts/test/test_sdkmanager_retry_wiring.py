"""Every download of the Android SDK goes through android/tools/sdkmanager_retry.py, which runs again a package that came down damaged.

The one call that does not is the install of the compile packages the runner image lacks (android-inbox.yml): it runs only when the image has none of them,
and a fake sdkmanager at the path of the image stands in for it in its test.
"""
from __future__ import annotations

import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
RAW = 'cmdline-tools/latest/bin/sdkmanager'
RETRY = 'android/tools/sdkmanager_retry.py'
WITHOUT_RETRY = 'Install the Android compile packages the image lacks'


def steps_with(text: str) -> list[tuple[str, str]]:
    found = []
    for path in sorted(WORKFLOWS.glob('*.yml')):
        for job, body in (yaml.safe_load(path.read_text()).get('jobs') or {}).items():
            for step in body.get('steps') or []:
                if text in step.get('run', ''):
                    found.append((f'{path.name}:{job}', step.get('name', '')))
    return found


class SdkManagerRetry(unittest.TestCase):
    def test_a_download_of_the_sdk_goes_through_the_retry(self) -> None:
        raw = [(where, name) for where, name in steps_with(RAW) if name != WITHOUT_RETRY]
        self.assertEqual(raw, [], 'these steps run sdkmanager itself: a package that comes down damaged fails them')

    def test_the_three_workflows_that_install_packages_use_it(self) -> None:
        used = {where.split(':')[0] for where, _ in steps_with('/sdkmanager_retry.py')}
        self.assertEqual(used, {'android-inbox.yml', 'android-protocol.yml', 'release-android.yml'})

    def test_the_retry_is_run_from_the_repository_root_or_the_probe_directory(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            text = path.read_text()
            probe = 'working-directory: android/protocol-probe' in text
            for line in text.splitlines():
                if '/sdkmanager_retry.py' in line and 'python3' in line:
                    self.assertIn('python3 ../tools/sdkmanager_retry.py' if probe else f'python3 {RETRY}', line)

    def test_the_tests_of_the_retry_run_in_a_job(self) -> None:
        self.assertIn('python3 android/tools/test_sdkmanager_retry.py', (WORKFLOWS / 'android-client.yml').read_text())


if __name__ == '__main__':
    unittest.main()
