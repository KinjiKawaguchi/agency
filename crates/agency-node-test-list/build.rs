//! Writes `node_tests!`, a macro that declares the test files of one part of agency-node's integration tests as
//! modules (`#[path = ...] mod name;`), and `FILES` and `PARTS`, for the check that no file is left out
//! (`tests/node/built_once.rs`).
use std::path::{Path, PathBuf};

/// How many test binaries the files are spread over: one for each of the jobs of rust.yml that run agency-node's test
/// targets (`scripts/ci/rust_test_parts.py`, parts 2 to 4), so that each job builds one of them, and on one machine they
/// compile at once. A file's part is a hash of its name, so a new file moves no other one.
const PARTS: u64 = 3;

/// The files that agency-node's Cargo.toml builds as test binaries of their own: each `path = "tests/<name>.rs"`.
fn own_binaries(manifest: &str) -> Vec<String> {
    manifest
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("path = \"tests/")?
                .strip_suffix('"')
                .map(str::to_owned)
        })
        .filter(|name| !name.contains('/'))
        .collect()
}

/// The test files directly in `tests`, by name, in order.
fn test_files(tests: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(tests)
        .expect("agency-node's tests directory")
        .map(|entry| entry.expect("an entry of the tests directory").path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn is_module_name(stem: &str) -> bool {
    stem.starts_with(|c: char| c.is_ascii_lowercase())
        && stem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Files that stand in a part chosen by hand, not by their name. A test that alone runs for tens of seconds sets how long the job of its part takes
/// (the tests of a part run at once, so the job lasts as long as its longest test), and the hash can put it in the part whose build is already the
/// longest. `message_replay_window.rs` is a loop of 33 million steps, 50 s in a debug build, and stands in part 1, the part that otherwise ends first
/// (`scripts/ci/rust_test_parts.py` says which job runs it).
const PINNED: &[(&str, u64)] = &[("message_replay_window.rs", 1)];

/// The part a file is in: the part it is pinned to, or else its name's 64-bit FNV-1a hash, modulo `PARTS`.
fn part_of(name: &str) -> u64 {
    if let Some((_, part)) = PINNED.iter().find(|(pinned, _)| *pinned == name) {
        return *part;
    }
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    hash % PARTS
}

/// The macro's arms, one a part, each declaring that part's files, and the files they declare: `FILES` is that list,
/// so that the check sees what the parts hold and not what they were meant to.
fn arms(tests: &Path, files: &[String]) -> (String, Vec<(String, u64)>) {
    let mut parts = vec![String::new(); PARTS as usize];
    let mut declared = Vec::new();
    for name in files {
        let stem = name.strip_suffix(".rs").unwrap();
        assert!(
            is_module_name(stem),
            "a test file's name must be a module name (a-z, 0-9, _): tests/{name}"
        );
        parts[part_of(name) as usize] += &format!(
            "        #[path = {:?}]\n        mod {stem};\n",
            tests.join(name)
        );
        declared.push((name.clone(), part_of(name)));
    }
    let arms = parts
        .iter()
        .enumerate()
        .map(|(part, modules)| format!("    ({part}) => {{\n{modules}    }};\n"))
        .collect();
    (arms, declared)
}

fn main() {
    let node = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../agency-node");
    let (tests, manifest) = (
        node.join("tests").canonicalize().unwrap(),
        node.join("Cargo.toml"),
    );
    println!("cargo:rerun-if-changed={}", tests.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    let own = own_binaries(&std::fs::read_to_string(&manifest).unwrap());
    let files: Vec<String> = test_files(&tests)
        .into_iter()
        .filter(|name| !own.contains(name))
        .collect();
    let (arms, declared) = arms(&tests, &files);
    let names: Vec<&str> = declared.iter().map(|(name, _)| name.as_str()).collect();
    let code = format!(
        "/// Declares the test files of one part of agency-node's integration tests as modules.\n#[macro_export]\nmacro_rules! node_tests {{\n{arms}}}\n\n/// The test files `node_tests!` declares, over all parts.\npub const FILES: &[&str] = &{names:?};\n\n/// Each of those files with the part it is in.\npub const PART_OF: &[(&str, u64)] = &{declared:?};\n\n/// How many parts, each a test binary.\npub const PARTS: usize = {PARTS};\n"
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("node_tests.rs");
    if std::fs::read_to_string(&out).ok().as_deref() != Some(code.as_str()) {
        std::fs::write(&out, code).unwrap();
    }
}
