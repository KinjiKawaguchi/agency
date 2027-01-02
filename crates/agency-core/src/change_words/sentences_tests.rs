//! Property: the fields of a change say all that its sentence says, unless they are marked as saying less (`says_all`).
//! The sentence is written again from the fields alone and is the same, byte for byte. The matches below have no `_` over
//! a subject or an outcome, so one added later does not compile here until it has its sentence.
//! Bounds: the changes of `property_tests` and those below, any number of them together and both ways, on one small org.
mod keys;
mod values;

use super::complete_tests::{definition, key, read, set};
use super::property_tests::changes;
use super::{all_changes, Change, UNNAMED_WORDS};
use crate::owner_changes::quoted;
use agency_proto::agent_settings::RunsOn;
use agency_proto::history::{
    ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange, RootStep,
};
use agency_proto::org::Role;
use agency_proto::{Custody, OrgDefinition};
use proptest::prelude::*;
use proptest::sample::subsequence;
use serde_json::{json, Value};

/// How a sentence names the kind of thing that `compare` lists.
fn noun(about: ChangeSubject) -> &'static str {
    match about {
        ChangeSubject::Member => "member",
        ChangeSubject::Device => "device",
        ChangeSubject::Department => "department",
        ChangeSubject::Team => "team",
        ChangeSubject::Kpi => "KPI",
        ChangeSubject::Seat => "seat",
        ChangeSubject::ExternalParty => "external party",
        ChangeSubject::Agent => "agent",
        ChangeSubject::Node => "node",
        ChangeSubject::Org
        | ChangeSubject::Root
        | ChangeSubject::RecoveryKey
        | ChangeSubject::SequencerKey
        | ChangeSubject::UnitKey
        | ChangeSubject::RevokedKeys
        | ChangeSubject::WeeklyBudget => panic!("{about:?} is not listed by its id"),
    }
}

/// The name of something that is added, and the unit it is put in.
fn named_in(fields: &HistoryChange) -> String {
    let name = quoted(fields.name.as_deref().unwrap_or("?"));
    match &fields.unit {
        Some(unit) => format!("({name}) to unit {unit}"),
        None => format!("({name})"),
    }
}

/// The sentence of a change that became nothing beside what was done.
fn plain(fields: &HistoryChange) -> String {
    let id = fields.id.as_deref().unwrap_or("?");
    let name = fields.name.as_deref().unwrap_or("?");
    let member = fields.member.as_ref().map_or("?", |id| id.as_str());
    match (fields.about, fields.kind) {
        (ChangeSubject::RecoveryKey, ChangeKind::Added) => "add a recovery key".into(),
        (ChangeSubject::RecoveryKey, ChangeKind::Changed) => "replace the recovery key".into(),
        (ChangeSubject::RecoveryKey, ChangeKind::Removed) => "remove the recovery key".into(),
        (ChangeSubject::SequencerKey, ChangeKind::Added) => "set the sequencer key".into(),
        (ChangeSubject::SequencerKey, ChangeKind::Changed) => "replace the sequencer key".into(),
        (ChangeSubject::SequencerKey, ChangeKind::Removed) => "remove the sequencer key".into(),
        (ChangeSubject::UnitKey, ChangeKind::Removed) => match &fields.agent {
            Some(agent) => format!("remove the key of unit {id} for agent {}", agent.id),
            None => format!("remove the key of unit {id}"),
        },
        (ChangeSubject::WeeklyBudget, ChangeKind::Removed) => {
            format!("clear the weekly budget of unit {id}")
        }
        (ChangeSubject::Device, ChangeKind::Added) => {
            format!("add device {} for {member}", quoted(name))
        }
        (ChangeSubject::Device, ChangeKind::Changed) => format!("change device {id} of {member}"),
        (ChangeSubject::Device, ChangeKind::Removed) => format!("remove device {id} of {member}"),
        (about, ChangeKind::Added) => format!("add {} {id} {}", noun(about), named_in(fields)),
        (about, ChangeKind::Changed) => format!("change {} {id}", noun(about)),
        (about, ChangeKind::Removed) => format!("remove {} {id}", noun(about)),
    }
}

fn step_sentence(
    fields: &HistoryChange,
    step: ChangeStep,
    origin_of: &dyn Fn(&str) -> String,
) -> String {
    let id = fields.id.as_deref().unwrap_or("?");
    let of_org = fields.about == ChangeSubject::Org;
    match step {
        ChangeStep::MovedToUnits => "move the org to units".into(),
        ChangeStep::Unnamed => UNNAMED_WORDS.into(),
        ChangeStep::UnitTurned => {
            let this = noun(fields.about);
            let other = if this == "team" { "department" } else { "team" };
            if fields.kind == ChangeKind::Added {
                format!("add {this} {id} {}, which was a {other}", named_in(fields))
            } else {
                format!("remove {this} {id}, which is a {other} now")
            }
        }
        ChangeStep::Placed => format!(
            "place team {id} on the node {}",
            origin_of(fields.place.as_deref().unwrap_or("?"))
        ),
        ChangeStep::NewKey if fields.about == ChangeSubject::Device => {
            let member = fields.member.as_ref().map_or("?", |id| id.as_str());
            format!("replace the key of device {id} of {member}")
        }
        ChangeStep::NewKey => format!("replace the key of member {id}"),
        ChangeStep::FirstKey => format!("give member {id} a key"),
        ChangeStep::NoKey => format!("take the key of member {id} away"),
        ChangeStep::HostsTeams if fields.kind == ChangeKind::Added => {
            let name = named_in(fields);
            format!("add member {id} {name} as an account that only hosts teams")
        }
        ChangeStep::HostsTeams => format!("make {id} an account that only hosts teams"),
        ChangeStep::Person => format!("make {id} a person"),
        ChangeStep::NoHead if of_org => "make no one the org's head".into(),
        ChangeStep::NoHead if fields.about == ChangeSubject::Department => {
            format!("make no one the head of department {id}")
        }
        ChangeStep::NoHead => format!("make no one the head of team {id}"),
        ChangeStep::NoOwner => format!("clear the owner of team {id}"),
        ChangeStep::NoAdder => format!("say that no agent added {}", values::with_adder(fields)),
        ChangeStep::NoTalkCustody => {
            format!("set no rule for who may write to the agents of team {id}")
        }
        ChangeStep::NoNodeProof if fields.about == ChangeSubject::Node => {
            format!("stop asking the teams of node {id} for the node's proof")
        }
        ChangeStep::NoNodeProof => format!("stop asking team {id} for a node's proof"),
        ChangeStep::NoJob => format!("clear the job of agent {id}"),
        ChangeStep::BriefGiven => format!("set the brief of agent {id}"),
        ChangeStep::BriefChanged => format!("change the brief of agent {id}"),
        ChangeStep::BriefCleared => format!("clear the brief of agent {id}"),
        ChangeStep::NoRunsOn => format!("clear what agent {id} runs on"),
        ChangeStep::IdRetired => format!("retire the agent id {id}"),
        ChangeStep::IdFreeAgain => format!("let the agent id {id} be used again"),
        ChangeStep::PracticesGiven => format!("set the practices of team {id}"),
        ChangeStep::PracticesChanged => format!("change the practices of team {id}"),
        ChangeStep::PracticesCleared => format!("clear the practices of team {id}"),
        ChangeStep::NoRuntime => format!("clear the runtime of node {id}"),
        ChangeStep::NoSevenDayThreshold => format!("clear the 7-day threshold of node {id}"),
        ChangeStep::NoUnit
        | ChangeStep::NoCustody
        | ChangeStep::TeamOwnerAnswers
        | ChangeStep::AskAboutGiven
        | ChangeStep::AskAboutChanged
        | ChangeStep::AskAboutCleared
        | ChangeStep::HostedByRoot
        | ChangeStep::NotHostedByRoot
        | ChangeStep::NoPlan
        | ChangeStep::ShownToTeams
        | ChangeStep::NotShownToTeams => values::step(fields, step),
    }
}

/// The sentence that `fields` say. `origin_of` gives the origin of a node by the name the fields have for it.
fn sentence_of(fields: &HistoryChange, origin_of: &dyn Fn(&str) -> String) -> String {
    let id = fields.id.as_deref().unwrap_or("?");
    let Some(became) = &fields.became else {
        return plain(fields);
    };
    match became {
        ChangeOutcome::WeeklyBudgetUsd(_)
        | ChangeOutcome::Unit(_)
        | ChangeOutcome::Name(_)
        | ChangeOutcome::Custody(_)
        | ChangeOutcome::AddedAt(_)
        | ChangeOutcome::AnsweredBy(_)
        | ChangeOutcome::PlannedWeeklyBudgetUsd(_)
        | ChangeOutcome::PlannedShares(_)
        | ChangeOutcome::Aim(_)
        | ChangeOutcome::NoAim(_)
        | ChangeOutcome::KpiKind(_)
        | ChangeOutcome::KpiUnit(_)
        | ChangeOutcome::GoodWhen(_)
        | ChangeOutcome::Target(_)
        | ChangeOutcome::NoTarget(_)
        | ChangeOutcome::TakesPart(_)
        | ChangeOutcome::TakesNoPart(_) => values::sentence(fields, became),
        ChangeOutcome::Node(name) => {
            format!("move team {id} to the node {}", origin_of(name))
        }
        ChangeOutcome::Role(role) => match (fields.kind, role) {
            (ChangeKind::Added, _) => format!("{} as answerer", plain(fields)),
            (_, Role::Answerer) => format!("make {id} an answerer"),
            (_, Role::Member) => format!("make {id} a member"),
        },
        ChangeOutcome::Root(RootStep::NewKey) => "move the root to a new key".into(),
        ChangeOutcome::Root(RootStep::RecoveryStarted) => "start a recovery".into(),
        ChangeOutcome::Root(RootStep::RecoveryCancelled) => "cancel the waiting recovery".into(),
        ChangeOutcome::InUnit(unit) => panic!("nothing becomes what it was in: {unit:?}"),
        ChangeOutcome::Account(now)
            if fields.about == ChangeSubject::Member && fields.was.is_none() =>
        {
            format!("let account {now} act as member {id}")
        }
        ChangeOutcome::Account(now) => match &fields.was {
            Some(ChangeOutcome::Account(was)) => {
                format!("move member {id} from account {was} to account {now}")
            }
            _ => format!("make {now} the root"),
        },
        ChangeOutcome::Step(step) => step_sentence(fields, *step, origin_of),
        ChangeOutcome::Head(head) => match fields.about {
            ChangeSubject::Org => format!("make {} the org's head", head.id),
            ChangeSubject::Department => format!("make {} the head of department {id}", head.id),
            _ => format!("make {} the head of team {id}", head.id),
        },
        ChangeOutcome::Owner(owner) => format!("make {} the owner of team {id}", owner.id),
        ChangeOutcome::AddedBy(agent) => format!(
            "say that agent {} added {}",
            agent.id,
            values::with_adder(fields)
        ),
        ChangeOutcome::TalkCustody(custody) if custody.contains(&Custody::Browser) => {
            format!("let browsers write to the agents of team {id}")
        }
        ChangeOutcome::TalkCustody(_) => {
            format!("let only the hardware write to the agents of team {id}")
        }
        ChangeOutcome::Takes(taken) => match &taken.name {
            Some(name) => format!("{id} takes seat {} ({})", taken.id, quoted(name)),
            None => format!("{id} takes {}, which is no seat", taken.id),
        },
        ChangeOutcome::GivesUp(given) => format!("{id} gives up {}", given.id),
        ChangeOutcome::KeyTerms(terms) => keys::sentence(fields, terms),
        ChangeOutcome::Keys(count) if fields.kind == ChangeKind::Added => {
            format!("stop revoking {count} key(s)")
        }
        ChangeOutcome::Keys(count) => format!("revoke {count} key(s)"),
        ChangeOutcome::Job(job) => format!("make agent {id} {}", quoted(job)),
        ChangeOutcome::RunsOn(RunsOn {
            product,
            model,
            effort,
        }) => {
            let model = model.as_ref().map_or(String::new(), |of| format!(" {of}"));
            let effort = effort
                .as_ref()
                .map_or(String::new(), |of| format!(" ({of})"));
            format!("run agent {id} on {product}{model}{effort}")
        }
        ChangeOutcome::WorkingSections(names) => {
            let names = names.join(", ");
            format!("change the working settings of team {id}: {names}")
        }
        ChangeOutcome::Runtime(runtime) => format!("run the teams of node {id} with {runtime}"),
        ChangeOutcome::SevenDayThreshold(percent) => {
            format!("set the 7-day threshold of node {id} to {percent}%")
        }
        ChangeOutcome::FundingReader(member) => {
            format!("let member {} read the funding of node {id}", member.id)
        }
        ChangeOutcome::FundingReaderKey(member) => {
            let member = &member.id;
            format!("pin another key of member {member} to read the funding of node {id}")
        }
        ChangeOutcome::NoFundingReader(member) => {
            format!("stop member {} reading the funding of node {id}", member.id)
        }
        ChangeOutcome::ProofKey(key) => format!("take key {key} for the proof of node {id}"),
        ChangeOutcome::NoProofKey(key) => {
            format!("no longer take key {key} for the proof of node {id}")
        }
        ChangeOutcome::NodeProof(mode) if fields.about == ChangeSubject::Node => {
            let mode = mode.name();
            format!("ask the teams of node {id} for the node's proof ({mode})")
        }
        ChangeOutcome::NodeProof(mode) => {
            format!("ask team {id} for its node's proof ({})", mode.name())
        }
        ChangeOutcome::NodeProofChanged(mode) => {
            format!(
                "change the node's proof asked of team {id} ({})",
                mode.name()
            )
        }
    }
}

/// The changes from `before` to `after` whose fields say less than their sentence and are not marked so, and those with
/// no mark at all. A value says the whole of its line, so none stands on a marked one.
fn unsaid(before: &OrgDefinition, after: &OrgDefinition) -> Vec<String> {
    let origin_of = |name: &str| {
        let node = after.nodes().iter().find(|node| node.label == name);
        node.map_or(name, |node| node.origin.as_str()).to_owned()
    };
    let is_unsaid = |one: &Change| match one.fields.says_all {
        Some(true) => sentence_of(&one.fields, &origin_of) != one.words,
        Some(false) => one.fields.became.is_some(),
        None => true,
    };
    all_changes(before, after)
        .iter()
        .filter(|one| is_unsaid(one))
        .map(|one| format!("{:?}: {:?}", one.words, one.fields))
        .collect()
}

/// An org with what the changes below need: a second member with a device, a seat, and a unit that is no team under
/// another.
fn base() -> Value {
    let mut base = definition();
    set(
        &mut base,
        "",
        "seats",
        &json!([{ "id": "designer", "label": "Designer" }]),
    );
    let people = base["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(10), "role": "member",
        "devices": [device(11, "Laptop")] }));
    let units = base["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "ops", "label": "Ops" }));
    base
}

fn device(seed: u8, label: &str) -> Value {
    json!({ "id": format!("device-{label}").to_lowercase(), "label": label, "publicKey": key(seed),
        "addedAt": "2026-12-01T00:00:00Z" })
}

/// The changes that only `base` can have, beside those of `property_tests`.
fn more_changes() -> Vec<(&'static str, &'static str, Value)> {
    let proof = |mode: &str| json!({ "mode": mode, "keys": [key(9)] });
    let reader = |member: &str, digit: &str| json!({ "member": member, "key": digit.repeat(32) });
    let other = "https://other.example";
    vec![
        ("", "seats", json!([])),
        ("/people/1", "publicKey", key(12)),
        ("/people/1", "kind", json!("node")),
        ("/people/1", "role", json!("answerer")),
        ("/people/1", "unit", json!("ops")),
        ("/people/1", "formerly", json!(["designer", "gone"])),
        ("/people/1", "devices", json!([device(13, "Laptop")])),
        ("/people/1", "devices", json!([device(14, "Phone")])),
        ("/units/0", "head", json!("scout")),
        ("/units/0", "addedBy", json!("scout")),
        ("/units/0", "parent", json!("ops")),
        ("/units/0/team", "node", json!(other)),
        ("/units/0/team", "talk", json!({ "custody": ["hardware"] })),
        ("/units/0/team", "participants", json!({ "scout": "scout" })),
        ("/units/1", "head", json!("bob")),
        ("/units/1", "parent", json!("ops")),
        ("/units/1", "addedBy", json!("scout")),
        (
            "/units/0/team",
            "workingSettings",
            json!({ "storyPoints": { "scale": [1, 2] }, "alerts": 1 }),
        ),
        ("/units/0/team", "workingSettings", json!({ "alerts": 2 })),
        (
            "/nodes/0",
            "funding",
            json!({ "sevenDayThreshold": 80, "readers": [reader("alice", "a"), reader("bob", "a")] }),
        ),
        (
            "/nodes/0",
            "funding",
            json!({ "sevenDayThreshold": 90, "readers": [reader("bob", "b")] }),
        ),
        (
            "/nodes/0",
            "proof",
            json!({ "mode": "warn", "keys": [key(18)] }),
        ),
        ("/nodes/0", "proof", proof("warn")),
        ("/nodes/0", "proof", proof("require")),
        ("/root", "publicKey", key(15)),
        ("/root", "pending", json!({ "publicKey": key(5) })),
        ("/root", "account", json!("bob")),
        ("/agents/0", "unit", json!("qa")),
        ("/agents/0", "job", json!("Tester")),
        ("/agents/0", "job", json!("Wri\nter")),
        ("/agents/0", "brief", json!("Look")),
        ("/agents/0", "runsOn", json!({ "product": "codex" })),
        (
            "/agents/0",
            "runsOn",
            json!({ "product": "codex", "effort": "high" }),
        ),
        (
            "/agents/0",
            "runsOn",
            json!({ "product": "claude-code", "model": "claude-opus-5-5", "effort": "low" }),
        ),
    ]
}

fn every_change_here() -> Vec<(&'static str, &'static str, Value)> {
    let all = changes().into_iter().chain(more_changes());
    all.chain(keys::changes())
        .chain(values::changes())
        .collect()
}

fn with(chosen: &[(&str, &str, Value)]) -> OrgDefinition {
    let mut next = base();
    for (at, field, value) in chosen {
        set(&mut next, at, field, value);
    }
    read(&next)
}

proptest! {
    #[test]
    fn a_sentence_is_written_from_its_fields_alone(
        from in subsequence(every_change_here(), 0..=every_change_here().len()),
        to in subsequence(every_change_here(), 0..=every_change_here().len())
    ) {
        let found = unsaid(&with(&from), &with(&to));
        prop_assert!(found.is_empty(), "the fields do not say:\n{}", found.join("\n"));
    }
}

/// Each change alone and taken back, so that none is left to chance.
#[test]
fn each_change_alone_is_said_by_its_fields_both_ways() {
    let before = with(&[]);
    for one in every_change_here() {
        let after = with(std::slice::from_ref(&one));
        for (from, to) in [(&before, &after), (&after, &before)] {
            // A notice is told apart as a removal by this word.
            for one in all_changes(from, to) {
                let is_removal = one.fields.kind == ChangeKind::Removed
                    && !matches!(
                        one.fields.about,
                        ChangeSubject::WeeklyBudget | ChangeSubject::RevokedKeys
                    );
                assert_eq!(
                    one.words.starts_with("remove "),
                    is_removal,
                    "{}",
                    one.words
                );
            }
        }
        let (made, taken_back) = (unsaid(&before, &after), unsaid(&after, &before));
        assert!(
            made.is_empty() && taken_back.is_empty(),
            "{one:?}: {made:?} {taken_back:?}"
        );
    }
}

/// Members, devices and units that come and go, the move to units, and a change no words name.
#[test]
fn what_is_added_removed_or_has_no_words_is_said_by_its_fields() {
    let before = with(&[]);
    let mut more = base();
    let people = more["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "carol", "label": "Carol", "account": "carol", "publicKey": key(16), "role": "answerer" }));
    people.push(json!({ "id": "host", "label": "Host", "account": "host", "publicKey": key(17), "role": "member", "kind": "node" }));
    let units = more["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "web", "label": "Web", "parent": "ops", "team": { "node": "https://host.example" } }));
    units.push(json!({ "id": "art", "label": "Art", "parent": "ops" }));
    let more = read(&more);
    assert_eq!(unsaid(&before, &more), [""; 0]);
    assert_eq!(unsaid(&more, &before), [""; 0]);

    let mut other = base();
    set(&mut other, "", "org", &json!("other"));
    let other = read(&other);
    let unnamed = super::every_change_with_fields(&before, &other);
    assert_eq!(unnamed.len(), 1, "{unnamed:?}");
    assert_eq!(
        sentence_of(&unnamed[0].1, &|name| name.to_owned()),
        UNNAMED_WORDS
    );
}
