//! Red's read of #3967: only `make_device_key` may say that the app generated a key. A record is made in two ways,
//! `KeyRecord::created`, which no code outside the crate can call, and `KeyRecord::loaded`, which takes the fact as a
//! file holds it, so the call sites of both are listed here: a new one is a change to this list, read as such.
use std::path::{Path, PathBuf};

/// The call sites of `KeyRecord::loaded` in the sources of the desktop crates: the storage loader, when there is one.
const LOADERS: &[&str] = &[];

/// The only source that calls `KeyRecord::created`.
const MAKER: &str = "desktop-decide/src/lifetime.rs";

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                sources(&path, found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The source files under a `src` folder of any crate beside this one, with their path from the crates folder.
fn crate_sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut found);
        }
    }
    let mut files: Vec<_> = found
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(&crates)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (relative, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort();
    files
}

fn files_that_call(name: &str) -> Vec<String> {
    crate_sources()
        .into_iter()
        .filter(|(relative, text)| relative != "desktop-decide/src/keys.rs" && text.contains(name))
        .map(|(relative, _)| relative)
        .collect()
}

#[test]
fn only_make_device_key_builds_a_record_with_the_fact_set() {
    assert_eq!(
        files_that_call("KeyRecord::created("),
        vec![MAKER.to_owned()]
    );
}

#[test]
fn only_the_storage_loader_builds_a_record_from_a_file() {
    assert_eq!(files_that_call("KeyRecord::loaded("), LOADERS.to_vec());
}
