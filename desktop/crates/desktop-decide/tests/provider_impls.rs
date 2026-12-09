//! P12 of #2138: no software key is shipped. What the app signs with is a `Provider`, so the types that are one are
//! listed here, read from the source of every crate of the desktop: a new `impl Provider for` in code that is not a
//! test is a change to this list, and so a change someone reads. `DeviceKey` is the one the app's own keys are made
//! into, and only `qualify` makes it; a key store's raw key is a `RawKey`, which no code that takes a `Provider`
//! accepts.
use std::fs;
use std::path::{Path, PathBuf};

/// The `Provider`s outside tests: the type that the app's accepted keys are wrapped in, the qualification run's own
/// key, and the capture build's throwaway key, which is behind the `capture-fixtures` feature and has no `Qualified`,
/// so it can never make a device request.
const PROVIDERS: &[(&str, &str)] = &[
    ("agency-desktop/src/capture_fixtures.rs", "ThrowawayKey"),
    ("desktop-cng/src/qualification.rs", "Qualifying"),
    ("desktop-decide/src/lifetime.rs", "DeviceKey"),
];

/// The `RawKey`s outside tests: the keys of the platform's key store.
const RAW_KEYS: &[(&str, &str)] = &[("desktop-cng/src/key.rs", "CngKey")];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate is in the crates folder")
        .to_path_buf()
}

fn is_test_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    name == "tests.rs" || name.ends_with("_tests.rs")
}

fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("a folder of sources is readable") {
        let path = entry.expect("an entry is readable").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") && !is_test_file(&path) {
            found.push(path);
        }
    }
}

fn all_sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(crates()).expect("the crates folder is readable") {
        let src = entry.expect("an entry is readable").path().join("src");
        if src.is_dir() {
            sources(&src, &mut found);
        }
    }
    found.sort();
    found
}

/// The text of a source without its comment lines, in one line with single spaces.
fn code(source: &str) -> String {
    let lines: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .collect();
    lines.join(" ")
}

/// The types that `trait_name` is implemented for in `text`: whatever follows `<trait_name> for `, up to the first
/// character that is not part of a name, and the implementations of a type named in a path included.
fn implementors(text: &str, trait_name: &str) -> Vec<String> {
    let needle = format!("{trait_name} for ");
    let mut found = Vec::new();
    for (at, _) in text.match_indices(&needle) {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let name: String = text[at + needle.len()..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
            .collect();
        found.push(name.rsplit(':').next().unwrap_or("").to_owned());
    }
    found
}

fn sites(trait_name: &str) -> Vec<(String, String)> {
    let root = crates();
    let mut found = Vec::new();
    for path in all_sources() {
        let text = code(&fs::read_to_string(&path).expect("a source is readable"));
        let relative = path
            .strip_prefix(&root)
            .expect("a source is in the crates folder");
        let relative = relative.to_string_lossy().replace('\\', "/");
        for name in implementors(&text, trait_name) {
            found.push((relative.clone(), name));
        }
    }
    found.sort();
    found
}

fn listed(list: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut listed: Vec<(String, String)> = list
        .iter()
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect();
    listed.sort();
    listed
}

#[test]
fn only_the_listed_types_are_providers_outside_tests() {
    assert_eq!(
        sites("Provider"),
        listed(PROVIDERS),
        "an `impl Provider for` outside a test is added or gone: P12 of #2138 lists them"
    );
}

#[test]
fn only_the_stores_keys_are_raw_keys_outside_tests() {
    assert_eq!(
        sites("RawKey"),
        listed(RAW_KEYS),
        "an `impl RawKey for` outside a test is added or gone: a raw key is no `Provider`"
    );
}

#[test]
fn the_finder_reads_an_implementation_in_each_form_a_header_takes() {
    let text = code(
        "impl Provider for A {}\nimpl<K: RawKey> Provider for B<K> {}\nimpl<O> desktop_decide::Provider\n    for C<O> where O: X {}\nimpl<T> Provider for T {}\nimpl NotProvider for D {}\n// impl Provider for Commented {}\n",
    );
    assert_eq!(implementors(&text, "Provider"), vec!["A", "B", "C", "T"]);
}
