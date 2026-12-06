//! No descriptor reaches a command but its standard input, output and error. Before exec, the child marks every
//! descriptor above standard error close-on-exec, so that one the node's process was handed down without the mark
//! (its own carry it already) is not passed on. They are marked rather than closed so that the one the standard
//! library reports a failed exec through still works. Where the marking cannot be done, the command is not run.
use std::io;
use tokio::process::Command;

/// Has `command` mark every descriptor above standard error close-on-exec when it starts.
pub(super) fn none_inherited(command: &mut Command) {
    // The bound is read here, in the node's process, since between fork and exec only system calls are safe.
    let bound = descriptor_bound();
    // SAFETY: `marked_above_standard` makes only system calls and allocates nothing.
    unsafe { command.pre_exec(move || marked_above_standard(bound)) };
}

/// One past the highest descriptor the process can hold: the hard limit, since a soft limit lowered later leaves the
/// descriptors above it open, and on macOS at most `kern.maxfilesperproc`. None when nothing bounds it.
pub(super) fn descriptor_bound() -> Option<libc::c_int> {
    let hard = rustix::process::getrlimit(rustix::process::Resource::Nofile).maximum;
    let bound = match (hard, per_process_cap()) {
        (Some(hard), Some(cap)) => hard.min(cap),
        (Some(bound), None) | (None, Some(bound)) => bound,
        (None, None) => return None,
    };
    libc::c_int::try_from(bound).ok()
}

#[cfg(target_os = "macos")]
fn per_process_cap() -> Option<u64> {
    let mut cap: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    // SAFETY: the name is a C string, and `cap` and `size` are an int and its size.
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.maxfilesperproc".as_ptr(),
            (&raw mut cap).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (read == 0).then(|| u64::try_from(cap).ok()).flatten()
}

#[cfg(not(target_os = "macos"))]
fn per_process_cap() -> Option<u64> {
    None
}

/// In the child: `close_range` marks them all at once where there is one (Linux 5.11), and otherwise, or where it is
/// refused (an older kernel, a seccomp profile), they are marked one at a time up to `bound`.
fn marked_above_standard(bound: Option<libc::c_int>) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let (all, flags) = (libc::c_uint::MAX, libc::CLOSE_RANGE_CLOEXEC);
        // SAFETY: `close_range` on descriptors only; with this flag it closes none.
        if unsafe { libc::syscall(libc::SYS_close_range, 3, all, flags) } == 0 {
            return Ok(());
        }
        let refused = io::Error::last_os_error();
        if !close_range_is_missing(refused.raw_os_error()) {
            return Err(refused);
        }
    }
    marked_one_at_a_time(bound)
}

/// The answers of a kernel or a seccomp profile that does not take `close_range`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn close_range_is_missing(error: Option<i32>) -> bool {
    matches!(error, Some(libc::ENOSYS | libc::EPERM | libc::EINVAL))
}

/// Without a bound there is no way to know every descriptor was marked. The error is made without allocating.
fn marked_one_at_a_time(bound: Option<libc::c_int>) -> io::Result<()> {
    let bound = bound.ok_or_else(|| io::Error::from_raw_os_error(libc::EMFILE))?;
    for descriptor in 3..bound {
        // SAFETY: `fcntl` on a descriptor number; one that is not open answers EBADF, which is no descriptor to mark.
        unsafe { libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy of standard input without close-on-exec, and whether it has the mark.
    fn unmarked() -> libc::c_int {
        // SAFETY: `dup` of the test's own standard input; the copy is closed by the test that made it.
        let copy = unsafe { libc::dup(0) };
        assert!(copy > 2 && !is_marked(copy), "{copy}");
        copy
    }

    fn is_marked(descriptor: libc::c_int) -> bool {
        // SAFETY: `fcntl` reads the descriptor's flags.
        unsafe { libc::fcntl(descriptor, libc::F_GETFD) & libc::FD_CLOEXEC != 0 }
    }

    #[test]
    fn one_at_a_time_marks_a_descriptor_below_the_bound_and_without_a_bound_refuses() {
        let copy = unmarked();
        marked_one_at_a_time(Some(copy + 1)).unwrap();
        assert!(is_marked(copy));
        // SAFETY: the copy made above, closed once.
        unsafe { libc::close(copy) };
        assert_eq!(
            marked_one_at_a_time(None).unwrap_err().raw_os_error(),
            Some(libc::EMFILE)
        );
    }

    #[test]
    fn the_bound_is_above_every_descriptor_held() {
        let copy = unmarked();
        let bound = descriptor_bound().unwrap();
        // SAFETY: the copy made above, closed once.
        unsafe { libc::close(copy) };
        assert!(bound > copy, "{bound} {copy}");
    }

    #[test]
    fn a_missing_close_range_falls_back_and_any_other_refusal_does_not() {
        for missing in [libc::ENOSYS, libc::EPERM, libc::EINVAL] {
            assert!(close_range_is_missing(Some(missing)), "{missing}");
        }
        for other in [libc::EBADF, libc::ENOMEM] {
            assert!(!close_range_is_missing(Some(other)), "{other}");
        }
        assert!(!close_range_is_missing(None));
    }
}
