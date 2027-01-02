//! Each change's fields: what was done, what it is about, and its id, name and member, beside the sentence.
use crate::change_words::every_change_with_fields;
use agency_proto::agent_settings::RunsOn;
use agency_proto::history::{
    ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange, KeyTerm, NamedId, RootStep,
};
use agency_proto::org::{Device, Person, Role, Root};
use agency_proto::org_nodes::OrgNode;
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::seat::Seat;
use agency_proto::unit_keys::Delegation;
use agency_proto::{AccountKey, Id, OrgDefinition, PublicKey, Timestamp};
use ChangeKind::{Added, Changed, Removed};
use ChangeSubject as About;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn device(seed: u8, label: &str) -> Device {
    let added_at = Timestamp::parse("2026-12-01T00:00:00Z").unwrap();
    Device::new(key(seed).device_id(), label.to_owned(), key(seed), added_at)
}

fn person(raw: &str, label: &str, seed: u8) -> Person {
    Person::new(id(raw), label, id(raw), key(seed))
}

/// acme written in units: a team `app` with the agent `lead`, the members alice (the root) and bob, and a seat dan.
fn before() -> OrgDefinition {
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key(1)),
        "2026-12-17T00:00:00Z".into(),
    );
    let mut body = agency_proto::org_units::lift(&body).unwrap();
    body.units_mut()
        .push(OrgUnit::new(id("app"), "App").with_team("https://one.example.com"));
    let mut bob = person("bob", "Bob", 2);
    bob.devices.push(device(3, "Laptop"));
    let mut body = body
        .with_people(vec![person("alice", "Alice", 1), bob])
        .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("app")))]);
    body.seats = vec![Seat::new(id("dan"), "Dan")];
    body
}

/// The version after `before` with `edit` made to it.
fn next(before: &OrgDefinition, edit: impl FnOnce(&mut OrgDefinition)) -> OrgDefinition {
    let mut after = before.clone();
    after.version += 1;
    edit(&mut after);
    after
}

fn fields(before: &OrgDefinition, after: &OrgDefinition) -> Vec<(String, HistoryChange)> {
    every_change_with_fields(before, after)
}

/// The fields of a line that say all that its sentence says.
fn one(kind: ChangeKind, about: ChangeSubject) -> HistoryChange {
    HistoryChange::new(kind, about).with_says_all(true)
}

fn said(words: impl Into<String>, fields: HistoryChange) -> (String, HistoryChange) {
    (words.into(), fields)
}

/// The fields of the sentence `words`, which must be among `all`.
fn assert_fields_of(all: &[(String, HistoryChange)], words: &str, expected: HistoryChange) {
    let found = all.iter().find(|(said, _)| said == words);
    assert_eq!(found.map(|(_, fields)| fields), Some(&expected), "{all:?}");
}

#[test]
fn members_their_devices_their_claims_and_seats_are_named_with_what_was_done() {
    let before = before();
    let after = next(&before, |body| {
        let bob = &mut body.people[1];
        bob.role = Role::Answerer;
        bob.devices[0].label = "Desk".into();
        bob.devices.push(device(4, "Phone"));
        bob.formerly = vec![id("dan")];
        body.people.push(person("carol", "Carol", 5));
        body.seats.clear();
    });
    let (laptop, phone) = (key(3).device_id(), key(4).device_id());
    let bob = |kind| one(kind, About::Member).with_id("bob").with_name("Bob");
    let of_bob = |kind, device: &Id, name: &str| {
        one(kind, About::Device)
            .with_id(device)
            .with_name(name)
            .with_member(id("bob"))
            .with_place("Bob")
    };
    assert_eq!(
        fields(&before, &after),
        [
            said(
                "make bob an answerer",
                bob(Changed).with_outcome(ChangeOutcome::Role(Role::Answerer))
            ),
            said(
                format!("rename device {laptop} of bob from \"Laptop\" to \"Desk\""),
                of_bob(Changed, &laptop, "Desk")
                    .with_was(ChangeOutcome::name("Laptop"))
                    .with_outcome(ChangeOutcome::name("Desk"))
            ),
            said(
                "add device \"Phone\" for bob",
                of_bob(Added, &phone, "Phone")
            ),
            said(
                format!("state no place where the key of device {phone} of bob is kept"),
                of_bob(Changed, &phone, "Phone")
                    .with_outcome(ChangeOutcome::Step(ChangeStep::NoCustody))
            ),
            said(
                "bob takes seat dan (\"Dan\")",
                bob(Changed)
                    .with_outcome(ChangeOutcome::Takes(NamedId::new(id("dan"), Some("Dan"))))
            ),
            said(
                "add member carol (\"Carol\")",
                one(Added, About::Member)
                    .with_id("carol")
                    .with_name("Carol")
            ),
            said(
                "remove seat dan",
                one(Removed, About::Seat).with_id("dan").with_name("Dan")
            ),
        ]
    );
}

#[test]
fn a_removed_member_and_device_are_named_as_the_version_before_named_them() {
    let before = before();
    let without_device = next(&before, |body| body.people[1].devices.clear());
    let laptop = key(3).device_id();
    assert_eq!(
        fields(&before, &without_device),
        [said(
            format!("remove device {laptop} of bob"),
            one(Removed, About::Device)
                .with_id(&laptop)
                .with_name("Laptop")
                .with_member(id("bob"))
                .with_place("Bob")
        )]
    );
    let without_bob = next(&before, |body| {
        body.people.truncate(1);
    });
    assert_eq!(
        fields(&before, &without_bob),
        [said(
            "remove member bob",
            one(Removed, About::Member).with_id("bob").with_name("Bob")
        )]
    );
}

/// The key of unit `app` for bob, with `agents` agents.
fn delegation(agents: u32) -> Delegation {
    Delegation {
        unit: id("app"),
        account: id("bob"),
        public_key: key(9),
        units: 1,
        agents,
    }
}

/// The words of `delegation(agents)`.
fn key_of_app(agents: &str) -> String {
    let code = key(9).pairing_code();
    format!("set the key of unit app for bob (pairing code {code}, at most 1 unit below it, at most {agents} in it)")
}

#[test]
fn what_the_root_sets_is_added_changed_and_removed() {
    let before = before();
    let set = next(&before, |body| {
        body.root.recovery = Some(key(6));
        body.root.sequencer = Some(key(7));
        body.root.delegations = vec![delegation(2)];
    });
    let again = next(&set, |body| {
        body.root.recovery = Some(key(8));
        body.root.sequencer = Some(key(10));
        body.root.delegations = vec![delegation(3)];
    });
    let cleared = next(&again, |body| {
        body.root.recovery = None;
        body.root.sequencer = None;
        body.root.delegations.clear();
    });
    let unit_key = |kind| one(kind, About::UnitKey).with_id("app").with_name("App");
    let held = |kind, agents| {
        let terms = vec![
            KeyTerm::Account(id("bob")),
            KeyTerm::PairingCode(key(9).pairing_code()),
            KeyTerm::MostUnits(1),
            KeyTerm::MostAgents(agents),
        ];
        let became = ChangeOutcome::KeyTerms(terms);
        unit_key(kind).with_member(id("bob")).with_outcome(became)
    };
    assert_eq!(
        fields(&before, &set),
        [
            said("add a recovery key", one(Added, About::RecoveryKey)),
            said("set the sequencer key", one(Added, About::SequencerKey)),
            said(key_of_app("2 agents"), held(Added, 2)),
        ]
    );
    assert_eq!(
        fields(&set, &again),
        [
            said("replace the recovery key", one(Changed, About::RecoveryKey)),
            said(
                "replace the sequencer key",
                one(Changed, About::SequencerKey)
            ),
            said(key_of_app("3 agents"), held(Changed, 3)),
        ]
    );
    assert_eq!(
        fields(&again, &cleared),
        [
            said("remove the recovery key", one(Removed, About::RecoveryKey)),
            said(
                "remove the sequencer key",
                one(Removed, About::SequencerKey)
            ),
            said("remove the key of unit app", unit_key(Removed)),
        ]
    );
}

#[test]
fn a_new_root_names_who_it_is_and_a_revoked_key_is_a_removal() {
    let before = before();
    let after = next(&before, |body| {
        body.root.public_key = key(11);
        body.root.account = id("bob");
        body.revoked = vec![key(1)];
    });
    let all = fields(&before, &after);
    assert_fields_of(
        &all,
        "move the root to a new key",
        one(Changed, About::Root).with_outcome(ChangeOutcome::Root(RootStep::NewKey)),
    );
    assert_fields_of(
        &all,
        "make bob the root",
        one(Changed, About::Root)
            .with_member(id("bob"))
            .with_name("Bob")
            .with_outcome(ChangeOutcome::Account(id("bob"))),
    );
    assert_fields_of(
        &all,
        "revoke 1 key(s)",
        one(Removed, About::RevokedKeys).with_outcome(ChangeOutcome::Keys(1)),
    );
}

#[test]
fn the_org_its_units_and_their_budgets() {
    let before = before();
    let set_amount = |body: &mut OrgDefinition, usd| {
        let app = body
            .units_mut()
            .iter_mut()
            .find(|unit| unit.id == id("app"))
            .unwrap();
        app.weekly_budget_usd = usd;
    };
    let set = next(&before, |body| {
        body.label = "Acme Inc".into();
        body.units_mut().push(OrgUnit::new(id("ops"), "Ops"));
        set_amount(body, Some(50));
    });
    let again = next(&set, |body| set_amount(body, Some(60)));
    let cleared = next(&again, |body| set_amount(body, None));
    let budget = |kind| {
        one(kind, About::WeeklyBudget)
            .with_id("app")
            .with_name("App")
    };
    let all = fields(&before, &set);
    let org = || one(Changed, About::Org).with_name("Acme Inc");
    assert_fields_of(
        &all,
        "rename the org from \"Acme\" to \"Acme Inc\"",
        org()
            .with_was(ChangeOutcome::name("Acme"))
            .with_outcome(ChangeOutcome::name("Acme Inc")),
    );
    assert_fields_of(
        &all,
        "add department ops (\"Ops\")",
        one(Added, About::Department)
            .with_id("ops")
            .with_name("Ops"),
    );
    assert_fields_of(
        &all,
        "set a weekly budget of 50 USD for unit app",
        budget(Added).with_outcome(ChangeOutcome::WeeklyBudgetUsd(50)),
    );
    assert_fields_of(
        &fields(&set, &again),
        "change the weekly budget of unit app from 50 to 60 USD",
        budget(Changed)
            .with_was(ChangeOutcome::WeeklyBudgetUsd(50))
            .with_outcome(ChangeOutcome::WeeklyBudgetUsd(60)),
    );
    assert_fields_of(
        &fields(&again, &cleared),
        "clear the weekly budget of unit app",
        budget(Removed),
    );
}

#[test]
fn nodes_and_the_settings_of_agents_and_teams() {
    let before = before();
    let origin = "https://two.example.com";
    let added = next(&before, |body| {
        *body = body.clone().with_nodes(vec![OrgNode::new(origin, "Two")]);
    });
    let node = |kind, name: &str| one(kind, About::Node).with_id(origin).with_name(name);
    assert_eq!(
        fields(&before, &added),
        [said(
            format!("add node {origin} (\"Two\")"),
            node(Added, "Two")
        )]
    );
    let renamed = next(&added, |body| {
        *body = body
            .clone()
            .with_nodes(vec![OrgNode::new(origin, "Second")]);
    });
    assert_eq!(
        fields(&added, &renamed),
        [said(
            format!("rename node {origin} from \"Two\" to \"Second\""),
            node(Changed, "Second")
                .with_was(ChangeOutcome::name("Two"))
                .with_outcome(ChangeOutcome::name("Second"))
        )]
    );
    let gone = next(&renamed, |body| *body = body.clone().with_nodes(vec![]));
    assert_eq!(
        fields(&renamed, &gone),
        [said(
            format!("remove node {origin}"),
            node(Removed, "Second")
        )]
    );

    let set = next(&before, |body| {
        let agents = body
            .agents()
            .iter()
            .cloned()
            .map(|agent| agent.with_runs_on(Some(RunsOn::new("claude-code"))))
            .collect();
        *body = body.clone().with_agents(agents);
        for unit in body
            .units_mut()
            .iter_mut()
            .filter(|one| one.id == id("app"))
        {
            *unit = unit.clone().with_practices(Some("review twice".into()));
        }
    });
    let all = fields(&before, &set);
    assert_fields_of(
        &all,
        "run agent lead on claude-code",
        one(Changed, About::Agent)
            .with_id("lead")
            .with_name("Lead")
            .with_outcome(ChangeOutcome::RunsOn(RunsOn::new("claude-code"))),
    );
    assert_fields_of(
        &all,
        "set the practices of team app",
        one(Changed, About::Team)
            .with_id("app")
            .with_name("App")
            .with_outcome(ChangeOutcome::Step(ChangeStep::PracticesGiven)),
    );
}
