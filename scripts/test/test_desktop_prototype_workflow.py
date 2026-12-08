"""The desktop's check workflows: what each runs and where, and the build cache of the desktop's own workspace."""

from __future__ import annotations

import posixpath
import re
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
SETUP_RUST = yaml.safe_load((ROOT / '.github' / 'actions' / 'setup-rust' / 'action.yml').read_text())


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers_of(document: dict) -> dict:
    # YAML 1.1 reads the key `on` as the boolean True.
    return document.get(True) or document.get('on')


def triggers(document: dict) -> set[str]:
    return set(triggers_of(document))


PROTOTYPE = load('desktop-prototype.yml')
INBOX = PROTOTYPE['jobs']['inbox']
MUTANTS = load('desktop-mutants.yml')
CAPTURES = load('desktop-captures.yml')


def step(name: str) -> dict:
    return next(candidate for candidate in INBOX['steps'] if candidate.get('name') == name)


def runs(document: dict) -> str:
    return ' '.join(str(candidate.get('run', '')) for job in document['jobs'].values() for candidate in job['steps'])



# What only runs the app (a display, fonts, a Vulkan driver), which the deciding-line mutants' tests do not.
RUNTIME_ONLY = {'libvulkan1', 'mesa-vulkan-drivers', 'xvfb', 'xdotool', 'imagemagick', 'dbus-x11', 'fonts-dejavu-core', 'fonts-noto-cjk',
                'vulkan-tools'}


def packages(job: dict) -> list[str]:
    """The packages a job installs with apt, in order, without the options."""
    found = [re.search(r'apt-get install ([^;}\n]+)', candidate['run']).group(1).split() for candidate in job['steps']
             if 'apt-get install' in candidate.get('run', '')]
    assert len(found) == 1, found
    return [word for word in found[0] if not word.startswith('-')]

class WhatEachWorkflowRuns(unittest.TestCase):
    def test_the_check_of_a_pull_request_runs_neither_the_deciding_line_mutants_nor_the_captures(self) -> None:
        self.assertEqual(set(PROTOTYPE['jobs']), {'inbox', 'warm-mutants'})
        self.assertNotIn('ci/mutants.py', runs(PROTOTYPE))
        self.assertNotIn('screenshots.sh', runs(PROTOTYPE))

    def test_it_keeps_the_start_test_its_mutants_and_the_dependency_guard_on_every_runner(self) -> None:
        for name in ('Test dependency guard and mutants', 'Break the start test and the packaging checks', 'Start the app once (--smoke)'):
            with self.subTest(name):
                self.assertNotIn('runner.os', str(step(name).get('if', '')))

    def test_the_lint_runs_on_linux_only(self) -> None:
        # desktop/ has no item that only Windows compiles; its platform switches are cfg! expressions, which compile both ways on every runner.
        self.assertIn("runner.os == 'Linux'", step('Lint the workspace')['if'])

    def test_the_deciding_line_mutants_are_a_linux_job_of_their_own_that_the_merge_train_skips(self) -> None:
        job = MUTANTS['jobs']['mutants']
        self.assertEqual(job['runs-on'], 'ubuntu-latest')
        self.assertEqual(job['if'], "${{ !startsWith(github.head_ref, 'train/') }}")
        legs: dict[str, list[str]] = {}
        for leg in job['strategy']['matrix']['include']:
            legs.setdefault(leg['script'], []).append(leg['shard'])
        self.assertEqual(list(legs), ['mutants', 'client_mutants', 'inbox_mutants', 'decide_mutants', 'talk_mutants'])
        for script, shards in legs.items():
            # Every leg of a script, once: together they run each of its cases (ci/mutant_legs.py, agency#2578).
            self.assertEqual(shards, [f'{leg}/{len(shards)}' for leg in range(1, len(shards) + 1)], script)
        run = next(candidate for candidate in job['steps'] if candidate.get('name') == 'Run deciding-line mutants')
        self.assertEqual(run['env']['MUTANTS_SHARD'], '${{ matrix.shard }}')
        self.assertIn('workflow_call', triggers(MUTANTS))

    def test_the_run_of_main_builds_the_packages_the_mutants_test_in_a_job_and_a_cache_of_its_own(self) -> None:
        job = PROTOTYPE['jobs']['warm-mutants']
        self.assertIn("github.ref == 'refs/heads/main'", job['if'], 'a pull request does not save a cache, so it would only spend the time')
        self.assertIn("(inputs.os || 'ubuntu-latest') == 'ubuntu-latest'", job['if'], 'the mutants run on Linux')
        self.assertEqual(job['runs-on'], 'ubuntu-latest')
        self.assertEqual([candidate['run'] for candidate in job['steps'] if 'warm_mutants' in candidate.get('run', '')], ['python ci/warm_mutants.py'])
        setup = next(candidate for candidate in job['steps'] if candidate.get('uses') == './.github/actions/setup-rust')['with']
        self.assertEqual(setup['shared-key'], 'desktop-mutants')
        self.assertNotIn('save-cache', setup, 'the run of main saves it')

    def setup_key(self, job: dict) -> str:
        return next(candidate for candidate in job['steps'] if candidate.get('uses') == './.github/actions/setup-rust')['with']['shared-key']

    def test_the_mutants_restore_that_cache_and_the_inbox_job_does_not(self) -> None:
        # The entry of the inbox job is restored by every pull request and by the Windows run: it holds the build of the workspace and nothing else.
        key = 'desktop-mutants'
        restored = [candidate['with']['shared-key'] for candidate in MUTANTS['jobs']['mutants']['steps'] if candidate.get('uses') == './.github/actions/setup-rust']
        self.assertEqual(restored, [key])
        self.assertNotIn(key, yaml.safe_dump(INBOX), 'the inbox job names neither the key nor the script that builds for it')
        self.assertNotIn('python ci/warm_mutants.py', runs({'jobs': {'inbox': INBOX}}), 'what the inbox job builds stays the workspace')
        self.assertEqual(self.setup_key(INBOX), 'desktop-prototype')

    def test_the_mutants_job_links_against_what_the_build_it_restores_was_built_with(self) -> None:
        # The mutants' tests draw on GPUI's test platform, which opens no display and shapes no text: the legs leave out what only runs the app.
        built, linked = packages(PROTOTYPE['jobs']['warm-mutants']), packages(MUTANTS['jobs']['mutants'])
        self.assertEqual(linked, [name for name in built if name not in RUNTIME_ONLY])
        self.assertTrue(RUNTIME_ONLY <= set(built), 'each package left out is one the build installs')

    def test_every_job_that_builds_installs_the_same_packages_and_the_inbox_job_waits_for_them_before_the_build(self) -> None:
        self.assertEqual(packages(INBOX), packages(PROTOTYPE['jobs']['warm-mutants']))
        names = [candidate.get('name') for candidate in INBOX['steps']]
        start, wait = names.index('Install the Linux build and display dependencies'), names.index('Wait for the Linux build and display dependencies')
        self.assertLess(start, wait)
        self.assertLess(wait, names.index('Build the native application'))
        installing, waiting = INBOX['steps'][start], INBOX['steps'][wait]
        self.assertEqual((installing['id'], installing['background']), ('apt', True))
        self.assertNotIn('if', installing, 'a wait takes no `if`: on Windows the same step ends at once')
        self.assertIn('[ "$RUNNER_OS" = Linux ] || exit 0', installing['run'].splitlines()[0])
        self.assertEqual(waiting.get('wait'), 'apt', 'a failed install fails the job at the wait')
        self.assertNotIn('continue-on-error', waiting)
        for candidate in INBOX['steps']:
            self.assertNotIn('nohup', candidate.get('run', ''))
            self.assertNotIn('apt.status', candidate.get('run', ''))

    def test_the_tests_run_beside_the_lint_and_a_failed_test_fails_the_job_at_the_wait(self) -> None:
        names = [candidate.get('name') for candidate in INBOX['steps']]
        compiling, testing, waiting = (names.index(name) for name in ('Compile the tests', 'Test behavior and GPUI interactions', 'Wait for the tests'))
        self.assertEqual(step('Compile the tests')['run'], 'cargo test --workspace --locked --no-run')
        self.assertNotIn('background', step('Compile the tests'), 'the compile holds cargo\'s lock: the lint would wait for it')
        self.assertEqual(step('Test behavior and GPUI interactions')['run'], 'cargo test --workspace --locked')
        self.assertEqual((step('Test behavior and GPUI interactions')['id'], step('Test behavior and GPUI interactions')['background']), ('tests', True))
        self.assertNotIn('continue-on-error', step('Test behavior and GPUI interactions'))
        self.assertEqual(step('Wait for the tests')['wait'], 'tests', 'a failed test fails the job here')
        self.assertNotIn('continue-on-error', step('Wait for the tests'))
        self.assertLess(compiling, testing)
        beside = [names.index(name) for name in ('Lint the workspace', 'Test and lint the capture feature', 'Start the app once (--smoke)')]
        for index in beside:
            self.assertTrue(testing < index < waiting, 'these run while the tests do')

    def test_the_sources_are_changed_only_after_the_wait_for_the_tests_and_only_when_it_ended_well(self) -> None:
        names = [candidate.get('name') for candidate in INBOX['steps']]
        self.assertLess(names.index('Wait for the tests'), names.index('Break the start test and the packaging checks'))
        self.assertNotIn('id', step('Wait for the tests'), 'a wait has no outcome of its own: the tests step has it')
        self.assertIn("steps.tests.outcome == 'success'", step('Break the start test and the packaging checks')['if'])
        for name in names[:names.index('Wait for the tests')]:
            self.assertNotIn('app_mutants', str(step(name).get('run', '')), 'the mutants rewrite the sources the tests read')

    def test_the_captures_run_by_hand_only(self) -> None:
        self.assertEqual(triggers(CAPTURES), {'workflow_dispatch'})
        self.assertIn('screenshots.sh', runs(CAPTURES))
        callers = [f'{path.name}: {name}' for path in sorted(WORKFLOWS.glob('*.yml')) for name, job in (load(path.name).get('jobs') or {}).items()
                   if 'desktop-captures.yml' in str(job.get('uses', ''))]
        self.assertEqual(callers, [], 'no workflow calls the captures')


class WhatAPushToMainRunsFor(unittest.TestCase):
    def test_a_push_that_changes_a_crate_the_desktop_builds_from_outside_desktop_runs_its_checks(self) -> None:
        # Read from the manifests: a path dependency outside desktop/ is built by the desktop, so a change to it is checked on main too.
        outside = {}
        for manifest in (ROOT / 'desktop' / 'crates').glob('*/Cargo.toml'):
            for target in re.findall(r'path\s*=\s*"([^"]+)"', manifest.read_text()):
                crate = (manifest.parent / target).resolve()
                if not crate.is_relative_to(ROOT / 'desktop'):
                    outside[crate.relative_to(ROOT).as_posix()] = '.workspace = true' in (crate / 'Cargo.toml').read_text()
        self.assertIn('crates/agency-proto', outside, 'the manifests are read')
        # desktop-prototype.yml has no filter: main.yml calls it after every push.
        paths = triggers_of(load('desktop-windows.yml'))['push']['paths']
        for crate, inherits in outside.items():
            with self.subTest(crate=crate):
                self.assertIn(f'{crate}/**', paths)
                if inherits:
                    self.assertIn('Cargo.toml', paths, 'it takes versions from the root workspace')
        self.assertNotIn('push', triggers_of(PROTOTYPE), 'a push of its own is a second run of the commit')


class TheBuildCacheOfTheDesktopWorkspace(unittest.TestCase):
    def setup_step(self, job: dict) -> dict:
        return next(candidate for candidate in job['steps'] if candidate.get('uses') == './.github/actions/setup-rust')

    def test_the_cache_is_on_for_linux_and_names_the_directory_the_workspace_builds_into(self) -> None:
        self.assertEqual(self.setup_step(INBOX)['with'].get('cache'), "${{ runner.os == 'Linux' }}")
        for document in (PROTOTYPE, MUTANTS, CAPTURES):
            self.assertEqual(document['env']['CARGO_TARGET_DIR'], '${{ github.workspace }}/../desktop-target')

    def test_the_target_the_cache_is_given_is_the_one_cargo_builds_into(self) -> None:
        # Swatinem/rust-cache joins the target it is given to the directory of the workspace (`path.join(root, target)`), not to the checkout.
        checkout = '/work/repo/repo'
        for document in (PROTOTYPE, MUTANTS, CAPTURES):
            for job in document['jobs'].values():
                workspace_directory, target = (part.strip() for part in self.setup_step(job)['with']['workspaces'].split('->'))
                cached = posixpath.normpath(posixpath.join(checkout, workspace_directory, target))
                built = posixpath.normpath(document['env']['CARGO_TARGET_DIR'].replace('${{ github.workspace }}', checkout))
                self.assertEqual(cached, built)

    def test_only_the_check_saves_the_cache_on_main_and_the_others_read_it(self) -> None:
        self.assertNotIn('save-cache', self.setup_step(INBOX)['with'])
        self.assertEqual(SETUP_RUST['inputs']['save-cache']['default'], 'main')
        for document, saved_by in ((MUTANTS, PROTOTYPE['jobs']['warm-mutants']), (CAPTURES, INBOX)):
            for job in document['jobs'].values():
                self.assertEqual(self.setup_step(job)['with']['save-cache'], 'never')
                self.assertEqual(self.setup_step(job)['with']['shared-key'], self.setup_step(saved_by)['with']['shared-key'])

    def test_the_action_hands_the_workspaces_to_the_cache_and_defaults_to_the_root_workspace(self) -> None:
        self.assertEqual(SETUP_RUST['inputs']['workspaces']['default'], '')
        cache = next(candidate for candidate in SETUP_RUST['runs']['steps'] if candidate.get('uses', '').startswith('Swatinem/rust-cache@'))
        self.assertEqual(cache['with']['workspaces'], '${{ inputs.workspaces }}')


if __name__ == '__main__':
    unittest.main()
