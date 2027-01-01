mod common;

use agency_client_protocol::{
    complete_held_approval, held_approval_change_digest, held_approval_signing_text,
    prepare_held_approval, read_held_terms, HeldChangeFields, PreparedHeldApproval, ProtocolError,
};
use agency_proto::held_approval::HeldApproval;
use agency_proto::{canonical::canonical_of, Kind, PublicKey, Signed};
use common::{text, vectors};
use serde_json::{json, Value};
use std::sync::Arc;

const BAD: ProtocolError = ProtocolError::InvalidHeldApproval;

fn signing_text(prepared: &Arc<PreparedHeldApproval>) -> Vec<u8> {
    held_approval_signing_text(prepared.clone())
}

fn change_digest(prepared: &Arc<PreparedHeldApproval>) -> String {
    held_approval_change_digest(prepared.clone())
}

fn completed(
    prepared: &Arc<PreparedHeldApproval>,
    signature: String,
) -> Result<String, ProtocolError> {
    complete_held_approval(prepared.clone(), signature)
}

/// The terms the node answers for the pinned held change: the newest version it was approved after, the least custody and
/// the change as `rootChanges` gives it (with its words and the time it came).
fn terms() -> Value {
    let all = vectors();
    let held = &all["heldApproval"];
    let newest: Value = serde_json::from_str(&text(&held["newest"], "canonical")).unwrap();
    json!({
        "org": newest["org"],
        "root": newest["root"]["publicKey"],
        "account": newest["root"]["account"],
        "after": newest["version"],
        "afterDigest": text(&held["newest"], "digest"),
        "custody": "hardware",
        "change": held["held"],
    })
}

/// The pinned approval by the phone's P-256 key, as its canonical body carries each field.
fn phone() -> (Value, Value) {
    let all = vectors();
    let phone = all["heldApproval"]["phone"].clone();
    let body: Value = serde_json::from_str(&text(&phone, "canonical")).unwrap();
    (phone, body)
}

fn prepare_with(
    terms: &Value,
    body: &Value,
    key: &str,
) -> Result<Arc<PreparedHeldApproval>, ProtocolError> {
    let field = |name: &str| body[name].as_str().unwrap().to_owned();
    prepare_held_approval(
        terms.to_string(),
        field("device"),
        key.to_owned(),
        field("at"),
        field("ends"),
        field("once"),
    )
}

fn prepare_pinned() -> Arc<PreparedHeldApproval> {
    let (phone, body) = phone();
    prepare_with(&terms(), &body, &text(&phone, "publicKey")).unwrap()
}

#[test]
fn the_pinned_approval_is_made_byte_for_byte_from_the_terms() {
    let (phone, body) = phone();
    let prepared = prepare_pinned();
    assert_eq!(
        signing_text(&prepared),
        text(&phone, "signingText").as_bytes()
    );
    assert!(signing_text(&prepared).starts_with(b"agency/v1/held-approval\n"));
    let digest = text(&vectors()["heldApproval"]["change"], "digest");
    assert_eq!(change_digest(&prepared), digest);
    assert_eq!(body["change"], digest.as_str());
}

#[test]
fn the_pinned_signature_completes_the_approval_the_node_verifies() {
    let (phone, body) = phone();
    let document = completed(&prepare_pinned(), text(&phone, "signature")).unwrap();
    let signed: Signed<HeldApproval> = serde_json::from_str(&document).unwrap();
    assert_eq!(serde_json::to_value(&signed.body).unwrap(), body);
    assert_eq!(signed.signer.as_str(), text(&phone, "signer"));
    let key = PublicKey::try_from(text(&phone, "publicKey")).unwrap();
    assert!(signed.verify(Kind::HeldApproval, &key));
    assert_eq!(document, canonical_of(&signed).unwrap());
}

#[test]
fn a_signature_that_is_not_for_this_approval_never_completes_it() {
    let (phone, _) = phone();
    let browser = text(&vectors()["heldApproval"]["browser"], "signature");
    let prepared = prepare_pinned();
    assert_eq!(
        completed(&prepared, browser).unwrap_err(),
        ProtocolError::InvalidSignature
    );
    assert_eq!(
        completed(&prepared, String::new()).unwrap_err(),
        ProtocolError::InvalidSignature
    );
    let short = text(&phone, "signature")[..87].to_owned();
    assert_eq!(
        completed(&prepared, short).unwrap_err(),
        ProtocolError::InvalidSignature
    );
}

#[test]
fn the_other_pinned_key_makes_its_own_approval() {
    let all = vectors();
    let browser = &all["heldApproval"]["browser"];
    let body: Value = serde_json::from_str(&text(browser, "canonical")).unwrap();
    let prepared = prepare_with(&terms(), &body, &text(browser, "publicKey")).unwrap();
    assert_eq!(
        signing_text(&prepared),
        text(browser, "signingText").as_bytes()
    );
    assert!(completed(&prepared, text(browser, "signature")).is_ok());
}

#[test]
fn the_terms_are_read_as_the_fields_the_digest_binds() {
    let read = read_held_terms(terms().to_string()).unwrap();
    let held = &vectors()["heldApproval"]["held"];
    assert_eq!(read.org, "acme");
    assert_eq!(read.account, "alice");
    assert_eq!(read.after, 2);
    assert_eq!(read.custody, "hardware");
    assert_eq!(
        read.after_digest,
        text(&vectors()["heldApproval"]["newest"], "digest")
    );
    assert_eq!(read.root, terms()["root"].as_str().unwrap());
    let change = read.change;
    assert_eq!(change.id, text(held, "id"));
    assert_eq!(change.org, "acme");
    assert_eq!(change.kind, "clearTarget");
    assert_eq!(change.member, "alice");
    assert_eq!(change.kpi.as_deref(), Some("activation"));
    assert_eq!(change.unit.as_deref(), Some("app"));
    assert_eq!(
        change,
        HeldChangeFields {
            id: text(held, "id"),
            org: "acme".into(),
            kind: "clearTarget".into(),
            member: "alice".into(),
            label: None,
            device: None,
            key: None,
            key_custody: None,
            team: None,
            epic: None,
            kpi: Some("activation".into()),
            replaces: None,
            unit: Some("app".into()),
            value: None,
            by: None,
            weekly_budget_usd: None,
            after: None,
            changes: Vec::new(),
            custody: None,
        }
    );
}

#[test]
fn every_field_of_a_change_is_read_and_none_is_invented() {
    let browser = text(&vectors()["heldApproval"]["browser"], "publicKey");
    let mut terms = terms();
    terms["change"] = json!({
        "id": "h1", "org": "acme", "kind": "setTarget", "member": "bob", "label": "Phone",
        "device": "d-phone", "key": browser, "keyCustody": "hardware", "team": "app",
        "epic": "Launch", "kpi": "activation", "replaces": "retention", "unit": "web",
        "value": "12.5", "by": "2027-01-31", "weeklyBudgetUsd": 40, "after": 7,
        "changes": ["one", "two"], "custody": ["hardware", "browser"],
        "what": "words", "receivedAt": "2026-12-17T12:00:00Z",
    });
    let change = read_held_terms(terms.to_string()).unwrap().change;
    assert_eq!(
        change,
        HeldChangeFields {
            id: "h1".into(),
            org: "acme".into(),
            kind: "setTarget".into(),
            member: "bob".into(),
            label: Some("Phone".into()),
            device: Some("d-phone".into()),
            key: Some(browser),
            key_custody: Some("hardware".into()),
            team: Some("app".into()),
            epic: Some("Launch".into()),
            kpi: Some("activation".into()),
            replaces: Some("retention".into()),
            unit: Some("web".into()),
            value: Some("12.5".into()),
            by: Some("2027-01-31".into()),
            weekly_budget_usd: Some(40),
            after: Some(7),
            changes: vec!["one".into(), "two".into()],
            custody: Some(vec!["hardware".into(), "browser".into()]),
        }
    );
}

#[test]
fn a_new_kpi_is_not_offered_while_its_fields_are_not_shown() {
    let mut other = terms();
    other["change"]["kind"] = json!("addKpi");
    assert!(read_held_terms(other.to_string()).is_ok());
    other["change"]["newKpi"] = json!({
        "id": "signups", "label": "Sign-ups", "kind": "product", "unit": "count", "goodWhen": "higher",
    });
    assert_eq!(read_held_terms(other.to_string()).unwrap_err(), BAD);
}

/// The digest leaves the fields of a version's lines out, so no sheet may say words from them.
#[test]
fn a_change_with_fields_that_no_approval_binds_is_not_offered() {
    let mut other = terms();
    other["change"]["kind"] = json!("unitChange");
    other["change"]["changes"] = json!(["add member bob (Bob)"]);
    assert!(read_held_terms(other.to_string()).is_ok());
    other["change"]["changeDetails"] =
        json!([{ "kind": "added", "about": "member", "id": "bob", "name": "Bob" }]);
    assert_eq!(read_held_terms(other.to_string()).unwrap_err(), BAD);
}

#[test]
fn the_node_s_words_and_the_time_it_came_bind_nothing() {
    let (phone, body) = phone();
    let mut other = terms();
    other["change"]["what"] = json!("some other words");
    other["change"]["receivedAt"] = json!("2030-01-01T00:00:00Z");
    let prepared = prepare_with(&other, &body, &text(&phone, "publicKey")).unwrap();
    assert_eq!(
        signing_text(&prepared),
        text(&phone, "signingText").as_bytes()
    );
}

#[test]
fn a_changed_field_is_another_digest_and_another_text() {
    let (phone, body) = phone();
    let key = text(&phone, "publicKey");
    let edits: [(&str, Value); 5] = [
        ("unit", json!("web")),
        ("kpi", json!("retention")),
        ("member", json!("bob")),
        ("kind", json!("setAim")),
        ("id", json!("another-handle")),
    ];
    for (field, value) in edits {
        let mut other = terms();
        other["change"][field] = value;
        let prepared = prepare_with(&other, &body, &key).unwrap();
        assert_ne!(
            change_digest(&prepared),
            body["change"].as_str().unwrap(),
            "{field}"
        );
        assert_ne!(
            signing_text(&prepared),
            text(&phone, "signingText").as_bytes(),
            "{field}"
        );
    }
}

#[test]
fn terms_that_are_not_exactly_what_the_node_answers_are_refused() {
    let (phone, body) = phone();
    let key = text(&phone, "publicKey");
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let mut unknown_field = terms();
    unknown_field["extra"] = json!(1);
    cases.push(("an unknown field", unknown_field));
    let mut missing = terms();
    missing.as_object_mut().unwrap().remove("afterDigest");
    cases.push(("a missing field", missing));
    let mut kind = terms();
    kind["change"]["kind"] = json!("future");
    cases.push(("a kind it does not know", kind));
    let mut org = terms();
    org["change"]["org"] = json!("beta");
    cases.push(("a change of another org", org));
    let mut custody = terms();
    custody["custody"] = json!("anyone");
    cases.push(("a custody it does not know", custody));
    let mut root = terms();
    root["root"] = json!("not a key");
    cases.push(("a root that is no key", root));
    for (name, case) in cases {
        assert_eq!(
            read_held_terms(case.to_string()).unwrap_err(),
            BAD,
            "{name}"
        );
        assert_eq!(prepare_with(&case, &body, &key).unwrap_err(), BAD, "{name}");
    }
    for text in ["", "{", "[]", "null", "\"terms\""] {
        assert_eq!(read_held_terms(text.into()).unwrap_err(), BAD, "{text}");
    }
}

/// The terms as the node answers them, padded in one note to exactly `size` bytes.
fn terms_of_size(size: usize) -> String {
    let mut padded = terms();
    padded["change"]["changes"] = json!([""]);
    let base = padded.to_string().len();
    padded["change"]["changes"] = json!(["x".repeat(size - base)]);
    let text = padded.to_string();
    assert_eq!(text.len(), size);
    text
}

#[test]
fn terms_of_more_than_the_limit_are_refused_whole_and_the_limit_itself_is_read() {
    assert!(read_held_terms(terms_of_size(65_536)).is_ok());
    assert_eq!(read_held_terms(terms_of_size(65_537)).unwrap_err(), BAD);
    assert_eq!(read_held_terms(terms_of_size(70_000)).unwrap_err(), BAD);
    let (phone, body) = phone();
    let attempt = |size: usize| {
        let field = |name: &str| body[name].as_str().unwrap().to_owned();
        prepare_held_approval(
            terms_of_size(size),
            text(&phone, "signer"),
            text(&phone, "publicKey"),
            field("at"),
            field("ends"),
            field("once"),
        )
    };
    assert!(attempt(65_536).is_ok());
    assert_eq!(attempt(65_537).unwrap_err(), BAD);
}

fn prepare_times(at: &str, ends: &str) -> Result<Arc<PreparedHeldApproval>, ProtocolError> {
    let (phone, body) = phone();
    prepare_held_approval(
        terms().to_string(),
        text(&phone, "signer"),
        text(&phone, "publicKey"),
        at.into(),
        ends.into(),
        body["once"].as_str().unwrap().into(),
    )
}

#[test]
fn an_approval_lives_a_moment_and_at_most_ten_minutes() {
    let at = "2026-12-17T12:00:00Z";
    assert!(prepare_times(at, "2026-12-17T12:00:01Z").is_ok());
    assert!(prepare_times(at, "2026-12-17T12:10:00Z").is_ok());
    assert_eq!(prepare_times(at, "2026-12-17T12:10:01Z").unwrap_err(), BAD);
    assert_eq!(prepare_times(at, at).unwrap_err(), BAD);
    assert_eq!(prepare_times(at, "2026-12-17T11:59:59Z").unwrap_err(), BAD);
    assert_eq!(prepare_times(at, "2026-12-18T12:00:00Z").unwrap_err(), BAD);
    for bad in ["", "tomorrow", "2026-12-17T12:00:00+09:00"] {
        assert_eq!(
            prepare_times(bad, "2026-12-17T12:05:00Z").unwrap_err(),
            BAD,
            "{bad}"
        );
        assert_eq!(prepare_times(at, bad).unwrap_err(), BAD, "{bad}");
    }
}

#[test]
fn a_one_time_id_is_32_lowercase_hex_characters() {
    let (phone, _) = phone();
    let attempt = |once: &str| {
        prepare_held_approval(
            terms().to_string(),
            text(&phone, "signer"),
            text(&phone, "publicKey"),
            "2026-12-17T12:00:00Z".into(),
            "2026-12-17T12:05:00Z".into(),
            once.into(),
        )
    };
    assert!(attempt("00112233445566778899aabbccddeeff").is_ok());
    for once in [
        "",
        "00112233445566778899aabbccddeef",
        "00112233445566778899aabbccddeeff0",
        "00112233445566778899AABBCCDDEEFF",
        "00112233445566778899aabbccddeefg",
    ] {
        assert_eq!(attempt(once).unwrap_err(), BAD, "{once}");
    }
}

#[test]
fn the_signer_and_the_key_are_read_before_anything_is_made() {
    let (phone, body) = phone();
    let attempt = |device: &str, key: &str| {
        prepare_held_approval(
            terms().to_string(),
            device.into(),
            key.into(),
            "2026-12-17T12:00:00Z".into(),
            "2026-12-17T12:05:00Z".into(),
            body["once"].as_str().unwrap().into(),
        )
    };
    let (device, key) = (text(&phone, "signer"), text(&phone, "publicKey"));
    assert_eq!(
        attempt("Not An Id", &key).unwrap_err(),
        ProtocolError::InvalidSigner
    );
    assert_eq!(attempt("", &key).unwrap_err(), ProtocolError::InvalidSigner);
    assert_eq!(
        attempt(&device, "").unwrap_err(),
        ProtocolError::InvalidPublicKey
    );
    assert_eq!(
        attempt(&device, &"k".repeat(129)).unwrap_err(),
        ProtocolError::InvalidPublicKey
    );
    assert!(attempt(&device, &key).is_ok());
}

#[test]
fn a_field_of_the_change_that_the_library_does_not_read_is_refused() {
    let (phone, body) = phone();
    let mut nested = terms();
    nested["change"]["extra"] = json!(1);
    assert_eq!(read_held_terms(nested.to_string()).unwrap_err(), BAD);
    assert_eq!(
        prepare_with(&nested, &body, &text(&phone, "publicKey")).unwrap_err(),
        BAD
    );
    let mut null = terms();
    null["change"]["label"] = json!(null);
    assert_eq!(read_held_terms(null.to_string()).unwrap_err(), BAD);
}

#[test]
fn every_field_shown_is_bound() {
    let (phone, body) = phone();
    let key = text(&phone, "publicKey");
    let browser = text(&vectors()["heldApproval"]["browser"], "publicKey");
    let full = json!({
        "id": "h1", "org": "acme", "kind": "setTarget", "member": "bob", "label": "Phone",
        "device": "d-phone", "key": browser, "keyCustody": "hardware", "team": "app",
        "epic": "Launch", "kpi": "activation", "replaces": "retention", "unit": "web",
        "value": "12.5", "by": "2027-01-31", "weeklyBudgetUsd": 40, "after": 7,
        "changes": ["one", "two"], "custody": ["hardware", "browser"],
        "what": "words", "receivedAt": "2026-12-17T12:00:00Z",
    });
    let with = |change: Value| {
        let mut t = terms();
        t["change"] = change;
        prepare_with(&t, &body, &key)
    };
    let base = with(full.clone()).unwrap();
    let edits: Vec<(&str, Value)> = vec![
        ("label", json!("Tablet")),
        ("device", json!("d-other")),
        ("key", json!(key.clone())),
        ("keyCustody", json!("browser")),
        ("team", json!("web")),
        ("epic", json!("Other")),
        ("kpi", json!("retention")),
        ("replaces", json!("activation")),
        ("unit", json!("app")),
        ("value", json!("13")),
        ("by", json!("2027-02-01")),
        ("weeklyBudgetUsd", json!(41)),
        ("after", json!(8)),
        ("changes", json!(["one"])),
        ("custody", json!(["hardware"])),
        ("member", json!("carol")),
        ("kind", json!("setAim")),
        ("id", json!("h2")),
    ];
    for (field, value) in edits {
        let mut changed = full.clone();
        changed[field] = value;
        let other = with(changed).unwrap();
        assert_ne!(
            change_digest(&other),
            change_digest(&base),
            "{field} changed"
        );
        assert_ne!(signing_text(&other), signing_text(&base), "{field} changed");
        let mut gone = full.clone();
        gone.as_object_mut().unwrap().remove(field);
        // A field the change cannot do without is not read at all; any other one that is left out must change what is signed.
        if let Ok(left_out) = with(gone) {
            assert_ne!(
                change_digest(&left_out),
                change_digest(&base),
                "{field} left out"
            );
            assert_ne!(
                signing_text(&left_out),
                signing_text(&base),
                "{field} left out"
            );
        }
    }
}
