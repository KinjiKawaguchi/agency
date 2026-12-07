use crate::Words;

// The words of a decision that the app's own key signs. The web signs in the browser, so the sentences about the
// key have no web counterpart; they were agreed with the web's owner, and the web says the same event the same way
// when it has one. The rest of the decide box is the web's own and is generated in `labels.rs` and `templates.rs`.
impl Words {
    /// Said instead of the decide buttons where the app has no key provider that is qualified to sign.
    pub const fn signing_unavailable(self) -> &'static str {
        match self {
            Self::English => {
                "This app cannot sign decisions. To decide, open Agency in an app whose key custody is hardware (the iPhone app or the Mac app)."
            }
            Self::Japanese => {
                "このアプリでは決定に署名できません。決めるときは、鍵の保管場所がハードウェアのアプリ（iPhone アプリか Mac アプリ）で Agency を開いてください。"
            }
        }
    }

    /// The key's provider failed. What the person wrote is kept.
    pub const fn signing_failed(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key could not sign this. Nothing was sent, and what you wrote is kept. Try again."
            }
            Self::Japanese => {
                "このアプリの鍵では署名できませんでした。何も送っていません。書いた内容は残っています。もう一度試してください。"
            }
        }
    }

    /// The key is gone or can no longer be used.
    pub const fn signing_key_gone(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key can no longer be used. Nothing was sent. Decide in a browser or app that is already added, or add this app again."
            }
            Self::Japanese => {
                "このアプリの鍵はもう使えません。何も送っていません。すでに追加したブラウザかアプリで決めるか、このアプリをもう一度追加してください。"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn every_sentence(words: Words) -> [&'static str; 3] {
        [
            words.signing_unavailable(),
            words.signing_failed(),
            words.signing_key_gone(),
        ]
    }

    #[test]
    fn each_says_its_own_sentence_in_each_language() {
        for words in [Words::English, Words::Japanese] {
            let sentences = every_sentence(words);
            for (index, sentence) in sentences.iter().enumerate() {
                assert!(!sentence.is_empty());
                assert!(!sentences[..index].contains(sentence));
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

    /// The glossary's words: the app (the client), a device named by the browsers and apps that sign, and key custody.
    #[test]
    fn the_glossarys_terms_are_kept() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for banned in ["computer", "Computer", "コンピュータ", "端末", "デバイス"]
                {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
                assert!(text.contains("app") || text.contains("アプリ"), "{text}");
            }
        }
        assert!(
            Words::English
                .signing_unavailable()
                .contains("key custody is hardware")
        );
        assert!(
            Words::Japanese
                .signing_unavailable()
                .contains("鍵の保管場所がハードウェア")
        );
        assert!(
            Words::Japanese
                .signing_key_gone()
                .contains("ブラウザかアプリ")
        );
    }

    /// A failure says that nothing was sent; only the failed one says that what was written is kept.
    #[test]
    fn a_failure_says_nothing_was_sent() {
        for words in [Words::English, Words::Japanese] {
            for text in [words.signing_failed(), words.signing_key_gone()] {
                assert!(
                    text.contains("Nothing was sent") || text.contains("何も送っていません"),
                    "{text}"
                );
            }
        }
    }
}
