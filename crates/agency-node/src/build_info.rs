//! The commit this node was built from (`build.rs`), told by `agency --version` and by the Client API's about
//! answer, so that what a machine runs can be read and not only inferred from its release.
use agency_proto::about::Build;

/// What `agency --version` prints after the name: the release, and the commit with whether the tree was changed
/// (`0.5.0 (commit 1a2b3c4d5)`, `0.5.0 (commit 1a2b3c4d5, dirty)`, or `0.5.0 (commit unknown)`).
pub const VERSION_LINE: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (commit ",
    env!("AGENCY_BUILD_COMMIT"),
    env!("AGENCY_BUILD_DIRTY_SUFFIX"),
    ")"
);

/// The commit of this build, or `None` when the build did not know it.
pub fn build() -> Option<Build> {
    of(
        env!("AGENCY_BUILD_COMMIT"),
        env!("AGENCY_BUILD_DIRTY") == "true",
    )
}

fn of(commit: &str, is_dirty: bool) -> Option<Build> {
    (commit != "unknown").then(|| Build::new(commit, is_dirty))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_commit_is_no_build_and_a_known_one_keeps_whether_it_was_dirty() {
        assert_eq!(of("unknown", true), None);
        assert_eq!(of("1a2b3c4d5", false), Some(Build::new("1a2b3c4d5", false)));
        assert_eq!(of("1a2b3c4d5", true), Some(Build::new("1a2b3c4d5", true)));
    }
}
