use crate::Words;

// What the composer says that the web has no counterpart for: the web signs in the browser, retries a send by itself and
// never has a key the app cannot qualify. The rest of the composer is the web's own and is generated in `talk.rs`.
impl Words {
    /// The app has no key it may sign messages with (no provider qualified for talk). What was written stays in the box.
    pub const fn composer_no_key(self) -> &'static str {
        match self {
            Self::English => {
                "This app has no key of this device that it can sign messages with. What you wrote is kept."
            }
            Self::Japanese => {
                "このアプリには、メッセージに署名できる鍵がありません。書いた内容は残っています。"
            }
        }
    }

    /// The person did not give their presence to the key, or the key's provider failed. Nothing was sent.
    pub const fn composer_not_signed(self) -> &'static str {
        match self {
            Self::English => "Not signed. What you wrote is kept.",
            Self::Japanese => "署名しませんでした。書いた内容は残っています。",
        }
    }

    /// The node is full or asked to wait (503, 429): the same message is sent again by the person.
    pub const fn composer_busy(self) -> &'static str {
        match self {
            Self::English => "The node is busy. Not sent yet.",
            Self::Japanese => "ノードが混み合っています。まだ送れていません。",
        }
    }

    /// What the node asked to wait, in whole seconds.
    pub fn composer_busy_wait(self, seconds: usize) -> String {
        match self {
            Self::English if seconds == 1 => "Try again in 1 second.".to_owned(),
            Self::English => format!("Try again in {} seconds.", crate::integer(seconds)),
            Self::Japanese => format!("{} 秒後にもう一度試せます。", crate::integer(seconds)),
        }
    }

    /// The node did not answer: the message may have been kept, and sending it again does not deliver it twice.
    pub const fn composer_not_answering(self) -> &'static str {
        match self {
            Self::English => {
                "The node did not answer, so it is not known whether it took the message. Send again: the same message is not delivered twice."
            }
            Self::Japanese => {
                "ノードから返事がなく、メッセージを受け取ったかどうかは分かりません。もう一度送っても、同じメッセージが二度届くことはありません。"
            }
        }
    }

    /// The message is over an hour old: no node takes it, and the words go back to the box.
    pub const fn composer_expired(self) -> &'static str {
        match self {
            Self::English => "This message is over an hour old, so no node takes it. Write again.",
            Self::Japanese => {
                "このメッセージは 1 時間を過ぎているため、どのノードも受け付けません。書き直してください。"
            }
        }
    }

    /// The button that posts the same message again after a busy node or no answer.
    pub const fn composer_send_again(self) -> &'static str {
        match self {
            Self::English => "Send again",
            Self::Japanese => "もう一度送る",
        }
    }

    /// The team takes messages only from keys kept in `taken` (each as `custody_*` says it), and this app's key is
    /// kept in hardware: what the person sends is shown as not delivered.
    pub fn composer_custody_takes(self, taken: &[&str]) -> String {
        match self {
            Self::English => format!(
                "This team takes messages only from a key kept in {}. This app’s key is kept in hardware, so what you send is shown as not delivered.",
                taken.join(" or ")
            ),
            Self::Japanese => format!(
                "このチームがメッセージを受け取るのは、鍵を{}に置いたブラウザやアプリからだけです。このアプリの鍵はハードウェアにあるため、送った内容は「届きませんでした」と表示されます。",
                taken.join("または")
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn every_sentence(words: Words) -> Vec<String> {
        vec![
            words.composer_no_key().to_owned(),
            words.composer_not_signed().to_owned(),
            words.composer_busy().to_owned(),
            words.composer_busy_wait(5),
            words.composer_not_answering().to_owned(),
            words.composer_expired().to_owned(),
            words.composer_send_again().to_owned(),
            words.composer_custody_takes(&[words.custody_file()]),
        ]
    }

    #[test]
    fn each_says_its_own_sentence_in_each_language() {
        for words in [Words::English, Words::Japanese] {
            let sentences = every_sentence(words);
            for (index, sentence) in sentences.iter().enumerate() {
                assert!(!sentence.is_empty());
                assert!(!sentences[..index].contains(sentence), "{sentence}");
            }
        }
        assert!(
            every_sentence(Words::English)
                .iter()
                .all(|text| text.is_ascii() || text.contains('’'))
        );
        assert!(
            every_sentence(Words::Japanese)
                .iter()
                .all(|text| !text.is_ascii())
        );
    }

    /// The glossary's terms: no computer, no デバイス or 端末, a node is a node.
    #[test]
    fn the_glossarys_terms_are_kept() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for banned in ["computer", "Computer", "コンピュータ", "端末", "デバイス"]
                {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
            }
        }
        assert!(Words::Japanese.composer_busy().contains("ノード"));
        assert!(Words::English.composer_not_answering().contains("node"));
    }

    /// A failure that left the words in the box says so; a busy node, no answer and an expiry are about the message that
    /// was sent, and say what to do next.
    #[test]
    fn the_failures_that_keep_the_words_say_so() {
        for (english, japanese) in [
            (
                Words::English.composer_no_key(),
                Words::Japanese.composer_no_key(),
            ),
            (
                Words::English.composer_not_signed(),
                Words::Japanese.composer_not_signed(),
            ),
        ] {
            assert!(english.contains("What you wrote is kept."));
            assert!(japanese.contains("書いた内容は残っています"));
        }
        assert!(Words::English.composer_expired().ends_with("Write again."));
        assert!(
            Words::Japanese
                .composer_expired()
                .ends_with("書き直してください。")
        );
    }

    /// Nothing in the composer says that a secret in a message is caught: the node does not check a member's own words.
    #[test]
    fn nothing_promises_that_secrets_are_caught() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for promise in ["secret", "Secret", "シークレット", "機密", "パスワード"]
                {
                    assert!(!text.contains(promise), "{promise} in {text}");
                }
            }
        }
    }

    #[test]
    fn a_wait_is_whole_seconds_with_a_singular_in_english_and_digits_in_both() {
        assert_eq!(
            Words::English.composer_busy_wait(1),
            "Try again in 1 second."
        );
        assert_eq!(
            Words::English.composer_busy_wait(0),
            "Try again in 0 seconds."
        );
        assert_eq!(
            Words::English.composer_busy_wait(1234),
            "Try again in 1,234 seconds."
        );
        assert_eq!(
            Words::Japanese.composer_busy_wait(5),
            "5 秒後にもう一度試せます。"
        );
        assert_eq!(
            Words::Japanese.composer_busy_wait(1234),
            "1,234 秒後にもう一度試せます。"
        );
    }

    #[test]
    fn the_custody_a_team_takes_is_named_in_each_languages_joining() {
        assert_eq!(
            Words::English.composer_custody_takes(&["a browser profile", "a file"]),
            "This team takes messages only from a key kept in a browser profile or a file. This app’s key is kept in hardware, so what you send is shown as not delivered."
        );
        assert_eq!(
            Words::Japanese.composer_custody_takes(&["ブラウザのプロファイル", "ファイル"]),
            "このチームがメッセージを受け取るのは、鍵をブラウザのプロファイルまたはファイルに置いたブラウザやアプリからだけです。このアプリの鍵はハードウェアにあるため、送った内容は「届きませんでした」と表示されます。"
        );
    }

    #[test]
    fn the_web_words_the_composer_uses_are_the_webs() {
        assert_eq!(Words::English.composer_field("Lead"), "Message to Lead");
        assert_eq!(Words::Japanese.composer_field("Lead"), "Leadへのメッセージ");
        assert_eq!(
            Words::English.composer_send_with("Ctrl"),
            "Send (Ctrl Enter)"
        );
        assert_eq!(Words::English.composer_count("12", "4,000"), "12 / 4,000");
        assert_eq!(
            Words::English.composer_too_long("4,000"),
            "A message is at most 4,000 characters."
        );
        assert_eq!(Words::English.composer_not_sent(), "Not sent.");
        assert_eq!(Words::English.composer_signing(), "Signing…");
        assert_eq!(Words::English.composer_write_again(), "Write again");
        assert!(
            Words::English
                .composer_cannot_add_in("acme")
                .contains("not added in acme")
        );
        let japanese = Words::Japanese.composer_cannot_add_in("acme");
        assert!(japanese.starts_with("このアプリは、acme に追加されていない"));
        assert!(!japanese.contains("ブラウザ"));
        assert_eq!(Words::English.custody_hardware(), "hardware");
    }
}
