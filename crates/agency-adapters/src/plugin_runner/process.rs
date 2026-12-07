//! One call of a command: spawned in a process group of its own with the environment it is given and nothing else,
//! one request written to stdin and closed, stdout read up to a cap, standard error drained and dropped, all under one
//! deadline. Whatever way the call ends, the group is stopped and the command reaped before `call` returns; on Linux
//! every process the command started ends too, also one that left its group (`reaper`). When the command exits, what
//! it left of its group ends at once, so that its output ends with it. No descriptor reaches the command but its
//! standard input, output and error, and it runs under the limits of `limits`.
use agency_proto::plugin::MAX_ANSWER_BYTES;
#[cfg(not(target_os = "linux"))]
use rustix::process::kill_process_group;
use rustix::process::{Pid, Signal};
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::time::{timeout_at, Instant};

/// How long a group stopped with TERM has to end before it is killed (on Linux, the reaper's grace for the command).
#[cfg(not(target_os = "linux"))]
const TERM_GRACE: Duration = Duration::from_millis(500);
/// Standard error is read in pieces of this size and each is dropped: no more of it is ever held.
const STDERR_PIECE: usize = 4 * 1024;

/// What a command is run with. `env` is all of its environment.
pub(super) struct Call {
    pub argv: Vec<String>,
    pub env: Vec<(String, super::Secret)>,
    pub dir: PathBuf,
    pub input: Vec<u8>,
    pub timeout: Duration,
}

/// How a call ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Ended {
    /// It exited 0 having written these bytes (at most `MAX_ANSWER_BYTES`).
    Answered(Vec<u8>),
    /// It could not be started, or it exited otherwise than with 0.
    Failed,
    /// It wrote more than `MAX_ANSWER_BYTES`.
    TooLarge,
    /// The deadline passed first.
    TimedOut,
}

/// Runs `call` to its end, as above.
pub(super) async fn call(call: Call) -> Ended {
    let deadline = Instant::now() + call.timeout;
    let Some((program, args)) = call.argv.split_first() else {
        return Ended::Failed;
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .envs(call.env.iter().map(|(name, value)| (name, value.expose())))
        .current_dir(&call.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    super::descriptors::none_inherited(&mut command);
    super::limits::limited(&mut command);
    #[cfg(target_os = "linux")]
    super::reaper::reaped(&mut command);
    // The error of a spawn is never kept: it says nothing a reader needs, and the node's words are `failed`.
    let Ok(mut child) = command.spawn() else {
        return Ended::Failed;
    };
    let group = child.id().and_then(|id| Pid::from_raw(id as i32));
    let drain = child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(drain(stderr)));
    let ended = match timeout_at(deadline, talk(&mut child, group, call.input)).await {
        Ok(ended) => ended,
        Err(_) => Ended::TimedOut,
    };
    // Standard error is drained until the group is stopped, so that what a command writes there as it ends (a shell
    // saying a job was stopped) does not kill it before it has ended of itself.
    stop(&mut child, group, &ended).await;
    if let Some(drain) = drain {
        drain.abort();
    }
    ended
}

/// Writes the request while stdout is read and the exit is waited for.
async fn talk(child: &mut Child, group: Option<Pid>, input: Vec<u8>) -> Ended {
    let stdin = child.stdin.take();
    let write = async move {
        if let Some(mut stdin) = stdin {
            // A command that exits without reading its request has the answer it gives: the write's error is not.
            let _ = stdin.write_all(&input).await;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return Ended::Failed;
    };
    let ((), ended) = tokio::join!(write, answered(child, group, capped(stdout)));
    ended
}

/// The answer once stdout has ended and the command has exited. A command that exits while stdout is still open (a
/// process it left holds it) has what is left of its group ended, so that stdout ends.
async fn answered(
    child: &mut Child,
    group: Option<Pid>,
    read: impl std::future::Future<Output = Result<Vec<u8>, Ended>>,
) -> Ended {
    tokio::pin!(read);
    let status = tokio::select! {
        read = &mut read => {
            return match read {
                Ok(bytes) => ended_with(child.wait().await.ok(), bytes),
                Err(ended) => ended,
            };
        }
        status = child.wait() => status.ok(),
    };
    end_what_is_left(group);
    match read.await {
        Ok(bytes) => ended_with(status, bytes),
        Err(ended) => ended,
    }
}

/// Ends what the exited command left of its group.
#[cfg(not(target_os = "linux"))]
fn end_what_is_left(group: Option<Pid>) {
    if let Some(group) = group {
        let _ = kill_process_group(group, Signal::KILL);
    }
}

/// On Linux the reaper has ended everything the command started before it exits.
#[cfg(target_os = "linux")]
fn end_what_is_left(_group: Option<Pid>) {}

fn ended_with(status: Option<ExitStatus>, bytes: Vec<u8>) -> Ended {
    match status {
        Some(status) if is_success(status) => Ended::Answered(bytes),
        _ => Ended::Failed,
    }
}

fn is_success(status: ExitStatus) -> bool {
    status.code() == Some(0)
}

/// All of `stdout` if it is at most `MAX_ANSWER_BYTES`; `TooLarge` as soon as one byte more is read.
async fn capped(stdout: impl AsyncRead + Unpin) -> Result<Vec<u8>, Ended> {
    let mut bytes = Vec::new();
    let limit = MAX_ANSWER_BYTES as u64 + 1;
    match stdout.take(limit).read_to_end(&mut bytes).await {
        Ok(_) if bytes.len() <= MAX_ANSWER_BYTES => Ok(bytes),
        Ok(_) => Err(Ended::TooLarge),
        Err(_) => Err(Ended::Failed),
    }
}

/// Reads standard error to its end and keeps none of it.
async fn drain(mut stderr: impl AsyncRead + Unpin) {
    let mut piece = vec![0u8; STDERR_PIECE];
    while matches!(stderr.read(&mut piece).await, Ok(read) if read > 0) {}
}

/// Ends what is left of the call's group and reaps the command. A call that ran out of time, or wrote too much, gets
/// TERM and a grace first. On Linux the group is the reaper's alone, and the reaper passes TERM on, gives the grace and
/// ends everything the command started before it exits, so it has its own longer grace; the reaper is signalled by its
/// own pid and only while it is not reaped (`sent`). Elsewhere the group is signalled: a group's id is not given to
/// another process while any process of the group is left, and what is assumed is that one is left when the group is
/// signalled after the command has been reaped.
async fn stop(child: &mut Child, group: Option<Pid>, ended: &Ended) {
    let Some(group) = group else {
        let _ = child.kill().await;
        return;
    };
    if matches!(ended, Ended::TimedOut | Ended::TooLarge) {
        signal_what_is_left(child, group, Signal::TERM);
        let _ = tokio::time::timeout(grace(), child.wait()).await;
    }
    signal_what_is_left(child, group, Signal::KILL);
    let _ = child.wait().await;
}

#[cfg(target_os = "linux")]
fn signal_what_is_left(child: &Child, _group: Pid, signal: Signal) {
    if let Some(reaper) = child.id().and_then(|id| Pid::from_raw(id as i32)) {
        sent(child, reaper, signal);
    }
}

#[cfg(not(target_os = "linux"))]
fn signal_what_is_left(_child: &Child, group: Pid, signal: Signal) {
    let _ = kill_process_group(group, signal);
}

/// Sends `signal` to `to`, the reaper. `child.id()` is `None` once tokio has reaped it, and until then its pid is its
/// own, alive or not yet waited for: a signal sent after the reap could reach a process that took the number.
#[cfg(target_os = "linux")]
fn sent(
    // Read only by a test build, which records whether `to` had been reaped when it was signalled.
    #[cfg_attr(not(test), allow(unused_variables))] child: &Child,
    to: Pid,
    signal: Signal,
) {
    #[cfg(test)]
    signals_sent::record(to, signal, child.id().is_none());
    let _ = rustix::process::kill_process(to, signal);
}

/// What a test reads: each signal the runner sent on this thread, with whether its process had been reaped then.
#[cfg(all(test, target_os = "linux"))]
pub(super) mod signals_sent {
    use rustix::process::{Pid, Signal};
    use std::cell::RefCell;

    thread_local! {
        static SENT: RefCell<Vec<(Pid, Signal, bool)>> = const { RefCell::new(Vec::new()) };
    }

    pub(in super::super) fn record(to: Pid, signal: Signal, was_reaped: bool) {
        SENT.with(|sent| sent.borrow_mut().push((to, signal, was_reaped)));
    }

    /// The signals sent on this thread since the last call, and none kept.
    pub(in super::super) fn taken() -> Vec<(Pid, Signal, bool)> {
        SENT.with(|sent| sent.borrow_mut().drain(..).collect())
    }
}

#[cfg(target_os = "linux")]
fn grace() -> Duration {
    super::reaper::REAPER_GRACE
}

#[cfg(not(target_os = "linux"))]
fn grace() -> Duration {
    TERM_GRACE
}
