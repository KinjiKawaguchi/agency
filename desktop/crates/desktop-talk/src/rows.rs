use desktop_client::talk::AgentState;
use desktop_client::talk::{Agent, LastKind};
use desktop_inbox::utc_millis;
use desktop_words::Words;

/// What the row of an agent says of its last entry: when and by whom, and the node's one line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LastLine<'a> {
    /// "You wrote 5 minutes ago", "It replied yesterday"; for a kind this app does not know, only when.
    pub said: String,
    /// The node's line, left out for a held reply and for a kind this app does not know.
    pub text: Option<&'a str>,
}

/// The last line of an agent's row, or nothing: no conversation yet, or a time the node did not give in its one
/// form (it is not shown rather than guessed). `now` is milliseconds since the Unix epoch.
pub fn last_line<'a>(agent: &'a Agent, words: Words, now: i64) -> Option<LastLine<'a>> {
    let last = agent.last.as_ref()?;
    let when = words.ago(now - utc_millis(&last.at)?);
    let said = match last.kind {
        LastKind::Message => words.talk_last_message(&when),
        LastKind::Reply => words.talk_last_reply(&when),
        LastKind::Held => words.talk_last_held(&when),
        LastKind::Unknown => words.talk_last_unknown(&when),
    };
    Some(LastLine {
        said,
        text: last.text.as_deref(),
    })
}

/// What the agent is doing, in words, and nothing for a state the team's runtime did not give: never drawn as idle.
pub fn state_words(state: Option<AgentState>, words: Words) -> Option<&'static str> {
    match state? {
        AgentState::Working => Some(words.state_working()),
        AgentState::Idle => Some(words.state_idle()),
        AgentState::Away => Some(words.state_away()),
        AgentState::Unknown => None,
    }
}

/// The number the row's badge says: the node's count when it is more than none, and nothing for 0 and for a count the
/// node did not give.
pub fn unread_badge(agent: &Agent) -> Option<u32> {
    agent.unread.filter(|count| *count > 0)
}
