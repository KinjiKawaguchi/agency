use crate::Words;

// The sign-in screen's words. The desktop app signs in through the system browser, which the web does not, so these
// have no web counterpart; they were agreed with the web's owner. Three sentences are the web's own and are
// generated in `labels.rs`: `sign_in_unreachable` (`app.unreachable`), `sign_in_busy` (`app.writeBusy`) and the end
// of `sign_in_not_accepted` (`app.writeNotAccepted`).
impl Words {
    /// Before a first sign-in, and after the person cancelled one.
    pub const fn sign_in_fresh(self) -> &'static str {
        match self {
            Self::English => "Sign in to read your inbox.",
            Self::Japanese => "サインインすると、受信箱を読めます。",
        }
    }

    pub const fn sign_in_button(self) -> &'static str {
        match self {
            Self::English => "Sign in",
            Self::Japanese => "サインイン",
        }
    }

    pub const fn sign_in_cancel(self) -> &'static str {
        match self {
            Self::English => "Cancel",
            Self::Japanese => "キャンセル",
        }
    }

    /// The port the app listens on, for the person to compare with the node's page.
    pub fn sign_in_waiting(self, port: u16) -> String {
        match self {
            Self::English => {
                format!("Continue in your browser, but only if the node's page shows port {port}.")
            }
            Self::Japanese => format!(
                "ブラウザで続けてください。ノードの画面に、ポート {port} と出ているときだけ続けてください。"
            ),
        }
    }

    pub const fn sign_in_expired(self) -> &'static str {
        match self {
            Self::English => "Your sign-in expired. Sign in again to read your inbox.",
            Self::Japanese => {
                "サインインの有効期限が切れました。もう一度サインインすると、受信箱を読めます。"
            }
        }
    }

    pub const fn sign_in_not_set_up(self) -> &'static str {
        match self {
            Self::English => {
                "This node does not sign the desktop app in. Ask the node's owner to turn on the desktop sign-in (access.allowLoopbackSignIn)."
            }
            Self::Japanese => {
                "このノードは、デスクトップアプリのサインインを許していません。ノードの管理者に、デスクトップのサインインを許すよう頼んでください（access.allowLoopbackSignIn）。"
            }
        }
    }

    pub const fn sign_in_no_store(self) -> &'static str {
        match self {
            Self::English => {
                "This machine cannot keep the sign-in, so the app cannot sign in here. Start or unlock the machine's password store, then try again."
            }
            Self::Japanese => {
                "このマシンはサインインを保管できないため、ここではサインインできません。パスワードの保管庫を起動するか、ロックを解除して、もう一度試してください。"
            }
        }
    }

    /// A sign-in was kept, and the store would not give it back.
    pub const fn sign_in_store_unreadable(self) -> &'static str {
        match self {
            Self::English => {
                "The kept sign-in could not be read. Unlock the machine's password store, then try again."
            }
            Self::Japanese => {
                "保管されたサインインを読めませんでした。パスワードの保管庫のロックを解除して、もう一度試してください。"
            }
        }
    }

    pub const fn sign_in_port(self) -> &'static str {
        match self {
            Self::English => {
                "The app could not get ready for the browser's return. Check that no other app uses the port, then try again."
            }
            Self::Japanese => {
                "ブラウザの戻りを待つ準備ができませんでした。ほかのアプリがそのポートを使っていないか確かめて、もう一度試してください。"
            }
        }
    }

    pub const fn sign_in_timed_out(self) -> &'static str {
        match self {
            Self::English => "The browser did not answer in time. Try again.",
            Self::Japanese => "ブラウザの返事が時間内に来ませんでした。もう一度試してください。",
        }
    }

    /// The node does not say why it did not take the sign-in, so the person is told to try again: the sentence of
    /// the screen, then the web's, as the web puts a failed write's two sentences together.
    pub fn sign_in_not_accepted_text(self) -> String {
        match self {
            Self::English => format!(
                "Could not sign in. {} Try again.",
                self.sign_in_not_accepted()
            ),
            Self::Japanese => format!(
                "サインインできませんでした。{}もう一度試してください。",
                self.sign_in_not_accepted()
            ),
        }
    }

    pub const fn sign_in_bad_answer(self) -> &'static str {
        match self {
            Self::English => "The node gave an answer that could not be used.",
            Self::Japanese => "ノードの答えを使えませんでした。",
        }
    }

    /// What the browser's own page says when it comes back to the app. It does not say the sign-in worked, since
    /// the node has not yet taken the code.
    pub const fn sign_in_page(self) -> &'static str {
        match self {
            Self::English => "Go back to the app. You can close this page.",
            Self::Japanese => "アプリに戻ってください。このページは閉じてかまいません。",
        }
    }

    pub const fn sign_in_browser(self) -> &'static str {
        match self {
            Self::English => "The browser could not be opened.",
            Self::Japanese => "ブラウザを開けませんでした。",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn every_sentence(words: Words) -> Vec<String> {
        vec![
            words.sign_in_fresh().into(),
            words.sign_in_button().into(),
            words.sign_in_cancel().into(),
            words.sign_in_waiting(49152),
            words.sign_in_expired().into(),
            words.sign_in_not_set_up().into(),
            words.sign_in_no_store().into(),
            words.sign_in_store_unreadable().into(),
            words.sign_in_port().into(),
            words.sign_in_timed_out().into(),
            words.sign_in_not_accepted_text(),
            words.sign_in_bad_answer().into(),
            words.sign_in_browser().into(),
            words.sign_in_page().into(),
            words.sign_in_unreachable().into(),
            words.sign_in_busy().into(),
        ]
    }

    #[test]
    fn each_state_says_its_own_sentence_in_each_language() {
        for words in [Words::English, Words::Japanese] {
            let sentences = every_sentence(words);
            let distinct: std::collections::BTreeSet<_> = sentences.iter().collect();
            assert_eq!(distinct.len(), sentences.len(), "{words:?}");
            assert!(sentences.iter().all(|sentence| !sentence.trim().is_empty()));
        }
        assert!(
            every_sentence(Words::English)
                .iter()
                .all(|text| text.is_ascii())
        );
        assert!(
            every_sentence(Words::Japanese)
                .iter()
                .all(|text| !text.is_ascii())
        );
    }

    #[test]
    fn the_waiting_sentence_names_the_port_to_compare() {
        for words in [Words::English, Words::Japanese] {
            let text = words.sign_in_waiting(49152);
            assert_eq!(text.matches("49152").count(), 1, "{text}");
            assert!(!words.sign_in_waiting(1024).contains("49152"));
        }
    }

    /// The glossary's words: a machine, not a computer, and the node's owner is its administrator.
    #[test]
    fn the_glossarys_terms_are_kept() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for banned in [
                    "computer",
                    "Computer",
                    "コンピュータ",
                    "持ち主",
                    "オーナー",
                    "ホスト",
                ] {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
            }
        }
        assert!(Words::English.sign_in_no_store().contains("machine"));
        assert!(Words::Japanese.sign_in_no_store().contains("マシン"));
        assert!(
            Words::Japanese
                .sign_in_not_set_up()
                .contains("ノードの管理者")
        );
    }

    /// The three sentences that are the web's are said as the web says them (`labels.rs` is generated from it).
    #[test]
    fn the_web_sentences_are_used_whole() {
        let accepted = Words::English.sign_in_not_accepted_text();
        assert!(accepted.contains(Words::English.sign_in_not_accepted()));
        let accepted = Words::Japanese.sign_in_not_accepted_text();
        assert!(accepted.contains(Words::Japanese.sign_in_not_accepted()));
        assert_eq!(
            Words::Japanese.sign_in_unreachable(),
            "ノードに接続できません。少し待って、もう一度試してください。"
        );
    }
}
