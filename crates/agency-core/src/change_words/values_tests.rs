//! The value each sentence comes with, and its mark: the names in a value are in no sentence, so the sentence written from
//! the fields (`sentences_tests`) does not show a wrong one.
use super::complete_tests::{definition, key, read, set};
use super::every_change_with_fields;
use agency_proto::history::{ChangeOutcome, ChangeStep, HistoryChange, NamedId};
use agency_proto::org_nodes::NodeProofMode;
use agency_proto::{Custody, Id};
use serde_json::{json, Value};

fn named(id: &str, name: Option<&str>) -> NamedId {
    NamedId::new(Id::parse(id).unwrap(), name)
}

/// `definition` with a member bob whose account has another id, and a seat.
fn base() -> Value {
    let mut base = definition();
    base["seats"] = json!([{ "id": "designer", "label": "Designer" }]);
    let people = base["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "bob", "label": "Bob", "account": "bob-at-home", "publicKey": key(3), "role": "member" }));
    base
}

fn with(from: &Value, edits: &[(&str, &str, Value)]) -> Value {
    let mut next = from.clone();
    for (at, field, value) in edits {
        set(&mut next, at, field, value);
    }
    next
}

/// The fields of the sentence `words` among the changes from `before` to `after`.
fn fields_of(before: &Value, after: &Value, words: &str) -> HistoryChange {
    let all = every_change_with_fields(&read(before), &read(after));
    let found = all.iter().find(|(said, _)| said == words);
    found
        .unwrap_or_else(|| panic!("no {words:?} in {all:?}"))
        .1
        .clone()
}

fn check(before: &Value, after: &Value, words: &str, became: ChangeOutcome) {
    let fields = fields_of(before, after, words);
    assert_eq!(fields.became, Some(became), "{words}");
    assert_eq!(fields.says_all, Some(true), "{words}");
}

#[test]
fn who_heads_owns_or_added_a_unit_is_named_by_id_and_name() {
    let base = base();
    for (at, field, id, words, became, cleared, step) in [
        (
            "/units/0",
            "head",
            "scout",
            "make scout the head of team dev",
            ChangeOutcome::Head(named("scout", Some("Scout"))),
            "make no one the head of team dev",
            ChangeStep::NoHead,
        ),
        (
            "/units/1",
            "head",
            "bob",
            "change department qa",
            ChangeOutcome::Head(named("bob", Some("Bob"))),
            "change department qa",
            ChangeStep::NoHead,
        ),
        (
            "/units/0/team",
            "owner",
            "bob",
            "make bob the owner of team dev",
            ChangeOutcome::Owner(named("bob", Some("Bob"))),
            "clear the owner of team dev",
            ChangeStep::NoOwner,
        ),
        (
            "/units/1",
            "addedBy",
            "scout",
            "say that agent scout added unit qa",
            ChangeOutcome::AddedBy(named("scout", Some("Scout"))),
            "say that no agent added unit qa",
            ChangeStep::NoAdder,
        ),
    ] {
        let set = with(&base, &[(at, field, json!(id))]);
        check(&base, &set, words, became);
        check(&set, &base, cleared, ChangeOutcome::Step(step));
    }
}

/// Nothing keeps the ids of people and agents apart, and the head of a unit may be either.
#[test]
fn a_head_that_is_a_person_and_an_agent_of_one_id_is_named_by_neither() {
    let mut before = base();
    let agents = before["agents"].as_array_mut().unwrap();
    agents.push(json!({ "id": "bob", "label": "Builder", "unit": "dev" }));
    let after = with(&before, &[("/units/0", "head", json!("bob"))]);
    check(
        &before,
        &after,
        "make bob the head of team dev",
        ChangeOutcome::Head(named("bob", None)),
    );
}

/// A seat is named as the version names it in which it is a seat: the one before for who takes it, the one after for who
/// gives it up.
#[test]
fn an_id_that_is_taken_or_given_up_is_named_where_it_is_a_seat() {
    let before = base();
    let taken = with(
        &before,
        &[
            ("", "seats", json!([])),
            ("/people/1", "formerly", json!(["designer", "gone"])),
        ],
    );
    let takes = ChangeOutcome::Takes(named("designer", Some("Designer")));
    check(&before, &taken, "bob takes seat designer (Designer)", takes);
    let other = ChangeOutcome::Takes(named("gone", None));
    check(&before, &taken, "bob takes gone, which is no seat", other);
    let gives = ChangeOutcome::GivesUp(named("designer", Some("Designer")));
    check(&taken, &before, "bob gives up designer", gives);
    let gives = ChangeOutcome::GivesUp(named("gone", None));
    check(&taken, &before, "bob gives up gone", gives);
}

#[test]
fn who_may_write_to_a_team_and_the_proof_asked_of_it_are_values() {
    let before = base();
    let talk = |custody: Value| with(&before, &[("/units/0/team", "talk", custody)]);
    let hardware = talk(json!({ "custody": ["hardware"] }));
    let words = "let only the hardware write to the agents of team dev";
    let became = ChangeOutcome::TalkCustody(vec![Custody::Hardware]);
    check(&before, &hardware, words, became);
    let words = "set no rule for who may write to the agents of team dev";
    let none = ChangeOutcome::Step(ChangeStep::NoTalkCustody);
    check(&hardware, &before, words, none);

    let proof = |mode: &str| json!({ "mode": mode, "keys": [key(9)] });
    let warned = with(&before, &[("/nodes/0", "proof", proof("warn"))]);
    let required = with(&before, &[("/nodes/0", "proof", proof("require"))]);
    check(
        &before,
        &warned,
        "ask team dev for its node's proof (warn)",
        ChangeOutcome::NodeProof(NodeProofMode::Warn),
    );
    check(
        &warned,
        &required,
        "change the node's proof asked of team dev (require)",
        ChangeOutcome::NodeProofChanged(NodeProofMode::Require),
    );
    check(
        &required,
        &before,
        "stop asking team dev for a node's proof",
        ChangeOutcome::Step(ChangeStep::NoNodeProof),
    );
}

/// The sentence names an account. The member's id says it only where the two are the same.
#[test]
fn a_new_root_is_said_by_its_member_only_where_the_account_has_the_members_id() {
    let mut before = base();
    let people = before["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "carol", "label": "Carol", "account": "carol", "publicKey": key(4), "role": "member" }));
    for (account, member, says_all) in [
        ("carol", Some("carol"), true),
        ("bob-at-home", Some("bob"), false),
        ("stranger", None, false),
    ] {
        let after = with(&before, &[("/root", "account", json!(account))]);
        let fields = fields_of(&before, &after, &format!("make {account} the root"));
        assert_eq!(fields.member.as_ref().map(Id::as_str), member);
        assert_eq!(fields.says_all, Some(says_all), "{account}");
    }
}

/// A right that somebody gets is never said whole by what was done alone.
#[test]
fn a_line_whose_sentence_says_more_is_marked() {
    let before = with(&base(), &[("/root", "agentDelegations", Value::Null)]);
    let after = with(
        &base(),
        &[
            ("", "revoked", json!([key(7)])),
            ("/nodes/0", "runtime", json!("acme-runtime")),
            ("/agents/0", "brief", json!("Look")),
            ("/units/0/team", "practices", json!("Write tests first.")),
            ("/units/0/team", "participants", json!({ "scout": "scout" })),
        ],
    );
    let marked = |before: &Value, after: &Value| -> Vec<String> {
        every_change_with_fields(&read(before), &read(after))
            .into_iter()
            .filter(|(_, fields)| fields.says_all == Some(false))
            .map(|(words, _)| words)
            .collect()
    };
    let said = marked(&before, &after);
    assert_eq!(said.len(), 6, "{said:?}");
    assert!(
        said[0].starts_with("set a key of unit dev for agent scout (pairing code "),
        "{said:?}"
    );
    let taken_back = marked(&after, &before);
    assert!(
        taken_back.contains(&"remove the key of unit dev for agent scout".to_owned()),
        "{taken_back:?}"
    );
}
