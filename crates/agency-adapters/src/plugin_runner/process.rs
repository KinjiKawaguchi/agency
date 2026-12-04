//! One call of a command: spawned in a process group of its own with the environment it is given and nothing else,
//! one request written to stdin and closed, stdout read up to a cap, standard error drained and dropped, all under one
//! deadline. Whatever way the call ends, the group is stopped and the command reaped before `call` returns. No
//! descriptor reaches the command but its standard input, output and error.
use agency_proto::plugin::MAX_ANSWER_BYTES;
use rustix::process::{kill_process_group, Pid, Signal};
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::time::{timeout_at, Instant};

/// How long a group stopped with TERM has to end before it is killed.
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
    // SAFETY: `inherited_marked` makes only system calls, which are safe between fork and exec.
    unsafe { command.pre_exec(inherited_marked) };
    // The error of a spawn is never kept: it says nothing a reader needs, and the node's words are `failed`.
    let Ok(mut child) = command.spawn() else {
        return Ended::Failed;
    };
    let group = child.id().and_then(|id| Pid::from_raw(id as i32));
    let drain = child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(drain(stderr)));
    let ended = match timeout_at(deadline, talk(&mut child, call.input)).await {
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

/// Writes the request while stdout is read, then waits for the exit.
async fn talk(child: &mut Child, input: Vec<u8>) -> Ended {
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
    let ((), read) = tokio::join!(write, capped(stdout));
    let bytes = match read {
        Ok(bytes) => bytes,
        Err(ended) => return ended,
    };
    match child.wait().await {
        Ok(status) if is_success(status) => Ended::Answered(bytes),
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
/// TERM and a short grace first. A group's id is not given to another process while any process of the group is
/// left, so the KILL reaches this group's processes only.
async fn stop(child: &mut Child, group: Option<Pid>, ended: &Ended) {
    let Some(group) = group else {
        let _ = child.kill().await;
        return;
    };
    if matches!(ended, Ended::TimedOut | Ended::TooLarge) {
        let _ = kill_process_group(group, Signal::TERM);
        let _ = tokio::time::timeout(TERM_GRACE, child.wait()).await;
    }
    let _ = kill_process_group(group, Signal::KILL);
    let _ = child.wait().await;
}

/// In the child, before exec: every descriptor above standard error is marked close-on-exec, so that the command gets
/// none that the node's process was handed down without the mark (its own carry it already). They are marked rather
/// than closed so that the one the standard library reports a failed exec through still works. Where the marking
/// fails, the command is not run.
#[cfg(target_os = "linux")]
fn inherited_marked() -> std::io::Result<()> {
    let all = libc::c_uint::MAX;
    let flags = libc::CLOSE_RANGE_CLOEXEC;
    // SAFETY: `close_range` (Linux 5.11) on descriptors only; with this flag it closes none.
    let marked = unsafe { libc::syscall(libc::SYS_close_range, 3, all, flags) };
    if marked != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// As above, one descriptor at a time up to the process's limit, since there is no `close_range` to mark them with.
#[cfg(not(target_os = "linux"))]
fn inherited_marked() -> std::io::Result<()> {
    // SAFETY: `sysconf` reads a limit.
    let limit = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) };
    // No limit to stop at is no way to know every descriptor was marked. The error is made without allocating.
    let limit = libc::c_int::try_from(limit)
        .ok()
        .filter(|limit| *limit > 0)
        .ok_or_else(|| std::io::Error::from_raw_os_error(libc::EMFILE))?;
    for descriptor in 3..limit {
        // SAFETY: `fcntl` on a descriptor number; one that is not open answers EBADF, which is no descriptor to mark.
        unsafe { libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    Ok(())
}
