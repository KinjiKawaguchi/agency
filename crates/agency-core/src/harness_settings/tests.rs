use super::*;
use crate::config::RuntimeCommand;
use agency_proto::clock;
use agency_proto::org::{Allocation, Custody, Person, Root, TeamPlace, TeamPlan};
use agency_proto::org_units::Agent;
use agency_proto::AccountKey;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn now() -> OffsetDateTime {
    clock::parse("2026-12-13T10:00:00Z").unwrap()
}

fn plan() -> TeamPlan {
    TeamPlan::new(
        Allocation {
            new_feature: 60,
            improvement: 20,
            maintenance: 10,
            debt: 10,
            incident: 0,
        },
        500,
    )
}

fn definition() -> OrgDefinition {
    let key = AccountKey::from_seed([1; 32]).public();
    let mut definition = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key.clone()),
        "2026-12-01T00:00:00Z".into(),
    )
    .with_agents(vec![Agent::new(id("planner"), "Planner", None)]);
    definition.people = vec![Person::new(id("bob"), "Bob", id("bob"), key)];
    definition
        .teams_mut()
        .push(TeamPlace::new(id("app"), "App", "https://alice.example").with_plan(Some(plan())));
    definition
}

fn hosted() -> HostedTeam {
    HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["scrum".into()]),
    )
    .with_people(
        [
            ("reviewer".to_owned(), id("bob")),
            ("dev".to_owned(), id("planner")),
            ("ghost".to_owned(), id("ghost")),
            ("board".to_owned(), id("bob")),
        ]
        .into(),
    )
}

fn answer(outcome: Outcome) -> Answer {
    Answer {
        version: 3,
        at: now(),
        outcome,
        settings: Some(settings_of(&hosted(), &definition()).unwrap()),
    }
}

#[test]
fn the_settings_name_the_owner_each_participant_the_org_has_by_kind_the_custody_and_the_plan() {
    let settings = settings_of(&hosted(), &definition()).unwrap();
    assert_eq!(settings.owner, id("alice"));
    // `ghost` names an id the org lacks, and `board` is a reserved name: neither is handed.
    assert_eq!(
        settings.participants,
        vec![
            SettingsParticipant {
                name: "dev".into(),
                kind: ParticipantKind::Agent,
                id: id("planner"),
            },
            SettingsParticipant {
                name: "reviewer".into(),
                kind: ParticipantKind::Member,
                id: id("bob"),
            },
        ]
    );
    assert_eq!(settings.talk_custody, vec![Custody::Hardware]);
    assert_eq!(settings.plan, Some(plan()));
}

#[test]
fn an_account_that_only_hosts_teams_is_handed_as_no_participant() {
    let mut definition = definition();
    let mut host = Person::new(
        id("host"),
        "Host",
        id("host"),
        AccountKey::from_seed([2; 32]).public(),
    );
    host.kind = Some(agency_proto::org_units::MemberKind::Node);
    definition.people.push(host);
    let hosted = hosted().with_people([("runner".to_owned(), id("host"))].into());
    let settings = settings_of(&hosted, &definition).unwrap();
    assert_eq!(settings.participants, vec![]);
}

#[test]
fn the_custody_is_the_definitions_and_this_nodes_own_is_never_read() {
    let browsers = hosted().with_talk_custody(vec![Custody::Hardware, Custody::Browser]);
    assert_eq!(
        settings_of(&browsers, &definition()).unwrap().talk_custody,
        vec![Custody::Hardware],
        "a definition that sets none gives the default, and a local setting never widens it"
    );
    let files = hosted().with_talk_custody(vec![Custody::File]);
    assert_eq!(
        settings_of(&files, &definition()).unwrap().talk_custody,
        vec![Custody::Hardware],
        "a wrong local setting is not read either"
    );
}

#[test]
fn applied_settings_are_handed_again_only_when_they_change() {
    let applied = answer(Outcome::Applied);
    let same = settings_of(&hosted(), &definition()).unwrap();
    assert!(!applied.is_due(Some(&same), now() + Duration::days(30)));
    let changed = TeamSettings { plan: None, ..same };
    assert!(applied.is_due(Some(&changed), now()));
    assert!(
        applied.is_due(None, now()),
        "settings that can no longer be worked out"
    );
}

#[test]
fn a_failure_is_handed_again_after_a_minute_a_refusal_after_half_an_hour_and_a_harness_without_the_op_after_five(
) {
    let same = settings_of(&hosted(), &definition()).unwrap();
    let cases = [(false, AFTER_FAILURE), (true, AFTER_REFUSAL)];
    for (is_refusal, wait) in cases {
        let failed = answer(Outcome::NotApplied {
            reason: "no".into(),
            is_refusal,
        });
        assert!(!failed.is_due(Some(&same), now() + wait - Duration::seconds(1)));
        assert!(failed.is_due(Some(&same), now() + wait));
    }
    let not_taken = answer(Outcome::NotTaken);
    assert!(!not_taken.is_due(Some(&same), now() + AFTER_NOT_TAKEN - Duration::seconds(1)));
    assert!(not_taken.is_due(Some(&same), now() + AFTER_NOT_TAKEN));
}

#[test]
fn settings_that_cannot_be_worked_out_are_tried_again_only_once_they_can() {
    let unworkable = Answer {
        settings: None,
        ..answer(Outcome::NotWorkedOut("wrong".into()))
    };
    assert!(!unworkable.is_due(None, now() + Duration::days(1)));
    let same = settings_of(&hosted(), &definition()).unwrap();
    assert!(unworkable.is_due(Some(&same), now()));
}

#[test]
fn a_reason_is_kept_printable_and_short() {
    let error = RuntimeError {
        status: 503,
        message: format!("bad\u{202e}{}", "x".repeat(1_000)),
    };
    let Outcome::NotApplied { reason, is_refusal } = not_applied(&error) else {
        panic!("not applied");
    };
    assert!(!is_refusal);
    assert!(reason.starts_with("bad?x"));
    assert_eq!(reason.chars().count(), MOST_REASON_CHARS);
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    fn outcome() -> impl Strategy<Value = Outcome> {
        prop_oneof![
            Just(Outcome::Applied),
            any::<bool>().prop_map(|is_refusal| Outcome::NotApplied {
                reason: "no".into(),
                is_refusal,
            }),
            Just(Outcome::NotTaken),
            Just(Outcome::NotWorkedOut("wrong".into())),
        ]
    }

    /// Settings that differ by their plan's budget, or none (`0`).
    fn settings(budget: u32) -> Option<TeamSettings> {
        (budget > 0).then(|| TeamSettings {
            plan: Some(TeamPlan::new(plan().allocation, budget)),
            ..settings_of(&hosted(), &definition()).unwrap()
        })
    }

    proptest! {
        /// Settings that changed are always handed, whatever the harness answered last and however soon; settings a
        /// harness applied are never handed again, however late.
        #[test]
        fn changed_settings_are_always_due_and_applied_ones_never(
            kept in 0u32..4,
            now_budget in 0u32..4,
            outcome in outcome(),
            seconds in 0i64..(7 * 24 * 3600),
        ) {
            let answer = Answer { settings: settings(kept), ..answer(outcome.clone()) };
            let later = now() + Duration::seconds(seconds);
            let is_due = answer.is_due(settings(now_budget).as_ref(), later);
            if kept != now_budget {
                prop_assert!(is_due);
            } else if outcome == Outcome::Applied {
                prop_assert!(!is_due);
            }
        }
    }
}
