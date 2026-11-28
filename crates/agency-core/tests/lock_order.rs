//! Every writer of a version that also takes the node's write lock takes the lock of the org's versions first
//! (`orgs::hold_versions`): the node that serves tries the versions lock for a while, and must not hold the write
//! lock meanwhile, or a decision waits behind a join that waits on a command. Read from the sources, so a writer that
//! takes them in the other order fails here even where no other test reaches it.
use std::path::{Path, PathBuf};

/// Every Rust source under `dir`, so that a file that takes both locks is checked without being listed.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// Each function of `source` with its text: from one `fn` line to the next.
fn functions(source: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    for line in source.lines() {
        let trimmed = line.trim_start();
        let is_fn = [
            "fn ",
            "pub fn ",
            "pub(crate) fn ",
            "async fn ",
            "pub async fn ",
            "pub(crate) async fn ",
        ]
        .iter()
        .any(|start| trimmed.starts_with(start));
        if is_fn {
            found.push((trimmed.to_owned(), String::new()));
        }
        if let Some((_, text)) = found.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    found
}

/// Where the versions lock is taken in `text` and where the write lock is, when both are.
fn both_locks(text: &str) -> Option<(usize, usize)> {
    Some((text.find("hold_versions(")?, text.find("write_lock()")?))
}

#[test]
fn the_versions_lock_comes_before_the_write_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut checked = 0;
    for file in sources(&root) {
        let source = std::fs::read_to_string(&file).unwrap();
        for (name, text) in functions(&source) {
            let Some((versions, write)) = both_locks(&text) else {
                continue;
            };
            checked += 1;
            assert!(
                versions < write,
                "{}: `{name}` takes the write lock before the versions lock",
                file.display()
            );
        }
    }
    // accept_join, accept_device_change, receive, sign_held and claims::confirm.
    assert!(
        checked >= 5,
        "only {checked} functions take both locks: the sources moved"
    );
}

#[test]
fn a_function_that_takes_them_in_the_other_order_is_found() {
    let swapped = "pub async fn f() {\n    let _guard = node.write_lock().lock().await;\n    let _v = hold_versions(node, org)?;\n}\n";
    let (name, text) = functions(swapped).remove(0);
    assert!(name.starts_with("pub async fn f"));
    let (versions, write) = both_locks(&text).unwrap();
    assert!(versions > write);
    let one = "fn g() {\n    let _v = hold_versions(node, org)?;\n}\n";
    assert_eq!(both_locks(&functions(one).remove(0).1), None);
}
