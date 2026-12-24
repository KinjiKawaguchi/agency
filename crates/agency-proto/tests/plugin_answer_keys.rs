//! A property over generated answers ("Plugins" in docs/protocol.md; agency#2013, proof 4): **no answer of any bytes
//! gives an error or a kept answer that holds a key the node gave the command**, for `read` and for `describe`.
//!
//! What is generated: a key of 8 to 13 characters, `?` among them, or of 8 to 10 digits; answers built from the whole parts catalog (and a
//! `mock`, and a part of a type the node does not know), measures, numbers, unknown members, and describes with settings and
//! rules. Every text is made of pieces of the key: the key itself, the key with one of its characters (its `?` among
//! them) or every `?` turned into a hidden character, its halves, `\r\n`, and short runs of letters and hidden
//! characters. A number a `bars` part holds (an item's `value`, its `max`) is the key's own when the key is digits,
//! the key's with a digit before it, or a small one. A quarter of the answers are written with every character of every text
//! as a `\u` escape (a surrogate pair for `𝄞`), and a quarter are cut short or have one byte changed or inserted, so that answers that
//! are not JSON, or are JSON of another shape, are read as well. The answers that must be refused as a whole are written
//! as they are, with every character escaped, or with every other character escaped, so that one character of a key is
//! a `\u` escape (a surrogate pair for `𝄞`) between characters written as they are.
//!
//! What is assumed: one key at a time (`tripped` looks for each key alone, so two keys are two such runs), and a
//! key long enough to be given (`MIN_KEY_CHARS`). What is not shown: a key encoded, split or changed in any other
//! way, which the tripwire does not claim to catch (docs/protocol.md). A number is looked at as its decimal text once
//! read: one beyond 64 bits, or with a fraction or an exponent, is read as a double, whose text is not the digits the
//! answer wrote when they are more than a double holds (about 17), so a key of digits is generated of 8 to 10 digits only.
use agency_proto::plugin::{read_answer, read_describe, BadAnswer};
use proptest::prelude::*;
use proptest::sample::{select, Index};
use serde::Serialize;
use serde_json::{json, Value};

/// The characters a key is made of: `?` is the one a hidden character becomes when a text is made printable, and `𝄞`
/// is outside the Basic Multilingual Plane, so that an escaped answer writes it as a surrogate pair.
const KEY_CHARS: [char; 8] = ['a', 'b', '?', '-', '_', 'é', '1', '𝄞'];
/// Characters that a text made printable changes: to `?`, or a line break kept or folded.
const HIDDEN: [char; 9] = [
    '\t', '\r', '\n', '\u{7}', '\u{7f}', '\u{85}', '\u{200b}', '\u{202e}', '\u{2066}',
];

fn key() -> impl Strategy<Value = String> {
    let chars = prop::collection::vec(select(KEY_CHARS.to_vec()), 8..14)
        .prop_map(|chars| chars.into_iter().collect());
    let digits = (10_000_000..=u32::MAX).prop_map(|number| number.to_string());
    prop_oneof![3 => chars, 1 => digits]
}

/// A number of a `bars` part: the key's own when the key is digits, the key's with a digit before it, or a small one.
fn number(key: &str) -> BoxedStrategy<u32> {
    let small = 1..1000u32;
    let Ok(own) = key.parse::<u32>() else {
        return small.boxed();
    };
    let key = key.to_owned();
    let longer = (1..=9u32).prop_map(move |digit| format!("{digit}{key}").parse().unwrap_or(own));
    prop_oneof![Just(own), longer, small].boxed()
}

/// One piece of a text, made from `key`.
fn piece(key: String) -> impl Strategy<Value = String> {
    let whole = key.clone();
    let one_hidden = (any::<Index>(), select(HIDDEN.to_vec())).prop_map({
        let key = key.clone();
        move |(at, hidden)| {
            let mut chars: Vec<char> = key.chars().collect();
            let at = at.index(chars.len());
            chars[at] = hidden;
            chars.into_iter().collect::<String>()
        }
    });
    let every_question = select(HIDDEN.to_vec()).prop_map({
        let key = key.clone();
        move |hidden| key.replace('?', &hidden.to_string())
    });
    let half = any::<bool>().prop_map({
        let key = key.clone();
        move |is_first| {
            let chars: Vec<char> = key.chars().collect();
            let middle = chars.len() / 2;
            let half = if is_first {
                &chars[..middle]
            } else {
                &chars[middle..]
            };
            half.iter().collect::<String>()
        }
    });
    let run = prop::collection::vec(
        select(
            KEY_CHARS
                .iter()
                .chain(HIDDEN.iter())
                .copied()
                .collect::<Vec<_>>(),
        ),
        0..6,
    )
    .prop_map(|chars| chars.into_iter().collect::<String>());
    prop_oneof![
        Just(whole),
        one_hidden,
        every_question,
        half,
        Just("\r\n".to_owned()),
        run,
    ]
}

fn text(key: String) -> impl Strategy<Value = String> {
    prop::collection::vec(piece(key), 0..4).prop_map(|pieces| pieces.concat())
}

/// A part of the catalog, a `mock`, or a part of a type the node does not know.
fn part(key: String) -> impl Strategy<Value = Value> {
    let t = || text(key.clone());
    prop_oneof![
        (t(), t())
            .prop_map(|(title, text)| json!({ "type": "text", "title": title, "text": text })),
        (t(), t(), t()).prop_map(|(label, from, to)| {
            json!({ "type": "delta", "rows": [{ "label": label, "from": from, "to": to }] })
        }),
        (t(), t(), t()).prop_map(|(title, column, cell)| {
            json!({ "type": "table", "title": title, "columns": [column], "rows": [[cell]] })
        }),
        (t(), t(), number(&key), number(&key)).prop_map(|(label, unit, value, max)| {
            json!({ "type": "bars", "items": [{ "label": label, "value": value }], "max": max, "unit": unit })
        }),
        (t(), any::<bool>()).prop_map(|(text, done)| {
            json!({ "type": "checklist", "items": [{ "text": text, "done": done }] })
        }),
        t().prop_map(|text| json!({ "type": "caution", "text": text })),
        t().prop_map(|text| json!({ "type": "source", "text": text })),
        (t(), t()).prop_map(|(title, fallback)| {
            json!({ "type": "mock", "title": title, "html": "<p>a</p>", "fallback": fallback })
        }),
        (t(), t()).prop_map(|(name, value)| {
            let mut part = json!({ "type": "gauge" });
            part[name] = json!(value);
            part
        }),
    ]
}

fn read(key: String) -> impl Strategy<Value = Value> {
    let measure = (
        prop_oneof![Just("high".to_owned()), text(key.clone())],
        prop_oneof![Just("87.5".to_owned()), text(key.clone())],
    )
        .prop_map(|(id, value)| json!({ "id": id, "value": value }));
    let number = (
        prop_oneof![Just("open".to_owned()), text(key.clone())],
        prop_oneof![Just("2026-11-23".to_owned()), text(key.clone())],
        prop_oneof![
            Just("87.5".to_owned()),
            Just(key.clone()),
            text(key.clone())
        ],
    )
        .prop_map(
            |(output, date, value)| json!({ "output": output, "date": date, "value": value }),
        );
    (
        prop::collection::vec(part(key.clone()), 0..4),
        prop::collection::vec(measure, 0..3),
        prop::collection::vec(number, 0..3),
        text(key),
    )
        .prop_map(|(parts, measures, numbers, name)| {
            let mut answer = json!({ "parts": parts, "measures": measures, "numbers": numbers });
            answer[name] = json!(true);
            answer
        })
}

fn describe(key: String) -> impl Strategy<Value = Value> {
    let t = || text(key.clone());
    let kind = select(vec!["text", "integer", "lines", "url", "choice"]);
    let setting = (t(), t(), kind, t(), t()).prop_map(|(name, label, kind, choice, default)| {
        let name = if name.is_empty() { "repos".to_owned() } else { name };
        json!({ "name": name, "label": label, "kind": kind, "choices": [choice], "default": default })
    });
    let rule = (t(), t(), t()).prop_map(|(id, label, default)| {
        json!({ "id": id, "label": label, "kind": "atMost", "measure": "m", "unit": "count", "default": default })
    });
    (
        t(),
        prop::collection::vec(setting, 0..3),
        prop::collection::vec(rule, 0..3),
    )
        .prop_map(|(version, settings, rules)| {
            json!({ "plugins": ["agency-plugin/1"], "version": version, "settings": settings, "rules": rules })
        })
}

/// The answer's bytes, as they are or cut short, with one byte changed, or with one byte inserted.
fn bytes(answer: Value) -> impl Strategy<Value = Vec<u8>> {
    let written = answer.to_string().into_bytes();
    let at = any::<Index>();
    prop_oneof![
        2 => Just(written.clone()),
        1 => Just(escaped(&answer).into_bytes()),
        1 => (at.clone(), 0..3u8).prop_map({
            let written = written.clone();
            move |(at, how)| {
                let mut bytes = written.clone();
                let at = at.index(bytes.len().max(1)).min(bytes.len());
                match how {
                    0 => bytes.truncate(at),
                    1 if at < bytes.len() => bytes[at] = bytes[at].wrapping_add(1),
                    _ => bytes.insert(at, b'"'),
                }
                bytes
            }
        }),
    ]
}

/// `value` as JSON with every character of every text and member name written as a `\u` escape (two for a character
/// outside the Basic Multilingual Plane), so that a key is in the answer only once its escapes are undone.
fn escaped(value: &Value) -> String {
    escaped_where(value, &|_| true)
}

/// `value` as JSON with the characters of each text and member name at the places `is_escaped` names written as `\u`
/// escapes, and the others as they are.
fn escaped_where(value: &Value, is_escaped: &dyn Fn(usize) -> bool) -> String {
    let text = |text: &str| -> String {
        let chars: String = text
            .chars()
            .enumerate()
            .map(|(at, one)| {
                if !is_escaped(at) {
                    return serde_json::to_string(&one.to_string())
                        .unwrap()
                        .trim_matches('"')
                        .to_owned();
                }
                one.encode_utf16(&mut [0; 2])
                    .iter()
                    .map(|unit| format!("\\u{unit:04x}"))
                    .collect()
            })
            .collect();
        format!("\"{chars}\"")
    };
    match value {
        Value::String(one) => text(one),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(|item| escaped_where(item, is_escaped))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(members) => {
            let written: Vec<String> = members
                .iter()
                .map(|(name, member)| {
                    format!("{}:{}", text(name), escaped_where(member, is_escaped))
                })
                .collect();
            format!("{{{}}}", written.join(","))
        }
        other => other.to_string(),
    }
}

/// Every text, member name and number (as its decimal text) in `value`.
fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Number(number) => vec![number.to_string()],
        Value::Array(items) => items.iter().flat_map(texts).collect(),
        Value::Object(members) => members
            .iter()
            .flat_map(|(name, member)| std::iter::once(name.clone()).chain(texts(member)))
            .collect(),
        _ => vec![],
    }
}

fn holds_no_key<T: Serialize>(
    result: Result<T, BadAnswer>,
    key: &str,
) -> Result<(), TestCaseError> {
    match result {
        Ok(kept) => {
            let kept = serde_json::to_value(&kept).unwrap();
            let found = texts(&kept).into_iter().find(|text| text.contains(key));
            prop_assert!(
                found.is_none(),
                "kept {found:?}, which holds the key {key:?}"
            );
        }
        Err(bad) => {
            let words = format!("{bad:?}");
            prop_assert!(!words.contains(key), "{words} holds the key {key:?}");
        }
    }
    Ok(())
}

fn read_case() -> impl Strategy<Value = (String, Vec<u8>)> {
    key().prop_flat_map(|key| {
        let answer = read(key.clone()).prop_flat_map(bytes);
        (Just(key), answer)
    })
}

fn describe_case() -> impl Strategy<Value = (String, Vec<u8>)> {
    key().prop_flat_map(|key| {
        let answer = describe(key.clone()).prop_flat_map(bytes);
        (Just(key), answer)
    })
}

/// How an answer is written whole.
#[derive(Clone, Copy, Debug)]
enum Written {
    AsItIs,
    EveryCharacterEscaped,
    /// The characters at even places escaped (`first` false: at odd places).
    EveryOtherEscaped {
        first: bool,
    },
}

fn written() -> impl Strategy<Value = Written> {
    prop_oneof![
        Just(Written::AsItIs),
        Just(Written::EveryCharacterEscaped),
        any::<bool>().prop_map(|first| Written::EveryOtherEscaped { first }),
    ]
}

/// An answer written whole: its bytes, and whether a text, member name or number of it holds the key as read.
fn whole(key: &str, answer: &Value, how: Written) -> (Vec<u8>, bool) {
    let bytes = match how {
        Written::AsItIs => answer.to_string(),
        Written::EveryCharacterEscaped => escaped(answer),
        Written::EveryOtherEscaped { first } => escaped_where(answer, &|at| (at % 2 == 0) == first),
    };
    // However it is written, it is the same answer once read.
    assert_eq!(serde_json::from_str::<Value>(&bytes).unwrap(), *answer);
    let holds = texts(answer).iter().any(|text| text.contains(key));
    (bytes.into_bytes(), holds)
}

fn whole_read_case() -> impl Strategy<Value = (String, Value, Written)> {
    key().prop_flat_map(|key| (Just(key.clone()), read(key), written()))
}

fn whole_describe_case() -> impl Strategy<Value = (String, Value, Written)> {
    key().prop_flat_map(|key| (Just(key.clone()), describe(key), written()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// The refusal is of the answer as a whole: a key anywhere in it as read, in a member the node would leave out too,
    /// and written with its characters escaped, all or every other one, makes it `badAnswer`, never a kept answer
    /// without that member.
    #[test]
    fn a_read_answer_holding_a_key_anywhere_is_refused_as_a_whole((key, answer, how) in whole_read_case()) {
        let (bytes, holds) = whole(&key, &answer, how);
        if holds {
            prop_assert!(matches!(read_answer(&bytes, &[&key]), Err(BadAnswer::KeyInAnswer)));
        }
    }

    #[test]
    fn a_describe_holding_a_key_anywhere_is_refused_as_a_whole((key, answer, how) in whole_describe_case()) {
        let (bytes, holds) = whole(&key, &answer, how);
        if holds {
            prop_assert!(matches!(read_describe(&bytes, &[&key]), Err(BadAnswer::KeyInAnswer)));
        }
    }

    #[test]
    fn no_read_answer_of_any_bytes_keeps_or_words_a_key((key, bytes) in read_case()) {
        holds_no_key(read_answer(&bytes, &[&key]), &key)?;
    }

    #[test]
    fn no_describe_of_any_bytes_keeps_or_words_a_key((key, bytes) in describe_case()) {
        holds_no_key(read_describe(&bytes, &[&key]), &key)?;
    }
}
