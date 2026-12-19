//! No release builds the Windows key store. A release builds `agency-desktop` with the files of `desktop/release` (at every
//! depth: the Windows half is in `desktop/release/windows`) and `release-desktop.yml`, and with the crate's default features,
//! which Cargo turns on unless told not to. So the key store is built by a release when one of those files names its feature
//! (or asks for every feature), or when the default features, followed through the features they name, include it.
//!
//! What is proved: the tree as it is passes, and each row below plants one way a release would build the key store, in memory,
//! and is refused. What is assumed: a release builds only through these files, and only the package `agency-desktop` turns the
//! feature on (no other crate of the workspace names it).
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FEATURE: &str = "windows-device-key";

/// Every file under `dir`, at any depth.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| {
            if path.is_dir() {
                files_under(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// The features a manifest turns on by default, followed through the features each one names.
fn default_features(manifest: &str) -> BTreeSet<String> {
    let manifest: toml::Table = manifest.parse().expect("the manifest is TOML");
    let features = manifest
        .get("features")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let named = |feature: &str| -> Vec<String> {
        features
            .get(feature)
            .and_then(toml::Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(|name| name.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let (mut on, mut next) = (BTreeSet::new(), named("default"));
    while let Some(feature) = next.pop() {
        if on.insert(feature.clone()) {
            next.extend(named(&feature));
        }
    }
    on
}

/// Why a release with this manifest and these files builds the key store, or `None` when it does not.
fn builds_the_key_store(manifest: &str, files: &[(PathBuf, String)]) -> Option<String> {
    if default_features(manifest).contains(FEATURE) {
        return Some(format!(
            "agency-desktop's default features turn on {FEATURE}"
        ));
    }
    files
        .iter()
        .find(|(_, text)| text.contains(FEATURE) || text.contains("--all-features"))
        .map(|(path, _)| format!("{} names {FEATURE} or every feature", path.display()))
}

/// The manifest of `agency-desktop` and the files that build the app a release ships, with their text.
fn release_as_it_is() -> (String, Vec<(PathBuf, String)>) {
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = crate_folder.join("../../..");
    let manifest = std::fs::read_to_string(crate_folder.join("Cargo.toml")).unwrap();
    let mut paths = files_under(&root.join("desktop/release"));
    paths.push(root.join(".github/workflows/release-desktop.yml"));
    let files = paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            (path, text)
        })
        .collect();
    (manifest, files)
}

#[test]
fn no_release_builds_the_windows_key_store() {
    let (manifest, files) = release_as_it_is();
    let named = |part: &str| files.iter().any(|(path, _)| path.ends_with(part));
    assert!(
        named("release-desktop.yml") && named("common.sh"),
        "the release's files are found"
    );
    assert!(
        named("windows/package-installer.sh"),
        "the files below desktop/release/windows are read"
    );
    assert!(
        manifest.contains(FEATURE),
        "the manifest read is the one that declares the feature"
    );
    assert_eq!(
        builds_the_key_store(&manifest, &files),
        None,
        "a release builds the Windows key store, which signs only once a machine's qualification is recorded"
    );
}

const MANIFEST: &str = r#"
[package]
name = "agency-desktop"

[features]
capture-fixtures = ["dep:base64"]
windows-device-key = ["dep:desktop-cng"]
"#;

fn with_features(lines: &str) -> String {
    MANIFEST.replace("[features]\n", &format!("[features]\n{lines}\n"))
}

fn release_files(windows_installer: &str) -> Vec<(PathBuf, String)> {
    vec![
        (
            PathBuf::from(".github/workflows/release-desktop.yml"),
            "cargo build --release --locked -p agency-desktop".to_owned(),
        ),
        (
            PathBuf::from("desktop/release/common.sh"),
            "build_app() { cargo build --release -p agency-desktop; }".to_owned(),
        ),
        (
            PathBuf::from("desktop/release/windows/package-installer.sh"),
            windows_installer.to_owned(),
        ),
    ]
}

#[test]
fn each_way_a_release_would_build_the_key_store_is_refused() {
    let clean = release_files("iscc agency-desktop.iss");
    assert_eq!(
        builds_the_key_store(MANIFEST, &clean),
        None,
        "the tree with no such way passes"
    );
    assert_eq!(
        builds_the_key_store(&with_features(r#"default = ["capture-fixtures"]"#), &clean),
        None,
        "a default that does not reach the feature passes"
    );
    let refused = [
        (
            "the feature is a default",
            with_features(r#"default = ["windows-device-key"]"#),
            clean.clone(),
        ),
        (
            "a default names a feature that names it",
            with_features("default = [\"signing\"]\nsigning = [\"windows-device-key\"]"),
            clean.clone(),
        ),
        (
            "a default reaches it two features down, past a cycle",
            with_features("default = [\"a\"]\na = [\"b\", \"a\"]\nb = [\"windows-device-key\"]"),
            clean.clone(),
        ),
        (
            "a file below desktop/release/windows names it",
            MANIFEST.to_owned(),
            release_files("cargo build --release --features agency-desktop/windows-device-key"),
        ),
        (
            "a file asks for every feature",
            MANIFEST.to_owned(),
            release_files("cargo build --release --all-features"),
        ),
    ];
    for (row, manifest, files) in refused {
        assert!(
            builds_the_key_store(&manifest, &files).is_some(),
            "refused when {row}"
        );
    }
}

#[test]
fn the_release_folder_is_read_at_every_depth() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../desktop/release");
    let files = files_under(&root);
    for nested in [
        "windows/agency-desktop.iss",
        "windows/test/run.sh",
        "test/run.sh",
    ] {
        assert!(
            files.iter().any(|path| path.ends_with(nested)),
            "{nested} is read"
        );
    }
    assert!(
        files.iter().all(|path| path.is_file()),
        "only files are listed"
    );
}
