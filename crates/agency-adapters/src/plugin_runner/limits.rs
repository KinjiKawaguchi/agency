//! The resource limits a command runs under ("How a command is run" in docs/protocol.md): no file it writes is longer
//! than `MAX_FILE_BYTES`, it leaves no core file, and on Linux its address space is at most `MAX_ADDRESS_SPACE_BYTES`
//! (macOS does not enforce that limit, so it is not set there). Each limit is set for the soft and the hard bound, so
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
