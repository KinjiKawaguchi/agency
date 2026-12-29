//! What a JSON parser says of a text is not passed on: its words are its own, and an error of the node reaches answers
//! and log lines. So each call of the parser in a source of `agency-adapters` drops the parser's error in the same
//! expression, or stands in `KNOWN` with why it need not. A read of a file of the data directory calls
//! `strict_read` instead, which has the words for all of them (`tests/file_errors.rs` checks what each read says).
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The files with calls that do something else with the parser's error, how many, and why that is right.
const KNOWN: [(&str, usize, &str); 5] = [
    (
        "built_in_plugins/maintenance/github.rs",
        1,
        "a match whose other arm drops it",
    ),
    (
        "files/config.rs",
        1,
        "says it only when it names a setting this release does not know",
    ),
    ("peers.rs", 1, "says the place in the answer, not the words"),
    (
        "talk_harness.rs",
        1,
        "a `Value` takes any JSON, so that the words are of the syntax alone",
    ),
    (
        "talk_paths.rs",
        1,
        "a `Value` takes any JSON, so that the words are of the syntax alone",
    ),
];

/// What may follow the call: each drops the error.
const DROPS: [&str; 6] = [
    ".ok()",
    ".map_err(|_|",
    ".is_ok",
    ".unwrap_or_default()",
    ".unwrap_or(",
    "else {",
];

/// Other ways to the parser, which the search below would not see.
const OTHER_WAYS: [&str; 4] = [
    "serde_json::de::",
    "serde_json::Deserializer",
    "serde_json as ",
    "serde_json::*",
];

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.is_dir() {
            if name != "tests" {
                found.extend(rust_files(&path));
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// `source` without its comments and without the test module at its end.
fn production(source: &str) -> String {
    let mut lines = vec![];
    let mut all = source.lines().peekable();
    while let Some(line) = all.next() {
        let is_for_tests = line.starts_with("#[cfg(test)]") || line.starts_with("#[cfg(all(test,");
        let opens_a_module = all
            .peek()
            .is_some_and(|next| next.contains("mod ") && next.ends_with('{'));
        if is_for_tests && opens_a_module {
            break;
        }
        if !line.trim_start().starts_with("//") {
            lines.push(line);
        }
    }
    lines.join("\n")
}

/// What follows the call whose arguments start at the first `(` of `text`.
fn after_the_call(text: &str) -> &str {
    let mut depth = 0;
    for (at, one) in text.char_indices() {
        match one {
            '(' => depth += 1,
            ')' if depth == 1 => return text[at + 1..].trim_start(),
            ')' => depth -= 1,
            _ => {}
        }
    }
    ""
}

/// The calls of the parser in `source` whose error is not dropped in the same expression, and the names it is reached
/// by in another way: the text of each up to the end of its line.
fn passed_on(source: &str) -> Vec<String> {
    let source = production(source);
    let line_at = |at: usize| source[at..].lines().next().unwrap_or_default().to_owned();
    let calls = source
        .match_indices("serde_json::from_")
        .filter(|(at, _)| {
            let after = after_the_call(&source[*at..]);
            !DROPS.iter().any(|drop| after.starts_with(drop))
        })
        .map(|(at, _)| line_at(at));
    let others = OTHER_WAYS
        .iter()
        .flat_map(|way| source.match_indices(way))
        .map(|(at, _)| line_at(at));
    let imports = source
        .match_indices("use serde_json::")
        .map(|(at, _)| source[at..].split(';').next().unwrap_or_default())
        // One by its full name is among the calls already.
        .filter(|import| import.contains("from_") && !import.contains("serde_json::from_"))
        .map(str::to_owned);
    calls.chain(others).chain(imports).collect()
}

#[test]
fn no_source_passes_the_parsers_words_on() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = rust_files(&root);
    assert!(files.len() > 50, "the sources are read: {}", files.len());
    let found: BTreeMap<String, Vec<String>> = files
        .iter()
        .map(|path| {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            (name, passed_on(&std::fs::read_to_string(path).unwrap()))
        })
        .filter(|(_, calls)| !calls.is_empty())
        .collect();
    for (file, calls) in &found {
        let known = KNOWN.iter().find(|(name, ..)| name == file);
        assert_eq!(
            calls.len(),
            known.map_or(0, |(_, count, _)| *count),
            "{file} does something with the parser's error: read a file through `strict_read`, or drop the error with \
             `map_err(|_| …)`: {calls:?}"
        );
    }
    for (file, _, why) in KNOWN {
        assert!(
            found.contains_key(file),
            "{file} is in KNOWN ({why}) and has no such call any more"
        );
    }
}

#[test]
fn a_call_that_uses_the_error_is_found_however_it_is_written() {
    for source in [
        "let one = serde_json::from_str(&text).map_err(|error| io_error(path, error));",
        "let one: Vec<T> = serde_json::from_str::<Vec<T>>(&text)?;",
        "serde_json::from_slice(&bytes(of(path)))\n    .map(Some)\n    .map_err(|error| said(error))",
        "match serde_json::from_reader(file) {\n    Err(error) => log(error),\n}",
        "let one = serde_json::from_value(value).unwrap();",
        "use serde_json::{from_str, Value};",
        "use serde_json::from_slice;",
        "use serde_json as json;",
        "let mut read = serde_json::Deserializer::from_str(&text);",
        "#[cfg(test)]\nfn only_for_tests() {}\nlet one = serde_json::from_str(&text)?;",
    ] {
        assert_eq!(passed_on(source).len(), 1, "{source}");
    }
}

#[test]
fn a_call_that_drops_the_error_and_one_in_a_test_are_not_found() {
    for source in [
        "let one = serde_json::from_str(&text).ok()?;",
        "let one = serde_json::from_str(&text)\n    .map_err(|_| \"it does not parse\".to_owned());",
        "let Ok(one) = serde_json::from_str::<Value>(&text(1)) else {\n    return;\n};",
        "let one: Value = serde_json::from_slice(&bytes).unwrap_or_default();",
        "// serde_json::from_str(&text)? would pass them on",
        "use serde_json::{json, Value};",
        "#[cfg(test)]\nmod tests {\n    let one = serde_json::from_str(&text).unwrap();\n}",
        "#[cfg(all(test, unix))]\nmod tests {\n    let one = serde_json::from_str(&text).unwrap();\n}",
    ] {
        assert_eq!(passed_on(source), Vec::<String>::new(), "{source}");
    }
}
