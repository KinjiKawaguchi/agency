//! Who a team's requests are for: the one rule that says which of them a reader decides, and what a reader sees of a team.
use super::Replica;
use crate::config::HostedTeam;
use agency_proto::view::{AnswersFor, Request, WaitingOn};
use agency_proto::{Id, OrgDefinition, TeamView};

/// A person's name in a hosted team's runtime: their entry in `people`, or `owner` for the team's owner.
/// `None` when the team does not address them.
pub fn viewer_name(hosted: &HostedTeam, person: &Id) -> Option<String> {
    let mapped = hosted
        .people
        .iter()
        .find(|(_, id)| *id == person)
        .map(|(name, _)| name.clone());
    mapped.or_else(|| (&hosted.owner == person).then(|| "owner".to_owned()))
}

/// Who reads a team's requests, as this node knows them.
pub enum Reader<'a> {
    /// A team on this node: its hosted-team configuration maps runtime names to org people, seats, and
    /// external parties, which the org definition says who answers for.
    Hosted {
        hosted: &'a HostedTeam,
        person: &'a Id,
        definition: &'a OrgDefinition,
    },
    /// A team on another node: the reader's runtime name there and the seats and external parties they
    /// answer for there, as that node reported them.
    Remote {
        viewer: Option<&'a str>,
        answers_for: &'a [AnswersFor],
    },
    /// A team on another node that answered the last read with 404: that node runs no such team, so it refuses
    /// every decision for it, and no request of its last view is the reader's to answer.
    Unserved,
}

impl<'a> Reader<'a> {
    /// The reader of a team on another node, from the last replica of it.
    pub fn of_replica(replica: &'a Replica) -> Self {
        Self::remote(
            replica.viewer.as_deref(),
            &replica.answers_for,
            replica.is_not_found,
        )
    }

    /// The reader of a team on another node, from the parts of its replica: `is_not_found` is whether the last read
    /// ended in the team's node answering 404 (`Replica::is_not_found`).
    pub fn remote(
        viewer: Option<&'a str>,
        answers_for: &'a [AnswersFor],
        is_not_found: bool,
    ) -> Self {
        if is_not_found {
            return Reader::Unserved;
        }
        Reader::Remote {
            viewer,
            answers_for,
        }
    }

    /// The reader's runtime name on the team's node, which names who waits on them: none on a team that is not served.
    pub fn viewer_name(&self) -> Option<&'a str> {
        match self {
            Reader::Remote { viewer, .. } => *viewer,
            Reader::Hosted { .. } | Reader::Unserved => None,
        }
    }
}

/// The members who answer a request that is addressed to `addressee` on the team `hosted`: the member
/// itself; for a seat someone took, that member; for a seat, the members in its `relays`, or the team's owner
/// when it has none; for an external party, the members in its `relays`; for an agent or an account that only hosts
/// teams, the team's owner. A seat, an external party, an agent and a node account answer nothing themselves.
pub fn answerers<'a>(
    definition: &'a OrgDefinition,
    hosted: &'a HostedTeam,
    addressee: &'a Id,
) -> Vec<&'a Id> {
    if let Some(taker) = definition
        .people
        .iter()
        .find(|one| one.formerly.contains(addressee))
    {
        return vec![&taker.id];
    }
    if let Some(seat) = definition.seats.iter().find(|one| &one.id == addressee) {
        return if seat.relays.is_empty() {
            vec![&hosted.owner]
        } else {
            seat.relays.iter().collect()
        };
    }
    if let Some(external) = definition.externals.iter().find(|one| &one.id == addressee) {
        return external.relays.iter().collect();
    }
    // An agent and an account that only hosts teams sign no decision (they have no devices), so a request a
    // team's `people` addresses to one goes to the team's owner instead of to no one.
    if definition.signs_no_decision(addressee) {
        return vec![&hosted.owner];
    }
    vec![addressee]
}

/// The seat or external party a request is addressed to on the team `hosted`, with its id and its label;
/// `None` when it is addressed to a member.
pub fn addressed_party<'a>(
    definition: &'a OrgDefinition,
    hosted: &'a HostedTeam,
    to: Option<&str>,
) -> Option<(&'a Id, &'a str)> {
    let addressee = hosted.addressee(to);
    let seat = definition.seats.iter().find(|one| &one.id == addressee);
    let external = definition.externals.iter().find(|one| &one.id == addressee);
    seat.map(|one| (&one.id, one.label.as_str()))
        .or_else(|| external.map(|one| (&one.id, one.label.as_str())))
}

/// The seat or external party a request is addressed to on a team elsewhere, as the team's node said the
/// reader answers for it, with its id and label as `definition` has it. Only what this node's own definition
/// confirms is said: a seat or external party the org has and whose `relays` name the reader (or a seat with
/// none). `None` otherwise, when `to` names no party the reader answers for, or a seat the reader took. The
/// request may still be the reader's to answer (the team's node decides that); it is then said to be for no one.
pub fn remote_addressed_party<'a>(
    definition: &'a OrgDefinition,
    answers_for: &[AnswersFor],
    reader: &Id,
    to: Option<&str>,
) -> Option<(&'a Id, &'a str)> {
    let answered = answers_for
        .iter()
        .find(|one| Some(one.name.as_str()) == to)?;
    if is_taken_seat(definition, &answered.id) {
        return None;
    }
    // Only what this node's own definition says: a seat or external party of the org that the reader answers
    // for. A seat with no relays is answered by the team's owner, whom only the team's node knows.
    let seat = definition
        .seats
        .iter()
        .find(|one| one.id == answered.id)
        .filter(|one| one.relays.is_empty() || one.relays.contains(reader))
        .map(|one| (&one.id, one.label.as_str()));
    let external = || {
        definition
            .externals
            .iter()
            .find(|one| one.id == answered.id && one.relays.contains(reader))
            .map(|one| (&one.id, one.label.as_str()))
    };
    seat.or_else(external)
}

/// The one rule for which requests are the reader's to decide (docs/protocol.md, "Requests"): on a team
/// here, the reader answers the request when its addressee is the reader, or a seat or external party the
/// reader answers for (an absent or unmapped `to` goes to the team's owner); on a team elsewhere, `to` is
/// the reader's runtime name, or it is absent and that name is `owner`, or it is the name of a seat or
/// external party the team's node says the reader answers for. The team node's check of a decision
/// and every reader's list of their requests both go through it, so no one is shown a request they could
/// not answer, and no one answers one they cannot see.
pub fn is_addressed_to(reader: &Reader, request: &Request) -> bool {
    let to = request.to.as_deref();
    match reader {
        Reader::Hosted {
            hosted,
            person,
            definition,
        } => answerers(definition, hosted, hosted.addressee(to)).contains(person),
        Reader::Remote {
            viewer,
            answers_for,
        } => {
            let is_own = viewer.is_some_and(|viewer| to.unwrap_or("owner") == viewer);
            is_own || answers_for.iter().any(|one| Some(one.name.as_str()) == to)
        }
        Reader::Unserved => false,
    }
}

/// The ids of the requests in `view` that are the reader's to decide.
pub fn mine(view: &TeamView, reader: &Reader) -> Vec<String> {
    let requests = view.requests.iter();
    requests
        .filter(|request| is_addressed_to(reader, request))
        .map(|request| request.id.clone())
        .collect()
}

/// The people in `view` who can only continue once the viewer acts: their `waitingOn` names the viewer's
/// runtime name. Unlike a request's `to`, an unknown name is not the owner's, because `waitingOn` can name
/// anyone on the team, agents included. A viewer the team does not address has none.
pub fn waiting_on_viewer(view: &TeamView, viewer: Option<&str>) -> Vec<String> {
    let Some(viewer) = viewer else {
        return vec![];
    };
    let waiting = view.people.iter().filter(|person| {
        matches!(&person.waiting_on, Some(WaitingOn::Person { person: name }) if name == viewer)
    });
    waiting.map(|person| person.id.clone()).collect()
}

/// Whether `id` is a seat that a member took: it is no seat now, and is in that member's `formerly`.
fn is_taken_seat(definition: &OrgDefinition, id: &Id) -> bool {
    definition
        .people
        .iter()
        .any(|one| one.formerly.contains(id))
}

/// The seats and external parties of the org that the team's `people` name and that `person` answers for
/// on the team `hosted`, by the name the team's runtime knows each by. A seat the member took counts too: the
/// request to it is theirs, so the team's node keeps it in their list.
pub(super) fn answers_for(
    definition: &OrgDefinition,
    hosted: &HostedTeam,
    person: &Id,
) -> Vec<AnswersFor> {
    hosted
        .people
        .iter()
        .filter(|(_, id)| {
            let is_party = definition.seats.iter().any(|one| &one.id == *id)
                || definition.externals.iter().any(|one| &one.id == *id)
                || is_taken_seat(definition, id);
            is_party && answerers(definition, hosted, id).contains(&person)
        })
        .map(|(name, id)| AnswersFor {
            name: name.clone(),
            id: id.clone(),
        })
        .collect()
}

/// What an answerer reads of a team: only the requests addressed to them, which they need to answer,
/// and nothing of the team's people, work, or epics. A member reads it all.
pub fn answerer_view(
    view: TeamView,
    hosted: &HostedTeam,
    person: &Id,
    definition: &OrgDefinition,
) -> TeamView {
    let reader = Reader::Hosted {
        hosted,
        person,
        definition,
    };
    // Every field is named, so that a field added to the view has to be decided here before this compiles.
    let TeamView {
        org,
        team,
        label,
        generated_at,
        requests,
        ..
    } = view;
    TeamView {
        org,
        team,
        label,
        generated_at,
        requests: requests
            .into_iter()
            .filter(|request| is_addressed_to(&reader, request))
            .collect(),
        people: vec![],
        work: vec![],
        epics: vec![],
        needs_members: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::Timestamp;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn view(org: &str, team: &str) -> TeamView {
        let at = Timestamp::parse("2026-11-24T12:00:00Z").unwrap();
        TeamView {
            org: id(org),
            team: id(team),
            label: "App".into(),
            generated_at: at,
            people: vec![],
            requests: vec![],
            work: vec![],
            epics: vec![],
            needs_members: None,
        }
    }

    #[test]
    fn a_reader_who_is_not_a_member_is_not_told_what_the_team_needs() {
        use crate::config::RuntimeCommand;
        use agency_proto::needs::{NeedingIssue, NeedsMembers};
        let hosted = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        );
        let definition = definition_with(&["alice"]);
        let mut view = view("acme", "app");
        view.needs_members = Some(NeedsMembers {
            since: Timestamp::parse("2026-11-23T08:00:00Z").unwrap(),
            issues: vec![NeedingIssue {
                reference: "app#9".to_owned(),
                priority: None,
                waited_hours: 30,
            }],
        });
        let seen = answerer_view(view, &hosted, &id("bob"), &definition);
        assert_eq!(seen.needs_members, None);
    }

    #[test]
    fn viewers_are_named_by_the_people_map_then_as_owner() {
        use crate::config::RuntimeCommand;
        let hosted = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        )
        .with_people([("reviewer".to_owned(), id("bob"))].into());
        assert_eq!(viewer_name(&hosted, &id("alice")).as_deref(), Some("owner"));
        assert_eq!(
            viewer_name(&hosted, &id("bob")).as_deref(),
            Some("reviewer")
        );
        assert_eq!(viewer_name(&hosted, &id("carol")), None);
        let renamed = hosted.with_people([("kin".to_owned(), id("alice"))].into());
        assert_eq!(
            viewer_name(&renamed, &id("alice")).as_deref(),
            Some("kin"),
            "a mapped name wins over owner"
        );
    }

    fn request(to: Option<&str>) -> Request {
        use agency_proto::view::{AnswerWith, RequestKind};
        Request {
            id: "r-1".into(),
            kind: RequestKind::Question,
            title: "Make a key?".into(),
            context: String::new(),
            document: None,
            from: "lead".into(),
            to: to.map(str::to_owned),
            created_at: Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
            issue: None,
            blocks: vec![],
            options: vec![],
            thread: None,
            explanation: None,
            answer_with: AnswerWith {
                kind: agency_proto::EnvelopeKind::Answer,
                target: "r-1".into(),
            },
            waiting: None,
            via: None,
        }
    }

    fn person(id: &str, waiting_on: Option<WaitingOn>) -> agency_proto::view::PersonStatus {
        use agency_proto::view::{PersonKind, PersonRole, PersonState, PersonStatus};
        PersonStatus {
            id: id.into(),
            label: id.into(),
            kind: PersonKind::Agent,
            role: PersonRole::Member,
            state: PersonState::Working,
            since: None,
            waiting_on,
            status: String::new(),
            holding: vec![],
            talk_with: None,
        }
    }

    #[test]
    fn people_wait_on_the_viewer_only_by_the_viewers_own_name() {
        let on = |name: &str| {
            Some(WaitingOn::Person {
                person: name.into(),
            })
        };
        let team = TeamView {
            people: vec![
                person("backend", on("owner")),
                person("frontend", on("reviewer")),
                person("tester", on("backend")),
                person("writer", Some(WaitingOn::Lead)),
                person("lead", None),
            ],
            ..view("acme", "app")
        };
        assert_eq!(waiting_on_viewer(&team, Some("owner")), vec!["backend"]);
        assert_eq!(waiting_on_viewer(&team, Some("reviewer")), vec!["frontend"]);
        assert!(
            waiting_on_viewer(&team, None).is_empty(),
            "a viewer the team does not address"
        );
    }

    #[test]
    fn a_team_that_is_not_served_has_no_request_that_is_mine_and_no_one_waiting_on_the_viewer() {
        let on_reviewer = Some(WaitingOn::Person {
            person: "reviewer".into(),
        });
        let team = TeamView {
            requests: vec![request(Some("reviewer")), request(None)],
            people: vec![person("frontend", on_reviewer)],
            ..view("acme", "app")
        };
        let served = Reader::remote(Some("reviewer"), &[], false);
        assert_eq!(
            mine(&team, &served),
            vec!["r-1"],
            "a served team's request is its addressee's"
        );
        assert_eq!(
            waiting_on_viewer(&team, served.viewer_name()),
            vec!["frontend"]
        );

        let not_served = Reader::remote(Some("reviewer"), &[], true);
        assert!(
            mine(&team, &not_served).is_empty(),
            "its node refuses every answer"
        );
        assert!(waiting_on_viewer(&team, not_served.viewer_name()).is_empty());
    }

    #[test]
    fn the_reader_of_a_replica_is_not_served_exactly_when_its_last_read_was_a_404() {
        let served = Replica {
            viewer: Some("reviewer".into()),
            ..Replica::default()
        };
        let not_found = Replica {
            is_not_found: true,
            ..served.clone()
        };
        assert!(matches!(Reader::of_replica(&served), Reader::Remote { .. }));
        assert!(matches!(Reader::of_replica(&not_found), Reader::Unserved));
    }

    #[test]
    fn a_request_is_mine_by_one_rule() {
        use crate::config::RuntimeCommand;
        let hosted = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        )
        .with_people([("reviewer".to_owned(), id("bob"))].into());
        let (alice, bob) = (id("alice"), id("bob"));
        let definition = definition_with(&["alice", "bob"]);
        let here = |person| Reader::Hosted {
            hosted: &hosted,
            person,
            definition: &definition,
        };
        let cases = [
            ("absent to: the owner's", here(&alice), None, true),
            ("absent to: not the reviewer's", here(&bob), None, false),
            ("a mapped name", here(&bob), Some("reviewer"), true),
            (
                "an unmapped name: the owner's",
                here(&alice),
                Some("someone"),
                true,
            ),
            (
                "an unmapped name: not the reviewer's",
                here(&bob),
                Some("someone"),
                false,
            ),
        ];
        for (name, reader, to, expected) in cases {
            assert_eq!(is_addressed_to(&reader, &request(to)), expected, "{name}");
        }
        let elsewhere = |viewer| Reader::Remote {
            viewer,
            answers_for: &[],
        };
        let cases = [
            (
                "their name",
                elsewhere(Some("reviewer")),
                Some("reviewer"),
                true,
            ),
            (
                "another name",
                elsewhere(Some("reviewer")),
                Some("lead"),
                false,
            ),
            ("absent to, as owner", elsewhere(Some("owner")), None, true),
            (
                "absent to, as reviewer",
                elsewhere(Some("reviewer")),
                None,
                false,
            ),
            ("not addressed by the team", elsewhere(None), None, false),
        ];
        for (name, reader, to, expected) in cases {
            assert_eq!(is_addressed_to(&reader, &request(to)), expected, "{name}");
        }
        let answers_for = [AnswersFor {
            name: "finance".into(),
            id: id("carol"),
        }];
        let answering = |viewer| Reader::Remote {
            viewer,
            answers_for: &answers_for,
        };
        let cases = [
            (
                "a seat they answer for, with a name",
                answering(Some("reviewer")),
                Some("finance"),
                true,
            ),
            (
                "a seat they answer for, without a name in the team",
                answering(None),
                Some("finance"),
                true,
            ),
            (
                "a seat they do not answer for",
                answering(Some("reviewer")),
                Some("tax"),
                false,
            ),
            (
                "their own name still",
                answering(Some("reviewer")),
                Some("reviewer"),
                true,
            ),
            (
                "absent to goes to the owner, not to a seat",
                answering(None),
                None,
                false,
            ),
        ];
        for (name, reader, to, expected) in cases {
            assert_eq!(is_addressed_to(&reader, &request(to)), expected, "{name}");
        }
    }

    /// An org of these members, with no seats or external parties yet.
    fn definition_with(members: &[&str]) -> OrgDefinition {
        use agency_proto::org::{Person, Root};
        use agency_proto::AccountKey;
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let people: Vec<Person> = members
            .iter()
            .enumerate()
            .map(|(n, raw)| {
                Person::new(
                    id(raw),
                    raw.to_uppercase(),
                    id(raw),
                    AccountKey::from_seed([10 + n as u8; 32]).public(),
                )
            })
            .collect();
        OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-24T12:00:00Z".into(),
        )
        .with_people(people)
    }

    #[test]
    fn a_request_for_a_seat_or_an_external_party_is_the_members_who_answer_for_them() {
        use crate::config::RuntimeCommand;
        use agency_proto::seat::{External, Seat};
        let hosted = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        )
        .with_people(
            [
                ("reviewer", "bob"),
                ("finance", "carol"),
                ("tax", "dan"),
                ("counsel", "erin"),
                ("typo", "zed"),
            ]
            .map(|(name, member)| (name.to_owned(), id(member)))
            .into(),
        );
        let mut definition = definition_with(&["alice", "bob", "cara"]);
        let seat = |raw: &str, relays: &[&str]| {
            Seat::new(id(raw), format!("{raw} (seat)"))
                .with_relays(relays.iter().map(|one| id(one)).collect())
        };
        definition.seats = vec![seat("carol", &["bob"]), seat("dan", &[])];
        definition.externals = vec![External {
            id: id("erin"),
            label: "Erin (outside counsel)".into(),
            ask_about: vec![],
            relays: vec![id("alice"), id("cara")],
            added_by: None,
        }];
        let reads = |person: &str, to: Option<&str>| {
            let person = id(person);
            let reader = Reader::Hosted {
                hosted: &hosted,
                person: &person,
                definition: &definition,
            };
            is_addressed_to(&reader, &request(to))
        };
        // A seat with someone to answer for it: those members, and not the owner.
        assert!(reads("bob", Some("finance")));
        assert!(!reads("alice", Some("finance")) && !reads("cara", Some("finance")));
        // A seat with none: the team's owner.
        assert!(reads("alice", Some("tax")));
        assert!(!reads("bob", Some("tax")));
        // An external party: each of the members named, in any order, and no one else.
        assert!(reads("alice", Some("counsel")) && reads("cara", Some("counsel")));
        assert!(!reads("bob", Some("counsel")));
        // A member addressed directly, and a name that names no one, are what they were.
        assert!(reads("bob", Some("reviewer")) && !reads("alice", Some("reviewer")));
        assert!(reads("alice", None) && reads("alice", Some("unmapped")));
        assert!(
            !reads("alice", Some("typo")) && !reads("bob", Some("typo")),
            "an id that is nothing"
        );

        let party = |to: Option<&str>| {
            addressed_party(&definition, &hosted, to)
                .map(|(id, label)| (id.to_string(), label.to_owned()))
        };
        assert_eq!(
            party(Some("finance")),
            Some(("carol".into(), "carol (seat)".into()))
        );
        assert_eq!(party(Some("counsel")).map(|one| one.0), Some("erin".into()));
        assert_eq!(party(Some("reviewer")), None, "a member is not a party");
        assert_eq!(party(None), None, "the owner is a member");
    }
}
