use crate::Words;

// What the chat and the inbox say of a message, a decision or a comment that was signed with a key the org has removed: the node may have it, and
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
                "The key that signed it is no longer added in this org, so the same message cannot be sent again. If the first one did arrive, the agent gets both."
            }
            Self::Japanese => {
                "署名に使った鍵が、この組織の登録から外されています。そのため、同じメッセージをもう一度送ることはできません。前のメッセージが届いていたときは、エージェントには 2 通届きます。"
            }
        }
    }

    /// What the ⓘ beside a decision's line opens.
    pub const fn decision_ended_why(self) -> &'static str {
        match self {
            Self::English => {
                "The key that signed it is no longer added in this org, so the same decision cannot be sent again. If the first one did arrive, it counts, and the new one is refused."
            }
            Self::Japanese => {
                "署名に使った鍵が、この組織の登録から外されています。そのため、同じ決定をもう一度送ることはできません。前の決定が届いていたときは、前の決定が有効で、決め直しは受け付けられません。"
            }
        }
    }

    /// What the ⓘ beside a comment's line opens. Its button is the chat's (`composer_write_again`), since a comment decides nothing.
    pub const fn comment_ended_why(self) -> &'static str {
        match self {
            Self::English => {
                "The key that signed it is no longer added in this org, so the same comment cannot be sent again. If the first one did arrive, both are shown."
            }
            Self::Japanese => {
                "署名に使った鍵が、この組織の登録から外されています。そのため、同じコメントをもう一度送ることはできません。前のコメントが届いていたときは、2 つ並びます。"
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
    use std::collections::BTreeSet;

    #[test]
    fn what_ended_has_one_line_and_each_kind_its_own_reason() {
        for words in [Words::English, Words::Japanese] {
            assert_eq!(words.message_not_known(), words.decision_not_known());
            let reasons = [
                words.message_ended_why(),
                words.decision_ended_why(),
                words.comment_ended_why(),
            ];
            assert_eq!(BTreeSet::from(reasons).len(), 3);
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
        let ends = [
            (Words::English.message_ended_why(), "the agent gets both."),
            (Words::Japanese.message_ended_why(), "2 通届きます。"),
            (
                Words::English.decision_ended_why(),
                "it counts, and the new one is refused.",
            ),
            (
                Words::Japanese.decision_ended_why(),
                "決め直しは受け付けられません。",
            ),
            (Words::English.comment_ended_why(), "both are shown."),
            (Words::Japanese.comment_ended_why(), "2 つ並びます。"),
        ];
        for (reason, end) in ends {
            assert!(reason.ends_with(end), "{reason}");
        }
    }
}
