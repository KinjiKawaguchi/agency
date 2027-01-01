//! What the node gave, made safe to draw, as the web's `printable` (`web/src/shared/printable.ts`). A name, a label or
//! a title from the node may hold a character that reorders or hides how a line reads: a bidirectional override turns
//! "alice" into "ecila". Each such character is drawn as `?`. The set is the one file the node, the web and the Apple
//! apps read too (`testdata/label-hidden-chars.json`), taken in at build time.
use serde::Deserialize;
use serde_json::Value;
use std::sync::LazyLock;

/// The shared file's rules: the hidden ranges, what a text with lines keeps, and the only sequences kept whole.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    mark: String,
    hidden: Vec<[String; 2]>,
    text_keeps: Vec<String>,
    kept_sequences: Vec<Vec<String>>,
}

struct Set {
    mark: String,
    hidden: Vec<(u32, u32)>,
    text_keeps: Vec<char>,
    kept_sequences: Vec<Vec<char>>,
}

const SHARED: &str = include_str!("../../../../testdata/label-hidden-chars.json");

fn code_point(hex: &str) -> u32 {
    u32::from_str_radix(hex, 16).expect("the shared file's code points are hex")
}

static SET: LazyLock<Set> = LazyLock::new(|| {
    let rules: Rules = serde_json::from_str(SHARED).expect("the shared file is the rules");
    let character = |hex: &String| char::from_u32(code_point(hex)).expect("a character");
    Set {
        mark: rules.mark,
        hidden: rules
            .hidden
            .iter()
            .map(|[from, to]| (code_point(from), code_point(to)))
            .collect(),
        text_keeps: rules.text_keeps.iter().map(character).collect(),
        kept_sequences: rules
            .kept_sequences
            .iter()
            .map(|sequence| sequence.iter().map(character).collect())
            .collect(),
    }
});

/// The text with each hidden character as `?`, a kept sequence passed over whole; `keeps` are characters kept.
fn marked(text: &str, keeps: &[char]) -> String {
    let set = &*SET;
    let characters: Vec<char> = text.chars().collect();
    let mut drawn = String::with_capacity(text.len());
    let mut at = 0;
    while at < characters.len() {
        let rest = &characters[at..];
        if let Some(kept) = set
            .kept_sequences
            .iter()
            .find(|kept| rest.starts_with(kept))
        {
            drawn.extend(kept);
            at += kept.len();
            continue;
        }
        let character = rest[0];
        let point = u32::from(character);
        let is_hidden = !keeps.contains(&character)
            && set
                .hidden
                .iter()
                .any(|(from, to)| (*from..=*to).contains(&point));
        if is_hidden {
            drawn.push_str(&set.mark);
        } else {
            drawn.push(character);
        }
        at += 1;
    }
    drawn
}

/// A name, a label or a title: every hidden character as `?`.
pub fn printable(text: &str) -> String {
    marked(text, &[])
}

/// A text written with lines (a context, a document, a post): the same, its tabs and line breaks kept.
pub fn printable_text(text: &str) -> String {
    marked(text, &SET.text_keeps)
}

/// The strings of an answer that are identifiers: compared with one another, with the account the app was started
/// for, or put in a path, and never drawn. They, and the lists of them, are left as the node gave them; a value of
/// such a key that is not a string or a list of strings is walked like any other.
const IDENTIFIERS: [&str; 9] = [
    "id",
    "org",
    "team",
    "viewer",
    "by",
    "key",
    "mine",
    "waitingOnViewer",
    "blocks",
];

/// What an agent or a person wrote with lines: the web's `TEXT_KEYS`, and the texts of a request's explanation that
/// the web's explanation model keeps with their lines (`textOf` in `web/src/entities/explanation/model/model.ts`). An
/// option's `text` is one line all the same.
const TEXT_KEYS: [&str; 9] = [
    "context",
    "document",
    "detail",
    "text",
    "about",
    "whyNow",
    "ifNobodyDecides",
    "meaning",
    "fallback",
];

/// The key of the options, whose `text` is the one line an owner chooses by.
const OPTIONS: &str = "options";

fn is_identifier(value: &Value) -> bool {
    match value {
        Value::String(_) => true,
        Value::Array(items) => items.iter().all(Value::is_string),
        _ => false,
    }
}

/// An answer of the node with every string in it made printable, wherever it lies and whatever its key, before it is
/// read into the app's types: a key a screen starts to draw is safe without a list to add it to. Only identifiers
/// are left as the node gave them. What is drawn is not what the node gave, so a decision sent back must not echo
/// these strings.
pub(crate) fn made_printable(value: Value) -> Value {
    walk(value, false)
}

fn walk(value: Value, is_option: bool) -> Value {
    match value {
        Value::String(text) => Value::String(printable(&text)),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| walk(item, is_option))
                .collect(),
        ),
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, inside)| {
                    let drawn = match inside {
                        inside if IDENTIFIERS.contains(&key.as_str()) && is_identifier(&inside) => {
                            inside
                        }
                        Value::String(text)
                            if TEXT_KEYS.contains(&key.as_str())
                                && !(is_option && key == "text") =>
                        {
                            Value::String(printable_text(&text))
                        }
                        other => walk(other, key == OPTIONS),
                    };
                    (key, drawn)
                })
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::{made_printable, printable, printable_text};
    use serde_json::{Value, json};

    fn shared() -> Value {
        serde_json::from_str(super::SHARED).unwrap()
    }

    #[test]
    fn every_case_of_the_shared_file_is_drawn_as_it_says() {
        let file = shared();
        for (cases, draw) in [
            ("cases", printable as fn(&str) -> String),
            ("textCases", printable_text),
        ] {
            let cases = file[cases].as_array().unwrap();
            assert!(!cases.is_empty());
            for case in cases {
                let text = case["text"].as_str().unwrap();
                assert_eq!(draw(text), case["printable"].as_str().unwrap(), "{text:?}");
            }
        }
    }

    #[test]
    fn names_and_titles_are_one_line_and_texts_keep_their_lines_wherever_they_lie() {
        let answer = json!({
            "view": {"label": "Te\u{202E}am", "requests": [{
                "id": "r\u{202E}1",
                "title": "Ship\u{2028}it",
                "context": "Line one\nline\u{202E} two\tend",
                "thread": [{"from": "ali\u{202E}ce", "by": "alice", "text": "a\u{200B}b\r\n", "choice": "y\u{202E}es"}],
            }]},
            "rootChanges": [{"what": "w\u{202E}", "member": "m\u{202E}", "device": "d\u{202E}"}],
        });
        let drawn = made_printable(answer);
        let request = &drawn["view"]["requests"][0];
        assert_eq!(drawn["view"]["label"], "Te?am");
        assert_eq!(
            request["id"], "r\u{202E}1",
            "an identifier is checked, not redrawn"
        );
        assert_eq!(request["title"], "Ship?it");
        assert_eq!(request["context"], "Line one\nline? two\tend");
        let post = &request["thread"][0];
        assert_eq!(
            (&post["from"], &post["text"], &post["choice"]),
            (&json!("ali?ce"), &json!("a?b\r\n"), &json!("y?es"))
        );
        assert_eq!(post["by"], "alice");
        let change = &drawn["rootChanges"][0];
        assert_eq!(
            (&change["what"], &change["member"], &change["device"]),
            (&json!("w?"), &json!("m?"), &json!("d?"))
        );
    }

    /// Each key of the two lists is drawn as the web draws it, one by one, so that a key taken off a list fails here.
    #[test]
    fn each_key_of_the_lists_is_made_printable_by_its_own_kind() {
        let lines = [
            "label",
            "choiceLabel",
            "title",
            "summary",
            "status",
            "from",
            "choice",
            "what",
            "member",
            "device",
        ];
        let texts = [
            "context",
            "document",
            "detail",
            "text",
            "about",
            "whyNow",
            "ifNobodyDecides",
            "meaning",
            "fallback",
        ];
        let mut answer = serde_json::Map::new();
        for key in lines.into_iter().chain(texts) {
            answer.insert(key.into(), json!("a\u{202E}b\nc"));
        }
        let drawn = made_printable(json!({ "inside": [Value::Object(answer)] }));
        let drawn = &drawn["inside"][0];
        for key in lines {
            assert_eq!(drawn[key], "a?b?c", "{key} is one line");
        }
        for key in texts {
            assert_eq!(drawn[key], "a?b\nc", "{key} keeps its lines");
        }
    }

    /// Each identifier is left as the node gave it, as a string and as a list, so that taking one off the list fails here;
    /// a key no list names is made printable.
    #[test]
    fn only_identifiers_are_left_as_given_and_an_unnamed_key_is_printable() {
        let identifiers = [
            "id",
            "org",
            "team",
            "viewer",
            "by",
            "key",
            "mine",
            "waitingOnViewer",
            "blocks",
        ];
        for key in identifiers {
            let answer = json!({"inside": [{ key: "a\u{202E}b" }, { key: ["a\u{202E}b"] }]});
            assert_eq!(
                made_printable(answer.clone()),
                answer,
                "{key} is an identifier"
            );
        }
        let unnamed = made_printable(
            json!({"notYetDrawn": "a\u{202E}b", "nested": {"inside": ["c\u{2066}d"]}}),
        );
        assert_eq!(unnamed["notYetDrawn"], "a?b");
        assert_eq!(unnamed["nested"]["inside"][0], "c?d");
        let shaped = made_printable(json!({"id": {"label": "a\u{202E}b"}}));
        assert_eq!(
            shaped["id"]["label"], "a?b",
            "an identifier key holding more than strings is walked"
        );
        let mixed = made_printable(json!({"blocks": ["a\u{202E}b", {"label": "c\u{202E}d"}]}));
        assert_eq!(mixed["blocks"][0], "a?b");
        assert_eq!(
            mixed["blocks"][1]["label"], "c?d",
            "a list under an identifier key that is not all strings is walked"
        );
    }

    /// An option's text is the one line the owner chooses by, as on the web; its detail and a post's text keep lines.
    #[test]
    fn an_options_text_is_one_line_and_other_texts_keep_their_lines() {
        let answer = json!({"options": [{"key": "yes", "text": "Ship\nit", "detail": "Ship\nit"}],
                            "thread": [{"text": "Ship\nit"}]});
        let drawn = made_printable(answer);
        assert_eq!(drawn["options"][0]["text"], "Ship?it");
        assert_eq!(drawn["options"][0]["detail"], "Ship\nit");
        assert_eq!(drawn["thread"][0]["text"], "Ship\nit");
    }
}

/// A time not in the protocol's form is not drawn, but it comes out of the boundary printable all the same.
#[cfg(test)]
mod times {
    use super::made_printable;
    use serde_json::json;

    #[test]
    fn a_time_the_screen_may_draw_as_written_comes_out_printable() {
        let written = "2026-01-02\u{202E}Z00:00:00T";
        let answer = json!({
            "view": {"requests": [{"createdAt": written, "thread": [{"at": written}]}]},
            "rootChanges": [{"receivedAt": written}],
        });
        let drawn = made_printable(answer);
        let request = &drawn["view"]["requests"][0];
        for (name, value) in [
            ("createdAt", &request["createdAt"]),
            ("at", &request["thread"][0]["at"]),
            ("receivedAt", &drawn["rootChanges"][0]["receivedAt"]),
        ] {
            assert!(
                !value.as_str().unwrap().contains('\u{202E}'),
                "{name} drawn raw: {value}"
            );
        }
    }
}
