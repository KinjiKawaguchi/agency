#![allow(dead_code)]
use desktop_client::talk::{Agent, ConversationList, Custody, TalkWith, UnreadTeam};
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
