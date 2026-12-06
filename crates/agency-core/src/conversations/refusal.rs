//! The team's node's words for refusing a message, which the member's home node repeats. A refusal comes from another
//! machine, so the home node keeps and shows only these words, never the text it was sent: a sentence below as it is,
//! or the runtime's reason word from the protocol's list, or else `REFUSED_BY_TEAM_NODE`.

/// The message's `org` and `team` are not the route's.
pub const MISPLACED: &str = "the message's org and team differ from where it was sent";
/// Older than its hour, or too far ahead of the node's clock.
pub const NOT_FRESH: &str = "the message expired, or its time is too far ahead";
/// Messages are off for the team: its `talk` setting is wrong. The team's node says why after a colon, which is not repeated.
pub const TAKES_NONE: &str = "this team takes no messages now";
/// The signing device's custody is not one the team takes.
pub const CUSTODY: &str =
    "this device cannot write to agents: its key is not kept as this team takes";
/// The writer is not the team's owner.
pub const OWNER_ONLY: &str = "only the owner of this team writes to its agents";
/// No agent of the team is offered at the message's `to`.
pub const NO_AGENT: &str = "no agent of this team takes messages at that target";
/// The runtime refused it; a reason word from `RUNTIME_REASONS` may follow after ": ".
pub const RUNTIME_REFUSED: &str = "the team's runtime refused the message";
/// What a runtime may say why it refused a message (docs/protocol.md, "agency-runtime/1").
pub const RUNTIME_REASONS: [&str; 7] = [
    "signature",
    "device",
    "custody",
    "owner",
    "definition",
    "expired",
    "malformed",
];
/// What the home node says for any other refusal.
pub const REFUSED_BY_TEAM_NODE: &str = "the team's node refused the message";

/// The team's node's refusal `said` in this node's own words.
pub fn in_own_words(said: &str) -> String {
    const WHOLE: [&str; 5] = [MISPLACED, NOT_FRESH, CUSTODY, OWNER_ONLY, NO_AGENT];
    if WHOLE.contains(&said) || said == RUNTIME_REFUSED {
        return said.to_owned();
    }
    if said.starts_with(&format!("{TAKES_NONE}:")) {
        return TAKES_NONE.to_owned();
    }
    let word = said
        .strip_prefix(RUNTIME_REFUSED)
        .and_then(|rest| rest.strip_prefix(": "));
    match word.and_then(|word| RUNTIME_REASONS.into_iter().find(|known| *known == word)) {
        Some(word) => format!("{RUNTIME_REFUSED}: {word}"),
        None => REFUSED_BY_TEAM_NODE.to_owned(),
    }
}

/// The words a refused entry of a feed is kept in: the runtime's reason word when it is one of the protocol's, else none.
pub fn runtime_refused(word: Option<&str>) -> String {
    match word.and_then(|word| RUNTIME_REASONS.into_iter().find(|known| *known == word)) {
        Some(word) => format!("{RUNTIME_REFUSED}: {word}"),
        None => RUNTIME_REFUSED.to_owned(),
    }
}

/// The one word a feed says of a refusal kept in `said`, for a reader on another node: the runtime's reason word, or the
/// word of one of this node's own sentences that has one; none for any other.
pub fn reason_word(said: &str) -> Option<&'static str> {
    let word = match said {
        CUSTODY => "custody",
        OWNER_ONLY => "owner",
        NOT_FRESH => "expired",
        _ => said
            .strip_prefix(RUNTIME_REFUSED)
            .and_then(|rest| rest.strip_prefix(": "))?,
    };
    RUNTIME_REASONS.into_iter().find(|known| *known == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feed_says_a_refusal_in_one_word_of_the_protocols_or_none() {
        assert_eq!(reason_word(CUSTODY), Some("custody"));
        assert_eq!(reason_word(OWNER_ONLY), Some("owner"));
        assert_eq!(reason_word(NOT_FRESH), Some("expired"));
        assert_eq!(
            reason_word(&format!("{RUNTIME_REFUSED}: signature")),
            Some("signature")
        );
        assert_eq!(reason_word(&format!("{RUNTIME_REFUSED}: anything")), None);
        assert_eq!(reason_word(RUNTIME_REFUSED), None);
        assert_eq!(reason_word(NO_AGENT), None);
        assert_eq!(
            runtime_refused(Some("custody")),
            format!("{RUNTIME_REFUSED}: custody")
        );
        assert_eq!(
            runtime_refused(Some("Your key is in a file")),
            RUNTIME_REFUSED
        );
        assert_eq!(runtime_refused(None), RUNTIME_REFUSED);
    }

    #[test]
    fn only_the_team_nodes_own_sentences_are_repeated() {
        assert_eq!(in_own_words(OWNER_ONLY), OWNER_ONLY);
        assert_eq!(
            in_own_words(&format!("{RUNTIME_REFUSED}: custody")),
            format!("{RUNTIME_REFUSED}: custody")
        );
        assert_eq!(
            in_own_words(&format!(
                "{TAKES_NONE}: teams acme/app talk.custody is empty"
            )),
            TAKES_NONE
        );
        for said in [
            "\u{1b}[2J you were hacked",
            &format!("{RUNTIME_REFUSED}: \u{202e}gnihton"),
            &format!("{OWNER_ONLY} "),
            &"x".repeat(100_000),
            "",
        ] {
            assert_eq!(in_own_words(said), REFUSED_BY_TEAM_NODE, "{said:?}");
        }
    }
}
