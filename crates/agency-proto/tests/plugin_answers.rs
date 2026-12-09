//! A plugin's answers as the node reads them ("Plugins" in docs/protocol.md): the explanation's parts without `mock`,
//! the limits, printable texts, the key tripwire, a `describe`, and a setting's value against its spec.
use agency_proto::explanation::{limits, Part};
use agency_proto::plugin::{
    check_setting, read_answer, read_command_answer, read_describe, BadAnswer, Language,
    SettingKind, SettingSpec, SettingValue, MAX_ANSWER_BYTES,
};
use agency_proto::Id;
use serde_json::{json, Value};

const KEY: &str = "ghp_0123456789abcdef";

fn read(answer: Value) -> Result<agency_proto::plugin::ReadAnswer, BadAnswer> {
    read_answer(answer.to_string().as_bytes(), &[KEY])
}

fn good() -> Value {
    json!({
        "parts": [
            { "type": "text", "title": "Dependencies", "text": "3 repositories, 1 alert" },
            { "type": "checklist", "items": [{ "text": "app", "done": true }] }
        ],
        "measures": [{ "id": "high", "value": "1" }, { "id": "coverage", "value": "87.5" }]
    })
}

#[test]
fn a_good_answer_is_read_with_its_parts_and_measures() {
    let answer = read(good()).unwrap();
    assert_eq!(answer.parts.len(), 2);
    assert_eq!(answer.measures.len(), 2);
    assert_eq!(
        answer
            .measure(&Id::parse("coverage").unwrap())
            .map(|value| value.as_str()),
        Some("87.5")
    );
}

#[test]
fn a_mock_part_makes_the_whole_answer_bad() {
    let mut answer = good();
    answer["parts"].as_array_mut().unwrap().push(json!({
        "type": "mock", "title": "Look", "html": "<p>hi</p>", "fallback": "a page"
    }));
    assert_eq!(read(answer), Err(BadAnswer::Mock));
}

#[test]
fn a_part_of_a_type_the_node_does_not_know_is_left_out_and_the_rest_is_read() {
    let mut answer = good();
    answer["parts"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "gauge", "value": 3 }));
    assert_eq!(read(answer).unwrap().parts.len(), 2);
}

#[test]
fn a_known_part_that_does_not_parse_or_a_part_with_no_type_makes_the_whole_answer_bad() {
    for part in [json!({ "type": "text" }), json!({ "text": "no type" })] {
        let mut answer = good();
        answer["parts"].as_array_mut().unwrap().push(part.clone());
        assert!(
            matches!(read(answer), Err(BadAnswer::Malformed(_))),
            "{part}"
        );
    }
    assert!(
        matches!(read(json!({ "parts": [] })), Err(BadAnswer::Malformed(_))),
        "no measures"
    );
    assert!(
        matches!(read(json!([])), Err(BadAnswer::Malformed(_))),
        "not an object"
    );
    assert_eq!(read_answer(b"{ not json", &[KEY]), Err(BadAnswer::NotJson));
}

#[test]
fn any_limit_passed_makes_the_whole_answer_bad() {
    let text = |chars: usize| json!({ "type": "text", "text": "x".repeat(chars) });
    let cases = [
        (
            "21 parts",
            json!({ "parts": vec![text(1); 21], "measures": [] }),
        ),
        (
            "a text of 2,001",
            json!({ "parts": [text(2_001)], "measures": [] }),
        ),
        (
            "a title of 101",
            json!({ "parts": [{ "type": "caution", "text": "a" }, { "type": "text", "title": "t".repeat(101), "text": "a" }], "measures": [] }),
        ),
        (
            "over 30,000 in all",
            json!({ "parts": vec![text(2_000); 16], "measures": [] }),
        ),
        (
            "41 measures",
            json!({ "parts": [], "measures": (0..41).map(|n| json!({ "id": format!("m{n}"), "value": "1" })).collect::<Vec<_>>() }),
        ),
        (
            "a measure twice",
            json!({ "parts": [], "measures": [{ "id": "m", "value": "1" }, { "id": "m", "value": "2" }] }),
        ),
        (
            "a JSON number",
            json!({ "parts": [], "measures": [{ "id": "m", "value": 1 }] }),
        ),
        (
            "a value of two forms",
            json!({ "parts": [], "measures": [{ "id": "m", "value": "1.50" }] }),
        ),
    ];
    for (what, answer) in cases {
        assert!(
            matches!(
                read(answer),
                Err(BadAnswer::OverLimit(_) | BadAnswer::Malformed(_))
            ),
            "{what}"
        );
    }
    assert!(
        read(json!({ "parts": vec![text(2_000); 14], "measures": [] })).is_ok(),
        "within all"
    );
    assert!(
        read(json!({ "parts": vec![text(1); 20], "measures": [] })).is_ok(),
        "20 parts"
    );

    let big = format!(
        "{{\"parts\":[],\"measures\":[],\"pad\":\"{}\"}}",
        "x".repeat(MAX_ANSWER_BYTES)
    );
    assert_eq!(
        read_answer(big.as_bytes(), &[KEY]),
        Err(BadAnswer::TooLarge)
    );
}

#[test]
fn every_text_is_made_printable_before_its_limits_are_checked() {
    let answer = read(json!({
        "parts": [{ "type": "text", "title": "Ap\u{202e}p", "text": "line\nbreak\u{200b}" }],
        "measures": []
    }))
    .unwrap();
    let Part::Text { title, text, .. } = &answer.parts[0] else {
        panic!("{:?}", answer.parts)
    };
    assert_eq!(title.as_deref(), Some("Ap?p"));
    assert_eq!(text, "line\nbreak?");
}

#[test]
fn a_text_or_caution_part_keeps_its_line_breaks_as_an_explanation_s_does_and_every_other_text_is_one_line(
) {
    let answer = read(json!({
        "parts": [
            { "type": "text", "title": "two\nlines", "text": "a\r\nb\tc\rd\u{202e}" },
            { "type": "caution", "text": "x\ny" },
            { "type": "source", "text": "s\nt" },
            { "type": "checklist", "items": [{ "text": "u\nv", "done": false }] }
        ],
        "measures": []
    }))
    .unwrap();
    let texts: Vec<Value> = answer
        .parts
        .iter()
        .map(|part| serde_json::to_value(part).unwrap())
        .collect();
    assert_eq!(texts[0]["title"], "two?lines", "a title is one line");
    assert_eq!(
        texts[0]["text"], "a\nb?c?d?",
        "\\r\\n is one break; a tab and a lone \\r are not the paragraph's"
    );
    assert_eq!(texts[1]["text"], "x\ny");
    assert_eq!(
        texts[2]["text"], "s?t",
        "a source is one line, as an explanation's is"
    );
    assert_eq!(texts[3]["items"][0]["text"], "u?v");
}

#[test]
fn the_whole_of_the_parts_is_taken_at_its_limit_and_refused_one_over() {
    // Canonical JSON of the parts: `[{"text":"…","type":"text"}]` is 27 characters around the text.
    let whole = |chars: usize| {
        let parts: Vec<Value> = (0..15).map(|n| json!({ "type": "text", "text": "x".repeat(if n < 14 { 2_000 } else { chars }) })).collect();
        json!({ "parts": parts, "measures": [] })
    };
    let around = agency_proto::canonical::canonical_of(&whole(0)["parts"])
        .unwrap()
        .chars()
        .count();
    let fits = 30_000 - around;
    assert!(read(whole(fits)).is_ok(), "exactly 30,000");
    assert!(
        matches!(read(whole(fits + 1)), Err(BadAnswer::OverLimit(_))),
        "30,001"
    );
}

#[test]
fn the_tripwire_looks_before_any_text_is_made_printable() {
    let tabbed = "tab\tbefore-key";
    let answer =
        json!({ "parts": [{ "type": "source", "text": format!("x {tabbed} y") }], "measures": [] });
    assert_eq!(
        read_answer(answer.to_string().as_bytes(), &[tabbed]),
        Err(BadAnswer::KeyInAnswer)
    );
}

#[test]
fn a_key_that_the_japanese_rendering_holds_only_once_printable_is_a_key_in_the_answer() {
    let key = "abcd?efgh";
    let answer = json!({
        "parts": [{ "type": "source", "text": "see" }],
        "translations": { "ja": [{ "type": "source", "text": "see abcd\tefgh" }] },
        "measures": [],
    });
    assert_eq!(
        read_answer(answer.to_string().as_bytes(), &[key]),
        Err(BadAnswer::KeyInAnswer)
    );
    let without = json!({
        "parts": [{ "type": "source", "text": "see" }],
        "translations": { "ja": [{ "type": "source", "text": "see" }] },
        "measures": [],
    });
    assert!(read_answer(without.to_string().as_bytes(), &[key]).is_ok());
}

#[test]
fn a_key_too_short_to_be_given_is_never_looked_for() {
    assert!(read_answer(good().to_string().as_bytes(), &["", "1234567"]).is_ok());
    assert_eq!(
        read_answer(
            json!({ "parts": [], "measures": [], "x": "12345678" })
                .to_string()
                .as_bytes(),
            &["12345678"]
        ),
        Err(BadAnswer::KeyInAnswer),
        "eight characters is a key"
    );
}

#[test]
fn a_key_in_any_text_as_read_makes_the_whole_answer_bad_escaped_or_not() {
    let escaped: String = KEY
        .chars()
        .map(|c| format!("\\u{:04x}", c as u32))
        .collect();
    let cases = [
        format!(
            "{{\"parts\":[{{\"type\":\"text\",\"text\":\"token {KEY} here\"}}],\"measures\":[]}}"
        ),
        format!("{{\"parts\":[{{\"type\":\"source\",\"text\":\"{escaped}\"}}],\"measures\":[]}}"),
        format!("{{\"parts\":[{{\"type\":\"gauge\",\"note\":\"{KEY}\"}}],\"measures\":[]}}"),
        format!("{{\"parts\":[],\"measures\":[],\"{escaped}\":1}}"),
    ];
    for raw in cases {
        assert_eq!(
            read_answer(raw.as_bytes(), &[KEY]),
            Err(BadAnswer::KeyInAnswer),
            "{raw}"
        );
    }
    // The tripwire catches the value as it is, and says so: a key cut in two is not caught.
    let split = json!({ "parts": [{ "type": "text", "text": &KEY[..8] }, { "type": "text", "text": &KEY[8..] }], "measures": [] });
    assert!(read(split).is_ok());
}

fn spec(kind: SettingKind) -> SettingSpec {
    SettingSpec {
        name: Id::parse("repos").unwrap(),
        label: "Repositories".into(),
        kind,
        choices: (kind == SettingKind::Choice).then(|| vec!["daily".into(), "weekly".into()]),
        default: None,
    }
}

fn text(value: &str) -> SettingValue {
    SettingValue::Text(value.to_owned())
}

#[test]
fn a_setting_is_checked_against_its_spec() {
    let ok = [
        (SettingKind::Text, text(&"a".repeat(200))),
        (SettingKind::Integer, SettingValue::Integer(999_999_999)),
        (SettingKind::Integer, SettingValue::Integer(-999_999_999)),
        (
            SettingKind::Lines,
            SettingValue::Lines(vec!["acme/app".into(); 50]),
        ),
        (SettingKind::Url, text("https://status.example.com/health")),
        (SettingKind::Url, text("https://example.com:8443")),
        (SettingKind::Choice, text("weekly")),
    ];
    for (kind, value) in ok {
        assert_eq!(
            check_setting(&spec(kind), &value),
            Ok(()),
            "{kind:?} {value:?}"
        );
    }
    let refused = [
        (SettingKind::Text, text(&"a".repeat(201))),
        (SettingKind::Text, text("two\nlines")),
        (SettingKind::Text, text("hid\u{202e}den")),
        (SettingKind::Text, SettingValue::Integer(1)),
        (SettingKind::Integer, SettingValue::Integer(1_000_000_000)),
        (SettingKind::Integer, SettingValue::Integer(-1_000_000_000)),
        (SettingKind::Integer, SettingValue::Integer(i64::MIN)),
        (SettingKind::Integer, text("1")),
        (
            SettingKind::Lines,
            SettingValue::Lines(vec!["a".into(); 51]),
        ),
        (SettingKind::Lines, SettingValue::Lines(vec!["a\nb".into()])),
        (SettingKind::Lines, text("a")),
        (SettingKind::Url, text("http://example.com")),
        (SettingKind::Url, text("https://")),
        (SettingKind::Url, text("https:///path")),
        (SettingKind::Url, text("https://alice:pw@example.com")),
        (SettingKind::Url, text("https://alice@example.com")),
        (
            SettingKind::Url,
            text(&format!("https://example.com/{}", "a".repeat(2_029))),
        ),
        (SettingKind::Url, text("https://exa mple.com")),
        (SettingKind::Choice, text("monthly")),
        (SettingKind::Choice, SettingValue::Integer(1)),
    ];
    for (kind, value) in refused {
        assert!(
            check_setting(&spec(kind), &value).is_err(),
            "{kind:?} {value:?}"
        );
    }
    let longest = format!("https://example.com/{}", "a".repeat(2_028));
    assert_eq!(longest.chars().count(), 2_048);
    assert_eq!(
        check_setting(&spec(SettingKind::Url), &text(&longest)),
        Ok(())
    );
}

fn describe(extra: Value) -> Value {
    let mut answer = json!({
        "plugins": ["agency-plugin/1"],
        "version": "1.2.0",
        "settings": [{ "name": "repos", "label": "Repositories", "kind": "lines" }],
        "rules": [{ "id": "no-high", "label": "No high alerts", "kind": "atMost", "measure": "high", "unit": "count", "default": "0" }]
    });
    for (name, value) in extra.as_object().unwrap() {
        answer[name] = value.clone();
    }
    answer
}

fn described(answer: Value) -> Result<agency_proto::plugin::Description, BadAnswer> {
    read_describe(answer.to_string().as_bytes(), &[KEY])
}

#[test]
fn a_describe_is_read_with_its_limits_and_says_whether_it_speaks_the_exchange() {
    let read = described(describe(json!({}))).unwrap();
    assert!(read.speaks_protocol());
    assert!(
        !described(describe(json!({ "plugins": ["agency-plugin/2"] })))
            .unwrap()
            .speaks_protocol()
    );

    let setting = |n: usize| json!({ "name": format!("s{n}"), "label": "S", "kind": "text" });
    let rule = |n: usize| json!({ "id": format!("r{n}"), "label": "R", "kind": "atLeast", "measure": "m", "unit": "percent" });
    let refused = [
        (
            "11 settings",
            json!({ "settings": (0..11).map(setting).collect::<Vec<_>>() }),
        ),
        (
            "21 rules",
            json!({ "rules": (0..21).map(rule).collect::<Vec<_>>() }),
        ),
        ("a version of 65", json!({ "version": "v".repeat(65) })),
        (
            "a label of 81",
            json!({ "settings": [{ "name": "s", "label": "l".repeat(81), "kind": "text" }] }),
        ),
        (
            "an empty label",
            json!({ "rules": [{ "id": "r", "label": "", "kind": "atMost", "measure": "m", "unit": "count" }] }),
        ),
        (
            "a setting twice",
            json!({ "settings": [setting(1), setting(1)] }),
        ),
        ("a rule twice", json!({ "rules": [rule(1), rule(1)] })),
        (
            "a choice with no choices",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "choice" }] }),
        ),
        (
            "a choice with an empty list",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "choice", "choices": [] }] }),
        ),
        (
            "a choice with 21",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "choice", "choices": (0..21).map(|n| format!("c{n}")).collect::<Vec<_>>() }] }),
        ),
        (
            "an empty choice",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "choice", "choices": [""] }] }),
        ),
        (
            "choices on a text",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "text", "choices": ["a"] }] }),
        ),
        (
            "a default its spec refuses",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "url", "default": "http://example.com" }] }),
        ),
        (
            "a kind it does not know",
            json!({ "settings": [{ "name": "s", "label": "S", "kind": "secret" }] }),
        ),
        (
            "a rule default as a number",
            json!({ "rules": [{ "id": "r", "label": "R", "kind": "atMost", "measure": "m", "unit": "count", "default": 0 }] }),
        ),
    ];
    for (what, extra) in refused {
        assert!(described(describe(extra)).is_err(), "{what}");
    }
    let choices = json!({ "settings": [{ "name": "s", "label": "S", "kind": "choice", "choices": (0..20).map(|n| format!("c{n}")).collect::<Vec<_>>(), "default": "c19" }] });
    assert!(
        described(describe(choices)).is_ok(),
        "20 choices and a default among them"
    );
    let longest = json!({ "version": "v".repeat(64), "rules": [{ "id": "r", "label": "l".repeat(80), "kind": "atMost", "measure": "m", "unit": "count" }] });
    assert!(
        described(describe(longest)).is_ok(),
        "a version of 64 and a label of 80"
    );
    let fullest = json!({ "settings": (0..10).map(setting).collect::<Vec<_>>(), "rules": (0..20).map(rule).collect::<Vec<_>>() });
    assert!(
        described(describe(fullest)).is_ok(),
        "10 settings and 20 rules"
    );

    let hidden = described(describe(json!({ "version": "1\u{202e}2", "rules": [{ "id": "r", "label": "No\u{200b}ne", "kind": "atMost", "measure": "m", "unit": "count" }] }))).unwrap();
    assert_eq!(hidden.version.as_deref(), Some("1?2"));
    assert_eq!(hidden.rules[0].label, "No?ne");
}

#[test]
fn the_tripwire_looks_at_a_describe_before_any_text_is_made_printable() {
    let tabbed = "tab\tbefore-key";
    for extra in [
        json!({ "version": format!("1 {tabbed}") }),
        json!({ "settings": [{ "name": "repos", "label": format!("see {tabbed}"), "kind": "lines" }] }),
    ] {
        let answer = describe(extra.clone());
        assert_eq!(
            read_describe(answer.to_string().as_bytes(), &[tabbed]),
            Err(BadAnswer::KeyInAnswer),
            "{extra}"
        );
    }
}

#[test]
fn a_describe_that_holds_a_key_is_refused_as_a_read_is() {
    for extra in [
        json!({ "version": KEY }),
        json!({ "rules": [{ "id": "r", "label": format!("see {KEY}"), "kind": "atMost", "measure": "m", "unit": "count" }] }),
        json!({ "later": { KEY: 1 } }),
    ] {
        assert_eq!(
            described(describe(extra.clone())),
            Err(BadAnswer::KeyInAnswer),
            "{extra}"
        );
    }
}

/// The words of a bad answer, whatever made it bad.
fn reason(bad: BadAnswer) -> String {
    match bad {
        BadAnswer::Malformed(words) | BadAnswer::OverLimit(words) => words,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_bad_answer_is_told_in_the_node_s_own_words_never_with_a_text_of_the_answer() {
    // A text the plugin chose, which the node did not give it and so cannot know to look for.
    const CHOSEN: &str = "zq-chosen-0123456789";
    let describes = [
        json!({ "rules": [{ "id": "r", "label": "R", "kind": CHOSEN, "measure": "m", "unit": "count" }] }),
        json!({ "rules": [{ "id": "r", "label": "R", "kind": "atMost", "measure": "m", "unit": "count", "default": CHOSEN }] }),
        json!({ "settings": [{ "name": CHOSEN, "label": "S", "kind": "url", "default": "http://example.com" }] }),
        json!({ "settings": [{ "name": CHOSEN, "label": "S", "kind": "choice" }] }),
        json!({ "settings": [{ "name": CHOSEN, "label": "S", "kind": "text", "choices": ["a"] }] }),
        json!({ "plugins": CHOSEN }),
    ];
    for extra in describes {
        let words = reason(described(describe(extra.clone())).unwrap_err());
        assert!(!words.contains(CHOSEN), "{extra}: {words}");
    }
    let long = "9".repeat(100_000);
    let reads = [
        json!({ "parts": [], "measures": [{ "id": "m", "value": long }] }),
        json!({ "parts": [], "measures": [{ "id": CHOSEN, "value": 1 }] }),
        json!({ "parts": [{ "type": "delta", "rows": CHOSEN }], "measures": [] }),
        json!({ "parts": [{ "type": "text", "text": "a", CHOSEN: 1, "title": [CHOSEN] }], "measures": [] }),
        json!({ "parts": [], "measures": CHOSEN }),
    ];
    for answer in reads {
        let words = reason(read(answer.clone()).unwrap_err());
        assert!(
            !words.contains(CHOSEN) && !words.contains("99999"),
            "{words}"
        );
        assert!(
            words.chars().count() <= 200,
            "{} characters: {words}",
            words.chars().count()
        );
    }
}

fn table_with(tones: Value) -> Value {
    json!({ "parts": [{
        "type": "table", "columns": ["", "Alerts", "Update"],
        "rows": [["app", "2", "1 d"], ["web", "0", "9 d"]],
        "tones": tones
    }], "measures": [] })
}

#[test]
fn a_plugins_text_and_table_cells_may_carry_a_tone_the_node_checks() {
    let answer = read(json!({ "parts": [{ "type": "text", "text": "2 repos, 1 breaks a rule", "tone": "warn" }], "measures": [] })).unwrap();
    let Part::Text { tone, .. } = &answer.parts[0] else {
        panic!("a text part");
    };
    assert_eq!(*tone, Some(agency_proto::explanation::Tone::Warn));
    let tones = json!([
        { "row": 0, "column": 1, "tone": "warn" },
        { "row": 1, "column": 1, "tone": "good" },
        { "row": 1, "column": 2, "tone": "good" }
    ]);
    assert!(read(table_with(tones)).is_ok());
    assert!(read(table_with(json!([]))).is_ok());
}

#[test]
fn a_tone_that_is_not_of_a_cell_twice_given_or_not_a_word_of_the_node_makes_the_answer_bad() {
    let in_range = json!([{ "row": 1, "column": 2, "tone": "good" }]);
    assert!(read(table_with(in_range)).is_ok());
    for bad in [
        json!([{ "row": 2, "column": 0, "tone": "good" }]),
        json!([{ "row": 0, "column": 3, "tone": "good" }]),
        json!([{ "row": 0, "column": 1, "tone": "good" }, { "row": 0, "column": 1, "tone": "warn" }]),
        json!([{ "row": 0, "column": 1, "tone": "red" }]),
        json!([{ "row": 0, "column": 1, "tone": "#ff0000" }]),
    ] {
        assert!(read(table_with(bad.clone())).is_err(), "{bad}");
    }
    let text = |tone: &str| json!({ "parts": [{ "type": "text", "text": "x", "tone": tone }], "measures": [] });
    assert!(read(text("good")).is_ok() && read(text("warn")).is_ok());
    assert!(read(text("amber")).is_err());
}

fn with_items(items: Vec<Value>) -> Value {
    json!({ "parts": [], "measures": [{ "id": "m", "value": "1", "items": items }] })
}

fn item(name: &str) -> Value {
    json!({ "name": name, "value": "1" })
}

#[test]
fn a_measures_items_are_taken_at_fifty_and_a_name_at_eighty_characters_and_refused_one_over() {
    let fifty: Vec<Value> = (0..50).map(|n| item(&format!("repo-{n}"))).collect();
    let answer = read(with_items(fifty.clone())).unwrap();
    assert_eq!(answer.measures[0].items.len(), 50);
    let mut fifty_one = fifty;
    fifty_one.push(item("repo-50"));
    assert!(matches!(
        read(with_items(fifty_one)),
        Err(BadAnswer::OverLimit(_))
    ));
    assert!(read(with_items(vec![item(&"a".repeat(80))])).is_ok());
    assert!(matches!(
        read(with_items(vec![item(&"a".repeat(81))])),
        Err(BadAnswer::OverLimit(_))
    ));
    assert!(matches!(
        read(with_items(vec![item("")])),
        Err(BadAnswer::OverLimit(_))
    ));
}

#[test]
fn an_item_given_twice_under_a_measure_makes_the_answer_bad_and_the_same_name_under_two_measures_does_not(
) {
    assert!(matches!(
        read(with_items(vec![item("a"), item("a")])),
        Err(BadAnswer::Malformed(_))
    ));
    let two = json!({ "parts": [], "measures": [
        { "id": "m", "value": "1", "items": [item("a")] },
        { "id": "n", "value": "1", "items": [item("a")] },
    ] });
    assert!(read(two).is_ok());
}

#[test]
fn an_items_name_is_made_printable_and_a_name_that_is_the_key_makes_the_answer_bad() {
    let answer = read(with_items(vec![item("acme/\u{202e}web")])).unwrap();
    assert!(answer.measures[0].items[0]
        .name
        .chars()
        .all(|c| !c.is_control()));
    assert_ne!(answer.measures[0].items[0].name, "acme/\u{202e}web");
    assert!(matches!(
        read(with_items(vec![item(KEY)])),
        Err(BadAnswer::KeyInAnswer)
    ));
}

fn with_translations(translations: Value) -> Value {
    json!({
        "parts": [{ "type": "text", "text": "2 repositories" }],
        "translations": translations,
        "measures": [{ "id": "high", "value": "1" }]
    })
}

fn japanese() -> Value {
    json!({ "ja": [{ "type": "text", "text": "2 リポジトリ" }] })
}

#[test]
fn a_rendering_in_japanese_is_read_with_the_measures_given_once() {
    let answer = read(with_translations(japanese())).unwrap();
    assert_eq!(answer.measures.len(), 1);
    let text = |language| match answer.parts_for(language) {
        [Part::Text { text, .. }] => text.clone(),
        other => panic!("one text part: {other:?}"),
    };
    assert_eq!(text(Language::English), "2 repositories");
    assert_eq!(text(Language::Japanese), "2 リポジトリ");
    // An answer with no rendering gives its English parts to a reader of Japanese.
    let plain = read(good()).unwrap();
    assert_eq!(plain.parts_for(Language::Japanese), &plain.parts[..]);
}

#[test]
fn the_language_of_a_reader_is_japanese_for_ja_and_english_for_any_other_word_or_none() {
    assert_eq!(Language::from_query(Some("ja")), Language::Japanese);
    for other in [Some("en"), Some("fr"), Some("JA"), Some(""), None] {
        assert_eq!(Language::from_query(other), Language::English, "{other:?}");
    }
}

#[test]
fn a_rendering_that_fails_any_check_makes_the_whole_answer_bad() {
    let ja = |parts: Value| with_translations(json!({ "ja": parts }));
    let text = |text: &str| json!([{ "type": "text", "text": text }]);
    // Only `ja` is a language of this version.
    for other in [
        json!({ "ja": [], "fr": [] }),
        json!({ "fr": [{ "type": "text", "text": "x" }] }),
    ] {
        assert!(matches!(
            read(with_translations(other)),
            Err(BadAnswer::Malformed(_))
        ));
    }
    // Not an object, no parts of `ja`, parts that are not a list, a part of the shape of none.
    for malformed in [
        json!("ja"),
        json!({}),
        json!({ "ja": "x" }),
        json!({ "ja": [{ "type": "text" }] }),
    ] {
        assert!(matches!(
            read(with_translations(malformed)),
            Err(BadAnswer::Malformed(_))
        ));
    }
    // The limits and `mock` bind each rendering on its own.
    let too_many: Vec<Value> = (0..=limits::PARTS)
        .map(|_| json!({ "type": "text", "text": "x" }))
        .collect();
    assert!(matches!(
        read(ja(json!(too_many))),
        Err(BadAnswer::OverLimit(_))
    ));
    assert!(matches!(
        read(ja(text(&"x".repeat(limits::WHOLE + 1)))),
        Err(BadAnswer::OverLimit(_))
    ));
    assert_eq!(
        read(ja(json!([{ "type": "mock", "html": "<p>x</p>" }]))),
        Err(BadAnswer::Mock)
    );
    // The value of a key is in no rendering.
    assert_eq!(
        read(ja(text(&format!("token {KEY}")))),
        Err(BadAnswer::KeyInAnswer)
    );
    // A rendering is made printable as the parts are.
    let printable = read(ja(text("a\u{202e}b"))).unwrap();
    let [Part::Text { text, .. }] = printable.parts_for(Language::Japanese) else {
        panic!("one text part");
    };
    assert!(!text.contains('\u{202e}'), "{text:?}");
}

#[test]
fn only_a_plugin_built_into_the_node_gives_translations() {
    let bytes = with_translations(japanese()).to_string();
    assert_eq!(
        read_command_answer(bytes.as_bytes(), &[KEY]),
        Err(BadAnswer::Malformed(
            "only a plugin built into the node gives translations".into()
        ))
    );
    assert!(read_command_answer(good().to_string().as_bytes(), &[KEY]).is_ok());
}
