#!/usr/bin/env python3
"""Whether the nightly full run of main was started in the last hours already (agency#2400).

    night_started.py            # reads REPO and RUN_ID of the environment; exit 0: a start of the night run succeeded within WINDOW_HOURS, so this one does nothing; exit 1: none did

main-full-start.yml is started by GitHub's clock (late by hours, sometimes dropped) and by a timer on the lab machine (on time). Whichever is first starts the night run, and the other
finds its run here and does nothing. Only a successful run of the start counts: one that failed started nothing. Any doubt (the API does not answer) answers 1, since two night runs cost
minutes and none costs the caches that only a full run of main saves.
"""
from __future__ import annotations

import os
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from github_api import Gh  # noqa: E402

WINDOW_HOURS = 20
WORKFLOW = 'main-full-start.yml'


def parse(moment: str) -> datetime:
    return datetime.strptime(moment, '%Y-%m-%dT%H:%M:%SZ').replace(tzinfo=timezone.utc)


def started_within(runs: list[dict], this_run: int, now: datetime, hours: int = WINDOW_HOURS) -> bool:
    """A run of the start other than this one that succeeded and was created at most `hours` ago."""
    since = now - timedelta(hours=hours)
    return any(run['id'] != this_run and run.get('conclusion') == 'success' and parse(run['created_at']) >= since for run in runs)


def run(gh: Gh, environment: dict[str, str], now: datetime | None = None) -> bool:
    """True when the night run was started already; never raises."""
    try:
        runs = gh.get(f"repos/{environment['REPO']}/actions/workflows/{WORKFLOW}/runs?branch=main&status=success&per_page=30")['workflow_runs']
        return started_within(runs, int(environment['RUN_ID']), now or datetime.now(timezone.utc))
    except Exception as problem:  # noqa: BLE001 - whatever the reason, start the night run
        print(f'could not tell ({type(problem).__name__}): the night run starts')
        return False


def main() -> int:
    environment = {name: os.environ.get(name, '') for name in ('REPO', 'RUN_ID')}
    done = run(Gh(), environment)
    print('a start of the night run succeeded in the last %d hours: nothing to do' % WINDOW_HOURS if done else 'no start of the night run in the last %d hours' % WINDOW_HOURS)
    return 0 if done else 1


if __name__ == '__main__':
    sys.exit(main())
