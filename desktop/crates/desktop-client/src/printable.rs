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

/// The one-line strings of an answer that the screens draw: the web's labels and titles, and the names a post, a
/// held change or a chosen option carries, which the web makes printable where it draws them.
const LINE_KEYS: [&str; 10] = [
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

/// What an agent or a person wrote with lines, as the web's `TEXT_KEYS`.
const TEXT_KEYS: [&str; 4] = ["context", "document", "detail", "text"];

/// An answer of the node with every such string in it made printable, wherever it lies, before it is read into the
/// app's types, so that nothing the app draws skips it. Identifiers are left as the node gave them: they are checked
/// as identifiers. What is drawn is not what the node gave, so a decision sent back must not echo these strings.
pub(crate) fn made_printable(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(made_printable).collect()),
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, inside)| {
                    let drawn = match inside {
                        Value::String(text) if LINE_KEYS.contains(&key.as_str()) => {
                            Value::String(printable(&text))
                        }
                        Value::String(text) if TEXT_KEYS.contains(&key.as_str()) => {
                            Value::String(printable_text(&text))
                        }
                        other => made_printable(other),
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
        let texts = ["context", "document", "detail", "text"];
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
}
