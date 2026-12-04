"""Every model reports its result even when an earlier model fails."""

import pathlib
import shlex
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]


class ModelStepsReportIndependently(unittest.TestCase):
    def test_every_model_runs_unless_cancelled_and_keeps_its_failure(self):
        workflow = yaml.safe_load((ROOT / '.github/workflows/tla-model.yml').read_text())
        steps = workflow['jobs']['held-owner-change']['steps']
        models = [step for step in steps if 'scripts/ci/check_tla.py' in step.get('run', '')]
        configs = set()
        for step in models:
            with self.subTest(step=step['name']):
                self.assertEqual(step.get('if'), '${{ !cancelled() }}')
                self.assertFalse(step.get('continue-on-error', False))
                command = shlex.split(step['run'])
                directory = command[command.index('--spec-dir') + 1] if '--spec-dir' in command else 'spec/owner-changes'
                module = command[command.index('--module') + 1] if '--module' in command else 'HeldOwnerChange'
                config = ROOT / directory / f'{module}.cfg'
                self.assertTrue(config.is_file())
                self.assertNotIn(config, configs)
                configs.add(config)
        expected = set((ROOT / 'spec').glob('android-*/**/*.cfg'))
        expected.add(ROOT / 'spec/owner-changes/HeldOwnerChange.cfg')
        self.assertEqual(configs, expected, 'a missing model must not look like a passing run')


if __name__ == '__main__':
    unittest.main()
