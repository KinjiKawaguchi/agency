"""e2e.yml: the browser job is cut into parts that together hold the whole suite once (agency#2400)."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
DOCUMENT = yaml.safe_load((ROOT / '.github' / 'workflows' / 'e2e.yml').read_text())
JOB = DOCUMENT['jobs']['browser']
SHARDS = JOB['strategy']['matrix']['shard']
PROCESSES = 2


def step(name: str) -> dict:
    return next(candidate for candidate in JOB['steps'] if candidate.get('name') == name)


class TheSuiteInParts(unittest.TestCase):
    def test_the_parts_are_numbered_from_one_and_a_part_that_fails_does_not_stop_the_others(self) -> None:
        self.assertEqual(SHARDS, list(range(1, len(SHARDS) + 1)))
        self.assertGreater(len(SHARDS), 1)
        self.assertIs(JOB['strategy']['fail-fast'], False)

    def test_each_leg_runs_its_number_of_as_many_legs_as_there_are_in_processes_of_its_own(self) -> None:
        run = step('Run the end-to-end tests')
        self.assertEqual(run['env']['LEG'], '${{ matrix.shard }}')
        self.assertEqual(run['run'].strip(), '../scripts/ci/run-e2e-leg.sh "$LEG" %d %d' % (len(SHARDS), PROCESSES))
        self.assertNotIn('${{', run['run'], 'an expression in a command is a script injection: pass it with env')

    def test_a_process_keeps_its_port_results_and_report_apart_and_the_failed_ones_are_kept_for_every_process(self) -> None:
        script = (ROOT / 'scripts' / 'ci' / 'run-e2e-leg.sh').read_text()
        self.assertIn('AGENCY_E2E_PORT="$((base_port + process - 1))"', script)
        self.assertIn('E2E_REPORT_DIR="e2e-report-$process"', script)
        self.assertIn('--output "e2e-results-$process"', script)
        self.assertEqual(script.count('npm run build'), 1, 'the client is built once for the processes of a leg')
        upload = next(candidate for candidate in JOB['steps'] if candidate.get('with', {}).get('name') == 'web-e2e-report-${{ matrix.shard }}')
        self.assertEqual(upload['with']['path'].split(), ['web/e2e-report-*', 'web/e2e-results-*'])

    def test_a_preview_server_with_a_port_of_its_own_may_run_beside_another_which_vites_lock_would_refuse(self) -> None:
        config = (ROOT / 'web' / 'playwright.config.ts').read_text()
        self.assertIn("--strictPort${ownPort === undefined ? '' : ' --bypass-lock'}", config)

    def test_the_browser_tests_of_the_other_engines_run_once_in_a_job_of_their_own_that_installs_the_three_browsers(self) -> None:
        engines = DOCUMENT['jobs']['engines']
        runs = ' '.join(candidate.get('run', '') for candidate in engines['steps'])
        self.assertEqual(runs.count('npm run e2e:browsers'), 1)
        action = next(candidate for candidate in engines['steps'] if candidate.get('uses') == './.github/actions/playwright')
        self.assertEqual(action['with']['browsers'], 'chromium firefox webkit')
        self.assertFalse(any(str(candidate.get('uses', '')).endswith('/cache-on-main') for candidate in engines['steps']), 'the repository\'s caches are nearly full: the three browsers are not cached')
        for candidate in JOB['steps']:
            with self.subTest(step=candidate.get('name')):
                self.assertNotIn('e2e:browsers', candidate.get('run', ''))
                self.assertNotIn('firefox', str(candidate.get('with', {})))

    def test_the_parts_keep_their_artifacts_apart(self) -> None:
        names = [candidate['with']['name'] for candidate in JOB['steps'] if str(candidate.get('uses', '')).startswith('actions/upload-artifact@')]
        self.assertEqual(len(names), 2)
        for name in names:
            with self.subTest(name):
                self.assertRegex(name, r'-\$\{\{ matrix\.shard \}\}$')

    def test_the_readme_names_the_artifacts_of_the_parts(self) -> None:
        text = (ROOT / 'web' / 'README.md').read_text()
        self.assertIn('`web-screenshots-1` to `web-screenshots-%d`' % len(SHARDS), text)
        self.assertIsNone(re.search(r'`web-screenshots` artifact', text))


class ThePlaywrightCache(unittest.TestCase):
    KEY = "playwright-${{ runner.os }}-${{ hashFiles('web/package-lock.json') }}"

    def test_a_job_that_installs_the_browser_restores_and_saves_them_through_a_step_of_its_own_before_the_install(self) -> None:
        for name in ('browser', 'nodes'):
            with self.subTest(job=name):
                steps = DOCUMENT['jobs'][name]['steps']
                install = next(index for index, step in enumerate(steps) if step.get('uses') == './.github/actions/playwright')
                cache = steps[install - 1]
                self.assertEqual(cache['uses'], './.github/actions/cache-on-main', 'the save of a cache a composite action calls is skipped (agency#3454)')
                self.assertEqual(cache['with'], {'path': '~/.cache/ms-playwright', 'key': self.KEY})

    def test_the_install_action_has_no_cache_of_its_own(self) -> None:
        action = yaml.safe_load((ROOT / '.github' / 'actions' / 'playwright' / 'action.yml').read_text())
        self.assertNotIn('cache', action['inputs'])
        self.assertFalse([step for step in action['runs']['steps'] if 'cache' in str(step.get('uses', ''))])


class TheScreenshots(unittest.TestCase):
    def test_a_run_leaves_them_out_unless_it_is_asked_for_them_and_the_default_is_off(self) -> None:
        document = yaml.safe_load((ROOT / '.github' / 'workflows' / 'e2e.yml').read_text())
        triggers = document.get('on', document.get(True))
        for trigger in ('workflow_call', 'workflow_dispatch'):
            with self.subTest(trigger):
                self.assertEqual(triggers[trigger]['inputs']['screenshots']['type'], 'boolean')
                self.assertIs(triggers[trigger]['inputs']['screenshots']['default'], False)
        run = next(candidate for candidate in JOB['steps'] if candidate.get('name') == 'Run the end-to-end tests')
        self.assertEqual(run['env']['E2E_SCREENSHOTS'], "${{ inputs.screenshots && '1' || '0' }}")

    def test_the_artifact_of_the_screenshots_is_kept_only_when_they_were_taken(self) -> None:
        upload = next(candidate for candidate in JOB['steps'] if str(candidate.get('with', {}).get('name', '')).startswith('web-screenshots'))
        self.assertIn('inputs.screenshots', upload['if'])

    def test_every_screenshot_of_the_tests_goes_through_the_switch_and_the_area_checks_it_once(self) -> None:
        # A call of the page's or a locator's own `screenshot` is a picture the switch does not hold back; scripts/ci/check-e2e-screenshots.sh finds it,
        # in the area that the files it reads select (a change to a test selects the end-to-end area, not the scripts').
        checked = step('Check that every screenshot goes through the switch')
        self.assertEqual(checked['run'], 'scripts/ci/check-e2e-screenshots.sh')
        self.assertIn('matrix.shard == 1', checked['if'])


if __name__ == '__main__':
    unittest.main()
