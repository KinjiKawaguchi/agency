//! The list of available plugins is written on the node's machine and nowhere else (`docs/protocol.md`, "A plugin an
//! agent writes"): the node reads `plugins` from `config.json` and never sets it, so no route, request, decision or
//! answer can add, change or remove an entry. This reads every source of the workspace's crates outside their tests
//! and fails on a line that writes `NodeConfig.plugins`.
//!
//! What it assumes, since a scan of lines cannot see it: no code builds a `NodeConfig` from what a request carries,
//! and `config.json` is written only through `update_config`.
use std::path::{Path, PathBuf};

/// The files that may write the list. `config.rs` defines the field and `with_plugins`; a command of the CLI that
/// writes an entry on the machine would be named here, in the diff that adds it.
const ALLOWED: [&str; 1] = ["agency-core/src/config.rs"];

/// What writes the list: an assignment, a method that changes a `Vec` in place, a mutable borrow, or a
/// configuration built with it.
const WRITES: [&str; 13] = [
    ".plugins =",
    ".plugins.push(",
    ".plugins.insert(",
    ".plugins.extend(",
    ".plugins.append(",
    ".plugins.retain(",
    ".plugins.remove(",
    ".plugins.clear(",
    ".plugins.truncate(",
    ".plugins.drain(",
    ".plugins.iter_mut(",
    "mut config.plugins",
    "with_plugins(",
];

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

/// The first write of the list in `text`, as `line: text`, if it has one.
fn first_write(text: &str) -> Option<String> {
    text.lines().enumerate().find_map(|(at, line)| {
        let code = line.split("//").next().unwrap_or("");
        WRITES
            .iter()
            .any(|write| code.contains(write))
            .then(|| format!("{}: {}", at + 1, line.trim()))
    })
}

#[test]
fn a_write_of_the_list_is_found_and_a_read_is_not() {
    assert!(first_write("    config.plugins = vec![entry];").is_some());
    assert!(first_write("node.update_config(|config| config.plugins.push(entry))").is_some());
    assert!(first_write("let config = NodeConfig::new(url).with_plugins(list);").is_some());
    assert!(first_write("for plugin in &config.plugins {").is_none());
    assert!(first_write("// config.plugins = vec![] is never done").is_none());
}

#[test]
fn no_source_of_the_node_writes_the_list_of_available_plugins() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = vec![];
    for entry in std::fs::read_dir(&crates).unwrap().flatten() {
        let source = entry.path().join("src");
        if source.is_dir() {
            sources(&source, &mut files);
        }
    }
    assert!(files.len() > 50, "the crates' sources were found");
    let writes: Vec<String> = files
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
            first_write(&text).map(|line| format!("{shown}:{line}"))
        })
        .collect();
    assert!(
        writes.is_empty(),
        "only the machine writes `plugins` of config.json; these sources write it: {writes:#?}"
    );
}
