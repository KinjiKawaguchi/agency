//! Which agents' replies the person is told of, as the web tells them (`web/src/features/notices`, `engine.ts`,
//! `readings.ts` and `present.ts`): a reply is news when its conversation was read before and the reply was not in it,
//! a reply in the conversation on the screen is not told, and one notice names the agents that replied, never what
//! they wrote.
use crate::Place;
use desktop_client::talk::{Conversation, ConversationList, Entry};
use desktop_words::Words;
use std::collections::{HashMap, HashSet};

/// A reply that was not in its conversation the last time the conversation was read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewReply {
    pub place: Place,
    /// What the node calls the agent that replied.
    pub label: String,
    pub id: String,
}

/// The replies read of each conversation. A conversation not in it has not been read yet: its first read is what later
/// reads are told against, and tells nothing itself. Keep one for each account.
#[derive(Clone, Debug, Default)]
pub struct ReplyReadings {
    replies: HashMap<Place, HashSet<String>>,
}

impl ReplyReadings {
    /// What a read of `conversation` adds, and the readings with it.
    pub fn read(&self, conversation: &Conversation) -> (Self, Vec<NewReply>) {
        let place = place_of(conversation);
        let ids: Vec<&str> = conversation
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Reply { id, .. } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        let fresh = match self.replies.get(&place) {
            None => Vec::new(),
            Some(before) => ids
                .iter()
                .filter(|id| !before.contains(**id))
                .map(|id| NewReply {
                    place: place.clone(),
                    label: conversation.label.clone(),
                    id: (*id).to_owned(),
                })
                .collect(),
        };
        let mut replies = self.replies.clone();
        replies.insert(place, ids.into_iter().map(str::to_owned).collect());
        (Self { replies }, fresh)
    }
}

fn place_of(conversation: &Conversation) -> Place {
    Place {
        org: conversation.org.clone(),
        team: conversation.team.clone(),
        talk_with: conversation.talk_with.clone(),
    }
}

fn awaiting(list: &ConversationList) -> impl Iterator<Item = Place> + '_ {
    list.agents
        .iter()
        .filter(|agent| agent.is_awaiting_reply)
        .map(Place::of)
}

/// The conversations `before` named as awaiting a reply and `now` does not. The node stops saying a conversation awaits
/// as soon as the reply is kept, which can be before the app has read that reply: each is read once more, or that reply
/// is never told.
pub fn conversations_ended(
    before: Option<&ConversationList>,
    now: &ConversationList,
) -> Vec<Place> {
    let still: HashSet<Place> = awaiting(now).collect();
    before
        .map(|before| {
            awaiting(before)
                .filter(|place| !still.contains(place))
                .collect()
        })
        .unwrap_or_default()
}

/// The conversations to read for what is new: those `list` says await a reply, those that stopped awaiting, and the one
/// on the screen, each once.
pub fn conversations_to_read(
    list: &ConversationList,
    on_screen: Option<&Place>,
    ended: &[Place],
) -> Vec<Place> {
    let all = awaiting(list)
        .chain(ended.iter().cloned())
        .chain(on_screen.cloned());
    let mut seen: HashSet<Place> = HashSet::new();
    all.filter(|place| seen.insert(place.clone())).collect()
}

/// What the notification of some replies says and what it opens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplyNotice {
    pub title: &'static str,
    pub body: String,
    /// The conversation a click opens: the agent's when one agent replied, the talk list (`None`) when several did.
    pub opens: Option<Place>,
}

/// The notification of `replies`, or none when every one is in the conversation on the screen. One agent that replied
/// twice is one agent. When `is_title_shown` is false (the node keeps labels off notifications), no label is in it.
pub fn reply_notice(
    replies: &[NewReply],
    on_screen: Option<&Place>,
    is_title_shown: bool,
    words: Words,
) -> Option<ReplyNotice> {
    let mut agents: Vec<&NewReply> = Vec::new();
    for reply in replies {
        let is_on_screen = on_screen == Some(&reply.place);
        if !is_on_screen && !agents.iter().any(|one| one.place == reply.place) {
            agents.push(reply);
        }
    }
    let first = agents.first()?;
    let one = (agents.len() == 1).then_some(*first);
    let body = if is_title_shown {
        words.notice_reply(agents.len(), one.map_or("", |reply| reply.label.as_str()))
    } else {
        words.notice_reply_hidden().to_owned()
    };
    Some(ReplyNotice {
        title: words.app_name(),
        body,
        opens: one.map(|reply| reply.place.clone()),
    })
}
