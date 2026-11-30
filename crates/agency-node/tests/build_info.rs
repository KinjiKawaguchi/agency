//! The commit a node was built from (agency#1007): `agency --version` names it, the Client API's about answer
//! carries it, and the build script falls back to `unknown` where there is no checkout to ask.
mod common;

use agency_core::about::NODE_VERSION;
use agency_node::build_info::{build, VERSION_LINE};
use common::guests::{call, with_guest, CAROL};
use common::{alice, body, get};
use std::path::{Path, PathBuf};
use std::process::Command;

fn is_commit(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What `agency --version` prints, as `(commit, is_dirty)`; `commit` is `unknown` when the build did not know it.
fn read_version_line(line: &str) -> (String, bool) {
    let inside = line
        .strip_prefix(&format!("agency {NODE_VERSION} (commit "))
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("not the shape of a version line: {line:?}"));
    match inside.strip_suffix(", dirty") {
        Some(commit) => (commit.to_owned(), true),
        None => (inside.to_owned(), false),
    }
}

#[test]
fn the_version_names_the_commit_the_binary_was_built_from() {
    let data = tempfile::tempdir().unwrap();
    let out = common::agency_in(data.path())
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    let line = String::from_utf8(out.stdout).unwrap();
    let (commit, is_dirty) = read_version_line(line.trim_end());
    assert!(
        commit == "unknown" || is_commit(&commit),
        "a short commit or unknown: {commit:?}"
    );
    assert!(
        commit != "unknown" || !is_dirty,
        "an unknown commit is never said dirty: {line}"
    );
    assert_eq!(line.trim_end(), format!("agency {VERSION_LINE}"));
    match build() {
        Some(known) => assert_eq!((known.commit, known.dirty), (commit, is_dirty)),
        None => assert_eq!(commit, "unknown"),
    }
}

#[tokio::test]
async fn an_app_reads_the_build_in_the_about_answer() {
    let (alice, _) = alice().await;
    let (status, answer) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    match build() {
        Some(known) => {
            assert_eq!(answer["build"]["commit"], known.commit.as_str(), "{answer}");
            assert_eq!(answer["build"]["dirty"], known.dirty, "{answer}");
        }
        None => assert!(answer.get("build").is_none(), "left out, never null"),
    }
}

#[tokio::test]
async fn a_guest_reads_the_about_answer_without_the_build_and_the_owner_with_it() {
    let (alice, _) = with_guest().await;
    // A node that was built where the commit is unknown has none to give: this one is told one, so that the test
    // holds wherever it runs. A node that knows its commit keeps it (it is set once), and the test reads that one.
    alice
        .node
        .set_build(agency_proto::about::Build::new("abc1234", false));
    let known = alice
        .node
        .build()
        .cloned()
        .expect("the node has a build now");
    let (status, guest) = call(&alice, reqwest::Method::GET, "/api/about", CAROL, None).await;
    assert_eq!(status, 200, "{guest}");
    let (status, owner) = call(
        &alice,
        reqwest::Method::GET,
        "/api/about",
        "alice@example.com",
        None,
    )
    .await;
    assert_eq!(status, 200, "{owner}");
    assert!(
        guest.get("build").is_none(),
        "a guest is told no commit: {guest}"
    );
    assert_eq!(owner["build"]["commit"], known.commit.as_str(), "{owner}");
    assert_eq!(owner["build"]["dirty"], known.dirty, "{owner}");
    // Everything else is the same for both.
    let (mut owner, mut guest) = (owner, guest);
    owner.as_object_mut().unwrap().remove("build");
    guest.as_object_mut().unwrap().remove("build");
    assert_eq!(guest, owner);
}

// The build script, compiled and run on its own, as cargo runs it.

fn compiled_script(dir: &Path) -> PathBuf {
    let script = dir.join("build-script");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("build.rs");
    let status = Command::new(rustc)
        .args(["--edition", "2021", "-o"])
        .arg(&script)
        .arg(source)
        .status()
        .unwrap();
    assert!(status.success());
    script
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// The `cargo:rustc-env` lines the script prints when run in `package` with these variables of the environment.
fn run_script(script: &Path, package: &Path, env: &[(&str, &str)]) -> Vec<String> {
    let out = Command::new(script)
        .current_dir(package)
        .env("CARGO_MANIFEST_DIR", package)
        .env_remove("AGENCY_BUILD_COMMIT")
        .env_remove("AGENCY_BUILD_DIRTY")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("cargo:rustc-env=").map(str::to_owned))
        .collect()
}

#[test]
fn built_outside_git_the_commit_is_unknown_and_the_environment_can_name_one() {
    let work = tempfile::tempdir().unwrap();
    let script = compiled_script(work.path());
    let package = work.path().join("tarball/crates/agency-node");
    std::fs::create_dir_all(&package).unwrap();
    assert_eq!(
        run_script(&script, &package, &[]),
        [
            "AGENCY_BUILD_COMMIT=unknown",
            "AGENCY_BUILD_DIRTY=false",
            "AGENCY_BUILD_DIRTY_SUFFIX="
        ]
    );
    let named = run_script(
        &script,
        &package,
        &[
            ("AGENCY_BUILD_COMMIT", "1a2b3c4d5"),
            ("AGENCY_BUILD_DIRTY", "true"),
        ],
    );
    assert_eq!(
        named,
        [
            "AGENCY_BUILD_COMMIT=1a2b3c4d5",
            "AGENCY_BUILD_DIRTY=true",
            "AGENCY_BUILD_DIRTY_SUFFIX=, dirty"
        ]
    );
    let told_clean = run_script(
        &script,
        &package,
        &[
            ("AGENCY_BUILD_COMMIT", "1a2b3c4d5"),
            ("AGENCY_BUILD_DIRTY", "false"),
        ],
    );
    assert_eq!(
        told_clean,
        [
            "AGENCY_BUILD_COMMIT=1a2b3c4d5",
            "AGENCY_BUILD_DIRTY=false",
            "AGENCY_BUILD_DIRTY_SUFFIX="
        ]
    );
    let refused = run_script(
        &script,
        &package,
        &[("AGENCY_BUILD_COMMIT", "not a commit")],
    );
    assert_eq!(refused[0], "AGENCY_BUILD_COMMIT=unknown", "{refused:?}");
    let unknown_but_dirty = run_script(
        &script,
        &package,
        &[("AGENCY_BUILD_COMMIT", "?"), ("AGENCY_BUILD_DIRTY", "true")],
    );
    assert_eq!(
        unknown_but_dirty[2], "AGENCY_BUILD_DIRTY_SUFFIX=",
        "an unknown commit is never said dirty: {unknown_but_dirty:?}"
    );
}

#[test]
fn a_checkout_names_its_commit_and_says_when_it_has_uncommitted_changes() {
    let work = tempfile::tempdir().unwrap();
    let script = compiled_script(work.path());
    let repo = work.path().join("repo");
    let package = repo.join("crates/agency-node");
    std::fs::create_dir_all(&package).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(package.join("file.txt"), "one").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "one"]);
    let clean = run_script(&script, &package, &[]);
    assert!(
        is_commit(clean[0].strip_prefix("AGENCY_BUILD_COMMIT=").unwrap()),
        "{clean:?}"
    );
    assert_eq!(
        &clean[1..],
        ["AGENCY_BUILD_DIRTY=false", "AGENCY_BUILD_DIRTY_SUFFIX="]
    );
    std::fs::write(package.join("file.txt"), "two").unwrap();
    let dirty = run_script(&script, &package, &[]);
    assert_eq!(dirty[0], clean[0]);
    assert_eq!(
        &dirty[1..],
        [
            "AGENCY_BUILD_DIRTY=true",
            "AGENCY_BUILD_DIRTY_SUFFIX=, dirty"
        ]
    );
}

#[test]
fn a_package_that_only_sits_in_some_other_repository_does_not_take_its_commit() {
    let work = tempfile::tempdir().unwrap();
    let script = compiled_script(work.path());
    let elsewhere = work.path().join("home");
    let package = elsewhere.join(".cargo/registry/src/agency-node-0.5.0");
    std::fs::create_dir_all(&package).unwrap();
    git(&elsewhere, &["init", "-q"]);
    std::fs::write(elsewhere.join("note.txt"), "x").unwrap();
    git(&elsewhere, &["add", "-A"]);
    git(&elsewhere, &["commit", "-q", "-m", "x"]);
    assert_eq!(
        run_script(&script, &package, &[])[0],
        "AGENCY_BUILD_COMMIT=unknown"
    );
}
