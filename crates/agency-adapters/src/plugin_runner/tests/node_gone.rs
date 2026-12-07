//! What a node started ends when the node is gone. The node is a copy of this test binary that runs
//! `the_node_whose_command_outlives_it` and is killed while its command runs; the command outlives every timeout.
use super::*;
use agency_core::config::MAX_TIMEOUT_SECONDS;
use std::process::{Child, Command, Stdio};

/// Set on the copy of the test binary that plays the node: where it writes what it started.
const WRITES_TO: &str = "AGENCY_TEST_NODE_WRITES_TO";
/// Set when the command stops its reaper once it has started.
const STOPS_ITS_REAPER: &str = "AGENCY_TEST_COMMAND_STOPS_ITS_REAPER";

/// How long what the node started may outlive it: the reaper looks for its node once a second, then gives the
/// command's group its grace; the rest is a margin for a loaded machine.
const GONE_WITHIN: Duration = Duration::from_secs(10);
/// How long the node may take to start its command.
const STARTS_WITHIN: Duration = Duration::from_secs(30);

/// The command: a child in its group that ignores TERM, so that only the reaper's KILL after the grace ends it, then
/// the numbers of the child, the command and the reaper (its parent).
const STARTS: &str = "(trap '' TERM; exec sleep 300) </dev/null >/dev/null 2>&1 &\n\
    echo \"$! $$ $PPID\" > started.tmp\nmv started.tmp started\n";
/// What each number written by the node stands for, in its order.
const STARTED: [&str; 4] = [
    "the command's child",
    "the command",
    "the reaper",
    "the node",
];

const NODE_TEST: &str = "plugin_runner::tests::node_gone::the_node_whose_command_outlives_it";

/// A process known by its number and its start, so that a number taken by another process is never mistaken for it.
#[derive(Clone, Copy)]
struct Process {
    pid: i32,
    start: u64,
}

impl Process {
    /// The process that has `pid` now, if one has.
    fn of(pid: i32) -> Option<Self> {
        stat_of(pid).map(|(_, start)| Self { pid, start })
    }

    /// Whether it still runs: there, the same process, and not a zombie.
    fn is_running(self) -> bool {
        stat_of(self.pid)
            .is_some_and(|(state, start)| start == self.start && state != 'Z' && state != 'X')
    }

    /// Whether it is the same process, stopped by a signal.
    fn is_stopped(self) -> bool {
        stat_of(self.pid).is_some_and(|(state, start)| start == self.start && state == 'T')
    }

    fn killed(self) {
        if self.is_running() {
            // SAFETY: signals the process this one was, checked just above.
            unsafe { libc::kill(self.pid, libc::SIGKILL) };
        }
    }
}

/// The state and start time of `pid`, from `/proc`.
fn stat_of(pid: i32) -> Option<(char, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name, between parentheses, may hold spaces: the fields are read after its last one.
    let mut fields = stat.get(stat.rfind(')')? + 2..)?.split(' ');
    let state = fields.next()?.chars().next()?;
    let start = fields.nth(18)?.parse().ok()?;
    Some((state, start))
}

/// A copy of this test binary that runs `test` alone, with `variables`.
fn this_binary(test: &str, variables: &[(&str, &Path)]) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            test,
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .envs(variables.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Starts the node, kills it once its command runs, and gives the names of what it started
/// that is still running `GONE_WITHIN` after; it kills those before it returns.
fn left_after_the_node(stops_its_reaper: bool) -> Vec<&'static str> {
    let place = tempfile::tempdir().unwrap();
    let mut variables = vec![(WRITES_TO, place.path()), ("TMPDIR", place.path())];
    if stops_its_reaper {
        variables.push((STOPS_ITS_REAPER, place.path()));
    }
    let mut first = this_binary(NODE_TEST, &variables).spawn().unwrap();
    let Some(processes) = started(&place.path().join("started"), &mut first) else {
        panic!("the node did not start its command within {STARTS_WITHIN:?}");
    };
    // The case is a reaper its command stopped while the node was there: the node ends only once the reaper is stopped,
    // however late the command gets to it after writing what it started.
    if stops_its_reaper && !stopped_soon(processes[2]) {
        processes.iter().for_each(|process| process.killed());
        ended_first(&mut first);
        panic!("the command did not stop its reaper within {STARTS_WITHIN:?}");
    }
    processes[3].killed();
    let ended = Instant::now();
    let running = || -> Vec<&'static str> {
        STARTED[..3]
            .iter()
            .zip(&processes)
            .filter(|(_, process)| process.is_running())
            .map(|(name, _)| *name)
            .collect()
    };
    while !running().is_empty() && ended.elapsed() < GONE_WITHIN {
        std::thread::sleep(Duration::from_millis(50));
    }
    let left = running();
    processes.iter().for_each(|process| process.killed());
    ended_first(&mut first);
    left
}

/// The processes the node wrote down, once it has, all running; none if it did not within `STARTS_WITHIN`, and then
/// `first` is ended.
fn started(file: &Path, first: &mut Child) -> Option<Vec<Process>> {
    let waited = Instant::now();
    while !file.exists() {
        if waited.elapsed() > STARTS_WITHIN {
            ended_first(first);
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let text = std::fs::read_to_string(file).unwrap();
    let processes: Vec<Process> = text
        .split_whitespace()
        .map(|pid| {
            Process::of(pid.parse().unwrap()).expect("a process the node wrote down is not running")
        })
        .collect();
    assert_eq!(processes.len(), STARTED.len(), "the node wrote {text:?}");
    Some(processes)
}

/// Whether `reaper` is stopped within `STARTS_WITHIN`.
fn stopped_soon(reaper: Process) -> bool {
    let waited = Instant::now();
    while !reaper.is_stopped() {
        if waited.elapsed() > STARTS_WITHIN {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

fn ended_first(first: &mut Child) {
    let _ = first.kill();
    let _ = first.wait();
}

#[test]
fn a_command_ends_with_its_child_and_its_reaper_when_the_node_is_gone() {
    let left = left_after_the_node(false);
    assert!(
        left.is_empty(),
        "running {GONE_WITHIN:?} after the node was gone: {left:?}"
    );
}

/// The kernel continues the reaper when its node ends (the reaper's parent-death signal is CONT).
#[test]
fn a_command_that_stopped_its_reaper_ends_with_it_when_the_node_is_gone() {
    let left = left_after_the_node(true);
    assert!(
        left.is_empty(),
        "running {GONE_WITHIN:?} after the node was gone: {left:?}"
    );
}

#[tokio::test]
#[ignore = "run only by the tests above, as the node they end"]
async fn the_node_whose_command_outlives_it() {
    let out = std::env::var_os(WRITES_TO)
        .map(PathBuf::from)
        .expect("run it through the tests above");
    let script = if std::env::var_os(STOPS_ITS_REAPER).is_some() {
        format!("{STARTS}kill -STOP $PPID\nexec sleep 300\n")
    } else {
        format!("{STARTS}exec sleep 300\n")
    };
    let bench = bench();
    let plugin = bench
        .plugin("outlives", &script, &[])
        .with_timeout_seconds(MAX_TIMEOUT_SECONDS);
    let file = bench.working("outlives").join("started");
    let passed = tokio::task::spawn_blocking(move || {
        while !file.exists() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let numbers = std::fs::read_to_string(&file).unwrap();
        let line = format!("{} {}\n", numbers.trim(), std::process::id());
        std::fs::write(out.join("started.tmp"), line).unwrap();
        std::fs::rename(out.join("started.tmp"), out.join("started")).unwrap();
    });
    let _ = bench.runner.read(&plugin, &read_request()).await;
    passed.abort();
}
