//! Root commands run at the same time on the root's node (agency#794): each CLI command is a process of its own, so
//! they wait for each other on the lock of the org's versions, and every change each one printed is in the history,
//! one version each.
mod common;

use agency_adapters::files::DataDir;
use agency_core::ports::OrgStore;
use agency_proto::Id;
use common::agency_in;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Output;

const ROUNDS: usize = 8;
const AT_ONCE: usize = 3;

fn run(dir: &Path, args: &[&str]) -> Output {
    agency_in(dir).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn root_commands_at_once_each_keep_their_change_in_a_version_of_its_own() {
    let root = tempfile::TempDir::new().unwrap();
    let dir = root.path().join("node");
    let init = run(
        &dir,
        &[
            "init",
            "--account",
            "alice",
            "--label",
            "Alice",
            "--url",
            "http://127.0.0.1:1",
            "--listen",
            "127.0.0.1:1",
        ],
    );
    assert!(init.status.success(), "{}", text(&init.stderr));
    let created = run(&dir, &["org-create", "--org", "acme", "--label", "Acme"]);
    assert!(created.status.success(), "{}", text(&created.stderr));

    let mut added = vec![];
    for round in 0..ROUNDS {
        let running: Vec<(String, std::process::Child)> = (0..AT_ONCE)
            .map(|one| {
                let department = format!("d{round}x{one}");
                let child = agency_in(&dir)
                    .args([
                        "dept-add",
                        "--org",
                        "acme",
                        "--dept",
                        &department,
                        "--label",
                        "D",
                    ])
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                    .unwrap();
                (department, child)
            })
            .collect();
        for (department, child) in running {
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "dept-add {department}: {}",
                text(&output.stderr)
            );
            added.push(department);
        }
    }

    let store = DataDir::new(dir.clone());
    let org = Id::parse("acme").unwrap();
    let current = store.load_org(&org).unwrap().unwrap();
    let kept: BTreeSet<String> = current
        .body
        .groups()
        .map(|one| one.id.to_string())
        .collect();
    for department in &added {
        assert!(
            kept.contains(department),
            "{department} was printed as added and is gone"
        );
    }
    assert_eq!(
        current.body.version,
        1 + added.len() as u64,
        "one version for each command"
    );
    for version in 2..=current.body.version {
        let doc = store.load_org_version(&org, version).unwrap().unwrap();
        let before = store.load_org_version(&org, version - 1).unwrap().unwrap();
        assert_eq!(
            doc.body.prev.as_deref(),
            Some(before.digest().as_str()),
            "version {version} follows the one before"
        );
    }
}
