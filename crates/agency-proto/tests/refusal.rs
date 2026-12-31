//! The closed list of refusal codes (docs/protocol.md, "Refusals"): the names the clients know, the status each goes
//! with, and what a client reads of a code it does not know.
use agency_proto::refusal::{Refusal, RefusalCode};
use serde_json::{json, Value};
use ts_rs::TS;

fn listed() -> String {
    let codes: Vec<Value> = RefusalCode::ALL
        .iter()
        .map(|code| json!({ "code": code.as_str(), "status": code.status() }))
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({ "codes": codes })).unwrap();
    text.push('\n');
    text
}

#[test]
fn the_file_the_clients_read_is_the_list() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/refusal-codes.json"
    );
    let made = listed();
    if std::env::var("AGENCY_WRITE_FIXTURES").is_ok_and(|value| value == "1") {
        std::fs::write(path, &made).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        made,
        "testdata/refusal-codes.json is not the list; run AGENCY_WRITE_FIXTURES=1 cargo test -p agency-proto --test refusal and commit the file"
    );
}

#[test]
fn a_code_goes_by_the_name_the_wire_gives_it() {
    for &code in RefusalCode::ALL {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(code.as_str()));
        assert_eq!(RefusalCode::parse(code.as_str()), Some(code));
    }
}

#[test]
fn the_list_holds_each_code_once_and_all_of_them() {
    let names: Vec<&str> = RefusalCode::ALL.iter().map(|code| code.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "a name twice: {names:?}");
    // The generated type of the bindings is made of the enum, not of `ALL`: a code left out of `ALL` is missing here.
    let declared = RefusalCode::decl(&ts_rs::Config::default());
    for name in &names {
        assert!(
            declared.contains(&format!("\"{name}\"")),
            "{name} is not in {declared}"
        );
    }
    assert_eq!(declared.matches('"').count(), names.len() * 2, "{declared}");
}

#[test]
fn a_400_and_a_409_have_a_code_of_their_own_and_a_401_a_403_and_a_404_only_the_reasons_listed() {
    assert_eq!(RefusalCode::Invalid.status(), 400);
    assert_eq!(RefusalCode::Conflict.status(), 409);
    assert_eq!(RefusalCode::for_status(400), Some(RefusalCode::Invalid));
    assert_eq!(RefusalCode::for_status(409), Some(RefusalCode::Conflict));
    for status in [200, 401, 403, 404, 410, 429, 500, 503] {
        assert_eq!(RefusalCode::for_status(status), None, "{status}");
    }
    for &code in RefusalCode::ALL {
        assert!(
            [400, 401, 403, 404, 409].contains(&code.status()),
            "{code:?}"
        );
    }
    let of = |status: u16| -> Vec<RefusalCode> {
        let all = RefusalCode::ALL.iter().copied();
        all.filter(|code| code.status() == status).collect()
    };
    assert_eq!(
        of(401),
        [
            RefusalCode::SignInAgain,
            RefusalCode::DeviceNotListed,
            RefusalCode::SignatureDoesNotMatch
        ]
    );
    assert_eq!(of(403), [RefusalCode::MessageNotAllowed]);
    assert_eq!(of(404), [RefusalCode::AgentGone, RefusalCode::TeamGone]);
}

#[test]
fn a_refusal_has_the_code_of_its_status_or_a_reason_of_that_status() {
    let of = |status, reason| Refusal::of(status, "the sentence", reason);
    assert_eq!(of(400, None).code.as_deref(), Some("invalid"));
    assert_eq!(of(409, None).code.as_deref(), Some("conflict"));
    assert_eq!(
        of(400, Some(RefusalCode::EnvelopeExpired)).code.as_deref(),
        Some("envelopeExpired")
    );
    assert_eq!(
        of(409, Some(RefusalCode::KpiExists)).code.as_deref(),
        Some("kpiExists")
    );
    // A reason of the other status would tell a client the wrong thing: the status's own generic code goes.
    assert_eq!(
        of(409, Some(RefusalCode::EnvelopeExpired)).code.as_deref(),
        Some("conflict")
    );
    assert_eq!(
        of(400, Some(RefusalCode::KpiExists)).code.as_deref(),
        Some("invalid")
    );
    assert_eq!(of(404, Some(RefusalCode::KpiExists)).code, None);
    assert_eq!(of(403, None).code, None);
    assert_eq!(of(404, None).code, None);
    assert_eq!(
        of(403, Some(RefusalCode::MessageNotAllowed))
            .code
            .as_deref(),
        Some("messageNotAllowed")
    );
    assert_eq!(
        of(404, Some(RefusalCode::AgentGone)).code.as_deref(),
        Some("agentGone")
    );
    assert_eq!(of(403, Some(RefusalCode::TeamGone)).code, None);
    // A 401 has a reason of its own or none: never a 400's or a 409's, and never another 401's in its place.
    assert_eq!(of(401, None).code, None);
    assert_eq!(
        of(401, Some(RefusalCode::DeviceNotListed)).code.as_deref(),
        Some("deviceNotListed")
    );
    assert_eq!(of(401, Some(RefusalCode::KpiExists)).code, None);
    assert_eq!(
        of(400, Some(RefusalCode::SignInAgain)).code.as_deref(),
        Some("invalid")
    );
    assert_eq!(of(400, None).error, "the sentence");
}

#[test]
fn a_refusal_is_read_as_the_node_wrote_it() {
    let refusal: Refusal =
        serde_json::from_value(json!({ "error": "a sentence", "code": "kpiExists" })).unwrap();
    assert_eq!(refusal.known_code(), Some(RefusalCode::KpiExists));
    let none: Refusal = serde_json::from_value(json!({ "error": "a sentence" })).unwrap();
    assert_eq!(none.known_code(), None);
    assert_eq!(
        serde_json::to_value(&none).unwrap(),
        json!({ "error": "a sentence" }),
        "no code is left out, not null"
    );
}

#[test]
fn a_client_says_the_words_it_has_for_a_known_code_and_the_nodes_sentence_for_any_other() {
    let words = |code: RefusalCode| (code == RefusalCode::KpiExists).then(|| "words".to_owned());
    let said = |code: Option<&str>| {
        let refusal = Refusal {
            error: "the sentence".into(),
            code: code.map(str::to_owned),
        };
        refusal.say(words)
    };
    assert_eq!(said(Some("kpiExists")), "words");
    assert_eq!(
        said(Some("kpiUnchanged")),
        "the sentence",
        "a known code it has no words for"
    );
    assert_eq!(
        said(Some("aCodeOfANewerNode")),
        "the sentence",
        "a code it does not know"
    );
    assert_eq!(said(None), "the sentence", "an older node");
}
