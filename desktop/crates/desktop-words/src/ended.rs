use crate::Words;

// What the chat and the inbox say of a message or a decision that was signed with a key the org has removed: the node may have it, and
// the app cannot send it again. The web and the phones keep their key, so they have no such words.
impl Words {
    /// The line of a message: the same as a decision's (`decision_not_known`).
    pub const fn message_not_known(self) -> &'static str {
        self.decision_not_known()
    }

    /// What the ⓘ beside a message's line opens.
    pub const fn message_ended_why(self) -> &'static str {
        match self {
            Self::English => {
                "The key that signed it is no longer added in this org, so the same message cannot be sent again. If it did arrive, the agent gets a second message once you write again and send."
            }
            Self::Japanese => {
                "署名に使った鍵が、この組織の登録から外されています。そのため、同じメッセージをもう一度送ることはできません。届いていたときは、書き直して送ると、エージェントには 2 通届きます。"
            }
        }
    }

    /// What the ⓘ beside a decision's line opens. Its last sentence is the web's (`decided.unconfirmed`).
    pub const fn decision_ended_why(self) -> &'static str {
        match self {
            Self::English => {
                "The key that signed it is no longer added in this org, so the same decision cannot be sent again. If it did reach the team, deciding again is refused."
            }
            Self::Japanese => {
                "署名に使った鍵が、この組織の登録から外されています。そのため、同じ決定をもう一度送ることはできません。届いていたときは、もう一度決めても、受け付けられません。"
            }
        }
    }

    /// The button that opens the box of such a decision again.
    pub const fn decide_anew(self) -> &'static str {
        match self {
            Self::English => "Decide again",
            Self::Japanese => "決め直す",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    #[test]
    fn a_message_and_a_decision_that_ended_have_one_line_and_each_its_own_reason() {
        for words in [Words::English, Words::Japanese] {
            assert_eq!(words.message_not_known(), words.decision_not_known());
            assert_ne!(words.message_ended_why(), words.decision_ended_why());
        }
        assert_eq!(
            Words::Japanese.message_not_known(),
            "送信の結果を確認できませんでした。届いている場合があります。"
        );
    }

    #[test]
    fn the_buttons_say_what_comes_next() {
        assert_eq!(Words::English.decide_anew(), "Decide again");
        assert_eq!(Words::Japanese.decide_anew(), "決め直す");
        assert_eq!(Words::Japanese.composer_write_again(), "書き直す");
    }

    /// The person is told what a second one does, if the first did arrive.
    #[test]
    fn each_reason_says_what_a_second_one_does() {
        assert!(
            Words::English
                .message_ended_why()
                .contains("a second message")
        );
        assert!(Words::Japanese.message_ended_why().contains("2 通届きます"));
        assert!(
            Words::English
                .decision_ended_why()
                .ends_with("deciding again is refused.")
        );
        assert!(
            Words::Japanese
                .decision_ended_why()
                .ends_with("受け付けられません。")
        );
    }
}
