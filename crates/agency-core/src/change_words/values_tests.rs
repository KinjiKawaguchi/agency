//! The value each sentence comes with, and its mark: the names in a value are in no sentence, so the sentence written from
//! the fields (`sentences_tests`) does not show a wrong one.
use super::complete_tests::{definition, key, read, set};
use super::every_change_with_fields;
use agency_proto::history::{
    ChangeOutcome, ChangeStep, HistoryChange, KeyBound, KeyReach, KeyTerm, NamedId,
};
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
            "make bob the head of department qa",
            ChangeOutcome::Head(named("bob", Some("Bob"))),
            "make no one the head of department qa",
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
    check(
        &before,
        &taken,
        "bob takes seat designer (\"Designer\")",
        takes,
    );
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

/// The sentence names an account, which need not be the id of a member, nor belong to one.
#[test]
fn a_new_root_is_said_by_its_account() {
    let before = base();
    for (account, member) in [("bob-at-home", Some("bob")), ("stranger", None)] {
        let after = with(&before, &[("/root", "account", json!(account))]);
        let words = format!("make {account} the root");
        let became = ChangeOutcome::Account(Id::parse(account).unwrap());
        check(&before, &after, &words, became);
        let fields = fields_of(&before, &after, &words);
        assert_eq!(fields.member.as_ref().map(Id::as_str), member);
    }
}

/// Two units of one name are told apart by their id, for what is put in one and for what moves to one.
#[test]
fn what_is_put_in_a_unit_or_moved_to_it_has_the_units_id_beside_its_name() {
    let mut before = base();
    let units = before["units"].as_array_mut().unwrap();
    for id in ["finance", "finance-2"] {
        units.push(json!({ "id": id, "label": "Finance" }));
    }
    for unit in ["finance", "finance-2"] {
        let mut after = before.clone();
        let agents = after["agents"].as_array_mut().unwrap();
        agents.push(json!({ "id": "clerk", "label": "Clerk", "unit": unit }));
        let after = with(
            &after,
            &[
                ("/people/1", "unit", json!(unit)),
                ("/units/1", "parent", json!(unit)),
                ("/units/0", "parent", json!(unit)),
            ],
        );
        let added = fields_of(
            &before,
            &after,
            &format!("add agent clerk (\"Clerk\") to unit {unit}"),
        );
        assert_eq!(added.place.as_deref(), Some("Finance"));
        assert_eq!(added.unit.as_ref().map(Id::as_str), Some(unit));
        for what in ["member bob", "department qa from unit dev", "team dev"] {
            let words = format!("move {what} to unit {unit}");
            let moved = fields_of(&before, &after, &words);
            assert_eq!(moved.became, Some(ChangeOutcome::unit("Finance")));
            assert_eq!(moved.unit.as_ref().map(Id::as_str), Some(unit), "{words}");
        }
    }
    let renamed = with(&before, &[("/units/1", "label", json!("Quality"))]);
    let words = "rename department qa from \"QA\" to \"Quality\"";
    assert_eq!(fields_of(&before, &renamed, words).unit, None);
}

fn terms_of(fields: HistoryChange) -> Vec<KeyTerm> {
    match fields.became {
        Some(ChangeOutcome::KeyTerms(terms)) => terms,
        other => panic!("no terms: {other:?}"),
    }
}

/// A reader takes no missing term for "none": a new key has each of them, and says which bounds it lacks.
#[test]
fn a_new_key_of_an_agent_has_every_term_and_names_what_it_reaches() {
    let scouts = "/root/agentDelegations/0";
    let none = with(&base(), &[("/root", "agentDelegations", Value::Null)]);
    let mut set = with(
        &base(),
        &[
            (
                "",
                "externals",
                json!([{ "id": "vendor", "label": "Vendor", "relays": ["alice"] }]),
            ),
            (scouts, "units", json!(["qa", "gone"])),
            (scouts, "agents", json!(["scout"])),
            (scouts, "externals", json!(["vendor"])),
            (scouts, "perDay", json!(3)),
        ],
    );
    let all = every_change_with_fields(&read(&none), &read(&set));
    let (_, fields) = all
        .iter()
        .find(|(words, _)| words.starts_with("set a key of unit dev"))
        .unwrap();
    assert_eq!(fields.agent, Some(named("scout", Some("Scout"))));
    assert_eq!(fields.member, None);
    let code = read(&set).root.agent_delegations[0]
        .public_key
        .pairing_code();
    assert_eq!(
        terms_of(fields.clone()),
        [
            KeyTerm::PairingCode(code),
            KeyTerm::Without(KeyBound::Under),
            KeyTerm::Reach(KeyReach {
                whole_subtree: false,
                units: vec![named("qa", Some("QA")), named("gone", None)],
                agents: vec![named("scout", Some("Scout"))],
            }),
            KeyTerm::Externals(vec![named("vendor", Some("Vendor"))]),
            KeyTerm::WeeklyBudgetsUsd(0),
            KeyTerm::Without(KeyBound::Until),
            KeyTerm::Without(KeyBound::VersionsPerHour),
            KeyTerm::VersionsPerDay(3),
            KeyTerm::Without(KeyBound::RemovalsPerVersion),
            KeyTerm::Without(KeyBound::RemovalsPerHour),
        ]
    );

    // Of a changed key, only what changed: here a bound that it lost and a unit it is handed on from.
    let was = set.clone();
    super::complete_tests::set(&mut set, scouts, "perDay", &Value::Null);
    super::complete_tests::set(&mut set, scouts, "under", &json!("qa"));
    let words =
        "change the key of unit dev for agent scout: under unit qa, no limit on versions a day";
    let changed = fields_of(&was, &set, words);
    assert_eq!(
        terms_of(changed),
        [
            KeyTerm::Under(named("qa", Some("QA"))),
            KeyTerm::Without(KeyBound::VersionsPerDay),
        ]
    );
}

#[test]
fn a_removed_key_of_an_agent_names_the_agent_as_it_was() {
    let before = base();
    let after = with(
        &before,
        &[
            ("/root", "agentDelegations", Value::Null),
            ("", "agents", json!([])),
        ],
    );
    let fields = fields_of(
        &before,
        &after,
        "remove the key of unit dev for agent scout",
    );
    assert_eq!(fields.agent, Some(named("scout", Some("Scout"))));
    assert_eq!((fields.became, fields.says_all), (None, Some(true)));
}

/// An agent renamed in the version that takes its key away has the name it has now: it is the name on every screen.
#[test]
fn a_renamed_agent_that_loses_its_key_has_its_new_name() {
    let before = base();
    let mut after = with(&before, &[("/root", "agentDelegations", json!([]))]);
    let agents = after["agents"].as_array_mut().unwrap();
    let scout = agents.iter_mut().find(|one| one["id"] == "scout").unwrap();
    scout["label"] = json!("Finder");
    let fields = fields_of(
        &before,
        &after,
        "remove the key of unit dev for agent scout",
    );
    assert_eq!(fields.agent, Some(named("scout", Some("Finder"))));
}

/// The member who no longer reads may be gone: the name is that of the version before then, and the one they have now
/// where they are still here.
#[test]
fn who_reads_a_nodes_funding_is_named_by_id_and_name() {
    let node = "https://host.example";
    let readers = |digit: &str| {
        let readers = json!([{ "member": "bob", "key": digit.repeat(32) }]);
        with(
            &base(),
            &[("/nodes/0", "funding", json!({ "readers": readers }))],
        )
    };
    let bob = || named("bob", Some("Bob"));
    check(
        &base(),
        &readers("a"),
        &format!("let member bob read the funding of node {node}"),
        ChangeOutcome::FundingReader(bob()),
    );
    check(
        &readers("a"),
        &readers("b"),
        &format!("pin another key of member bob to read the funding of node {node}"),
        ChangeOutcome::FundingReaderKey(bob()),
    );
    let mut without_bob = base();
    without_bob["people"].as_array_mut().unwrap().pop();
    check(
        &readers("a"),
        &without_bob,
        &format!("stop member bob reading the funding of node {node}"),
        ChangeOutcome::NoFundingReader(bob()),
    );
    let mut renamed = base();
    let people = renamed["people"].as_array_mut().unwrap();
    people.last_mut().unwrap()["label"] = json!("Robert");
    check(
        &readers("a"),
        &renamed,
        &format!("stop member bob reading the funding of node {node}"),
        ChangeOutcome::NoFundingReader(named("bob", Some("Robert"))),
    );
}

/// What a brief, practices or a section of the working settings say is not in the fields, and the line says so: they
/// were set, changed or cleared.
#[test]
fn a_text_that_is_not_shown_is_only_said_to_have_changed() {
    let secret = "do-not-show";
    let before = base();
    let after = with(
        &before,
        &[
            ("/agents/0", "brief", json!(secret)),
            ("/units/0/team", "practices", json!(secret)),
            (
                "/units/0/team",
                "workingSettings",
                json!({ "alerts": secret, "storyPoints": 1 }),
            ),
        ],
    );
    let sections = vec!["alerts".to_owned(), "storyPoints".to_owned()];
    for (words, became) in [
        (
            "set the brief of agent scout",
            ChangeOutcome::Step(ChangeStep::BriefGiven),
        ),
        (
            "set the practices of team dev",
            ChangeOutcome::Step(ChangeStep::PracticesGiven),
        ),
        (
            "change the working settings of team dev: alerts, storyPoints",
            ChangeOutcome::WorkingSections(sections),
        ),
    ] {
        check(&before, &after, words, became);
    }
    let other = with(
        &after,
        &[
            ("/agents/0", "brief", json!("Read.")),
            ("/units/0/team", "practices", json!("Write tests first.")),
        ],
    );
    for (words, step) in [
        ("change the brief of agent scout", ChangeStep::BriefChanged),
        (
            "change the practices of team dev",
            ChangeStep::PracticesChanged,
        ),
    ] {
        check(&after, &other, words, ChangeOutcome::Step(step));
    }
    for (from, to) in [(&before, &after), (&after, &before), (&after, &other)] {
        let all = every_change_with_fields(&read(from), &read(to));
        assert!(
            !serde_json::to_string(&all).unwrap().contains(secret),
            "{all:?}"
        );
    }
}

/// The same targets in another order are another version to sign, and no single target says so.
#[test]
fn a_line_that_does_not_say_how_is_marked() {
    let target = |kpi: &str| json!({ "kpi": kpi, "value": "3", "by": "2026-12-31" });
    let ordered = |first, second| {
        let targets = json!([target(first), target(second)]);
        with(&base(), &[("/units/0", "targets", targets)])
    };
    let (before, after) = (ordered("speed", "cost"), ordered("cost", "speed"));
    let fields = fields_of(&before, &after, "change the targets of unit dev");
    assert_eq!((fields.became, fields.says_all), (None, Some(false)));
}
