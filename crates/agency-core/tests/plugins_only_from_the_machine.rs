//! The list of available plugins is written on the node's machine and nowhere else (`docs/protocol.md`, "A plugin an
//! agent writes"): the node reads `plugins` from `config.json` and never sets it, so no route, request, decision or
//! answer can add, change or remove an entry.
//!
//! The compiler holds most of it: `NodeConfig.plugins` is private to `agency_core::config`, so no other module can
//! reach the list, or an entry of it, mutably. What is left is the one way to build a configuration with a list,
//! `with_plugins`, which this test finds in no source of the workspace's crates outside their tests and the files
//! allowed to call it.
//!
//! What it assumes, since neither the compiler nor a scan sees it: no code builds a `NodeConfig` from what a request
//! carries (deserialising one from a body), and `config.json` is written only through `update_config`.
use std::path::{Path, PathBuf};

/// The files that may build a configuration with a list of plugins. `config.rs` defines `with_plugins`; a command
/// of the CLI that writes an entry on the machine would be named here, in the diff that adds it.
const ALLOWED: [&str; 1] = ["agency-core/src/config.rs"];

/// A call of the one function that sets the list from outside its module.
const BUILDS_A_LIST: &str = "with_plugins(";

/// The sources of the crates outside their tests: each crate's `src`, without a test module's file.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if name != "target" && name != "tests" {
                sources(&path, found);
            }
        } else if name.ends_with(".rs") && !is_test_file(name) {
            found.push(path);
        }
    }
}

fn is_test_file(name: &str) -> bool {
    name == "tests.rs" || name.ends_with("_tests.rs") || name.ends_with("_properties.rs")
}

/// The first line of `text` that calls `with_plugins`, as `line: text`, if it has one. A comment counts too: a scan
/// that took `//` for a comment would miss a call after a string that holds it.
fn first_call(text: &str) -> Option<String> {
    text.lines().enumerate().find_map(|(at, line)| {
        line.contains(BUILDS_A_LIST)
            .then(|| format!("{}: {}", at + 1, line.trim()))
    })
}

#[test]
fn a_call_is_found_wherever_it_stands_on_its_line() {
    assert!(first_call("let config = NodeConfig::new(url).with_plugins(list);").is_some());
    assert!(first_call("let at = \"https://acme\"; *c = c.clone().with_plugins(list);").is_some());
    assert!(first_call("    .with_plugins(list)").is_some());
    assert!(first_call("for plugin in config.plugins() {").is_none());
}

#[test]
fn no_source_of_the_node_builds_a_configuration_with_a_list_of_plugins() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = vec![];
    for entry in std::fs::read_dir(&crates).unwrap().flatten() {
        let source = entry.path().join("src");
        if source.is_dir() {
            sources(&source, &mut files);
        }
    }
    assert!(files.len() > 50, "the crates' sources were found");
    let calls: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let shown = file
                .strip_prefix(&crates)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/");
            if ALLOWED.contains(&shown.as_str()) {
                return None;
            }
            let text = std::fs::read_to_string(file).unwrap();
            first_call(&text).map(|line| format!("{shown}:{line}"))
        })
        .collect();
    assert!(
        calls.is_empty(),
        "only the machine writes `plugins` of config.json; these sources build a list: {calls:#?}"
    );
}
