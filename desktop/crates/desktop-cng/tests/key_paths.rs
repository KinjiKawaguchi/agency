//! P11 and P12 of #2138 as the adapter's source has them: the one path that replaces a key asks the name first, and
//! the qualification's record holds the key store's checks. The adapter runs on Windows only, and this reads its
//! source, so the checks run on every system.
const KEY: &str = include_str!("../src/key.rs");
const QUALIFICATION: &str = include_str!("../src/qualification.rs");
const QUALIFY: &str = include_str!("../src/bin/qualify.rs");
const STORE: &str = include_str!("../src/store.rs");

fn at(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("the source has `{needle}`"))
}

/// The text of the function `name` of `CngKey`, from its signature to the closing brace at the function's indent.
fn function(name: &str) -> &'static str {
    let start = at(KEY, &format!("fn {name}("));
    let length = KEY[start..]
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{name} ends"));
    &KEY[start..start + length]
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
        "record.with_checks(desktop_decide::run_store_checks(&mut CngStore, &scope))",
    );
    let written = at(QUALIFY, "desktop_decide::write_record(");
    let qualified = at(QUALIFY, "record.is_qualified()");
    assert!(
        joined < written && joined < qualified,
        "the record is joined before it is written and judged"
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
