//! The team's node answers a member's home node with that member's own conversation entries, from what it keeps (never
//! from the runtime): a signed read of `GET /fed/v1/teams/<org>/<team>/conversations?after=<n>&limit=<n>`. Its cursor
//! is the team's order of changes (`ConversationRecord::seq`). A reader that owns no team here gets an empty feed, so
//! the answer says nothing of who writes; every failure before the read is authenticated is the 404 of every route.
use super::{refusal, ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, Result};
use crate::node::Node;
use crate::read_auth::{verify_team_read_once, ReadAuth};
use crate::{routes, unseen};
use agency_proto::clock;
use agency_proto::conversation::{
    ConversationEntry, ConversationEntryKind, ConversationFeed, MAX_FEED_LIMIT,
};
use agency_proto::{Id, Timestamp};

/// A read's query as it came, and the path as received, which is what is checked when the query is not well formed.
pub struct FeedAsked<'a> {
    pub after: Option<&'a str>,
    pub limit: Option<&'a str>,
    pub received: &'a str,
}

/// The `after` and `limit` of a read: `after` a number of the order (none: from the oldest), `limit` 1 to 500.
fn parsed(asked: &FeedAsked<'_>) -> std::result::Result<(Option<u64>, u32), &'static str> {
    let after = match asked.after {
        None => None,
        Some(raw) if (1..=20).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit()) => {
            Some(raw.parse::<u64>().map_err(|_| "after is out of range")?)
        }
        Some(_) => return Err("after must be a number"),
    };
    let limit = asked.limit.ok_or("limit is needed")?;
    let limit = limit.parse::<u32>().map_err(|_| "limit must be a number")?;
    if !(1..=MAX_FEED_LIMIT).contains(&limit) {
        return Err("limit must be from 1 to 500");
    }
    Ok((after, limit))
}

/// The reader's own entries of a team on this node after `after`, oldest change first.
pub fn member_feed(
    node: &Node,
    org: &Id,
    team: &Id,
    asked: &FeedAsked<'_>,
    auth: &ReadAuth,
) -> Result<ConversationFeed> {
    let query = parsed(asked);
    let signed_path = match &query {
        Ok((after, limit)) => routes::conversations(org, team, *after, *limit),
        Err(_) => asked.received.to_owned(),
    };
    let hosted = node.hosted(org, team);
    let doc = crate::unseen::stored_definition(node, org);
    let reader = verify_team_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        hosted.is_some(),
        auth,
        "GET",
        &signed_path,
    )?;
    let hosted =
        hosted.ok_or_else(|| unseen::refused("a read of a team that does not run here"))?;
    let (after, limit) = query.map_err(Error::bad_request)?;
    let records = if hosted.owner == reader.id {
        node.store().conversation(org, team)?
    } else {
        vec![]
    };
    Ok(feed_of(
        org,
        team,
        &reader.id,
        records,
        after.unwrap_or(0),
        limit,
    ))
}

/// The feed of `member`'s records numbered after `after`: at most `limit` entries, their times never decreasing.
pub fn feed_of(
    org: &Id,
    team: &Id,
    member: &Id,
    records: Vec<ConversationRecord>,
    after: u64,
    limit: u32,
) -> ConversationFeed {
    let mut theirs: Vec<ConversationRecord> = records
        .into_iter()
        .filter(|record| &record.member == member && record.seq > after)
        .collect();
    theirs.sort_by_key(|record| record.seq);
    let mut feed = ConversationFeed {
        org: org.clone(),
        team: team.clone(),
        entries: vec![],
        cursor: after.to_string(),
        truncated: false,
    };
    let mut latest: Option<clock::OffsetDateTime> = None;
    for record in theirs {
        let Some(entry) = entry_of(&record) else {
            feed.cursor = record.seq.to_string();
            continue;
        };
        if feed.entries.len() == limit as usize {
            feed.truncated = true;
            break;
        }
        // Times never go back in a feed: a change is listed at the time it carries, or the latest before it.
        let at =
            clock::parse(entry.at.as_str()).map(|at| latest.map_or(at, |before| before.max(at)));
        latest = at.or(latest);
        let at = latest.and_then(|at| Timestamp::parse(&clock::format(at)).ok());
        feed.entries.push(ConversationEntry {
            at: at.unwrap_or(entry.at),
            ..entry
        });
        feed.cursor = record.seq.to_string();
    }
    feed
}

/// The entry a record is in a feed: a message is listed once it was delivered, expired or refused (never its text, and a
/// refusal with only its reason word, `refusal::reason_word`), a reply with its text, a held reply without.
fn entry_of(record: &ConversationRecord) -> Option<ConversationEntry> {
    let refused_because = match &record.entry {
        RecordEntry::Message {
            state: MessageState::Refused,
            reason,
            ..
        } => reason.as_deref().and_then(refusal::reason_word),
        _ => None,
    };
    let (id, kind, message, in_reply_to, text, at) = match &record.entry {
        RecordEntry::Message { id, state, .. } => {
            let (word, kind) = match state {
                MessageState::Delivered => ("delivered", ConversationEntryKind::Delivered),
                MessageState::Expired => ("expired", ConversationEntryKind::Expired),
                MessageState::Refused => ("refused", ConversationEntryKind::Refused),
                MessageState::Queued => return None,
            };
            (
                format!("{word}-{}", id.as_str()),
                kind,
                Some(id.clone()),
                vec![],
                None,
                &record.taken_at,
            )
        }
        RecordEntry::Reply {
            id,
            text,
            in_reply_to,
        } => (
            id.clone(),
            ConversationEntryKind::Reply,
            None,
            in_reply_to.clone(),
            Some(text.clone()),
            &record.at,
        ),
        RecordEntry::Held { id, in_reply_to } => (
            id.clone(),
            ConversationEntryKind::Held,
            None,
            in_reply_to.clone(),
            None,
            &record.at,
        ),
    };
    Some(ConversationEntry {
        id,
        at: Timestamp::parse(at).ok()?,
        kind,
        member: record.member.clone(),
        participant: record.participant.clone(),
        message,
        in_reply_to,
        text,
        refused_because: refused_because.map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::EnvelopeId;

    fn record(member: &str, seq: u64, state: MessageState) -> ConversationRecord {
        ConversationRecord {
            member: Id::parse(member).unwrap(),
            participant: "lead".into(),
            at: format!("2026-11-29T12:00:{seq:02}Z"),
            taken_at: format!("2026-11-29T12:00:{seq:02}Z"),
            entry: RecordEntry::Message {
                id: EnvelopeId::from_bytes([seq as u8; 16]),
                text: "What I wrote".into(),
                state,
                reason: None,
                is_unconfirmed: false,
            },
            seq,
            handed: None,
        }
    }

    fn acme() -> Id {
        Id::parse("acme").unwrap()
    }

    #[test]
    fn a_feed_holds_its_members_entries_only_and_never_a_messages_text() {
        let records = vec![
            record("alice", 1, MessageState::Delivered),
            record("bob", 2, MessageState::Delivered),
            record("alice", 3, MessageState::Queued),
            record("alice", 4, MessageState::Expired),
        ];
        let feed = feed_of(
            &acme(),
            &acme(),
            &Id::parse("alice").unwrap(),
            records,
            0,
            500,
        );
        let kinds: Vec<_> = feed.entries.iter().map(|one| one.kind).collect();
        assert_eq!(
            kinds,
            [
                ConversationEntryKind::Delivered,
                ConversationEntryKind::Expired
            ]
        );
        assert!(feed
            .entries
            .iter()
            .all(|one| one.member.as_str() == "alice" && one.text.is_none()));
        assert_eq!((feed.cursor.as_str(), feed.truncated), ("4", false));
    }

    #[test]
    fn a_cut_feed_ends_at_its_last_entry_and_times_never_go_back() {
        let mut late = record("alice", 1, MessageState::Delivered);
        late.taken_at = "2026-11-29T13:00:00Z".into();
        let records = vec![
            late,
            record("alice", 2, MessageState::Delivered),
            record("alice", 3, MessageState::Delivered),
        ];
        let feed = feed_of(
            &acme(),
            &acme(),
            &Id::parse("alice").unwrap(),
            records,
            0,
            2,
        );
        assert_eq!(
            (feed.entries.len(), feed.cursor.as_str(), feed.truncated),
            (2, "2", true)
        );
        assert_eq!(feed.entries[1].at.as_str(), "2026-11-29T13:00:00Z");
        feed.check(&acme(), &acme(), 2).unwrap();
    }
}
