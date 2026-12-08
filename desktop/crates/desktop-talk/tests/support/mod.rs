#![allow(dead_code)]
use desktop_client::talk::{
    Agent, AgentState, Conversation, ConversationList, Custody, Entry, MessageState, TalkWith,
    UnreadTeam,
};
use desktop_inbox::AccountKey;

pub fn account() -> AccountKey {
    AccountKey::new("https://node.example", "alice").unwrap()
}

pub fn agent(org: &str, team: &str, team_label: &str, talk_with: &str, label: &str) -> Agent {
    Agent {
        org: org.into(),
        team: team.into(),
        team_label: team_label.into(),
        talk_with: TalkWith::new(talk_with).unwrap(),
        label: label.into(),
        state: None,
        org_agent: None,
        last: None,
        is_awaiting_reply: false,
        unread: None,
        takes_custody: vec![Custody::Hardware],
    }
}

pub fn list(agents: Vec<Agent>) -> ConversationList {
    ConversationList {
        agents,
        unavailable: vec![],
    }
}

pub fn unread_team(org: &str, team: &str) -> UnreadTeam {
    UnreadTeam {
        org: org.into(),
        team: team.into(),
    }
}

pub fn conversation(state: Option<AgentState>, entries: Vec<Entry>) -> Conversation {
    Conversation {
        org: "acme".into(),
        team: "app".into(),
        team_label: "App".into(),
        talk_with: TalkWith::new("lead").unwrap(),
        label: "Lead".into(),
        state,
        read_at: Some("2026-12-08T09:00:00Z".into()),
        is_awaiting_reply: false,
        has_stopped_asking: false,
        entries,
    }
}

pub fn message(id: &str, at: &str, state: MessageState) -> Entry {
    Entry::Message {
        id: id.into(),
        at: at.into(),
        text: "Hello".into(),
        state,
        reason: None,
    }
}

pub fn reply(id: &str, at: &str, in_reply_to: &[&str]) -> Entry {
    Entry::Reply {
        id: id.into(),
        at: at.into(),
        text: "Hi".into(),
        in_reply_to: in_reply_to.iter().map(|id| (*id).into()).collect(),
        is_written_again: false,
    }
}

pub fn held(id: &str, at: &str, in_reply_to: &[&str]) -> Entry {
    Entry::Held {
        id: id.into(),
        at: at.into(),
        in_reply_to: in_reply_to.iter().map(|id| (*id).into()).collect(),
    }
}
