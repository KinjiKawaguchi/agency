//! Records the commit this node was built from, for `agency --version` and the Client API's about answer: the short
//! commit and whether the tree had changes that were not committed. Built with no checkout (a source archive,
//! `cargo install` from a registry), or with no `git`, the commit is `unknown`. A build that has no checkout can say
//! it: `AGENCY_BUILD_COMMIT` (and `AGENCY_BUILD_DIRTY`, `true` or `false`) are taken before git is asked.
use std::path::Path;
use std::process::Command;

/// What `git` prints for `args` run in this package's directory, when it succeeds.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_owned()
    })
}

/// Whether `text` is a commit as git writes one: 7 to 40 lowercase hexadecimal digits.
fn is_commit(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The git checkout this package is in, only when the package is inside it as this repository lays it out: a
/// package built from a registry or a source archive that happens to sit in another repository (a home directory under git)
/// would otherwise name that repository's commit.
fn is_in_checkout() -> bool {
    let (Some(top), Ok(here)) = (
        git(&["rev-parse", "--show-toplevel"]),
        std::env::var("CARGO_MANIFEST_DIR"),
    ) else {
        return false;
    };
    let expected = Path::new(&top).join("crates").join("agency-node");
    matches!(
        (expected.canonicalize(), Path::new(&here).canonicalize()),
        (Ok(a), Ok(b)) if a == b
    )
}

fn main() {
    for name in ["AGENCY_BUILD_COMMIT", "AGENCY_BUILD_DIRTY"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let from_env = std::env::var("AGENCY_BUILD_COMMIT").ok();
    let in_checkout = from_env.is_none() && is_in_checkout();
    let commit = from_env
        .or_else(|| {
            in_checkout
                .then(|| git(&["rev-parse", "--short=9", "HEAD"]))
                .flatten()
        })
        .filter(|commit| is_commit(commit))
        .unwrap_or_else(|| "unknown".to_owned());
    let dirty = match std::env::var("AGENCY_BUILD_DIRTY").as_deref() {
        Ok("true") => true,
        Ok(_) => false,
        Err(_) => in_checkout && git(&["status", "--porcelain"]).is_some_and(|out| !out.is_empty()),
    };
    if in_checkout {
        // The commit, and what is staged, changing say that the answer may have changed.
        for path in ["HEAD", "index", "packed-refs"] {
            if let Some(file) = git(&["rev-parse", "--git-path", path]) {
                println!("cargo:rerun-if-changed={file}");
            }
        }
        if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
            if let Some(file) = git(&["rev-parse", "--git-path", &branch]) {
                println!("cargo:rerun-if-changed={file}");
            }
        }
        println!("cargo:rerun-if-changed=src");
    }
    println!("cargo:rustc-env=AGENCY_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=AGENCY_BUILD_DIRTY={dirty}");
    println!(
        "cargo:rustc-env=AGENCY_BUILD_DIRTY_SUFFIX={}",
        if dirty && commit != "unknown" {
            ", dirty"
        } else {
            ""
        }
    );
}
