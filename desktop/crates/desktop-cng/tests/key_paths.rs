//! P11 and P12 of #2138 as the adapter's source has them: the one path that replaces a key asks the name first, and
//! the qualification's record holds the key store's checks. The adapter runs on Windows only, and this reads its
//! source, so the checks run on every system.
use std::path::{Path, PathBuf};

const KEY: &str = include_str!("../src/key.rs");
const QUALIFICATION: &str = include_str!("../src/qualification.rs");
const QUALIFY: &str = include_str!("../src/bin/qualify.rs");
const STORE: &str = include_str!("../src/store.rs");

fn at(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("the source has `{needle}`"))
}

/// The text of the function `name` of `CngKey` in `source`, from its signature to the closing brace at the function's
/// indent. A source checked out on Windows may end each line with `\r\n`; the text returned ends them with `\n` either
/// way.
fn function_of(source: &str, name: &str) -> String {
    let source = source.replace("\r\n", "\n");
    let start = at(&source, &format!("fn {name}("));
    let length = source[start..]
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{name} ends"));
    source[start..start + length].to_owned()
}

fn function(name: &str) -> String {
    function_of(KEY, name)
}

#[test]
fn a_name_of_the_form_of_a_device_key_is_refused_before_a_key_is_made_over_it() {
    let create = function("create");
    assert!(create.contains("NCRYPT_OVERWRITE_KEY_FLAG"));
    let ask = at(QUALIFICATION, "is_device_reference(name)");
    let refuse = at(QUALIFICATION, "return Err(NotCreated");
    let make = at(QUALIFICATION, "CngKey::create(name)");
    assert!(
        ask < refuse && refuse < make,
        "the name is asked, and refused, before the key is made"
    );
}

#[test]
fn the_app_makes_no_key_over_another_and_only_the_qualification_may() {
    assert!(!function("make_new").contains("NCRYPT_OVERWRITE_KEY_FLAG"));
    assert!(
        KEY.contains("pub(crate) fn create("),
        "the overwriting path is not public"
    );
    for (name, text) in [("store.rs", STORE), ("qualify.rs", QUALIFY)] {
        assert!(
            !text.contains("CngKey::create("),
            "{name} makes a key over one"
        );
        assert!(
            !text.contains("NCRYPT_OVERWRITE_KEY_FLAG"),
            "{name} sets the overwrite flag"
        );
    }
    assert_eq!(QUALIFICATION.matches("CngKey::create(").count(), 1);
}

#[test]
fn the_record_that_qualify_writes_holds_the_key_stores_checks() {
    let joined = at(
        QUALIFY,
        "record.with_checks(desktop_decide::run_store_checks(&mut store, &scope))",
    );
    let written = at(QUALIFY, "desktop_decide::write_record(");
    let qualified = at(QUALIFY, "record.is_qualified()");
    assert!(
        joined < written && joined < qualified,
        "the record is joined before it is written and judged"
    );
}

#[test]
fn a_run_removes_the_machines_record_first_and_keeps_its_own_at_the_end() {
    let forget = at(QUALIFY, "desktop_decide::forget_machine_record(&machine)");
    let make = at(QUALIFY, "Qualifying::create(");
    let joined = at(QUALIFY, "record.with_checks(");
    let keep = at(
        QUALIFY,
        "desktop_decide::keep_machine_record(&machine, &record)",
    );
    assert!(
        forget < make && make < joined && joined < keep,
        "the earlier record goes before a key is made, and the whole record is kept"
    );
}

/// The sources under `folder`, at any depth.
fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder of sources is readable") {
        let path = entry.expect("an entry is readable").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// The store that needs no record of the machine is the qualification run's alone: the app's comes from `CngStore::on`, which
/// takes what only reading a passed record gives.
#[test]
fn only_the_qualification_run_makes_a_store_without_the_machines_record() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&crates).expect("the crates folder is readable") {
        let src = entry.expect("an entry is readable").path().join("src");
        if src.is_dir() {
            sources(&src, &mut found);
        }
    }
    let callers: Vec<&PathBuf> = found
        .iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).expect("a source is readable");
            text.contains("for_qualification") && !path.ends_with("desktop-cng/src/store.rs")
        })
        .collect();
    assert_eq!(callers.len(), 1, "{callers:?}");
    assert!(callers[0].ends_with("desktop-cng/src/bin/qualify.rs"));
    assert!(
        STORE.contains("pub struct CngStore(());"),
        "the store is made only by its constructors"
    );
    assert!(STORE.contains("pub fn on(_: QualifiedMachine) -> Self"));
    let wiring = std::fs::read_to_string(crates.join("agency-desktop/src/pair/wiring.rs"));
    assert!(
        wiring.unwrap().contains("desktop_cng::CngStore::on("),
        "the app's store is the one that needs the record"
    );
}

#[test]
fn a_raw_key_of_the_store_is_no_provider() {
    let code: String = KEY
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(code.contains("impl RawKey for CngKey"));
    assert!(!code.contains("Provider for CngKey"));
}

#[test]
fn a_source_checked_out_with_crlf_line_endings_reads_as_the_same_function() {
    let lf = KEY.replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    for name in ["create", "make_new"] {
        assert_eq!(function_of(&crlf, name), function_of(&lf, name), "{name}");
    }
}
