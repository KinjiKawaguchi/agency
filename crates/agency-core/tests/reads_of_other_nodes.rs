//! Every read a node makes of a team on another node is signed the same way, through `read_auth::sign_team_read`: for that node
//! when it lists `readAudience`. A node refuses a read that names no node from an account it has seen read it by name, so a call site
//! that picked the other signature (`sign_read`) failed for every team on such a node, twice (#768). No source of agency-core
//! outside `read_auth.rs` signs a read with `sign_read`, and none signs a read of a team's node (`place.node`) any other way.
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files
        .into_iter()
        .filter(|path| path.file_name().is_some_and(|name| name != "read_auth.rs"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            (path.strip_prefix(&src).unwrap().display().to_string(), text)
        })
        .collect()
}

#[test]
fn no_read_of_another_node_names_no_node() {
    let found: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains("sign_read("))
        .map(|(file, _)| file)
        .collect();
    assert!(
        found.is_empty(),
        "sign a read of another node with sign_team_read or sign_for_peer: {found:?}"
    );
}

#[test]
fn every_read_of_a_teams_node_goes_through_one_helper() {
    let found: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| {
            text.lines()
                .any(|line| line.contains("sign_for_peer(") && line.contains("place.node"))
        })
        .map(|(file, _)| file)
        .collect();
    assert!(
        found.is_empty(),
        "read a team on its node with sign_team_read: {found:?}"
    );
}

#[test]
fn the_guard_sees_the_sources_it_guards() {
    let files = sources();
    assert!(files
        .iter()
        .any(|(file, text)| file.ends_with("tickets.rs") && text.contains("sign_team_read(")));
    assert!(files.len() > 20, "{} files", files.len());
}
