use crate::Words;

// The words of how a request to add this app gets approved, shown under the pairing code while it waits (agency#2138, 4c).
// They are the web's words of the same part of its devices screen (`devicesPage.approval`), shortened so that the command is
// said once, and with the desktop's own words for where the install guide is. The glossary's words: the browsers and apps
// that sign, the node, the machine.
impl Words {
    /// The button that opens and closes the explanation.
    pub const fn pairing_how_approved(self) -> &'static str {
        match self {
            Self::English => "How it gets approved",
            Self::Japanese => "承認のしかた",
        }
    }

    /// Why the person compares the codes before approving.
    pub const fn pairing_approval_why(self) -> &'static str {
        match self {
            Self::English => {
                "Compare the code above with the one the approving device shows. If one character differs, do not approve it: someone may have put another key in its place."
            }
            Self::Japanese => {
                "どちらの画面のコードも同じか確かめてください。1 文字でも違えば承認しないでください。違うコードを承認すると、知らないブラウザやアプリを追加してしまいます。"
            }
        }
    }

    /// An org where the account has devices: where one of them approves, or the node's machine.
    pub fn pairing_approval_from(self, devices: &str) -> String {
        match self {
            Self::English => format!(
                "Open Agency in one of {devices}, go to “Devices” in the settings, and approve this request there. Or approve it on the machine that runs the node, with the command below."
            ),
            Self::Japanese => format!(
                "{devices} のどれかで Agency を開き、「設定」の「署名に使うブラウザとアプリ」で、このコードのリクエストを承認してください。または、ノードを動かしているマシンで、下のコマンドで承認してください。"
            ),
        }
    }

    /// An org where the account has no device yet: only the node's machine approves.
    pub const fn pairing_approval_node_only(self) -> &'static str {
        match self {
            Self::English => {
                "No browser or app of yours signs there yet, so approve it on the machine that runs the node, with the command below."
            }
            Self::Japanese => {
                "まだ署名に使うブラウザもアプリも 1 つもないので、ノードを動かしているマシンで、下のコマンドで承認してください。"
            }
        }
    }

    /// What the command prints and what to do when it is not found.
    pub const fn pairing_approval_note(self) -> &'static str {
        match self {
            Self::English => {
                "It shows a code. If it is the one above, confirm it there. If the command is not found, run it with the full path of the agency program and its data directory; the install guide says how."
            }
            Self::Japanese => {
                "コードが表示されます。上のコードと同じなら、そこで確認してください。コマンドが見つからないときは、agency プログラムのフルパスとデータディレクトリを付けて実行してください。やり方はインストールの案内にあります。"
            }
        }
    }

    /// The command that approves on the node's machine when the node did not give its own (it gives its owner the one
    /// with the program's path and the data directory): the web's.
    pub const fn pairing_approval_command(self) -> &'static str {
        "agency device-add"
    }

    /// The labels of an org's devices, as one phrase: each in corner brackets in Japanese and in quotes in English, in
    /// the order the node lists them.
    pub fn pairing_approval_devices(self, labels: &[String]) -> String {
        let quoted: Vec<String> = labels
            .iter()
            .map(|label| match self {
                Self::English => format!("“{label}”"),
                Self::Japanese => format!("「{label}」"),
            })
            .collect();
        match self {
            Self::English => quoted.join(", "),
            Self::Japanese => quoted.join(""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn every_sentence(words: Words) -> Vec<String> {
        vec![
            words.pairing_how_approved().to_owned(),
            words.pairing_approval_why().to_owned(),
            words.pairing_approval_from("A").to_owned(),
            words.pairing_approval_node_only().to_owned(),
            words.pairing_approval_note().to_owned(),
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
                .all(|text| text.is_ascii() || text.contains('“') || text.contains('’'))
        );
        assert!(
            every_sentence(Words::Japanese)
                .iter()
                .all(|text| !text.is_ascii())
        );
    }

    /// The glossary's words, and none of its "Do not use" ones: the machine and the node, the browsers and apps that sign.
    #[test]
    fn the_glossarys_words_are_used_and_its_banned_ones_are_not() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                for banned in [
                    "端末",
                    "デバイス",
                    "ユーザー",
                    "サーバー",
                    "ホスト",
                    "コンピュータ",
                    "computer",
                    "server",
                ] {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
            }
        }
        assert!(
            Words::Japanese
                .pairing_approval_node_only()
                .contains("マシン")
        );
        assert!(Words::English.pairing_approval_note().contains("agency"));
        assert!(
            Words::Japanese
                .pairing_approval_from("x")
                .contains("署名に使うブラウザとアプリ")
        );
    }

    #[test]
    fn the_devices_of_an_org_are_said_in_the_order_the_node_lists_them() {
        let labels = vec!["iPhone".to_owned(), "Mac".to_owned()];
        assert_eq!(
            Words::Japanese.pairing_approval_devices(&labels),
            "「iPhone」「Mac」"
        );
        assert_eq!(
            Words::English.pairing_approval_devices(&labels),
            "“iPhone”, “Mac”"
        );
        assert!(
            Words::Japanese
                .pairing_approval_from(&Words::Japanese.pairing_approval_devices(&labels))
                .starts_with("「iPhone」「Mac」 のどれかで")
        );
    }

    /// A label is the account's own text and is said as it is: nothing is added to it or cut from it.
    #[test]
    fn a_label_is_said_as_given() {
        let labels = vec!["{devices} \"x\"".to_owned()];
        assert!(
            Words::English
                .pairing_approval_devices(&labels)
                .contains("{devices} \"x\"")
        );
    }

    #[test]
    fn the_command_is_the_webs_fallback() {
        for words in [Words::English, Words::Japanese] {
            assert_eq!(words.pairing_approval_command(), "agency device-add");
        }
    }
}
