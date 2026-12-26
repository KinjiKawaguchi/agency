//! Who may send words to the team's agents in a decision (agency#3526), over every envelope kind, payload, signing
//! custody and team setting.
//!
//! Proved: an `answer` or a `judge` whose text has anything in it is taken only from a device of a custody the team
//! takes messages from, and is refused otherwise with exactly a message's words (`refusal::CUSTODY`, or
//! `refusal::TAKES_NONE` and why, while the team's setting is wrong); every other envelope (an answer or a judgement with
//! empty text, which only picks an option, a `prioritize`, a `createTicket`) is taken whatever the custody and the
//! setting.
//! Assumed: the custody given is the signing device's as the definition lists it (`accept_envelope_for` reads it from
//! the device whose signature it checked), and the team's setting is read by `HostedTeam::talk_custody`, which the
//! talk check's own tests pin.
use agency_core::answer_custody::{check, needs_talk_custody};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::conversations::refusal;
use agency_core::ErrorKind;
use agency_proto::org::{OrgDefinition, Root};
use agency_proto::{AccountKey, Custody, Envelope, EnvelopeId, EnvelopeKind, Id, Payload};
use proptest::prelude::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn org() -> OrgDefinition {
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), AccountKey::from_seed([1; 32]).public()),
        "2026-12-01T12:00:00Z".into(),
    )
}

/// The team as this node sets it: nothing (hardware only), or a list, which may be one the node takes no message under.
fn team(setting: Option<Vec<Custody>>) -> HostedTeam {
    let team = HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["/usr/bin/scrum".into()]),
    );
    match setting {
        Some(custody) => team.with_talk_custody(custody),
        None => team,
    }
}

fn envelope(kind: EnvelopeKind, text: String, choice: Option<String>) -> Envelope {
    Envelope {
        id: EnvelopeId::from_bytes([7; 16]),
        kind,
        org: id("acme"),
        team: id("app"),
        target: "r-1".into(),
        payload: Payload {
            text,
            choice,
            seen: None,
        },
        account: id("alice"),
        at: "2026-12-01T12:00:00Z".into(),
    }
}

fn kinds() -> impl Strategy<Value = EnvelopeKind> {
    prop_oneof![
        Just(EnvelopeKind::Answer),
        Just(EnvelopeKind::Judge),
        Just(EnvelopeKind::Prioritize),
        Just(EnvelopeKind::CreateTicket),
    ]
}

fn custodies() -> impl Strategy<Value = Custody> {
    prop_oneof![
        Just(Custody::Hardware),
        Just(Custody::Browser),
        Just(Custody::File)
    ]
}

/// Every list a node's own setting could hold, the wrong ones included: none, or up to three custodies in any order.
fn settings() -> impl Strategy<Value = Option<Vec<Custody>>> {
    proptest::option::of(proptest::collection::vec(custodies(), 0..=3))
}

proptest! {
    #[test]
    fn only_an_answer_or_a_judgement_in_words_follows_the_teams_custody(
        kind in kinds(),
        text in prop_oneof![Just(String::new()), Just(" ".to_owned()), "\\PC{1,40}"],
        choice in proptest::option::of("[a-z]{1,8}"),
        custody in custodies(),
        setting in settings(),
    ) {
        let hosted = team(setting);
        let envelope = envelope(kind, text.clone(), choice);
        let in_words = matches!(kind, EnvelopeKind::Answer | EnvelopeKind::Judge) && !text.is_empty();
        prop_assert_eq!(needs_talk_custody(&envelope), in_words);
        let outcome = check(&hosted, &org(), &envelope, custody);
        if !in_words {
            prop_assert!(outcome.is_ok(), "{:?}", outcome);
            return Ok(());
        }
        // Who may answer in words is the definition's: this node's own `talk` is never read (agency#2824).
        match hosted.talk_custody(Some(&org())) {
            Ok(taken) if taken.contains(&custody) => prop_assert!(outcome.is_ok(), "{:?}", outcome),
            Ok(_) => {
                let refused = outcome.unwrap_err();
                prop_assert_eq!(refused.kind, ErrorKind::Forbidden);
                prop_assert_eq!(refused.message, refusal::CUSTODY);
            }
            Err(why) => {
                let refused = outcome.unwrap_err();
                prop_assert_eq!(refused.kind, ErrorKind::Forbidden);
                prop_assert_eq!(refused.message, format!("{}: {why}", refusal::TAKES_NONE));
            }
        }
    }

    #[test]
    fn a_file_key_never_answers_in_words(
        text in "\\PC{1,40}",
        choice in proptest::option::of("[a-z]{1,8}"),
        setting in settings(),
    ) {
        let envelope = envelope(EnvelopeKind::Answer, text, choice);
        prop_assert!(check(&team(setting), &org(), &envelope, Custody::File).is_err());
    }
}
