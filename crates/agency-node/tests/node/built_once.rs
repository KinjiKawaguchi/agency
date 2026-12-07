//! Every test file of agency-node is built once: as a module of one of the parts (`agency_node_test_list::FILES`), or as
//! a `[[test]]` of its own that Cargo.toml names. A file in neither would never run, since Cargo.toml turns off the
//! binary a file would otherwise get (`autotests = false`).
use std::path::Path;

fn manifest() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap()
}

/// The test files that Cargo.toml names, as `path = "tests/<name>"`.
fn named_tests(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("path = \"tests/")?
                .strip_suffix('"')
        })
        .collect()
}

fn test_files() -> Vec<String> {
    let mut files: Vec<String> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "rs"))
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
    files.sort();
    files
}

#[test]
fn every_test_file_is_in_a_part_or_a_binary_of_its_own_and_not_both() {
    let manifest = manifest();
    let own: Vec<&str> = named_tests(&manifest)
        .into_iter()
        .filter(|name| !name.contains('/'))
        .collect();
    let files = test_files();
    assert!(
        files.len() > 100,
        "the tests directory was not read: {files:?}"
    );
    let missing: Vec<&String> = files
        .iter()
        .filter(|name| {
            !agency_node_test_list::FILES.contains(&name.as_str()) && !own.contains(&name.as_str())
        })
        .collect();
    assert!(
        missing.is_empty(),
        "test files that build in no binary: {missing:?}"
    );
    let twice: Vec<&&str> = agency_node_test_list::FILES
        .iter()
        .filter(|name| own.contains(name))
        .collect();
    assert!(
        twice.is_empty(),
        "test files built twice, in a part and as a binary of their own: {twice:?}"
    );
    let gone: Vec<&&str> = own
        .iter()
        .filter(|name| !files.iter().any(|file| file == *name))
        .collect();
    assert!(
        gone.is_empty(),
        "Cargo.toml names test files that do not exist: {gone:?}"
    );
}

#[test]
fn every_part_is_a_test_binary() {
    let manifest = manifest();
    let named = named_tests(&manifest);
    let missing: Vec<String> = (0..agency_node_test_list::PARTS)
        .map(|part| format!("node/part_{part}.rs"))
        .filter(|part| !named.contains(&part.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "parts that Cargo.toml builds as no test binary: {missing:?}"
    );
}

/// A test that alone runs for 50 s sets how long the job of its part takes, and the hash had put it in the part whose build is the longest:
/// it stands in part 1 (`PINNED` in the build script of agency-node-test-list).
#[test]
fn the_slowest_test_file_stands_in_the_part_that_ends_first() {
    let part_of = |name: &str| {
        agency_node_test_list::PART_OF
            .iter()
            .find(|(file, _)| *file == name)
            .map(|(_, part)| *part)
    };
    assert_eq!(part_of("message_replay_window.rs"), Some(1));
}

#[test]
fn every_file_is_in_one_part_that_is_a_test_binary() {
    let parts = agency_node_test_list::PART_OF;
    let names: Vec<&str> = parts.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        agency_node_test_list::FILES,
        "the files and their parts list the same files"
    );
    let outside: Vec<&&str> = parts
        .iter()
        .filter(|(_, part)| *part >= agency_node_test_list::PARTS as u64)
        .map(|(name, _)| name)
        .collect();
    assert!(
        outside.is_empty(),
        "files in a part that is no binary: {outside:?}"
    );
}

/// Cargo would otherwise build each test file as a binary of its own too, and run its tests twice.
#[test]
fn cargo_builds_no_binary_a_file_for_itself() {
    let manifest = manifest();
    assert!(
        manifest
            .lines()
            .any(|line| line.trim() == "autotests = false"),
        "Cargo.toml does not turn off the binary each test file would get"
    );
}
