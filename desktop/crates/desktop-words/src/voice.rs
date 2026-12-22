use crate::Words;

// Voice input in the composer. The button's name is the web's (`icons.mic`) and the glossary's; the rest has no web
// counterpart, because the recognizer is Windows' and not a browser's: the agreement names Microsoft's online
// recognition, and each problem names the setting of Windows that changes it. Each problem says that typing goes on.
impl Words {
    /// The button that starts listening.
    pub const fn voice_speak(self) -> &'static str {
        match self {
            Self::English => "Voice input",
            Self::Japanese => "声で入力",
        }
    }

    /// The button while the app listens: it stops listening.
    pub const fn voice_stop(self) -> &'static str {
        match self {
            Self::English => "Stop",
            Self::Japanese => "止める",
        }
    }

    /// Shown under the field while the app listens and nothing is being guessed at yet.
    pub const fn voice_listening(self) -> &'static str {
        match self {
            Self::English => {
                "Listening. What you say goes into the field, and nothing is sent until you send it."
            }
            Self::Japanese => "聞いています。話した言葉は入力欄に入り、送るまで何も送られません。",
        }
    }

    /// Asked before the first listening of a run: the audio leaves the machine for Microsoft's recognition.
    pub const fn voice_agreement(self) -> &'static str {
        match self {
            Self::English => {
                "Windows sends what you say to Microsoft’s online speech recognition to turn it into text. Agency never receives the audio, and nothing is sent until you send the message."
            }
            Self::Japanese => {
                "Windows は、話した言葉を文字にするため、Microsoft のオンライン音声認識へ送ります。音声が Agency に届くことはなく、メッセージを送るまで何も送られません。"
            }
        }
    }

    /// Agrees, and starts listening.
    pub const fn voice_agree(self) -> &'static str {
        match self {
            Self::English => "Agree",
            Self::Japanese => "同意する",
        }
    }

    /// Does not agree: nothing is listened to.
    pub const fn voice_not_now(self) -> &'static str {
        match self {
            Self::English => "Not now",
            Self::Japanese => "今はしない",
        }
    }

    pub const fn voice_no_microphone(self) -> &'static str {
        match self {
            Self::English => "No microphone was found. You can keep typing.",
            Self::Japanese => "マイクが見つかりません。入力は続けられます。",
        }
    }

    pub const fn voice_blocked(self) -> &'static str {
        match self {
            Self::English => {
                "Windows does not let this app use the microphone. Allow it in Settings, under Privacy & security, Microphone. You can keep typing."
            }
            Self::Japanese => {
                "Windows が、このアプリにマイクを使わせていません。設定の「プライバシーとセキュリティ」の「マイク」で許可してください。入力は続けられます。"
            }
        }
    }

    pub const fn voice_online_off(self) -> &'static str {
        match self {
            Self::English => {
                "Online speech recognition is off in Windows. To speak, turn it on in Settings, under Privacy & security, Speech. You can keep typing."
            }
            Self::Japanese => {
                "Windows のオンライン音声認識がオフです。話すには、設定の「プライバシーとセキュリティ」の「音声認識」でオンにしてください。入力は続けられます。"
            }
        }
    }

    pub const fn voice_network(self) -> &'static str {
        match self {
            Self::English => {
                "Microsoft’s speech recognition needs the network, and it did not answer. You can keep typing."
            }
            Self::Japanese => {
                "Microsoft の音声認識にはネットワークが要りますが、応答がありませんでした。入力は続けられます。"
            }
        }
    }

    pub const fn voice_language(self) -> &'static str {
        match self {
            Self::English => {
                "Windows cannot recognize this language here. Add its speech in Settings, under Time & language, or keep typing."
            }
            Self::Japanese => {
                "Windows は、ここではこの言語を認識できません。設定の「時刻と言語」で音声認識を追加するか、入力を続けてください。"
            }
        }
    }

    pub const fn voice_failed(self) -> &'static str {
        match self {
            Self::English => "Voice input stopped. You can keep typing.",
            Self::Japanese => "声で入力できなくなりました。入力は続けられます。",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn every_sentence(words: Words) -> [&'static str; 12] {
        [
            words.voice_speak(),
            words.voice_stop(),
            words.voice_listening(),
            words.voice_agreement(),
            words.voice_agree(),
            words.voice_not_now(),
            words.voice_no_microphone(),
            words.voice_blocked(),
            words.voice_online_off(),
            words.voice_network(),
            words.voice_language(),
            words.voice_failed(),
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
            every_sentence(Words::Japanese)
                .iter()
                .all(|text| !text.is_ascii())
        );
    }

    /// A problem never stops the composer: each says that typing goes on.
    #[test]
    fn every_problem_says_typing_goes_on() {
        for words in [Words::English, Words::Japanese] {
            let typing = match words {
                Words::English => "keep typing",
                Words::Japanese => "入力",
            };
            for problem in &every_sentence(words)[6..] {
                assert!(problem.contains(typing), "{problem}");
            }
        }
    }

    /// The agreement names who receives the audio and says that nothing is sent by the voice.
    #[test]
    fn the_agreement_names_microsoft_and_promises_no_send() {
        assert!(Words::English.voice_agreement().contains("Microsoft"));
        assert!(
            Words::English
                .voice_agreement()
                .contains("nothing is sent until you send")
        );
        assert!(Words::Japanese.voice_agreement().contains("Microsoft"));
        assert!(
            Words::Japanese
                .voice_agreement()
                .contains("送るまで何も送られません")
        );
    }

    /// The glossary's terms: no computer, no デバイス or 端末, no user.
    #[test]
    fn the_glossarys_terms_are_kept() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for banned in [
                    "computer",
                    "コンピュータ",
                    "端末",
                    "デバイス",
                    "user",
                    "ユーザー",
                ] {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
            }
        }
    }
}
