//! The Client API's reads of the account's conversations (docs/protocol.md, "Messages to agents"): the agents it may
//! talk to, and one conversation. The home node works them out from what it keeps, and a screen draws them. A team's
//! words come from its runtime and its node, so every label passes through `printable` (RED-67); a message's words are
//! this node's own records of what its member signed, never the team node's (RED-73).
use super::last_line::last_line;
use super::reads::{count, id_of, new_replies, unread_of, ConversationReads};
use super::search::Needle;
use super::{gone, refusal, ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::views::{self, Replica};
use crate::waits_on;
use agency_proto::conversation_answers::{
    Conversation, ConversationItem, ConversationList, LastEntry, LastEntryKind, TalkableAgent,
    UnreadTeam,
};
use agency_proto::org::{printable, TeamPlace};
use agency_proto::refusal::RefusalCode;
use agency_proto::view::AgentParty;
use agency_proto::view::PersonStatus;
use agency_proto::waits_on::WaitsOn;
use agency_proto::OrgDefinition;
use agency_proto::{clock, Custody, EnvelopeId, Id, Timestamp};

/// What a team gives the account's reads.
enum TeamRead {
    /// The account does not own the team: it is no place to write.
    NotOwned,
    /// Its agents could not be read now (the runtime failed, or the team's node was not read yet).
    Unread,
    Read(TeamAgents),
}

/// What a team the account owns gives: its participants, the custodies it takes messages from, and which participants
/// are agents of the org (as this node's definition lists them).
struct TeamAgents {
    people: Vec<PersonStatus>,
    takes: Vec<Custody>,
    parties: Vec<AgentParty>,
}

/// How long the list waits for each team's runtime. The teams are read at once, so a runtime that does not answer holds
/// the list this long, never longer, and is listed as unavailable now.
pub const LIST_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// What the team gives the account, waiting for its runtime at most `wait` when there is one.
async fn team_read(
    node: &Node,
    definition: &OrgDefinition,
    me: &Id,
    place: &TeamPlace,
    wait: Option<std::time::Duration>,
) -> TeamRead {
    let org = &definition.org;
    if let Some(hosted) = node.hosted(org, &place.id) {
        if &hosted.owner != me {
            return TeamRead::NotOwned;
        }
        let takes = hosted.talk_custody(Some(definition)).unwrap_or_default();
        let view = match wait {
            Some(wait) => views::runtime_view_within(node, &hosted, wait).await,
            None => views::runtime_view(node, &hosted).await,
        };
        return match view {
            Ok(view) => TeamRead::Read(TeamAgents {
                parties: views::join_hosted(definition, &hosted, &view.people).said(),
                people: view.people,
                takes,
            }),
            Err(_) => TeamRead::Unread,
        };
    }
    match node.store().load_replica(org, &place.id) {
        Ok(Some(Replica {
            view: Some(view),
            may_message: true,
            takes_custody,
            agent_parties,
            person_parties,
            ..
        })) => TeamRead::Read(TeamAgents {
            parties: views::join_replica(
                definition,
                &place.id,
                &view.people,
                &agent_parties,
                &person_parties,
            )
            .said(),
            people: view.people,
            takes: takes_custody,
        }),
        Ok(Some(Replica { view: Some(_), .. })) => TeamRead::NotOwned,
        _ => TeamRead::Unread,
    }
}

/// The agents the account may talk to in every team it owns, newest conversation first, and the teams it could not read
/// now (a runtime that did not answer within `LIST_WAIT` among them).
pub async fn conversation_list(node: &Node) -> Result<ConversationList> {
    listed(node, None).await
}

/// What a row of the list is given beyond the conversation's own records.
struct Notes<'a> {
    /// The account's read marks; none when the node keeps no marks yet.
    reads: Option<&'a ConversationReads>,
    /// The words of a search: each agent is then given the newest entry that holds them.
    needle: Option<&'a Needle>,
}

/// The list, or with a `needle` the agents of it whose name, team or entries hold the words. The teams a search could not
/// read stay in `unavailable`, and the agents a card on the chart links to are those of the whole list, so that a
/// search names the same `orgAgent` as the list does.
pub(super) async fn listed(node: &Node, needle: Option<&Needle>) -> Result<ConversationList> {
    let account = node.account();
    let all_reads = node.store().conversation_reads()?;
    let notes = Notes {
        reads: all_reads.as_ref(),
        needle,
    };
    let docs = node.store().read_orgs()?;
    let places: Vec<(&OrgDefinition, Id, TeamPlace)> = docs
        .iter()
        .filter_map(|doc| {
            let me = doc.body.member(&account)?.id.clone();
            Some((&doc.body, me))
        })
        .flat_map(|(definition, me)| {
            definition
                .teams()
                .map(move |place| (definition, me.clone(), place))
        })
        .collect();
    let reads =
        futures_util::future::join_all(places.iter().map(|(definition, me, place)| {
            team_read(node, definition, me, place, Some(LIST_WAIT))
        }))
        .await;
    let (mut agents, mut unavailable) = (vec![], vec![]);
    for ((definition, me, place), read) in places.iter().zip(reads) {
        let org = &definition.org;
        match read {
            TeamRead::NotOwned => {}
            TeamRead::Unread => unavailable.push(UnreadTeam {
                org: org.clone(),
                team: place.id.clone(),
            }),
            TeamRead::Read(team) => {
                let records = node.store().conversation(org, &place.id)?;
                agents.extend(agents_of(org, place, me, &team, &records, &notes));
            }
        }
    }
    let mut agents = without_shared_org_agents(agents);
    agents.sort_by_key(|agent| {
        std::cmp::Reverse(
            agent
                .last
                .as_ref()
                .and_then(|last| clock::parse(last.at.as_str())),
        )
    });
    if let Some(needle) = needle {
        agents.retain(|agent| {
            agent.hit.is_some() || needle.matches(&agent.label) || needle.matches(&agent.team_label)
        });
    }
    Ok(ConversationList {
        agents,
        unavailable,
    })
}

fn agents_of(
    org: &Id,
    place: &TeamPlace,
    me: &Id,
    team: &TeamAgents,
    records: &[ConversationRecord],
    notes: &Notes,
) -> Vec<TalkableAgent> {
    team.people
        .iter()
        .filter_map(|person| {
            let talk_with = person.talk_target()?.to_owned();
            let theirs = of_conversation(records, me, &talk_with);
            Some(TalkableAgent {
                org: org.clone(),
                team: place.id.clone(),
                team_label: printable(&place.label),
                label: printable(&person.label),
                state: Some(person.state),
                org_agent: team
                    .parties
                    .iter()
                    .find(|party| party.name == person.id)
                    .map(|party| party.id.clone()),
                last: last_entry(&theirs),
                is_awaiting_reply: is_awaiting_reply(&theirs),
                unread: notes
                    .reads
                    .map(|reads| unread_of(reads, org, &place.id, &talk_with, &theirs)),
                hit: notes.needle.and_then(|needle| needle.hit_in(&theirs)),
                takes_custody: team.takes.clone(),
                talk_with,
            })
        })
        .collect()
}

/// The agents with no `orgAgent` where two of them name the same agent of an org: a card on the chart then links to
/// neither, rather than to one picked from the claims (RED-80).
fn without_shared_org_agents(agents: Vec<TalkableAgent>) -> Vec<TalkableAgent> {
    let claims = |org: &Id, named: &Id| {
        agents
            .iter()
            .filter(|agent| &agent.org == org && agent.org_agent.as_ref() == Some(named))
            .count()
    };
    let shared: Vec<(Id, Id)> = agents
        .iter()
        .filter_map(|agent| Some((agent.org.clone(), agent.org_agent.clone()?)))
        .filter(|(org, named)| claims(org, named) > 1)
        .collect();
    agents
        .into_iter()
        .map(|agent| {
            let is_shared = agent
                .org_agent
                .as_ref()
                .is_some_and(|named| shared.contains(&(agent.org.clone(), named.clone())));
            if is_shared {
                TalkableAgent {
                    org_agent: None,
                    ..agent
                }
            } else {
                agent
            }
        })
        .collect()
}

/// The records of one conversation, in the order they were kept (the order they were written and came).
pub(super) fn of_conversation<'a>(
    records: &'a [ConversationRecord],
    me: &Id,
    talk_with: &str,
) -> Vec<&'a ConversationRecord> {
    records
        .iter()
        .filter(|record| &record.member == me && record.participant == talk_with)
        .collect()
}

fn last_entry(records: &[&ConversationRecord]) -> Option<LastEntry> {
    let last = records.last()?;
    let kind = match last.entry {
        RecordEntry::Message { .. } => LastEntryKind::Message,
        RecordEntry::Reply { .. } => LastEntryKind::Reply,
        RecordEntry::Held { .. } => LastEntryKind::Held,
    };
    let text = match &last.entry {
        RecordEntry::Message { text, .. } | RecordEntry::Reply { text, .. } => last_line(text),
        RecordEntry::Held { .. } => None,
    };
    let state = match &last.entry {
        RecordEntry::Message { state, .. } => Some(wire_state(*state)),
        RecordEntry::Reply { .. } | RecordEntry::Held { .. } => None,
    };
    Some(LastEntry {
        at: Timestamp::parse(&last.at).ok()?,
        kind,
        text,
        state,
    })
}

/// A message that waits or was delivered, with no answer kept after it: a held reply ends the wait only once its
/// messages take no more answers (`ends_the_wait`).
fn is_awaiting_reply(records: &[&ConversationRecord]) -> bool {
    let last_message = records
        .iter()
        .rposition(|record| super::answered::is_waiting(record));
    let last_reply = records
        .iter()
        .rposition(|record| super::ends_the_wait(records.iter().copied(), &record.entry));
    last_message.is_some_and(|message| last_reply.is_none_or(|reply| reply < message))
}

/// One conversation of the account, oldest entry first. Owner only (403 otherwise); an agent the team does not offer and
/// that the account never wrote to is not found, with a code when it or its team has left the org (`gone`).
pub async fn conversation(
    node: &Node,
    org: &Id,
    team: &Id,
    talk_with: &str,
) -> Result<Conversation> {
    const UNKNOWN: &str = "no such conversation";
    let unknown = || Error::not_found(UNKNOWN);
    let doc = gone::definition(node, org, UNKNOWN)?;
    let me = &doc.body.member(&node.account()).ok_or_else(unknown)?.id;
    let place = gone::place(node, &doc.body, team, UNKNOWN)?;
    let people = conversation_people(team_read(node, &doc.body, me, &place, None).await)?;
    let agent = people
        .iter()
        .flatten()
        .find(|person| person.talk_target() == Some(talk_with));
    let is_gone = || {
        let is_offered = people.is_some().then_some(agent.is_some());
        gone::is_agent_gone(node, &doc.body, team, talk_with, is_offered)
    };
    let records = node.store().conversation(org, team)?;
    let theirs = of_conversation(&records, me, talk_with);
    if agent.is_none() && theirs.is_empty() {
        return Err(if is_gone() {
            unknown().with_code(RefusalCode::AgentGone)
        } else {
            unknown()
        });
    }
    let is_agent_gone = theirs.iter().any(|record| found_no_agent(record)) && is_gone();
    let (unread, first_unread) = unread_summary(node, org, team, talk_with, &theirs);
    let read_at = node.store().conversation_marks(org, team)?.read_at;
    let team_node = waits_on::team_node(node, org, team);
    let now = node.now();
    Ok(Conversation {
        org: org.clone(),
        team: team.clone(),
        team_label: printable(&place.label),
        talk_with: talk_with.to_owned(),
        label: printable(agent.map_or(talk_with, |person| person.label.as_str())),
        state: agent.map(|person| person.state),
        read_at: read_at.and_then(|at| Timestamp::parse(&at).ok()),
        is_awaiting_reply: is_awaiting_reply(&theirs),
        has_stopped_asking: super::has_stopped_asking(&theirs),
        unread,
        first_unread,
        entries: items_of(&theirs, is_agent_gone, &|record| {
            waits_on::of_message(&team_node, record, now)
        }),
    })
}

fn conversation_people(read: TeamRead) -> Result<Option<Vec<PersonStatus>>> {
    match read {
        TeamRead::NotOwned => Err(Error::new(
            ErrorKind::Forbidden,
            "only the owner of this team writes to its agents",
        )),
        TeamRead::Unread => Ok(None),
        TeamRead::Read(team) => Ok(Some(team.people)),
    }
}

/// A conversation can be read even when its read marks cannot.
fn unread_summary(
    node: &Node,
    org: &Id,
    team: &Id,
    talk_with: &str,
    theirs: &[&ConversationRecord],
) -> (Option<u32>, Option<String>) {
    let new = node
        .store()
        .conversation_reads()
        .ok()
        .flatten()
        .map(|reads| new_replies(&reads, org, team, talk_with, theirs));
    let first = new
        .as_deref()
        .and_then(|new| new.first())
        .map(|record| id_of(&record.entry).to_owned());
    (new.as_deref().map(count), first)
}

/// Whether `record` is a message that was refused because the team had no such agent.
fn found_no_agent(record: &ConversationRecord) -> bool {
    matches!(
        &record.entry,
        RecordEntry::Message { state: MessageState::Refused, reason: Some(reason), .. }
            if reason == refusal::NO_AGENT
    )
}

/// The entries a client reads of one conversation, oldest first: each with the entries before it, and with whether the
/// agent has left the org.
fn items_of(
    theirs: &[&ConversationRecord],
    is_agent_gone: bool,
    waits_on: &dyn Fn(&ConversationRecord) -> Option<WaitsOn>,
) -> Vec<ConversationItem> {
    theirs
        .iter()
        .enumerate()
        .filter_map(|(at, record)| {
            let code = (is_agent_gone && found_no_agent(record)).then_some(RefusalCode::AgentGone);
            item_of(record, &theirs[..at], code, waits_on)
        })
        .collect()
}

/// Whether a reply answers a message that a held reply `earlier` in its conversation answered: it was written again.
fn is_written_again(in_reply_to: &[EnvelopeId], earlier: &[&ConversationRecord]) -> bool {
    earlier.iter().any(|record| {
        matches!(&record.entry, RecordEntry::Held { in_reply_to: held, .. }
            if held.iter().any(|id| in_reply_to.contains(id)))
    })
}

/// The entry a client reads of `record`, with the entries `earlier` in its conversation, and for a message the `code`
/// that says why sending it again would change nothing.
fn item_of(
    record: &ConversationRecord,
    earlier: &[&ConversationRecord],
    code: Option<RefusalCode>,
    waits_on: &dyn Fn(&ConversationRecord) -> Option<WaitsOn>,
) -> Option<ConversationItem> {
    let at = Timestamp::parse(&record.at).ok()?;
    Some(match &record.entry {
        RecordEntry::Message {
            id,
            text,
            state,
            reason,
            ..
        } => ConversationItem::Message {
            id: id.clone(),
            at,
            text: text.clone(),
            state: wire_state(*state),
            reason: reason.clone(),
            code: code.map(|code| code.as_str().to_owned()),
            waits_on: (*state == MessageState::Queued)
                .then(|| waits_on(record))
                .flatten(),
        },
        RecordEntry::Reply {
            id,
            text,
            in_reply_to,
        } => ConversationItem::Reply {
            id: id.clone(),
            at,
            text: text.clone(),
            in_reply_to: in_reply_to.clone(),
            is_written_again: is_written_again(in_reply_to, earlier),
        },
        RecordEntry::Held { id, in_reply_to } => ConversationItem::Held {
            id: id.clone(),
            at,
            in_reply_to: in_reply_to.clone(),
        },
    })
}

fn wire_state(state: MessageState) -> agency_proto::conversation_answers::MessageState {
    use agency_proto::conversation_answers::MessageState as Wire;
    match state {
        MessageState::Queued => Wire::Queued,
        MessageState::Delivered => Wire::Delivered,
        MessageState::Expired => Wire::Expired,
        MessageState::Refused => Wire::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(org: &str, talk_with: &str, org_agent: &str) -> TalkableAgent {
        TalkableAgent {
            org: Id::parse(org).unwrap(),
            team: Id::parse("app").unwrap(),
            team_label: "App".into(),
            talk_with: talk_with.into(),
            label: talk_with.into(),
            state: None,
            org_agent: Some(Id::parse(org_agent).unwrap()),
            last: None,
            is_awaiting_reply: false,
            unread: None,
            hit: None,
            takes_custody: vec![],
        }
    }

    fn named(agents: &[TalkableAgent]) -> Vec<Option<&str>> {
        agents
            .iter()
            .map(|one| one.org_agent.as_ref().map(Id::as_str))
            .collect()
    }

    #[test]
    fn one_org_agent_named_twice_in_an_org_links_to_neither_and_the_same_id_in_two_orgs_is_two_agents(
    ) {
        let one_org = without_shared_org_agents(vec![
            agent("acme", "lead", "lead"),
            agent("acme", "swe-1", "lead"),
        ]);
        assert_eq!(named(&one_org), [None, None]);
        let two_orgs = without_shared_org_agents(vec![
            agent("acme", "lead", "lead"),
            agent("globex", "lead", "lead"),
        ]);
        assert_eq!(named(&two_orgs), [Some("lead"), Some("lead")]);
    }

    #[test]
    fn a_reply_is_written_again_only_after_a_held_answer_to_one_of_its_messages() {
        let (one, other) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let held = ConversationRecord {
            member: Id::parse("alice").unwrap(),
            participant: "lead".into(),
            at: "2026-12-02T10:00:00Z".into(),
            taken_at: "2026-12-02T10:00:00Z".into(),
            entry: RecordEntry::Held {
                id: "h-1".into(),
                in_reply_to: vec![one.clone()],
            },
            seq: 1,
            handed: None,
        };
        assert!(is_written_again(std::slice::from_ref(&one), &[&held]));
        assert!(is_written_again(&[other.clone(), one.clone()], &[&held]));
        assert!(!is_written_again(std::slice::from_ref(&other), &[&held]));
        assert!(!is_written_again(&[other], &[]));

        // Only a held answer before the reply marks it.
        let reply = ConversationRecord {
            entry: RecordEntry::Reply {
                id: "r-1".into(),
                text: "Yes.".into(),
                in_reply_to: vec![one],
            },
            ..held.clone()
        };
        let marks = |records: &[&ConversationRecord]| -> Vec<bool> {
            items_of(records, false, &|_| None)
                .into_iter()
                .filter_map(|item| match item {
                    ConversationItem::Reply {
                        is_written_again, ..
                    } => Some(is_written_again),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(marks(&[&held, &reply]), [true]);
        assert_eq!(marks(&[&reply, &held]), [false]);
    }
}
