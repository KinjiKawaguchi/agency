//! `plugins` of the vectors: the requests the node writes to a plugin's command, what it makes of answers, and the
//! states of rules ("Plugins" in docs/protocol.md).
use super::id;
use agency_proto::canonical::canonical_of;
use agency_proto::plugin::{
    beyond, evaluate, read_answer, read_command_answer, BadAnswer, DescribeRequest, Measure,
    MeasureItem, ReadAnswer, ReadRequest, RuleKind, RuleSpec, RuleUnit, SettingValue,
};
use agency_proto::target::TargetValue;
use agency_proto::timestamp::Date;
use agency_proto::Timestamp;
use serde_json::{json, Value};

/// The value of the key the vectors' plugin is given.
const KEY: &str = "ghp_0123456789abcdef";

fn result(raw: &str) -> Value {
    match read_answer(raw.as_bytes(), &[KEY]) {
        Ok(answer) => json!({ "read": answer }),
        Err(bad) => json!({ "bad": word(&bad) }),
    }
}

fn word(bad: &BadAnswer) -> &'static str {
    match bad {
        BadAnswer::TooLarge => "tooLarge",
        BadAnswer::NotJson => "notJson",
        BadAnswer::Malformed(_) => "malformed",
        BadAnswer::Mock => "mock",
        BadAnswer::OverLimit(_) => "overLimit",
        BadAnswer::KeyInAnswer => "keyInAnswer",
    }
}

const ANSWERS: [(&str, &str); 9] = [
    (
        "parts, a part of a type the node does not know, hidden characters, and measures",
        r#"{"parts":[{"type":"text","title":"Ap\u202ep","text":"one\ntwo"},{"type":"gauge","value":3},{"type":"delta","rows":[{"label":"High","from":"2","to":"1","effect":"better"}]}],"measures":[{"id":"high","value":"1"},{"id":"coverage","value":"87.5"}],"later":true}"#,
    ),
    (
        "a mock part",
        r#"{"parts":[{"type":"mock","title":"t","html":"<p>","fallback":"f"}],"measures":[]}"#,
    ),
    (
        "a key, escaped",
        r#"{"parts":[{"type":"source","text":"\u0067hp_0123456789abcdef"}],"measures":[]}"#,
    ),
    (
        "a key in a member name",
        r#"{"parts":[],"measures":[],"ghp_0123456789abcdef":1}"#,
    ),
    (
        "a measure as a JSON number",
        r#"{"parts":[],"measures":[{"id":"high","value":1}]}"#,
    ),
    (
        "a title over its limit",
        r#"{"parts":[{"type":"text","title":"0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789x","text":"a"}],"measures":[]}"#,
    ),
    (
        "a part with no type",
        r#"{"parts":[{"text":"a"}],"measures":[]}"#,
    ),
    (
        "paragraphs: a text and a caution keep their line breaks, a title and a source are one line",
        r#"{"parts":[{"type":"text","title":"t\nu","text":"a\r\nb\tc"},{"type":"caution","text":"x\ny"},{"type":"source","text":"s\nt"}],"measures":[]}"#,
    ),
    (
        "a key as a member name in a part left out",
        r#"{"parts":[{"type":"gauge","ghp_0123456789abcdef":1}],"measures":[]}"#,
    ),
];

fn rule(kind: RuleKind) -> RuleSpec {
    RuleSpec {
        id: id("r"),
        label: "R".into(),
        kind,
        measure: id("m"),
        unit: RuleUnit::Percent,
        default: None,
    }
}

fn rule_states() -> Vec<Value> {
    let cases: [(RuleKind, Option<&str>, Option<&str>); 7] = [
        (RuleKind::AtMost, Some("0"), Some("0")),
        (RuleKind::AtMost, Some("0.09"), Some("0.1")),
        (RuleKind::AtLeast, Some("99.9"), Some("99.89")),
        (RuleKind::AtLeast, Some("-0.5"), Some("-0.25")),
        (
            RuleKind::AtMost,
            Some("900000000000000"),
            Some("900000000000000.000001"),
        ),
        (RuleKind::AtMost, None, Some("1")),
        (RuleKind::AtLeast, Some("1"), None),
    ];
    cases
        .into_iter()
        .map(|(kind, limit, measure)| {
            let limit = limit.map(|raw| TargetValue::parse(raw).unwrap());
            let read = measure.map(|raw| ReadAnswer {
                parts: vec![],
                translations: None,
                measures: vec![agency_proto::plugin::Measure::new(
                    id("m"),
                    TargetValue::parse(raw).unwrap(),
                )],
                numbers: vec![],
                unread: vec![],
                nothing_to_count: vec![],
                counted_elsewhere: vec![],
                no_team_or_repository: vec![],
                shared_repository: vec![],
            });
            let state = evaluate(&rule(kind), limit.as_ref(), read.as_ref());
            json!({ "kind": kind, "limit": limit, "measure": measure, "state": state })
        })
        .collect()
}

pub fn plugin_vectors() -> Value {
    let settings = [
        (
            "repos".to_owned(),
            SettingValue::Lines(vec!["acme/app".into()]),
        ),
        ("tries".to_owned(), SettingValue::Integer(3)),
    ];
    let read = ReadRequest::new(
        id("acme"),
        id("app"),
        settings.into_iter().collect(),
        Timestamp::parse(super::AT).unwrap(),
    );
    json!({
        "describeRequest": canonical_of(&DescribeRequest::new()).unwrap(),
        "readRequest": canonical_of(&read).unwrap(),
        "key": KEY,
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
        "rules": rule_states(),
    })
}

/// `pluginKeptKey` of the vectors: a key that a text holds only once it is made printable (a tab becomes the key's
/// `?`). The tripwire looks at what would be kept as well as at what was read, so the answer is bad.
pub fn plugin_kept_key() -> Value {
    const KEPT_KEY: &str = "abcd?efgh";
    let raw = r#"{"parts":[{"type":"source","text":"see abcd\tefgh"}],"measures":[]}"#;
    let result = match read_answer(raw.as_bytes(), &[KEPT_KEY]) {
        Ok(answer) => json!({ "read": answer }),
        Err(bad) => json!({ "bad": word(&bad) }),
    };
    json!({ "key": KEPT_KEY, "answer": raw, "result": result })
}

/// `pluginMalformedKnownPart` of the vectors: a part of a type the node knows that does not parse (a table whose
/// columns are not a list). Unlike a part of a type it does not know, it is not left out: the whole answer is bad.
pub fn plugin_malformed_known_part() -> Value {
    let raw = r#"{"parts":[{"type":"table","title":"t","columns":"a","rows":[]}],"measures":[]}"#;
    json!({ "answer": raw, "result": result(raw) })
}

/// `partTones` of the vectors: a text part's `tone` and a table's `tones` as a plugin's answer is read, and as a request's
/// explanation is checked (it has none).
pub fn part_tones() -> Value {
    const ANSWERS: [(&str, &str); 6] = [
        (
            "a text tone and cell tones",
            r#"{"parts":[{"type":"text","text":"2 repos, 1 breaks a rule","tone":"warn"},{"type":"table","columns":["","Alerts"],"rows":[["app","2"],["web","0"]],"tones":[{"row":0,"column":1,"tone":"warn"},{"row":1,"column":1,"tone":"good"}]}],"measures":[]}"#,
        ),
        (
            "no tone, as before",
            r#"{"parts":[{"type":"text","text":"x"},{"type":"table","columns":["","A"],"rows":[["a","1"]]}],"measures":[]}"#,
        ),
        (
            "a word that is not good or warn",
            r#"{"parts":[{"type":"text","text":"x","tone":"red"}],"measures":[]}"#,
        ),
        (
            "a tone of a cell the table does not have",
            r#"{"parts":[{"type":"table","columns":["","A"],"rows":[["a","1"]],"tones":[{"row":1,"column":0,"tone":"good"}]}],"measures":[]}"#,
        ),
        (
            "a cell with two tones",
            r#"{"parts":[{"type":"table","columns":["","A"],"rows":[["a","1"]],"tones":[{"row":0,"column":1,"tone":"good"},{"row":0,"column":1,"tone":"warn"}]}],"measures":[]}"#,
        ),
        (
            "a colour in place of a word",
            r##"{"parts":[{"type":"text","text":"x","tone":"#ff0000"}],"measures":[]}"##,
        ),
    ];
    json!({
        "key": KEY,
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
    })
}

/// `pluginNumbers` of the vectors: the read request of a node that says its day, and what a node makes of the numbers
/// of an answer (agency#5079).
pub fn plugin_numbers() -> Value {
    const ANSWERS: [(&str, &str); 7] = [
        (
            "numbers of two outputs, one for each day",
            r#"{"parts":[],"measures":[],"numbers":[{"output":"open","date":"2026-11-23","value":"7"},{"output":"open","date":"2026-11-24","value":"6"},{"output":"wait","date":"2026-11-23","value":"-0.5"}]}"#,
        ),
        ("no numbers, as before", r#"{"parts":[],"measures":[]}"#),
        (
            "two numbers of an output for one day",
            r#"{"parts":[],"measures":[],"numbers":[{"output":"open","date":"2026-11-23","value":"7"},{"output":"open","date":"2026-11-23","value":"6"}]}"#,
        ),
        (
            "a date that is no day",
            r#"{"parts":[],"measures":[],"numbers":[{"output":"open","date":"2026-02-30","value":"1"}]}"#,
        ),
        (
            "a value that is a JSON number",
            r#"{"parts":[],"measures":[],"numbers":[{"output":"open","date":"2026-11-23","value":1}]}"#,
        ),
        (
            "numbers that are not a list",
            r#"{"parts":[],"measures":[],"numbers":{}}"#,
        ),
        (
            "an output named like the key",
            r#"{"parts":[],"measures":[],"numbers":[{"output":"ghp_0123456789abcdef","date":"2026-11-23","value":"1"}]}"#,
        ),
    ];
    let request = ReadRequest::new(
        id("acme"),
        id("app"),
        Default::default(),
        Timestamp::parse(super::AT).unwrap(),
    )
    .with_today(Date::parse("2026-11-24").unwrap());
    json!({
        "key": KEY,
        "readRequest": canonical_of(&request).unwrap(),
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
    })
}

/// `pluginUnread` of the vectors: the outputs an answer says it could not give (agency#5079).
pub fn plugin_unread() -> Value {
    const ANSWERS: [(&str, &str); 2] = [
        (
            "an output the read could not give",
            r#"{"parts":[],"measures":[],"unread":["open"]}"#,
        ),
        (
            "unread that is not a list of ids",
            r#"{"parts":[],"measures":[],"unread":"open"}"#,
        ),
    ];
    json!({
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
    })
}

/// `pluginUncounted` of the vectors: the outputs an answer says it has no number for although nothing failed
/// (agency#5476).
pub fn plugin_uncounted() -> Value {
    const ANSWERS: [(&str, &str); 3] = [
        (
            "an output with nothing to count",
            r#"{"parts":[],"measures":[],"nothingToCount":["open"]}"#,
        ),
        (
            "an output another node counts",
            r#"{"parts":[],"measures":[],"countedElsewhere":["open"]}"#,
        ),
        (
            "nothingToCount that is not a list of ids",
            r#"{"parts":[],"measures":[],"nothingToCount":"open"}"#,
        ),
    ];
    json!({
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
    })
}

/// `pluginUncountedCauses` of the vectors: the lists whose reason names why there is nothing to take (agency#5476).
pub fn plugin_uncounted_causes() -> Value {
    const ANSWERS: [(&str, &str); 2] = [
        (
            "an output of a unit with no team or repository",
            r#"{"parts":[],"measures":[],"noTeamOrRepository":["open"]}"#,
        ),
        (
            "an output a shared repository does not let be told apart",
            r#"{"parts":[],"measures":[],"sharedRepository":["open"]}"#,
        ),
    ];
    json!({
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
    })
}

/// `pluginRuleItems` of the vectors: a measure may carry the items it is made of, which the node compares with a rule's
/// limit as it does the measure and names when they break it, the first ten with the full count (agency#3444).
pub fn plugin_rule_items() -> Value {
    const ANSWERS: [(&str, &str); 6] = [
        (
            "items under a measure, a name made printable",
            r#"{"parts":[],"measures":[{"id":"m","value":"3","items":[{"name":"acme/app","value":"2"},{"name":"acme/\u202eweb","value":"1"}]}]}"#,
        ),
        (
            "no items, the measure as before",
            r#"{"parts":[],"measures":[{"id":"m","value":"3"}]}"#,
        ),
        (
            "an item given twice",
            r#"{"parts":[],"measures":[{"id":"m","value":"3","items":[{"name":"a","value":"1"},{"name":"a","value":"2"}]}]}"#,
        ),
        (
            "an item with no name",
            r#"{"parts":[],"measures":[{"id":"m","value":"1","items":[{"name":"","value":"1"}]}]}"#,
        ),
        (
            "an item whose value is not in the one form",
            r#"{"parts":[],"measures":[{"id":"m","value":"1","items":[{"name":"a","value":1}]}]}"#,
        ),
        (
            "an item named like the key",
            r#"{"parts":[],"measures":[{"id":"m","value":"1","items":[{"name":"ghp_0123456789abcdef","value":"1"}]}]}"#,
        ),
    ];
    let value = |raw: &str| TargetValue::parse(raw).unwrap();
    let names: Vec<String> = (0..12).map(|n| format!("repo-{n:02}")).collect();
    type Case<'a> = (RuleKind, &'a str, Vec<(&'a str, &'a str)>);
    let cases: [Case; 4] = [
        (
            RuleKind::AtMost,
            "0",
            vec![("repo-a", "0"), ("repo-b", "2"), ("repo-c", "1")],
        ),
        (RuleKind::AtMost, "0", vec![("repo-a", "0")]),
        (
            RuleKind::AtLeast,
            "99.9",
            vec![("svc-a", "99.95"), ("svc-b", "99.89")],
        ),
        (
            RuleKind::AtMost,
            "0",
            names.iter().map(|name| (name.as_str(), "1")).collect(),
        ),
    ];
    let rules: Vec<Value> = cases
        .into_iter()
        .map(|(kind, limit, items)| {
            let measure = Measure::new(id("m"), value("9")).with_items(
                items
                    .iter()
                    .map(|(name, one)| MeasureItem::new(*name, value(one)))
                    .collect(),
            );
            let read = ReadAnswer {
                parts: vec![],
                translations: None,
                measures: vec![measure],
                numbers: vec![],
                unread: vec![],
                nothing_to_count: vec![],
                counted_elsewhere: vec![],
                no_team_or_repository: vec![],
                shared_repository: vec![],
            };
            let named = beyond(&rule(kind), Some(&value(limit)), Some(&read));
            json!({ "kind": kind, "limit": limit, "items": items, "beyond": named })
        })
        .collect();
    json!({
        "key": KEY,
        "answers": ANSWERS.iter().map(|(what, raw)| json!({ "what": what, "answer": raw, "result": result(raw) })).collect::<Vec<_>>(),
        "rules": rules,
    })
}

/// `pluginTranslations` of the vectors: a plugin built into the node gives its parts in each language from one read
/// (`translations`), and each rendering is checked as any answer; a command's answer with `translations` is refused.
pub fn plugin_translations() -> Value {
    const ANSWERS: [(&str, &str); 6] = [
        (
            "a rendering in Japanese, the measures given once",
            r#"{"parts":[{"type":"text","text":"2 repositories"}],"translations":{"ja":[{"type":"text","text":"2 リポジトリ"}]},"measures":[{"id":"high","value":"1"}]}"#,
        ),
        (
            "no rendering",
            r#"{"parts":[{"type":"text","text":"2 repositories"}],"measures":[]}"#,
        ),
        (
            "a language this version does not have",
            r#"{"parts":[],"translations":{"fr":[]},"measures":[]}"#,
        ),
        (
            "a rendering that is not a list of parts",
            r#"{"parts":[],"translations":{"ja":"x"},"measures":[]}"#,
        ),
        (
            "a rendering that holds the value of a key",
            r#"{"parts":[],"translations":{"ja":[{"type":"text","text":"ghp_0123456789abcdef"}]},"measures":[]}"#,
        ),
        (
            "a rendering that is a mock",
            r#"{"parts":[],"translations":{"ja":[{"type":"mock","html":"<p>x</p>"}]},"measures":[]}"#,
        ),
    ];
    let for_a_command = |raw: &str| match read_command_answer(raw.as_bytes(), &[KEY]) {
        Ok(answer) => json!({ "read": answer }),
        Err(bad) => json!({ "bad": word(&bad) }),
    };
    json!({
        "key": KEY,
        "answers": ANSWERS.iter().map(|(what, raw)| json!({
            "what": what,
            "answer": raw,
            "result": result(raw),
            "resultOfACommand": for_a_command(raw),
        })).collect::<Vec<_>>(),
        "keptKey": translation_kept_key(),
    })
}

/// A key that a text of the Japanese rendering holds only once it is made printable (a tab becomes the key's `?`): the
/// English parts hold none, so only the check of what would be kept, translations included, finds it.
fn translation_kept_key() -> Value {
    const KEPT_KEY: &str = "abcd?efgh";
    let raw = r#"{"parts":[{"type":"source","text":"see"}],"translations":{"ja":[{"type":"source","text":"see abcd\tefgh"}]},"measures":[]}"#;
    let result = match read_answer(raw.as_bytes(), &[KEPT_KEY]) {
        Ok(answer) => json!({ "read": answer }),
        Err(bad) => json!({ "bad": word(&bad) }),
    };
    json!({ "key": KEPT_KEY, "answer": raw, "result": result })
}
