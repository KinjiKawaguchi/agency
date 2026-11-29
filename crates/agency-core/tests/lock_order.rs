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

/// Whether `line` declares a function, after any visibility (`pub`, `pub(crate)`, `pub(in path)`) and any of `async`,
/// `const` and `unsafe`.
fn declares_fn(line: &str) -> bool {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        rest = match after.trim_start().strip_prefix('(') {
            Some(inside) => inside.split_once(')').map_or("", |(_, tail)| tail),
            None => after,
        };
    }
    loop {
        let trimmed = rest.trim_start();
        match ["async ", "const ", "unsafe "]
            .iter()
            .find_map(|word| trimmed.strip_prefix(word))
        {
            Some(after) => rest = after,
            None => return trimmed.starts_with("fn "),
        }
    }
}

/// The line without its `//` comment (a doc comment too), so that a word in a comment is no call.
fn code_of(line: &str) -> &str {
    line.split_once("//").map_or(line, |(code, _)| code)
}

/// Each function of `source` with its code: from one `fn` declaration to the next.
fn functions(source: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    for line in source.lines() {
        if declares_fn(line) {
            found.push((line.trim_start().to_owned(), String::new()));
        }
        if let Some((_, text)) = found.last_mut() {
            text.push_str(code_of(line));
            text.push('\n');
        }
    }
    found
}

/// Where the versions lock is taken in `text` (`hold_versions`, which the port's `lock_versions` is behind) and where
/// the write lock is, when both are.
fn both_locks(text: &str) -> Option<(usize, usize)> {
    let versions = ["hold_versions(", "lock_versions("]
        .iter()
        .filter_map(|call| text.find(call))
        .min()?;
    Some((versions, text.find("write_lock()")?))
}

/// The functions of `source` that take the write lock before the versions lock.
fn swapped(source: &str) -> Vec<String> {
    functions(source)
        .into_iter()
        .filter(|(_, text)| both_locks(text).is_some_and(|(versions, write)| write < versions))
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn the_versions_lock_comes_before_the_write_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut checked = 0;
    for file in sources(&root) {
        let source = std::fs::read_to_string(&file).unwrap();
        checked += functions(&source)
            .iter()
            .filter(|(_, text)| both_locks(text).is_some())
            .count();
        let wrong = swapped(&source);
        assert!(
            wrong.is_empty(),
            "{}: {wrong:?} take the write lock before the versions lock",
            file.display()
        );
    }
    // accept_join, accept_device_change, receive, sign_held and claims::confirm.
    assert!(
        checked >= 5,
        "only {checked} functions take both locks: the sources moved"
    );
}

/// A function that takes the write lock and then the versions lock, written the way each probe says.
fn probe(declaration: &str) -> String {
    format!("{declaration} {{\n    let _guard = node.write_lock().lock().await;\n    let _v = hold_versions(node, org)?;\n}}\n")
}

#[test]
fn a_function_that_takes_them_in_the_other_order_is_found_however_it_is_declared() {
    for declaration in [
        "fn f()",
        "pub fn f()",
        "pub async fn f()",
        "pub(crate) async fn f()",
        "pub(super) async fn f()",
        "pub(in crate::orgs) fn f()",
        "pub const fn f()",
        "pub(super) async unsafe fn f()",
        "    async fn f()",
    ] {
        assert_eq!(swapped(&probe(declaration)).len(), 1, "{declaration}");
    }
    let (versions, write) = both_locks(&functions(&probe("pub async fn f()")).remove(0).1).unwrap();
    assert!(versions > write);
}

#[test]
fn a_function_that_takes_them_in_the_right_order_or_one_of_them_is_not_found() {
    let right = "pub(super) async fn g() {\n    let _v = hold_versions(node, org)?;\n    let _guard = node.write_lock().lock().await;\n}\n";
    assert!(swapped(right).is_empty());
    let one = "fn h() {\n    let _v = hold_versions(node, org)?;\n}\n";
    assert_eq!(both_locks(&functions(one).remove(0).1), None);
}

#[test]
fn a_comment_that_names_the_versions_lock_does_not_stand_for_taking_it() {
    let source = "pub async fn f() {\n    // see hold_versions( below\n    /// hold_versions(\n    let _guard = node.write_lock().lock().await;\n    let _v = hold_versions(node, org)?;\n}\n";
    assert_eq!(swapped(source).len(), 1);
}

#[test]
fn the_port_s_own_name_for_the_versions_lock_counts_too() {
    let source = "fn f() {\n    let _guard = node.write_lock().lock().await;\n    let _v = node.store().lock_versions(org, true)?;\n}\n";
    assert_eq!(swapped(source).len(), 1);
}

#[test]
fn a_function_declared_after_another_is_not_part_of_it() {
    let source = "fn a() {\n    let _guard = node.write_lock().lock().await;\n}\npub(super) fn b() {\n    let _v = hold_versions(node, org)?;\n}\n";
    assert!(swapped(source).is_empty());
}

#[test]
fn the_first_of_the_two_names_for_the_versions_lock_is_the_one_that_counts() {
    let source = "fn f() {\n    let _v = node.store().lock_versions(org, true)?;\n    let _guard = node.write_lock().lock().await;\n    let _again = hold_versions(node, org)?;\n}\n";
    assert!(swapped(source).is_empty());
}
