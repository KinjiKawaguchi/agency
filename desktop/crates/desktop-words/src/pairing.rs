use crate::Words;

// The words of the screen where this app asks to be added as a device of the account (agency#2138). They are the web's
// words of the same screen (`devicesPage` of the web catalog) with "this browser" said "this app", and four sentences
// the web has no counterpart for: where the key is kept, and three ways the request fails. The owner approved the
// table on 2026-12-10. A failure never shows the node's own reason, as the desktop's other lists do not.
/// The system the app runs on, as far as the first name it asks to be added under goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairingSystem {
    Windows,
    Linux,
}

impl Words {
    /// What the screen calls the thing it adds: the mark of this device.
    pub const fn pairing_this_app(self) -> &'static str {
        match self {
            Self::English => "This app",
            Self::Japanese => "このアプリ",
        }
    }

    /// Heading of the code the person compares on the approving device.
    pub const fn pairing_code_label(self) -> &'static str {
        match self {
            Self::English => "Pairing code of this app",
            Self::Japanese => "このアプリの照合コード",
        }
    }

    /// Label of the field for the name this app is added under.
    pub const fn pairing_name_label(self) -> &'static str {
        match self {
            Self::English => "Name for this app",
            Self::Japanese => "このアプリの名前",
        }
    }

    /// The name the field starts with: a fixed one from the system, and never the machine's own name, which can hold a
    /// person's or a company's name that the approving person would see. The person can change it.
    pub const fn pairing_first_name(self, system: PairingSystem) -> &'static str {
        match (self, system) {
            (Self::English, PairingSystem::Windows) => "Agency on Windows",
            (Self::English, PairingSystem::Linux) => "Agency on Linux",
            (Self::Japanese, PairingSystem::Windows) => "Windows の Agency",
            (Self::Japanese, PairingSystem::Linux) => "Linux の Agency",
        }
    }

    /// The line under the field that says where the first name came from.
    pub const fn pairing_name_help(self) -> &'static str {
        match self {
            Self::English => {
                "The first name comes from the system this app runs on. You can change it (up to 80 characters)."
            }
            Self::Japanese => {
                "はじめの名前は、使っている OS から付けました。変えられます（80 文字まで）。"
            }
        }
    }

    /// The field is empty: nothing is asked for.
    pub const fn pairing_name_empty(self) -> &'static str {
        match self {
            Self::English => "Write a name.",
            Self::Japanese => "名前を入力してください。",
        }
    }

    /// The name is longer than a device's label may be: nothing is asked for.
    pub const fn pairing_name_long(self) -> &'static str {
        match self {
            Self::English => "Use at most 80 characters.",
            Self::Japanese => "80 文字以内にしてください。",
        }
    }

    /// The button that makes the request.
    pub const fn pairing_ask(self) -> &'static str {
        match self {
            Self::English => "Add this app",
            Self::Japanese => "このアプリを登録",
        }
    }

    /// The same button while the node is being asked.
    pub const fn pairing_asking(self) -> &'static str {
        match self {
            Self::English => "Asking…",
            Self::Japanese => "リクエストしています…",
        }
    }

    /// Said before anything is asked: the app is not yet a device of the account.
    pub const fn pairing_not_added(self) -> &'static str {
        match self {
            Self::English => {
                "This app is not added yet. To decide or comment, it has to be added. Ask below, and the next screen says how it gets approved."
            }
            Self::Japanese => {
                "このアプリはまだ登録されていません。決めたり、コメントしたりするには、登録する必要があります。下のボタンでリクエストすると、次の画面で承認のしかたが分かります。"
            }
        }
    }

    /// Said while the request waits to be approved in `orgs`; `pairing_waiting` where none is named.
    pub fn pairing_waiting_for(self, orgs: &[String]) -> String {
        let Some((last, others)) = orgs.split_last() else {
            return self.pairing_waiting().to_owned();
        };
        match self {
            Self::English => {
                let named = if others.is_empty() {
                    last.clone()
                } else {
                    format!("{} and {last}", others.join(", "))
                };
                format!(
                    "Waiting to be added to {named}. This screen updates by itself once it is approved."
                )
            }
            Self::Japanese => format!(
                "{} への追加を待っています。承認されると、この画面は自動で切り替わります。",
                orgs.join("、")
            ),
        }
    }

    /// Said while the request waits for a person to approve it, and no org in particular is waited for.
    pub const fn pairing_waiting(self) -> &'static str {
        match self {
            Self::English => {
                "Waiting for you to approve this app. This screen updates by itself once it is approved."
            }
            Self::Japanese => {
                "このアプリの登録を待っています。承認されると、この画面は自動で切り替わります。"
            }
        }
    }

    /// Said when the node no longer holds the request open and the app is not added.
    pub const fn pairing_request_ended(self) -> &'static str {
        match self {
            Self::English => "The request is no longer open",
            Self::Japanese => "リクエストは無効になりました",
        }
    }

    /// The button that asks again after that.
    pub const fn pairing_ask_again(self) -> &'static str {
        match self {
            Self::English => "Ask again",
            Self::Japanese => "もう一度リクエスト",
        }
    }

    /// What the ⓘ beside that line opens: why the request ended, and that the code stays the same.
    pub const fn pairing_request_ended_why(self) -> &'static str {
        match self {
            Self::English => {
                "The node keeps a request only for a limited time. Asking again uses the same key, so the pairing code stays the same."
            }
            Self::Japanese => {
                "ノードがリクエストを預かる時間には限りがあります。もう一度リクエストしても同じ鍵を使うので、照合コードは変わりません。"
            }
        }
    }

    /// Said when the node lists this app's key as a device of the account.
    pub const fn pairing_added(self) -> &'static str {
        match self {
            Self::English => "This app is added. Your decisions are signed with its key.",
            Self::Japanese => "このアプリは登録済みです。決定には、このアプリの鍵で署名します。",
        }
    }

    /// The id the node gave this app as a device.
    pub fn pairing_added_as(self, id: &str) -> String {
        match self {
            Self::English => format!("Its id is {id}."),
            Self::Japanese => format!("このアプリの ID は {id} です。"),
        }
    }

    /// Where the key is kept. Said only where the app's key really is kept so (a key a qualified hardware provider
    /// holds, which never leaves it); a screen that cannot say so says the signing-unavailable sentence instead.
    pub const fn pairing_key_place(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key is kept by this machine’s hardware and cannot be taken out of it."
            }
            Self::Japanese => {
                "このアプリの鍵は、このマシンのハードウェアが保管します。外へ取り出せません。"
            }
        }
    }

    /// Said while the key is being made.
    pub const fn pairing_making_key(self) -> &'static str {
        match self {
            Self::English => "Making this app’s key…",
            Self::Japanese => "このアプリの鍵を作っています…",
        }
    }

    /// Said in the decide box, instead of its buttons, where the app has a key it may sign with and is not added as a
    /// device: what to do, and that what the person wrote is kept.
    pub const fn pairing_entry_decide(self) -> &'static str {
        match self {
            Self::English => "Add this app to decide or comment. What you wrote is kept.",
            Self::Japanese => {
                "決めたりコメントしたりするには、このアプリを登録してください。書いた内容は残してあります。"
            }
        }
    }

    /// The same in the box that writes to an agent.
    pub const fn pairing_entry_talk(self) -> &'static str {
        match self {
            Self::English => "Add this app to write to an agent. What you wrote is kept.",
            Self::Japanese => {
                "エージェントにメッセージを送るには、このアプリを登録してください。書いた内容は残してあります。"
            }
        }
    }

    /// Said when the node answered that an org of the account removed a device with this app's key: a removed device's key is
    /// never added again, so the app makes a new one when the person asks.
    pub const fn pairing_key_removed(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key was removed from an org of your account, so it cannot be added again. Make a new key for this app and ask to add that one."
            }
            Self::Japanese => {
                "このアプリの鍵は、アカウントのある組織で登録を解除されたため、もう一度登録することはできません。このアプリで新しい鍵を作り、その鍵の登録をリクエストしてください。"
            }
        }
    }

    /// What the new key will need: it is in no org yet.
    pub const fn pairing_key_removed_every_org(self) -> &'static str {
        match self {
            Self::English => {
                "The new key is in no org yet: every org this app was in has to add it again, each approved from another device there."
            }
            Self::Japanese => {
                "新しい鍵は、まだどの組織にも登録されていません。このアプリが登録されていたすべての組織で、もう一度登録が必要です。それぞれ、その組織の別の署名に使うブラウザやアプリから承認します。"
            }
        }
    }

    /// The button that makes the new key: only a person's press does.
    pub const fn pairing_make_new_key(self) -> &'static str {
        match self {
            Self::English => "Make a new key for this app",
            Self::Japanese => "このアプリで新しい鍵を作る",
        }
    }

    /// The same button while the key is being made.
    pub const fn pairing_making_new_key(self) -> &'static str {
        match self {
            Self::English => "Making a new key…",
            Self::Japanese => "新しい鍵を作っています…",
        }
    }

    /// The new key could not be made: the old one is as it was.
    pub const fn pairing_new_key_failed(self) -> &'static str {
        match self {
            Self::English => "This app could not make a new key.",
            Self::Japanese => "このアプリで新しい鍵を作れませんでした。",
        }
    }

    /// The app's list of keys could not be read, so no key was made: a list that cannot be read is never taken for an empty one.
    pub const fn pairing_keys_unread(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s list of keys could not be read, so no key was made. Nothing was changed. Try again."
            }
            Self::Japanese => {
                "このアプリの鍵の一覧を読めなかったため、鍵は作っていません。何も変えていません。もう一度試してください。"
            }
        }
    }

    /// Another window wrote the list of keys first: the key made here was deleted before it was named, and nothing was sent.
    pub const fn pairing_keys_changed(self) -> &'static str {
        match self {
            Self::English => {
                "Another window of this app changed its list of keys first, so the key made here was deleted. Nothing was sent. Try again."
            }
            Self::Japanese => {
                "このアプリのもう 1 つのウィンドウが先に鍵の一覧を変えたため、ここで作った鍵は消しました。何も送っていません。もう一度試してください。"
            }
        }
    }

    /// The list of keys could not be written: the key made was deleted before it was named, and nothing was sent.
    pub const fn pairing_keys_not_written(self) -> &'static str {
        match self {
            Self::English => {
                "This app could not save its list of keys, so the key made was deleted. Nothing was sent. Try again."
            }
            Self::Japanese => {
                "このアプリは鍵の一覧を保存できなかったため、作った鍵は消しました。何も送っていません。もう一度試してください。"
            }
        }
    }

    /// The list of keys could not be written, and whether it names the key made is not known: the key was kept, and nothing was sent.
    pub const fn pairing_keys_not_confirmed(self) -> &'static str {
        match self {
            Self::English => {
                "This app could not tell whether its list of keys was saved, so the key made was kept. Nothing was sent. Try again."
            }
            Self::Japanese => {
                "このアプリは鍵の一覧を保存できたか確かめられなかったため、作った鍵は残しました。何も送っていません。もう一度試してください。"
            }
        }
    }

    /// The key kept could not be opened, or none could be made: nothing was sent.
    pub const fn pairing_key_unusable(self) -> &'static str {
        match self {
            Self::English => "This app’s key could not be opened or made, so nothing was sent.",
            Self::Japanese => {
                "このアプリの鍵を開けなかったか、作れなかったため、何も送っていません。"
            }
        }
    }

    /// The key the app keeps for the pair is gone from the computer, or the computer reports it so that it may not sign: the app
    /// makes a new one when the person asks, and the device of the old key stays listed until it is removed.
    pub const fn pairing_key_lost(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key is gone from this computer or can no longer be used, so nothing was sent. Make a new key for this app and ask to add that one. This app stays listed with its old key until that is removed."
            }
            Self::Japanese => {
                "このアプリの鍵がこのコンピューターからなくなったか、使えなくなったため、何も送っていません。このアプリで新しい鍵を作り、その鍵の登録をリクエストしてください。古い鍵のこのアプリは、登録を解除するまで一覧に残ります。"
            }
        }
    }

    /// Something else in this app holds the key of the pair (an earlier page still finishing a step): nothing was asked, and
    /// a later press starts again.
    pub const fn pairing_key_in_use(self) -> &'static str {
        match self {
            Self::English => {
                "This app’s key is in use elsewhere in the app, so nothing was requested. Try again in a moment."
            }
            Self::Japanese => {
                "このアプリの鍵をアプリのほかの場所で使っているため、何もリクエストしていません。少し待ってから、もう一度試してください。"
            }
        }
    }

    /// The node did not answer: nothing was asked.
    pub const fn pairing_unreachable(self) -> &'static str {
        match self {
            Self::English => "The node could not be reached. Nothing was requested. Try again.",
            Self::Japanese => {
                "ノードに届きませんでした。何もリクエストしていません。もう一度試してください。"
            }
        }
    }

    /// The sign-in is gone: sign in again first.
    pub const fn pairing_signed_out(self) -> &'static str {
        match self {
            Self::English => "You are signed out. Sign in again, then add this app.",
            Self::Japanese => {
                "サインアウトされています。サインインし直してから、このアプリを登録してください。"
            }
        }
    }

    /// The node answered and did not take the request.
    pub const fn pairing_refused(self) -> &'static str {
        match self {
            Self::English => "The node did not accept the request.",
            Self::Japanese => "ノードがリクエストを受け付けませんでした。",
        }
    }

    /// Any other failure of the request: the web's own sentence.
    pub const fn pairing_ask_failed(self) -> &'static str {
        match self {
            Self::English => "Could not ask the node.",
            Self::Japanese => "ノードにリクエストできませんでした。",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PairingSystem, Words};

    fn every_sentence(words: Words) -> Vec<String> {
        vec![
            words.pairing_this_app().to_owned(),
            words.pairing_code_label().to_owned(),
            words.pairing_name_label().to_owned(),
            words.pairing_ask().to_owned(),
            words.pairing_asking().to_owned(),
            words.pairing_not_added().to_owned(),
            words.pairing_waiting().to_owned(),
            words.pairing_waiting_for(&["acme".to_owned()]),
            words.pairing_request_ended().to_owned(),
            words.pairing_ask_again().to_owned(),
            words.pairing_request_ended_why().to_owned(),
            words.pairing_added().to_owned(),
            words.pairing_added_as("d-1").to_owned(),
            words.pairing_key_place().to_owned(),
            words.pairing_making_key().to_owned(),
            words.pairing_unreachable().to_owned(),
            words.pairing_signed_out().to_owned(),
            words.pairing_refused().to_owned(),
            words.pairing_ask_failed().to_owned(),
            words.pairing_key_removed().to_owned(),
            words.pairing_key_removed_every_org().to_owned(),
            words.pairing_make_new_key().to_owned(),
            words.pairing_making_new_key().to_owned(),
            words.pairing_new_key_failed().to_owned(),
            words.pairing_keys_unread().to_owned(),
            words.pairing_keys_changed().to_owned(),
            words.pairing_keys_not_written().to_owned(),
            words.pairing_keys_not_confirmed().to_owned(),
            words.pairing_key_unusable().to_owned(),
            words.pairing_entry_decide().to_owned(),
            words.pairing_entry_talk().to_owned(),
            words.pairing_first_name(PairingSystem::Windows).to_owned(),
            words.pairing_first_name(PairingSystem::Linux).to_owned(),
            words.pairing_name_help().to_owned(),
            words.pairing_name_empty().to_owned(),
            words.pairing_name_long().to_owned(),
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
                .all(|text| text.is_ascii() || text.contains('’') || text.contains('…'))
        );
        assert!(
            every_sentence(Words::Japanese)
                .iter()
                .all(|text| !text.is_ascii())
        );
    }

    #[test]
    fn the_wait_names_each_org_and_none_where_none_is_known() {
        let orgs = ["acme", "lab", "club"].map(str::to_owned);
        for (count, english, japanese) in [
            (1, "acme", "acme"),
            (2, "acme and lab", "acme、lab"),
            (3, "acme, lab and club", "acme、lab、club"),
        ] {
            assert_eq!(
                Words::English.pairing_waiting_for(&orgs[..count]),
                format!(
                    "Waiting to be added to {english}. This screen updates by itself once it is approved."
                )
            );
            assert_eq!(
                Words::Japanese.pairing_waiting_for(&orgs[..count]),
                format!(
                    "{japanese} への追加を待っています。承認されると、この画面は自動で切り替わります。"
                )
            );
        }
        for words in [Words::English, Words::Japanese] {
            assert_eq!(words.pairing_waiting_for(&[]), words.pairing_waiting());
        }
    }

    /// The web says "this browser" where the app says "this app": no sentence of the app's screen calls the app a browser (the
    /// other devices of the account, which approve it, may be: the browsers and apps that sign).
    #[test]
    fn the_app_is_never_called_a_browser() {
        for words in [Words::English, Words::Japanese] {
            for text in every_sentence(words) {
                assert!(
                    !text.contains("this browser")
                        && !text.contains("This browser")
                        && !text.contains("このブラウザ"),
                    "{text}"
                );
            }
        }
    }

    /// The glossary's words: a device is never 端末 or デバイス.
    #[test]
    fn the_glossarys_banned_words_are_not_used() {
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
                ] {
                    assert!(!text.contains(banned), "{banned} in {text}");
                }
            }
        }
    }

    /// A failure says that nothing was asked or gives the node's answer no reason: the node's own words never appear.
    #[test]
    fn the_failures_name_no_reason_of_the_node() {
        for words in [Words::English, Words::Japanese] {
            for text in [
                words.pairing_unreachable(),
                words.pairing_signed_out(),
                words.pairing_refused(),
                words.pairing_ask_failed(),
            ] {
                assert!(!text.contains('{') && !text.contains(':'), "{text}");
            }
        }
    }

    /// The four reasons the key of the page was not started each say what was done with a key made (none, deleted, or kept) and that nothing was
    /// sent, and each ends with the way on; none gives a reason of the platform. The sentence that says a key was deleted is the one of a book
    /// read again that names nothing; the one of a book that cannot be told says the key was kept.
    #[test]
    fn the_key_start_failures_say_what_became_of_the_key_and_the_way_on() {
        for words in [Words::English, Words::Japanese] {
            let way_on = match words {
                Words::English => "Try again.",
                Words::Japanese => "もう一度試してください。",
            };
            for text in [
                words.pairing_keys_unread(),
                words.pairing_keys_changed(),
                words.pairing_keys_not_written(),
                words.pairing_keys_not_confirmed(),
            ] {
                assert!(text.ends_with(way_on), "{text}");
                assert!(!text.contains('{') && !text.contains(':'), "{text}");
            }
            let nothing_sent = match words {
                Words::English => "nothing was sent",
                Words::Japanese => "何も送っていません",
            };
            assert!(words.pairing_key_unusable().contains(nothing_sent));
            assert!(!words.pairing_keys_unread().contains("deleted"));
            let (deleted, kept) = match words {
                Words::English => ("was deleted", "was kept"),
                Words::Japanese => ("消しました", "残しました"),
            };
            assert!(words.pairing_keys_not_written().contains(deleted));
            assert!(!words.pairing_keys_not_written().contains(kept));
            assert!(words.pairing_keys_not_confirmed().contains(kept));
            assert!(!words.pairing_keys_not_confirmed().contains(deleted));
            assert!(
                words
                    .pairing_keys_changed()
                    .contains("changed its list of keys first")
                    || words
                        .pairing_keys_changed()
                        .contains("先に鍵の一覧を変えた")
            );
        }
    }

    /// The first name is the system's and nothing of this machine: it names no host, user or company.
    #[test]
    fn the_first_name_is_the_systems_and_never_the_machines() {
        assert_eq!(
            Words::Japanese.pairing_first_name(PairingSystem::Windows),
            "Windows の Agency"
        );
        assert_eq!(
            Words::Japanese.pairing_first_name(PairingSystem::Linux),
            "Linux の Agency"
        );
        assert_eq!(
            Words::English.pairing_first_name(PairingSystem::Windows),
            "Agency on Windows"
        );
        assert_eq!(
            Words::English.pairing_first_name(PairingSystem::Linux),
            "Agency on Linux"
        );
        for words in [Words::English, Words::Japanese] {
            for system in [PairingSystem::Windows, PairingSystem::Linux] {
                assert!(words.pairing_first_name(system).chars().count() <= 80);
            }
        }
    }

    /// The id is the node's, said once and unchanged.
    #[test]
    fn the_id_is_said_as_given() {
        assert_eq!(
            Words::Japanese.pairing_added_as("d-ab12"),
            "このアプリの ID は d-ab12 です。"
        );
        assert_eq!(
            Words::English.pairing_added_as("d-ab12"),
            "Its id is d-ab12."
        );
    }
}
