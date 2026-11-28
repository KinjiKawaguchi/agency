//! Every writer of a version that also takes the node's write lock takes the lock of the org's versions first
//! (`orgs::hold_versions`): the node that serves tries the versions lock for a while, and must not hold the write
//! lock meanwhile, or a decision waits behind a join that waits on a command. Read from the sources, so a writer that
//! takes them in the other order fails here even where no other test reaches it.
use std::path::Path;

/// The sources whose functions take both locks.
const WRITERS: [&str; 7] = [
    "src/claims.rs",
    "src/devices.rs",
    "src/invites.rs",
    "src/orgs/lifecycle.rs",
    "src/orgs/receive.rs",
    "src/pending_root.rs",
    "src/seats.rs",
];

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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0;
    for file in WRITERS {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        for (name, text) in functions(&source) {
            let Some((versions, write)) = both_locks(&text) else {
                continue;
            };
            checked += 1;
            assert!(
                versions < write,
                "{file}: `{name}` takes the write lock before the versions lock"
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
