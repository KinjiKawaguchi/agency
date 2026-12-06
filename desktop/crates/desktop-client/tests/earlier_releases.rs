//! What earlier nodes answered (`testdata/releases/<tag>/client/`, kept by `scripts/release/snapshot-data.sh`) must
//! still be read by today's desktop app (docs/compatibility.md, "Checks in CI"): the desktop app is installed
//! apart from its node, so it reads the answers of any node that still serves it, newer or older.
mod support;

use desktop_client::inbox::SourceKind;
use std::path::{Path, PathBuf};
use support::{FixtureTransport, TEAM_PATH};

/// The kept releases, each with the directory of what its node answered, by tag.
fn kept_releases() -> Vec<(String, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../testdata/releases");
    let mut kept: Vec<(String, PathBuf)> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| {
            let tag = path.file_name().unwrap().to_string_lossy().into_owned();
            (tag, path.join("client"))
        })
        .collect();
    kept.sort();
    kept
}

fn answer(directory: &Path, name: &str) -> Vec<u8> {
    std::fs::read(directory.join(name)).unwrap_or_else(|_| {
        panic!(
            "{} has no {name}: a kept release keeps what the desktop reads",
            directory.display()
        )
    })
}

#[test]
fn releases_are_kept_for_the_check_to_read() {
    assert!(
        kept_releases().len() >= 2,
        "the newest release and the minor releases before it are kept"
    );
}

/// The number of root changes an answer of `/api/me` lists, which the client reads for the owner only.
fn root_changes_listed(me: &[u8]) -> usize {
    let value: serde_json::Value = serde_json::from_slice(me).unwrap();
    value["rootChanges"].as_array().map_or(0, Vec::len)
}

#[test]
fn the_inbox_of_every_kept_release_is_read() {
    for (tag, directory) in kept_releases() {
        let local = answer(&directory, "team-snapshot-local.json");
        let me = answer(&directory, "me.json");
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, &me)
            .with(TEAM_PATH, 200, &local)
            .client()
            .inbox()
            .unwrap_or_else(|error| panic!("{tag} me.json: {error:?}"));
        assert_eq!(
            inbox.teams().len(),
            1,
            "{tag}: the one team the answer lists"
        );
        assert_eq!(
            inbox.teams()[0].source.known_kind(),
            SourceKind::Local,
            "{tag}"
        );
        assert!(
            inbox.requests().count() > 0,
            "{tag}: the viewer's requests are read"
        );
    }
}

#[test]
fn the_root_changes_of_every_kept_release_are_read() {
    for (tag, directory) in kept_releases() {
        let me = answer(&directory, "me-root-changes.json");
        let listed = root_changes_listed(&me);
        assert!(listed > 0, "{tag}: the kept answer lists root changes");
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, &me)
            .client()
            .inbox()
            .unwrap_or_else(|error| panic!("{tag} me-root-changes.json: {error:?}"));
        assert_eq!(inbox.me().root_changes.len(), listed, "{tag}");
    }
}

#[test]
fn a_member_of_every_kept_release_reads_the_replica_of_a_team_elsewhere() {
    for (tag, directory) in kept_releases() {
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, answer(&directory, "me-member.json"))
            .with(
                TEAM_PATH,
                200,
                answer(&directory, "team-snapshot-replica.json"),
            )
            .client()
            .inbox()
            .unwrap_or_else(|error| panic!("{tag}: {error:?}"));
        assert_eq!(
            inbox.teams()[0].source.known_kind(),
            SourceKind::Replica,
            "{tag}"
        );
        assert_eq!(
            inbox.requests().count(),
            0,
            "{tag}: a replica holds no request of the viewer's"
        );
    }
}
