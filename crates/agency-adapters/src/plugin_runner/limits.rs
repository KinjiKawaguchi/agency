//! The resource limits a command runs under ("How a command is run" in docs/protocol.md): no file it writes is longer
//! than `MAX_FILE_BYTES`, it leaves no core file, and on Linux its address space is at most `MAX_ADDRESS_SPACE_BYTES`
//! (macOS does not enforce that limit, so it is not set there), and on Linux it and what it starts can add at most
//! `MAX_NEW_TASKS` tasks to those the account has when it starts (`RLIMIT_NPROC` counts the tasks of the whole account,
//! and is checked only when a process that has the limit starts another, so it bounds the command and never the
//! node). Each limit is set for the soft and the hard bound, so
//! the command cannot raise it again, and never above a hard bound the node's process already has. Where a limit
//! cannot be set, the command is not run.
use rustix::process::{getrlimit, Resource};
use std::io;
use tokio::process::Command;

/// The longest file a command may write; writing past it ends the command (`SIGXFSZ`).
pub(super) const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// The most address space a command may map on Linux; a mapping past it fails.
#[cfg(target_os = "linux")]
pub(super) const MAX_ADDRESS_SPACE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// How many tasks (processes and threads) a command and what it starts may add to those the account has when it starts.
#[cfg(target_os = "linux")]
pub(super) const MAX_NEW_TASKS: u64 = 256;

/// The type `setrlimit` takes a resource as, which differs between platforms' bindings.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
type Limited = libc::__rlimit_resource_t;
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
type Limited = libc::c_int;

/// Has `command` set its limits when it starts.
pub(super) fn limited(command: &mut Command) {
    // The bounds are worked out here, in the node's process, since between fork and exec only system calls are safe.
    let limits = limits();
    // SAFETY: `set` makes only system calls and allocates nothing.
    unsafe { command.pre_exec(move || limits.iter().try_for_each(set)) };
}

/// Each limit, at most the hard bound the node's process has for it.
fn limits() -> Vec<(Limited, libc::rlim_t)> {
    let wanted = [
        (Resource::Fsize, libc::RLIMIT_FSIZE, MAX_FILE_BYTES),
        (Resource::Core, libc::RLIMIT_CORE, 0),
        #[cfg(target_os = "linux")]
        (Resource::As, libc::RLIMIT_AS, MAX_ADDRESS_SPACE_BYTES),
        #[cfg(target_os = "linux")]
        (
            Resource::Nproc,
            libc::RLIMIT_NPROC,
            tasks_of_this_account().saturating_add(MAX_NEW_TASKS),
        ),
    ];
    wanted
        .into_iter()
        .map(|(resource, name, most)| {
            let hard = getrlimit(resource).maximum.unwrap_or(u64::MAX);
            (
                name,
                libc::rlim_t::try_from(most.min(hard)).unwrap_or(libc::rlim_t::MAX),
            )
        })
        .collect()
}

/// How many tasks the account has now, as `RLIMIT_NPROC` counts them: the threads of every process whose real user is
/// this process's. A process `/proc` does not let this account read is not counted, so the bound can only be lower.
#[cfg(target_os = "linux")]
pub(super) fn tasks_of_this_account() -> u64 {
    let own = rustix::process::getuid().as_raw().to_string();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("status")).ok())
        .filter_map(|status| threads_of(&status, &own))
        .sum()
}

/// The `Threads:` of a `/proc/<pid>/status` text whose real user (the first number of `Uid:`) is `uid`.
#[cfg(target_os = "linux")]
fn threads_of(status: &str, uid: &str) -> Option<u64> {
    let field = |name: &str| status.lines().find_map(|line| line.strip_prefix(name));
    let real = field("Uid:")?.split_whitespace().next()?;
    if real != uid {
        return None;
    }
    field("Threads:")?.trim().parse().ok()
}

/// In the child: one limit, soft and hard.
fn set(&(resource, bound): &(Limited, libc::rlim_t)) -> io::Result<()> {
    let limit = libc::rlimit {
        rlim_cur: bound,
        rlim_max: bound,
    };
    // SAFETY: `setrlimit` with a limit it only reads.
    if unsafe { libc::setrlimit(resource, &limit) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn only_the_threads_of_a_process_whose_real_user_is_the_account_are_counted() {
        let status = |uid: &str| format!("Name:\tsh\nUid:\t{uid}\nGid:\t5\t5\t5\t5\nThreads:\t3\n");
        assert_eq!(
            threads_of(&status("1000\t1000\t1000\t1000"), "1000"),
            Some(3)
        );
        assert_eq!(threads_of(&status("1001\t1001\t1001\t1001"), "1000"), None);
        assert_eq!(
            threads_of(&status("1001\t1000\t1000\t1000"), "1000"),
            None,
            "the effective user is not counted"
        );
        assert_eq!(
            threads_of(&status("10000\t10000\t10000\t10000"), "1000"),
            None
        );
        assert_eq!(
            threads_of("Name:\tsh\nThreads:\t3\n", "1000"),
            None,
            "no Uid"
        );
    }
}
