"""scripts/ci/night_started.py: the second start of the nightly run of main does nothing (agency#2400)."""
from __future__ import annotations

import contextlib
import io
import os
import sys
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import night_started as ns  # noqa: E402

NOW = datetime(2026, 12, 7, 20, 0, 0, tzinfo=timezone.utc)
ENVIRONMENT = {'REPO': 'o/r', 'RUN_ID': '100'}


def made(hours_ago: float, run_id: int = 7, conclusion: str = 'success') -> dict:
    return {'id': run_id, 'conclusion': conclusion, 'created_at': (NOW - timedelta(hours=hours_ago)).strftime('%Y-%m-%dT%H:%M:%SZ')}


class Gh:
    def __init__(self, runs: list[dict] | None = None, broken: bool = False) -> None:
        self.runs, self.broken, self.asked = runs or [], broken, []

    def get(self, path: str):
        self.asked.append(path)
        if self.broken:
            raise RuntimeError('API error')
        return {'workflow_runs': self.runs}


class StartedWithin(unittest.TestCase):
    def test_a_successful_start_within_the_window_counts(self) -> None:
        self.assertTrue(ns.started_within([made(0.5)], 100, NOW))
        self.assertTrue(ns.started_within([made(19.9)], 100, NOW))

    def test_a_start_older_than_the_window_does_not(self) -> None:
        self.assertFalse(ns.started_within([made(20.1)], 100, NOW))
        self.assertFalse(ns.started_within([made(48)], 100, NOW))

    def test_a_start_that_failed_or_was_cancelled_or_has_not_ended_started_nothing(self) -> None:
        for conclusion in ('failure', 'cancelled', None):
            with self.subTest(conclusion=conclusion):
                self.assertFalse(ns.started_within([made(1, conclusion=conclusion)], 100, NOW))

    def test_this_run_is_not_its_own_earlier_start(self) -> None:
        self.assertFalse(ns.started_within([made(0.1, run_id=100)], 100, NOW))
        self.assertTrue(ns.started_within([made(0.1, run_id=100), made(3, run_id=99)], 100, NOW))

    def test_no_run_at_all_started_nothing(self) -> None:
        self.assertFalse(ns.started_within([], 100, NOW))


class TheRun(unittest.TestCase):
    def test_it_asks_for_the_successful_runs_of_the_start_on_main_and_nothing_else(self) -> None:
        gh = Gh([made(2)])
        self.assertTrue(ns.run(gh, ENVIRONMENT, NOW))
        self.assertEqual(gh.asked, ['repos/o/r/actions/workflows/main-full-start.yml/runs?branch=main&status=success&per_page=30'])

    def test_an_api_error_starts_the_night_run(self) -> None:
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertFalse(ns.run(Gh(broken=True), ENVIRONMENT, NOW))
        self.assertIn('the night run starts', out.getvalue())

    def test_an_answer_that_is_not_a_list_of_runs_starts_the_night_run(self) -> None:
        class Odd:
            def get(self, path: str):
                return {'unexpected': []}
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(ns.run(Odd(), ENVIRONMENT, NOW))

    def test_the_exit_status_is_0_when_one_started_and_1_when_none_did(self) -> None:
        for runs, status in (([made(1)], 0), ([], 1)):
            with self.subTest(status=status), mock.patch.dict(os.environ, ENVIRONMENT), mock.patch.object(ns, 'Gh', lambda runs=runs: Gh(runs)), \
                    mock.patch.object(ns, 'datetime', wraps=datetime) as clock, contextlib.redirect_stdout(io.StringIO()):
                clock.now.return_value = NOW
                self.assertEqual(ns.main(), status)


class TheWorkflow(unittest.TestCase):
    START = yaml.safe_load((ROOT / '.github' / 'workflows' / 'main-full-start.yml').read_text())

    def test_the_script_is_checked_out_before_it_runs_and_the_check_comes_before_the_dispatch_in_one_command(self) -> None:
        steps = self.START['jobs']['start']['steps']
        self.assertTrue(steps[0]['uses'].startswith('actions/checkout@'))
        self.assertIs(steps[0]['with']['persist-credentials'], False)
        self.assertEqual(steps[-1]['run'], 'python3 -I -B scripts/ci/night_started.py || gh workflow run main.yml --repo "${REPO}" --ref main -f night=true')
        self.assertEqual(steps[-1]['env']['RUN_ID'], '${{ github.run_id }}')

    def test_starts_are_queued_one_after_the_other_so_that_the_second_sees_the_first(self) -> None:
        self.assertEqual(self.START['concurrency'], {'group': 'main-full-start', 'cancel-in-progress': False})

    def test_the_clock_starts_it_at_twenty_hours_utc_and_a_run_by_hand_is_possible(self) -> None:
        on = self.START.get(True) or self.START.get('on')
        self.assertEqual(on['schedule'], [{'cron': '0 20 * * *'}])
        self.assertIn('workflow_dispatch', on)


if __name__ == '__main__':
    unittest.main()
