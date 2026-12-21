#!/usr/bin/env python3
"""What the iPhone simulator and its host know of how the page probe's app ended (agency#5106).

Run after the trials of `page-process-ios` when the job failed: `page_process_evidence.py <udid> <folder>` writes into <folder> the simulator's log of the last forty minutes, every report the
host wrote in those minutes, the host's log of the probe and of the memory kills, and the state of the machine, so that a failure that began outside the page can be read afterwards. The
folder is uploaded as an artifact, so **nothing of the environment is read or written**: no variable, no token, no file of the runner's home but the reports of the crashes (`~/Library/Logs/DiagnosticReports`),
and the processes are listed by their names, never by their arguments.

`cause_of_end` is the same reading in one line, for the verdict of `page_process.py`: the first thing the evidence names.
"""

from __future__ import annotations

import json
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path

WINDOW_SECONDS = 40 * 60.0
REPORT_SUFFIXES = ('.ips', '.crash', '.diag', '.spin')
MOST_BYTES = 2_000_000
MOST_PROCESSES = 10
COMMAND_SECONDS = 120
NOTHING_KEPT = 'nothing was kept of how the app ended'

SIMULATOR_PREDICATE = 'process == "pageprobe" OR process BEGINSWITH "com.apple.WebKit" OR process == "SpringBoard" OR process == "runningboardd" OR process == "launchd_sim"'
HOST_PREDICATE = 'process == "pageprobe" OR eventMessage CONTAINS "jetsam" OR eventMessage CONTAINS "memorystatus"'

Run = Callable[..., subprocess.CompletedProcess]


def reports_in_window(directory: Path, now: float, window: float = WINDOW_SECONDS) -> list[Path]:
    """The reports of a crash, a memory kill, a hang or a diagnosis that the host wrote in the last `window` seconds, oldest first."""
    try:
        found = [path for path in directory.iterdir() if path.suffix in REPORT_SUFFIXES and now - path.stat().st_mtime <= window]
    except OSError:
        return []
    return sorted(found, key=lambda path: path.stat().st_mtime)


def read_capped(path: Path) -> str:
    """The text of a report, at most `MOST_BYTES` of it."""
    with path.open('rb') as handle:
        return handle.read(MOST_BYTES).decode(errors='replace')


def command_text(command: list[str], run: Run = subprocess.run) -> str:
    """What a command printed, at most `MOST_BYTES` of it, or the name of what stopped it. A command that cannot be run is never an error of the job that keeps the evidence."""
    try:
        done = run(command, capture_output=True, text=True, timeout=COMMAND_SECONDS)
    except (OSError, subprocess.SubprocessError) as error:
        return f'could not be run: {type(error).__name__}\n'
    return (done.stdout or '')[:MOST_BYTES]


def largest_processes(listing: str) -> str:
    """The header and the first `MOST_PROCESSES` lines of a listing that is sorted by memory."""
    return '\n'.join(listing.splitlines()[:MOST_PROCESSES + 1]) + '\n'


def commands(udid: str) -> dict[str, list[str]]:
    """What is asked of the machine, by the name of the file that keeps the answer. A process is listed by its name (`comm`), never by its arguments or its environment."""
    return {
        'simulator-log.txt': ['xcrun', 'simctl', 'spawn', udid, 'log', 'show', '--last', '40m', '--style', 'compact', '--predicate', SIMULATOR_PREDICATE],
        'host-log.txt': ['log', 'show', '--last', '40m', '--style', 'compact', '--predicate', HOST_PREDICATE],
        'simulators.txt': ['xcrun', 'simctl', 'list', 'devices'],
        'runtimes.txt': ['xcrun', 'simctl', 'list', 'runtimes'],
        'system.txt': ['sw_vers'],
        'memory.txt': ['vm_stat'],
        'memory-pressure.txt': ['memory_pressure'],
        'processes.txt': ['ps', '-Axmo', 'pid,rss,%cpu,comm'],
    }


def collect(udid: str, folder: Path, now: float, reports_directory: Path, run: Run = subprocess.run) -> list[str]:
    """Writes the evidence into `folder` and answers the names of the files, in the order they were written."""
    folder.mkdir(parents=True, exist_ok=True)
    written: list[str] = []
    for name, command in commands(udid).items():
        text = command_text(command, run)
        (folder / name).write_text(largest_processes(text) if name == 'processes.txt' else text)
        written.append(name)
    for path in reports_in_window(reports_directory, now):
        (folder / f'report-{path.name}').write_text(read_capped(path))
        written.append(f'report-{path.name}')
    return written


def member(data: dict, key: str) -> dict:
    """A member of a report that is an object, and an empty one for any other."""
    value = data.get(key)
    return value if isinstance(value, dict) else {}


def describe_report(name: str, text: str) -> str:
    """One line of what a report of the probe says: its exception, its signal and why it ended. The first line of a report is its header, the rest is one JSON document."""
    body = text.split('\n', 1)[1] if '\n' in text else text
    try:
        data = json.loads(body)
    except ValueError:
        data = {}
    if not isinstance(data, dict):
        data = {}
    exception = member(data, 'exception')
    termination = member(data, 'termination')
    parts = [str(value) for value in (exception.get('type'), exception.get('signal'), termination.get('indicator') or termination.get('reason')) if value]
    return f'a report of the probe ({name}): ' + (', '.join(parts) if parts else 'its words could not be read')


def cause_of_end(reports: dict[str, str], simulator_log: list[str]) -> str:
    """The first thing the evidence names, most telling first: a report of the probe itself, a memory kill that names it, a report of any other process (a web process that died, the simulator's services),
    the last line the simulator's log has of the app, and then that nothing was kept. Reports are given by file name; the log by its lines."""
    for name, text in reports.items():
        if name.startswith('pageprobe'):
            return describe_report(name, text)
    for name, text in reports.items():
        if name.startswith('JetsamEvent'):
            return f'a memory kill report ({name}) ' + ('names the probe' if 'pageprobe' in text else 'does not name the probe')
    if reports:
        return f'a report of another process ({next(iter(reports))}) was written while the probe ran'
    for line in reversed(simulator_log):
        if 'pageprobe' in line:
            return f'the simulator log ends with: {line.strip()}'
    return NOTHING_KEPT


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    written = collect(argv[1], Path(argv[2]), time.time(), Path.home() / 'Library' / 'Logs' / 'DiagnosticReports')
    print(f'kept {len(written)} files: ' + ' '.join(written))
    return 0


if __name__ == '__main__':
    # mutants: skip next line: the entry point of the script; `main` is judged by its tests
    sys.exit(main(sys.argv))
