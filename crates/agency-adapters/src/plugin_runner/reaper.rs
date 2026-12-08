//! On Linux, every process a command starts ends with its call, also one that left the call's process group or session.
//! The node's child is a reaper (`PR_SET_CHILD_SUBREAPER`): it starts the command in a process group of its own, and
//! every process the command starts that loses its parent is handed to the reaper rather than to init. When the
//! command exits, when the node asks the reaper to stop it (TERM: passed on to the command's group, with a grace), or
//! when the node is gone (the reaper has another parent; no grace then, since no one is left to wait for the command),
//! the reaper kills its children one generation after another until it has none, and exits 0 only if the command
//! exited 0.
//!
//! The reaper runs between fork and exec of the node's process, so it makes only system calls and allocates nothing.
//! It closes every descriptor but the standard three before it starts the command, among them its copy of the one
//! through which the node's spawn learns that the exec was made, so that the spawn returns whatever the command then
//! does and the call's deadline runs on its thread. It closes the standard three once the command has started, so that
//! the command's output ends when the command's processes have ended.
//! Where the reaper cannot be made (no subreaper, no list of a process's children), the command is not run.
use std::io;
use std::time::Duration;
use tokio::process::Command;

/// How long the command has between TERM and KILL, as for a group (`process::TERM_GRACE`).
const TERM_GRACE_MS: u32 = 500;
/// At most this many rounds of killing the reaper's children, a millisecond apart.
const SWEEP_ROUNDS: u32 = 2_000;
/// How long the node waits for the reaper after TERM before it kills the reaper itself: the grace, the sweep and a
/// margin.
pub(super) const REAPER_GRACE: Duration = Duration::from_millis(TERM_GRACE_MS as u64 + 3_000);

/// Has `command` start as a reaper of the command it then runs. Where `/proc` is not a mount of the node's own pid
/// namespace, the command is not run: the reaper's list of its children names them by the numbers of the mount's
/// namespace, and `kill` takes the numbers of the reaper's, so the two would name different processes.
pub(super) fn reaped(command: &mut Command) {
    // The bound and the namespace are read here, in the node's process, since between fork and exec only system calls
    // are safe.
    let bound = super::descriptors::descriptor_bound();
    let is_own_namespace = std::fs::read_to_string("/proc/self/status")
        .is_ok_and(|status| is_own_pid_namespace(&status, std::process::id()));
    // The node's number, which the reaper's parent has for as long as the node is there.
    let node = libc::pid_t::try_from(std::process::id()).unwrap_or(libc::pid_t::MAX);
    // SAFETY: `become_reaper` makes only system calls and allocates nothing; the reaper never returns.
    unsafe {
        command.pre_exec(move || {
            if !is_own_namespace {
                return Err(io::Error::from_raw_os_error(libc::EPERM));
            }
            become_reaper(bound, node)
        })
    };
}

/// Whether `status`, the text of `/proc/self/status`, comes from a `/proc` of the pid namespace of the process whose
/// own pid is `pid`: its `NSpid` names exactly one number, and that number is `pid`. A mount of an outer namespace
/// names the process once for each namespace from the mount's down to its own; a status without `NSpid` says nothing,
/// and is taken as no.
fn is_own_pid_namespace(status: &str, pid: u32) -> bool {
    let Some(numbers) = status.lines().find_map(|line| line.strip_prefix("NSpid:")) else {
        return false;
    };
    let mut numbers = numbers.split_whitespace();
    let own = pid.to_string();
    numbers.next() == Some(own.as_str()) && numbers.next().is_none()
}

/// In the node's child: returns in the command's process, which then execs, and never in the reaper. `node` is the
/// number of the node's process.
fn become_reaper(bound: Option<libc::c_int>, node: libc::pid_t) -> io::Result<()> {
    // The reaper must close every descriptor it holds, or the node would wait on it for the command's output and for
    // the start of the call; without `close_range` it closes them one at a time up to `bound`.
    let can_close_all = closed_from(libc::c_uint::MAX) || bound.is_some();
    if !can_close_all {
        return Err(io::Error::from_raw_os_error(libc::EMFILE));
    }
    // The reaper reads its children from this file; without it the command is not run.
    if !can_list_children() {
        return Err(io::Error::from_raw_os_error(libc::ENOENT));
    }
    // SAFETY: `prctl` on this process.
    if unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // The kernel sends the reaper CONT when the node ends, whatever process it is handed to: a reaper that its command
    // stopped runs again, and the reaper, which waits for CONT, looks for the node at once. Sent early (the node's
    // thread that started it ended first), CONT changes nothing: the reaper ends what it holds only once its parent is
    // no longer the node, which it also looks for once a second.
    // SAFETY: `prctl` on this process.
    if unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGCONT, 0, 0, 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let (signals, before) = blocked()?;
    closed_above_standard(bound);
    // SAFETY: the process has one thread; the child only makes system calls before it execs.
    let command = unsafe { libc::fork() };
    if command < 0 {
        return Err(io::Error::last_os_error());
    }
    if command == 0 {
        return as_the_command(&before);
    }
    for descriptor in 0..3 {
        // SAFETY: closes this process's standard descriptors, which only the command uses.
        unsafe { libc::close(descriptor) };
    }
    let code = reap(command, &signals, node);
    // SAFETY: ends the reaper without running anything of the node's process.
    unsafe { libc::_exit(code) }
}

/// Closes every descriptor above the standard three: with `close_range`, or one at a time up to `bound`. The command
/// gets the standard three only (`descriptors`), so it loses none it would have had.
fn closed_above_standard(bound: Option<libc::c_int>) {
    if !closed_from(3) {
        for descriptor in 3..bound.unwrap_or(0) {
            // SAFETY: closes this process's descriptors only; the reaper writes and reads none of them.
            unsafe { libc::close(descriptor) };
        }
    }
}

/// Closes every descriptor from `first` up with `close_range`; false where there is none (Linux before 5.9) or it is
/// refused. From `c_uint::MAX` it closes none, which asks only whether it can.
fn closed_from(first: libc::c_uint) -> bool {
    // SAFETY: closes this process's descriptors only; the reaper writes and reads none of them.
    unsafe { libc::syscall(libc::SYS_close_range, first, libc::c_uint::MAX, 0) == 0 }
}

/// Whether this kernel lists a process's children (`CONFIG_PROC_CHILDREN`).
fn can_list_children() -> bool {
    // SAFETY: a C string; the descriptor is closed at once.
    let probe = unsafe { libc::open(CHILDREN.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if probe < 0 {
        return false;
    }
    // SAFETY: a descriptor of this process.
    unsafe { libc::close(probe) };
    true
}

/// The list of the calling thread's children; the reaper has one thread.
const CHILDREN: &std::ffi::CStr = c"/proc/thread-self/children";

/// Blocks TERM, CHLD and CONT, so that the reaper waits for them, and gives the set and the mask before. A blocked CONT
/// still runs a stopped reaper again.
fn blocked() -> io::Result<(libc::sigset_t, libc::sigset_t)> {
    // SAFETY: signal sets are plain data, filled by these calls before they are read.
    unsafe {
        let mut signals: libc::sigset_t = std::mem::zeroed();
        let mut before: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&raw mut signals);
        libc::sigaddset(&raw mut signals, libc::SIGTERM);
        libc::sigaddset(&raw mut signals, libc::SIGCHLD);
        libc::sigaddset(&raw mut signals, libc::SIGCONT);
        if libc::sigprocmask(libc::SIG_BLOCK, &raw const signals, &raw mut before) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((signals, before))
    }
}

/// In the command's process: a group of its own, killed if the reaper is, and the signals it had.
fn as_the_command(before: &libc::sigset_t) -> io::Result<()> {
    // SAFETY: calls on this process only.
    unsafe {
        if libc::setpgid(0, 0) != 0
            || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0
            || libc::sigprocmask(libc::SIG_SETMASK, before, std::ptr::null_mut()) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Waits for the command to exit, for TERM, or for the node (`node`) to be gone, then ends everything left; the
/// reaper's exit code. The node's end wakes the reaper (its CONT), and the node is also looked for once a second.
fn reap(command: libc::pid_t, signals: &libc::sigset_t, node: libc::pid_t) -> libc::c_int {
    let status = loop {
        if let Some(status) = reaped_now(command) {
            break Some(status);
        }
        let signal = waited(signals, 1_000);
        // With the node gone, no one waits for the command's output or its status: the sweep kills what is left at
        // once, without the grace TERM gives.
        if is_gone(node) {
            break None;
        }
        if signal == Some(libc::SIGTERM) {
            break termed(command, signals);
        }
    };
    swept(command);
    match status {
        Some(status) if libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0 => 0,
        _ => 1,
    }
}

/// Whether the node is gone: a process whose parent ends is handed to another (a subreaper above it, or init), so the
/// reaper's parent is the node exactly as long as the node is there.
fn is_gone(node: libc::pid_t) -> bool {
    // SAFETY: reads this process's parent.
    unsafe { libc::getppid() != node }
}

/// Reaps every child that has ended; the command's status if it was one of them.
fn reaped_now(command: libc::pid_t) -> Option<libc::c_int> {
    let mut found = None;
    loop {
        let mut status = 0;
        // SAFETY: waits for this process's children only, without blocking.
        let ended = unsafe { libc::waitpid(-1, &raw mut status, libc::WNOHANG) };
        if ended <= 0 {
            return found;
        }
        if ended == command {
            found = Some(status);
        }
    }
}

/// The signal of `signals` that came within `millis`, if any.
fn waited(signals: &libc::sigset_t, millis: u32) -> Option<libc::c_int> {
    let wait = libc::timespec {
        tv_sec: libc::time_t::from(millis / 1_000),
        tv_nsec: libc::c_long::from(millis % 1_000) * 1_000_000,
    };
    // SAFETY: waits for a blocked signal; no information is asked for.
    let signal = unsafe { libc::sigtimedwait(signals, std::ptr::null_mut(), &raw const wait) };
    (signal > 0).then_some(signal)
}

/// TERM to the command's group, and its status if it exits within the grace.
fn termed(command: libc::pid_t, signals: &libc::sigset_t) -> Option<libc::c_int> {
    // SAFETY: signals the command's group only.
    unsafe { libc::killpg(command, libc::SIGTERM) };
    for _ in 0..TERM_GRACE_MS / 10 {
        if let Some(status) = reaped_now(command) {
            return Some(status);
        }
        waited(signals, 10);
    }
    reaped_now(command)
}

/// Kills the reaper's children, a generation a round (the children of one it kills are handed to it), until none is
/// left.
fn swept(command: libc::pid_t) {
    for _ in 0..SWEEP_ROUNDS {
        killed_children();
        reaped_now(command);
        let mut status = 0;
        // SAFETY: asks whether this process has any child left, without blocking.
        let left = unsafe { libc::waitpid(-1, &raw mut status, libc::WNOHANG) };
        if left < 0 {
            return;
        }
        let pause = libc::timespec {
            tv_sec: 0,
            tv_nsec: 1_000_000,
        };
        // SAFETY: sleeps this thread.
        unsafe { libc::nanosleep(&raw const pause, std::ptr::null_mut()) };
    }
}

/// Sends KILL to each child of the reaper its children file lists whole in one read (`each_whole_pid`).
fn killed_children() {
    let mut list = [0u8; 4096];
    // SAFETY: a C string; the descriptor is closed below.
    let file = unsafe { libc::open(CHILDREN.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if file < 0 {
        return;
    }
    // SAFETY: reads into the buffer, at most its length.
    let read = unsafe { libc::read(file, list.as_mut_ptr().cast(), list.len()) };
    // SAFETY: the descriptor opened above.
    unsafe { libc::close(file) };
    let Ok(read) = usize::try_from(read) else {
        return;
    };
    each_whole_pid(&list[..read], |pid| {
        // SAFETY: a child of the reaper.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    });
}

/// Calls `each` with every pid `list` holds whole. The kernel writes a space after each pid, so digits with none after
/// them are a pid the end of the read cut short: never given, so that the next round reads it whole. Allocates
/// nothing, as the reaper may not.
fn each_whole_pid(list: &[u8], mut each: impl FnMut(libc::pid_t)) {
    let mut pid: libc::pid_t = 0;
    for &byte in list {
        if byte.is_ascii_digit() {
            pid = pid
                .saturating_mul(10)
                .saturating_add(libc::pid_t::from(byte - b'0'));
            continue;
        }
        if pid > 0 {
            each(pid);
        }
        pid = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn only_a_proc_of_the_processs_own_pid_namespace_is_its_own() {
        let status =
            |numbers: &str| format!("Name:\tagency\nPid:\t7\nNSpid:{numbers}\nNSpgid:\t7\n");
        for (numbers, is_own) in [
            ("\t7", true),
            (" 7 ", true),
            ("\t12345\t7", false),
            ("\t7\t1", false),
            ("\t12345", false),
            ("\t70", false),
            ("", false),
        ] {
            assert_eq!(
                is_own_pid_namespace(&status(numbers), 7),
                is_own,
                "{numbers:?}"
            );
        }
        assert!(
            !is_own_pid_namespace("Name:\tagency\nPid:\t7\n", 7),
            "no NSpid"
        );
    }

    fn whole(list: &[u8]) -> Vec<libc::pid_t> {
        let mut pids = Vec::new();
        each_whole_pid(list, |pid| pids.push(pid));
        pids
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        /// A list as the kernel writes it, cut at every point: exactly the pids whose space was read are given.
        #[test]
        fn a_list_cut_anywhere_gives_exactly_the_pids_read_whole(
            pids in proptest::collection::vec(1..=4_194_304i32, 0..12)
        ) {
            let list: String = pids.iter().map(|pid| format!("{pid} ")).collect();
            for cut in 0..=list.len() {
                let read_whole: Vec<libc::pid_t> = pids
                    .iter()
                    .scan(0, |end, pid| {
                        *end += pid.to_string().len() + 1;
                        Some((*end, *pid))
                    })
                    .filter(|(end, _)| *end <= cut)
                    .map(|(_, pid)| pid)
                    .collect();
                prop_assert_eq!(whole(&list.as_bytes()[..cut]), read_whole, "cut at {}", cut);
            }
        }
    }
}
