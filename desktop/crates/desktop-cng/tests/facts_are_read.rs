//! P2 of #2138: the adapter reads every fact it reports from the key and never returns one as a literal, so that what
//! the app decides on is what the platform said and not what the adapter hoped. A refusal for a key that cannot be
//! read is the one place that writes facts out (`refused_facts`).
//!
//! The adapter runs on Windows only, and this reads its source, so the check runs on every system.
const KEY: &str = include_str!("../src/key.rs");

/// The text of the method `name` of `CngKey` in `source`, from its signature to the closing brace at the method's
/// indent, with the lines ended as a checkout ends them: a source checked out on Windows may end each line with
/// `\r\n`, and the text returned ends them with `\n` either way.
fn method_of(source: &str, name: &str) -> String {
    let source = source.replace("\r\n", "\n");
    let start = source
        .find(&format!("    pub fn {name}("))
        .unwrap_or_else(|| panic!("{name} is a method of the key"));
    let length = source[start..]
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{name} ends"));
    source[start..start + length].to_owned()
}

fn method(name: &str) -> String {
    method_of(KEY, name)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| !(character.is_alphanumeric() || character == '_'))
        .filter(|word| !word.is_empty())
}

#[test]
fn no_fact_the_adapter_reports_is_a_literal() {
    for name in ["facts", "policy"] {
        let body = method(name);
        let literals: Vec<_> = words(&body)
            .filter(|word| matches!(*word, "true" | "false"))
            .collect();
        assert!(literals.is_empty(), "{name} writes {literals:?} as a fact");
    }
}

#[test]
fn each_fact_comes_from_a_property_of_the_key() {
    let body = method("facts");
    for property in [
        "NCRYPT_IMPL_TYPE_PROPERTY",
        "NCRYPT_EXPORT_POLICY_PROPERTY",
        "ui_flags",
    ] {
        assert!(body.contains(property), "facts reads {property}");
    }
}

#[test]
fn the_fact_that_the_app_made_the_key_is_read_from_what_made_it() {
    let body = method("policy");
    assert!(body.contains("is_generated_in_provider: self.was_made_here"));
}

#[test]
fn no_file_of_the_adapter_but_the_key_writes_a_policy_out() {
    for (name, text) in [
        ("store.rs", include_str!("../src/store.rs")),
        ("qualification.rs", include_str!("../src/qualification.rs")),
    ] {
        assert!(
            !text.contains("asks_presence_each_use:")
                && !text.contains("is_generated_in_provider:"),
            "{name} writes a policy as a literal"
        );
    }
}

#[test]
fn a_source_checked_out_with_crlf_line_endings_reads_as_the_same_method() {
    let lf = KEY.replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    for name in ["facts", "policy"] {
        assert_eq!(method_of(&crlf, name), method_of(&lf, name), "{name}");
    }
}
