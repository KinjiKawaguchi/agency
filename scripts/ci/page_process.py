#!/usr/bin/env python3
"""Whether the web process of a page that hangs ends when its view is let go (apple-page-tests.yml, agency#4111).

A probe app (apple/AgencyKit/Tests/PageProcess) makes the page's real session with a page that never stops, and says what it does by `MARK` lines. This script runs the probe, finds the page's own web
process from outside (the one new web content process of the platform that is busy when the page has run for five seconds), and reads it with `kill -0`:

- `keep` is the control: the view is held to the end, and the process must be seen alive at 5 s and at 15 s. A run that finds no such process fails: it would have seen nothing either after a release.
- `release` ends the page as a screen does when it closes: the process must be alive just before, and gone within two seconds of the release.
- `watch` and `watch-loading` leave the ending to the hang watch of the session, for a page that hangs after it is drawn and one that hangs while it loads: the process must be alive at 3 s, and gone within
  two seconds of the moment the probe says the watch has told it.

Each mark says when the probe said it, by the machine's own clock, which the host reads too. A busy runner can read a mark long after that: a reading that finds the process gone when the probe had already let
the page go says nothing, and the trial is run once more (`late_marks`, `counted_run`). A process that is gone before the page was let go is wrong at once, whatever the delay.

    page_process.py <mac|ios> <trials> <probe executable | simulator udid> <relay directory> [report]

With `report` the run measures and prints what is wrong as `REPORT:` lines and ends with status 0: a job that reads and does not gate.
"""
import os
import subprocess
import sys
import time
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field
from pathlib import Path

# mutants: skip next line: only where the sibling module is looked for; an index of the path decides nothing here
sys.path.insert(0, str(Path(__file__).resolve().parent))

import page_process_evidence as evidence  # noqa: E402

BUSY_PERCENT = 30.0
GONE_WITHIN_SECONDS = 2.0
POLL_SECONDS = 0.05
BUNDLE = 'test.pageprobe'
FINDING_MARKS = ('alive-5s', 'alive-3s')
ENDING_MARKS = ('released', 'told')
HELD_MARKS = (*FINDING_MARKS, 'releasing', 'alive-15s')  # said while the view is held: the process must be there
RUNS_AFTER_LAST_LOOK = 2.0  # seconds the probe holds the view after `alive-15s`, before it ends by itself
RUNS_AFTER_RELEASE = 6.0  # seconds the probe runs after an ending mark, before it ends by itself
ENDING_MODES = ('release', 'watch', 'watch-loading')
MOST_SAID = 20
EVIDENCE_LINES = 40
REPORT_AGE_SECONDS = 300.0


@dataclass
class Trial:
    mode: str
    pid: int | None = None
    alive: dict[str, bool] = field(default_factory=dict)
    gone_after: float | None = None
    state: str = ''
    notes: list[str] = field(default_factory=list)
    seen: dict[int, float] = field(default_factory=dict)
    tries: int = 0
    running_after_search: bool = True
    late: bool = False
    said: list[str] = field(default_factory=list)
    marks: list[str] = field(default_factory=list)
    said_at: dict[str, float] = field(default_factory=dict)
    read_at: dict[str, float] = field(default_factory=dict)
    release_read_by: float = 0.0


def cpu_amount(text: str) -> float:
    """A CPU column of `ps` as a number: a percent as it is, a CPU time `[[dd-]hh:]mm:ss.ss` in seconds."""
    if ':' not in text:
        return float(text)
    days, _, clock = text.rpartition('-')
    seconds = 0.0
    for part in clock.split(':'):
        seconds = seconds * 60 + float(part)
    return seconds + (float(days) * 86400 if days else 0.0)


def candidates(platform: str, listing: str) -> dict[int, float]:
    """The web content processes of the platform in a `ps -ax -o pid=,<%cpu or time>=,command=` listing, with that column as a number. The iPhone simulator's run from the runtime's own folder."""
    found: dict[int, float] = {}
    for line in listing.splitlines():
        parts = line.split(None, 2)
        if len(parts) < 3:
            continue
        in_simulator = 'simruntime' in parts[2]
        if platform == 'mac' and 'com.apple.WebKit.WebContent' in parts[2] and not in_simulator:
            found[int(parts[0])] = cpu_amount(parts[1])
        if platform == 'ios' and 'WebContentExtension' in parts[2] and in_simulator:
            found[int(parts[0])] = cpu_amount(parts[1])
    return found


def web_commands(listing: str) -> list[str]:
    """The pid and the last 60 characters of the command of every process that has WebContent in its command: what a reading that finds nothing was looking at."""
    found = []
    for line in listing.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and 'WebContent' in parts[2]:
            found.append(f'{parts[0]} ...{parts[2][-60:]}')
    return found


def busy_between(first: dict[int, float], second: dict[int, float], seconds: float) -> dict[int, float]:
    """The CPU percent each process used between two readings of its CPU time: what it is doing now, and not its average since it began (a process a page reuses has a low average)."""
    return {pid: 100.0 * (used - first[pid]) / seconds for pid, used in second.items() if pid in first}


def busy_new_pid(before: Iterable[int], now: dict[int, float]) -> int | None:
    """The one process that was not there before and is busy; none when there is none or more than one, since a pid that is not certain is not read."""
    known = set(before)
    busy = [pid for pid, percent in now.items() if pid not in known and percent > BUSY_PERCENT]
    return busy[0] if len(busy) == 1 else None


FINDING_TRIES = 6
SEARCH_SECONDS = 2 * FINDING_TRIES - 1  # each try reads for a second (busy_now) and the tries are a second apart


def find_busy_pid(before: set[int], find: Callable[[], dict[int, float]], sleep: Callable[[float], None]) -> int | None:
    """The page's process, looked for up to `FINDING_TRIES` times a second apart: the page is still hanging, and the listing of a busy runner can miss the one reading."""
    for attempt in range(FINDING_TRIES):
        pid = busy_new_pid(before, find())
        if pid is not None or attempt == FINDING_TRIES - 1:
            return pid
        sleep(1.0)
    return None


def mark_of(line: str) -> tuple[str, float | None] | None:
    """The mark a line of the probe says and the second it was said at (none when it names no time), or none for a line that is no mark."""
    words = line.split()
    if words[:1] != ['MARK'] or len(words) not in (2, 3):
        return None
    if len(words) == 2:
        return words[1], None
    try:
        return words[1], float(words[2])
    except ValueError:
        return None


def run_trial(mode: str, lines: Iterable[str], before: set[int], find: Callable[[], dict[int, float]],
              is_alive: Callable[[int], bool], clock: Callable[[], float], sleep: Callable[[float], None],
              state_of: Callable[[int], str] = lambda pid: '', log: Callable[[str], None] = lambda text: None,
              is_running: Callable[[], bool] = lambda: True) -> Trial:
    """Reads the probe's lines as they come; each mark after the first five seconds is a reading of the page's process. A process can end by itself when the probe ends, so a release that is read
    after the probe has ended (a late find of the process) or whose window runs past the probe's end says nothing: it is marked late and fails."""
    trial = Trial(mode)
    for line in lines:
        if line.split()[:1] == ['NOTE']:
            trial.notes.append(line.strip())
            continue
        said = mark_of(line)
        if said is None:
            if line.strip():
                trial.said = [*trial.said, line.strip()][-MOST_SAID:]
            continue
        mark, said_at = said
        trial.marks.append(mark)
        if said_at is not None:
            trial.said_at[mark] = said_at
        if mark in FINDING_MARKS:
            def look() -> dict[int, float]:
                trial.seen = find()
                trial.tries += 1
                log(f'  try {trial.tries} to find the page process: the web processes and the percent of CPU each used in the last second: {trial.seen}')
                return trial.seen

            trial.pid = find_busy_pid(before, look, sleep)
            if trial.pid is None:
                trial.running_after_search = is_running()
        if trial.pid is not None:
            trial.alive[mark] = is_alive(trial.pid)
        if trial.tries:
            trial.read_at[mark] = clock()
        if mark in ENDING_MARKS and trial.pid is not None:
            read_release(trial, is_alive, clock, sleep, state_of, is_running)
            trial.release_read_by = clock()
    return trial


def read_release(trial: Trial, is_alive: Callable[[int], bool], clock: Callable[[], float], sleep: Callable[[float], None],
                 state_of: Callable[[int], str], is_running: Callable[[], bool]) -> None:
    """Whether the process is gone within the window after the release, counted only while the probe still runs."""
    assert trial.pid is not None
    if not is_running():
        trial.late = True
        return
    trial.gone_after = wait_until_gone(trial.pid, is_alive, clock, sleep)
    if trial.gone_after is None:
        trial.state = state_of(trial.pid)
    elif not is_running():
        trial.gone_after = None
        trial.late = True


def wait_until_gone(pid: int, is_alive: Callable[[int], bool], clock: Callable[[], float], sleep: Callable[[float], None]) -> float | None:
    """Seconds until the process is gone, read every 50 ms, or none when it is still there after the limit."""
    start = clock()
    while is_alive(pid):
        if clock() - start >= GONE_WITHIN_SECONDS:
            return None
        sleep(POLL_SECONDS)
    return clock() - start


FOUND_NOTHING = 'no one busy web process was found at 5 s: the control sees nothing, so the run says nothing'
ENDED_DURING_SEARCH = 'the probe ended or crashed while the search ran, and the page\'s process went with it: nothing says the process was ever missing'
NEVER_SEARCHED = 'the find mark never came: the probe ended or crashed before 5 s, so nothing was searched for'
SEARCHED_AFTER_THE_END = 'the search began after the probe had run its whole course (it said all its marks): the host read it late, and the page\'s process was gone before it was looked for'


READ_LATE = 'the runner was late: the host read the page\'s process only after the probe had let the page go or had ended, so the reading says neither that the process stays nor that it goes'


def let_go_at(trial: Trial) -> float | None:
    """The second from which the page's process may be gone and nothing is wrong: when the probe said it let the page go, or the end of the control. None when the probe never came so far: it crashed or was ended."""
    for mark in ENDING_MARKS:
        if mark in trial.said_at:
            return trial.said_at[mark]
    return trial.said_at['alive-15s'] + RUNS_AFTER_LAST_LOOK if 'alive-15s' in trial.said_at else None


def late_marks(trial: Trial) -> list[str]:
    """The marks whose reading says nothing, because it came too late for what it found. While the view is held only a process that is gone can be a late reading's doing (one that is there was there before), and a
    reading in time that found it gone counts for the ones after it. A release is read late when more than the window had passed before the process was looked at and it was gone, or when the probe had come to its own end: one that no longer ran before that crashed, and is no late reading."""
    end = let_go_at(trial)
    if end is None:
        return []
    gone = [mark for mark in HELD_MARKS if mark in trial.read_at and not trial.alive.get(mark, False)]
    late = [mark for mark in gone if trial.read_at[mark] > end]
    if late != gone:
        return []
    for mark in ENDING_MARKS:
        if mark in trial.read_at:
            is_gone_late = trial.gone_after is not None and trial.read_at[mark] - end > GONE_WITHIN_SECONDS
            if is_gone_late or (trial.late and trial.release_read_by - end > RUNS_AFTER_RELEASE):
                late.append(mark)
    return late


def delays(trial: Trial) -> str:
    """How long after the probe said each mark its reading was done, for the log; the first one has the search in it."""
    return ', '.join(f'{mark} {trial.read_at[mark] - said_at:.1f} s' for mark, said_at in trial.said_at.items() if mark in trial.read_at)


def last_mark(mode: str) -> str:
    """The last mark the probe says in a mode before it ends by itself."""
    return 'alive-15s' if mode == 'keep' else 'after-6s'


def problems(trial: Trial) -> list[str]:
    """What is wrong with a trial, by name; nothing when it holds."""
    late = late_marks(trial)
    if trial.pid is None:
        if not trial.tries:
            return [NEVER_SEARCHED]
        if late:
            return [READ_LATE]
        if trial.running_after_search:
            return [FOUND_NOTHING]
        return [SEARCHED_AFTER_THE_END if last_mark(trial.mode) in trial.marks else ENDED_DURING_SEARCH]
    found: list[str] = []
    if trial.late and not set(ENDING_MARKS) & set(late):
        return ['the release was read when the probe had ended or ended during the reading, and the process can end with the probe: the reading says nothing']
    if trial.mode == 'keep':
        found += [f'the view is kept and the process is not alive at {mark}' for mark in ('alive-5s', 'alive-15s') if mark not in late and not trial.alive.get(mark, False)]
    if trial.mode == 'release' and 'releasing' not in late and not trial.alive.get('releasing', False):
        found.append('the process was not alive just before the release')
    if trial.mode.startswith('watch') and 'alive-3s' not in late and not trial.alive.get('alive-3s', False):
        found.append('the process was not alive before the watch told')
    if trial.mode in ENDING_MODES and trial.gone_after is None and not trial.late:
        found.append(f'the process is still alive {GONE_WITHIN_SECONDS:g} s after the page was let go')
    return found or ([READ_LATE] if late else [])


def log_of_probe(target: str, run: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run) -> list[str]:
    """The last lines the simulator's log has of the probe app in the two minutes before now: what the simulator knows of how the app ended."""
    command = ['xcrun', 'simctl', 'spawn', target, 'log', 'show', '--last', '2m', '--style', 'compact', '--predicate', 'process == "pageprobe"']
    try:
        done = run(command, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.SubprocessError) as error:
        return [f'the simulator log could not be read: {type(error).__name__}']
    return done.stdout.splitlines()[-EVIDENCE_LINES:] or ['the simulator log has no line of the probe']


def crash_reports(directory: Path, now: float) -> list[str]:
    """The reports the host wrote of a crash of the probe app in the last five minutes, each as its name and its first lines."""
    found: list[str] = []
    for report in sorted(directory.glob('pageprobe*.ips')):
        if now - report.stat().st_mtime <= REPORT_AGE_SECONDS:
            found.append(f'{report.name}:')
            found += report.read_text(errors='replace').splitlines()[:EVIDENCE_LINES]
    return found or ['no crash report of the probe was written']


OUTSIDE_THE_PAGE = 'the end came from outside the page: '


def host_evidence(platform: str, target: str, trial: Trial, log: Callable[[str], None]) -> str | None:
    """What was kept of a probe that ended while its page's process was searched for, since the end itself says nothing of why: what the probe printed, and on the simulator its log and the crash reports.
    On the simulator it answers the verdict too, which names the first thing the evidence gives (`page_process_evidence.cause_of_end`): the end of the probe's app is not the page's."""
    log('  what the probe said before it ended: ' + (' | '.join(trial.said) if trial.said else 'nothing but its marks'))
    if platform != 'ios':
        return None
    directory = Path.home() / 'Library' / 'Logs' / 'DiagnosticReports'
    now = time.time()
    log('  what the simulator log says of the probe app:')
    lines = log_of_probe(target)
    for line in lines:
        log(f'    {line}')
    log('  what the host wrote of a crash of the probe app:')
    for line in crash_reports(directory, now):
        log(f'    {line}')
    reports = {path.name: evidence.read_capped(path) for path in evidence.reports_in_window(directory, now, REPORT_AGE_SECONDS)}
    verdict = OUTSIDE_THE_PAGE + evidence.cause_of_end(reports, lines)
    log(f'  {verdict}')
    return verdict


def say(text: str) -> None:
    """A line of the log, shown at once."""
    # mutants: skip next line: flushing only decides when a line of the log shows
    print(text, flush=True)


def ps_listing(column: str = '%cpu') -> str:
    return subprocess.run(['ps', '-ax', '-o', f'pid=,{column}=,command='], capture_output=True, text=True, check=True).stdout


def busy_now(platform: str, sleep: Callable[[float], None] = time.sleep, seconds: float = 1.0) -> dict[int, float]:
    """The web content processes of the platform with the CPU percent each used in the last second."""
    first = candidates(platform, ps_listing('time'))
    sleep(seconds)
    listing = ps_listing('time')
    busy = busy_between(first, candidates(platform, listing), seconds)
    if not busy:
        say(f'  no web process of the platform was listed; the processes with WebContent in their command: {web_commands(listing)}')
    return busy


def process_exists(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def process_state(pid: int) -> str:
    """The state, parent, age and CPU of a process that is still there, as `ps` gives them: what is said of a page's process that outlives its view."""
    done = subprocess.run(['ps', '-o', 'stat=,ppid=,etime=,%cpu=', '-p', str(pid)], capture_output=True, text=True)
    return done.stdout.strip() or 'not listed'


def linger(pid: int, limit: float, report: Callable[[float, str], None] = lambda seconds, state: None) -> float | None:
    """How long the process stays after the probe has ended, read every 250 ms up to `limit` (its state is reported every five seconds); none when it is there still."""
    start = time.monotonic()
    reported = 0.0
    while process_exists(pid):
        elapsed = time.monotonic() - start
        if elapsed >= limit:
            return None
        if elapsed >= reported:
            report(elapsed, process_state(pid))
            reported += 5.0
        time.sleep(0.25)
    return time.monotonic() - start


def probe_command(platform: str, target: str, mode: str, relay: str, placement: str = 'shown') -> list[str]:
    if platform == 'mac':
        return [target, mode, relay, placement]
    return ['xcrun', 'simctl', 'launch', '--console', target, BUNDLE, mode, relay]


APP_COMMAND = 'PageProbe.app/pageprobe'


def pid_of_app(listing: str) -> int | None:
    """The pid of the simulator's probe app in a `ps -ax -o pid=,command=` listing: the app runs from the folder it was installed from, and the host sees it."""
    for line in listing.splitlines():
        parts = line.split(None, 1)
        if len(parts) == 2 and parts[0].isdigit() and APP_COMMAND in parts[1]:
            return int(parts[0])
    return None


class AppPid:
    """The pid of the simulator app, found in the process table when the probe says its first mark: `simctl launch --console` outlives the app by a couple of seconds and prints the app's pid late,
    so the probe runs while this pid does."""

    def __init__(self, listing: Callable[[], str]) -> None:
        self.listing = listing
        self.pid: int | None = None

    def watching(self, lines: Iterable[str]) -> Iterable[str]:
        for line in lines:
            if self.pid is None and line.startswith('MARK '):
                self.pid = pid_of_app(self.listing())
            yield line

    def is_running(self) -> bool:
        return self.pid is not None and process_exists(self.pid)


def run_one(platform: str, target: str, mode: str, relay: str, placement: str, label: str) -> list[str]:
    """One run of the probe, read and printed; what is wrong with it, by name."""
    before = set(candidates(platform, ps_listing('time')))
    probe = subprocess.Popen(probe_command(platform, target, mode, relay, placement), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    assert probe.stdout is not None
    app = AppPid(lambda: ps_listing('time'))
    trial = run_trial(mode, app.watching(probe.stdout), before, lambda: busy_now(platform), process_exists, time.monotonic, time.sleep, process_state, say,
                      app.is_running if platform == 'ios' else lambda: probe.poll() is None)
    status = probe.wait()
    readings = ' '.join(f'{mark}={"alive" if alive else "gone"}' for mark, alive in trial.alive.items())
    gone = 'not gone' if trial.gone_after is None else f'gone {trial.gone_after:.2f} s after the page was let go'
    say(f'{label} {mode}: pid {trial.pid} {readings} {gone if mode != "keep" else ""}'.rstrip())
    if delays(trial):
        say(f'  read after the probe said it: {delays(trial)}')
    for note in trial.notes:
        say(f'  {note}')
    found = problems(trial)
    if {ENDED_DURING_SEARCH, NEVER_SEARCHED, SEARCHED_AFTER_THE_END} & set(found):
        verdict = host_evidence(platform, target, trial, say)
        if verdict and SEARCHED_AFTER_THE_END not in found:
            found = found + [verdict]
    if mode != 'keep' and trial.pid is not None and trial.gone_after is None:
        after = linger(trial.pid, 60.0, lambda seconds, state: say(f'  {seconds:4.1f} s after the probe ended: {state}'))
        say(f'  the process ({trial.state}) {"is there 60 s after the probe ended" if after is None else f"was gone {after:.1f} s after the probe ended"}')
    return found + ([f'the probe ended with status {status}'] if status else [])


RUN_AGAIN = {
    FOUND_NOTHING: 'the first run found no process',
    SEARCHED_AFTER_THE_END: 'the first run was read after the probe had ended',
    READ_LATE: 'the first run was read late',
}


def counted_run(platform: str, target: str, mode: str, relay: str, label: str) -> list[str]:
    """A counted trial. A run that read nothing of the page's process says nothing (neither that the process stays nor that it goes), so it is run once more, and the second run is the one that counts. Three kinds of run
    are read so: one whose search ran and found no process at all while the probe still ran (a runner can stall for longer than the search lasts), one whose search began after the probe had said all its marks and
    ended with status 0 (the host read the probe's lines late: the stall was before the search, and the page's process was already let go), and one whose marks were read
    so late that the page had been let go before its process was looked at (`late_marks`). A run that never searched (no find mark came: the probe ended or crashed first),
    one that ended while the search ran without having said all its marks (a probe that crashed), and one that read the process wrong are never run again. The second run is a whole run of the probe, which reads the
    processes that are there before it starts again, and a second run that reads nothing fails (a process that was there before the probe, as a warmed one is, is never the page's, so it is nothing twice)."""
    found = run_one(platform, target, mode, relay, 'shown', label)
    if len(found) != 1 or found[0] not in RUN_AGAIN:
        return found
    say(f'  {label} {mode}: again: {RUN_AGAIN[found[0]]}, and says nothing; this run counts')
    return run_one(platform, target, mode, relay, 'shown', f'{label}, again')


def warm_up(platform: str, target: str, relay: str) -> None:
    """One run of the probe before the counted trials, whose result is not read: the first web view on a simulator that has just been booted can take longer than the search for the page's process lasts (a trial
    that found nothing at all, then every later one found it on the first try). The rule of the counted trials is the same, and a run that fails here says so and does not fail the job."""
    for problem in run_one(platform, target, WARM_UP_MODE, relay, 'shown', 'warm-up (not counted)'):
        say(f'  WARM-UP, not counted: {problem}')


WARM_UP_MODE = 'keep'


def main(argv: list[str]) -> int:
    if len(argv) not in (5, 6) or argv[1] not in ('mac', 'ios') or not argv[2].isdigit() or int(argv[2]) < 1 or (len(argv) == 6 and argv[5] != 'report'):
        print(__doc__, file=sys.stderr)
        return 2
    platform, trials, target, relay = argv[1], int(argv[2]), argv[3], argv[4]
    is_report = len(argv) == 6
    failed = False
    if platform == 'ios':
        warm_up(platform, target, relay)
    for number in range(trials):
        for mode in ('keep', 'release', 'watch', 'watch-loading'):
            found = counted_run(platform, target, mode, relay, f'trial {number}')
            for problem in found:
                print(f'  {"REPORT" if is_report else "FAIL"}: {problem}', file=sys.stderr)
            failed = failed or bool(found)
    if platform == 'mac':
        for placement in ('offscreen', 'none'):
            run_one(platform, target, 'release', relay, placement, f'reading, view {placement}')
        for reading in ('release-long', 'release-close', 'release-blank-wait'):
            run_one(platform, target, reading, relay, 'shown', f'reading, {reading}')
    return 1 if failed and not is_report else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
