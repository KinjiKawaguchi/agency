//! The snapshots of earlier releases and what the checks do with them: where they are kept, a copy that a
//! test may write to or damage, and the small readers of a data directory's file names.
use super::checks::read_everything;
use agency_proto::Id;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn releases_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/releases")
}

pub(super) fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// Every node data directory kept for an earlier release, as `(tag, node, path)`.
pub(super) fn snapshots() -> Vec<(String, String, PathBuf)> {
    let mut found = Vec::new();
    for release in sorted_entries(&releases_dir()) {
        let data = release.join("data");
        if !data.is_dir() {
            continue;
        }
        for node in sorted_entries(&data) {
            found.push((file_name(&release), file_name(&node), node));
        }
    }
    found
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in sorted_entries(from) {
        let target = to.join(file_name(&entry));
        if entry.is_dir() {
            copy_tree(&entry, &target);
        } else {
            std::fs::copy(&entry, &target).unwrap();
        }
    }
}

/// A copy of a snapshot in a temporary directory, which the node may write to and a test may damage.
pub(super) fn copy_of(snapshot: &Path) -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    copy_tree(snapshot, copy.path());
    copy
}

pub(super) fn parse_file(path: &Path) -> Result<Value, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(super) fn json_files(dir: &Path) -> Vec<PathBuf> {
    if !dir.is_dir() {
        return Vec::new();
    }
    sorted_entries(dir)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect()
}

pub(super) fn stem(path: &Path) -> String {
    path.file_stem().unwrap().to_string_lossy().into_owned()
}

pub(super) fn id(raw: &str) -> Result<Id, String> {
    Id::parse(raw).map_err(|error| format!("{raw}: {error}"))
}

/// A kept version's file name: `<digits>.json`.
pub(super) fn version_of(path: &Path) -> Option<u64> {
    let name = file_name(path);
    name.strip_suffix(".json")?.parse().ok()
}

/// The version a `<digits>.recovery-start.json` note belongs to: when this node took a version that starts a
/// recovery.
pub(super) fn recovery_start_of(path: &Path) -> Option<u64> {
    let name = file_name(path);
    name.strip_suffix(".recovery-start.json")?.parse().ok()
}

/// The version a `<digits>.taken.json` note belongs to: when this node first took that version.
pub(super) fn taken_of(path: &Path) -> Option<u64> {
    let name = file_name(path);
    name.strip_suffix(".taken.json")?.parse().ok()
}

/// The release of the oldest snapshot that is kept: what the earliest release that is still read wrote.
pub(super) fn oldest_release() -> String {
    snapshots()
        .into_iter()
        .map(|(tag, _, _)| tag)
        .min_by_key(|tag| version_numbers(tag))
        .expect("a kept snapshot")
}

/// `v0.10.2` as `[0, 10, 2]`, so that releases are ordered by number and not by text.
fn version_numbers(tag: &str) -> Vec<u64> {
    tag.trim_start_matches('v')
        .split('.')
        .map(|part| part.parse().expect("a number in a release tag"))
        .collect()
}

/// The snapshot of the oldest release that is kept, copied, so that a test can break one thing in it.
pub(super) fn damaged(node: &str, damage: impl FnOnce(&Path)) -> Result<usize, String> {
    damaged_in(&oldest_release(), node, damage)
}

/// The snapshot of a release, copied, so that a test can break one thing in it.
fn damaged_in(
    release: &str,
    node: &str,
    damage: impl FnOnce(&Path),
) -> Result<usize, String> {
    let snapshot = snapshots()
        .into_iter()
        .find(|(tag, name, _)| tag == release && name == node)
        .unwrap_or_else(|| panic!("the {release} snapshot"))
        .2;
    let copy = copy_of(&snapshot);
    damage(copy.path());
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(read_everything(copy.path()))
}

pub(super) fn rewrite(path: &Path, change: impl FnOnce(&mut Value)) {
    let mut value = parse_file(path).unwrap();
    change(&mut value);
    std::fs::write(path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
}
