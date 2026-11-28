//! A test that runs the `agency` binary keeps what the binary writes in the test's own directories: it starts
//! the binary through `common::agency_in`, which gives it a configuration directory of its own
//! (`XDG_CONFIG_HOME`). Run any other way, `agency org-create` writes the org's root key into the configuration of
//! the account the tests run as, which is how test keys piled up in a real `~/.config/agency`. This test reads the
//! tests and fails when the binary is started anywhere else, or when a test opens a node in its own process with the
//! default root key store and makes a root key on it (an org made, or its root key moved), which writes the same
//! place.
use std::path::Path;

#[test]
fn every_test_starts_the_binary_through_the_helper_that_gives_it_its_own_configuration() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut started_elsewhere = vec![];
    let mut files = 0;
    for entry in std::fs::read_dir(&tests).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        files += 1;
        let source = std::fs::read_to_string(&path).unwrap();
        let this = path.file_name().unwrap().to_string_lossy().into_owned();
        if this != "binary_keeps_to_test_dirs.rs" && source.contains("CARGO_BIN_EXE_agency") {
            started_elsewhere.push(this);
        }
    }
    assert!(files > 50, "the tests are read");
    assert!(
        started_elsewhere.is_empty(),
        "{started_elsewhere:?} start the binary themselves: use common::agency_in(dir)"
    );
    let common = std::fs::read_to_string(tests.join("common/mod.rs")).unwrap();
    assert!(
        common.contains("XDG_CONFIG_HOME"),
        "the helper gives the binary its own configuration"
    );
}

#[test]
fn a_test_that_opens_a_node_and_makes_a_root_key_keeps_it_in_memory() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut unkept = vec![];
    for entry in std::fs::read_dir(&tests).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let opens_with_defaults = source.contains("Overrides::default()");
        // Only a new root key is written: an org made, or its root key moved.
        let makes_a_root_key = ["orgs::create(", "rotate_root("]
            .iter()
            .any(|call| source.contains(call));
        if opens_with_defaults && makes_a_root_key && !source.contains("root_keys:") {
            unkept.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    assert!(
        unkept.is_empty(),
        "{unkept:?} open a node with the default root key store and make a root key: set Overrides::root_keys"
    );
}
