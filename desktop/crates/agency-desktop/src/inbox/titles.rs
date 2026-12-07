//! The app's words for what the node sends: a held change's title and a failed read's lines.
use desktop_client::inbox::RootChange;
use desktop_inbox::Failure;
use desktop_words::Words;

/// As the web's `describeChange`: the page's words for a known kind with its fields; the node's `what`
/// for a kind this app does not know or one that has lost a field, and a plain line when there is none.
pub fn root_title(words: Words, change: &RootChange) -> String {
    let member = change.member.as_str();
    match (
        change.kind.as_str(),
        change.label.as_deref(),
        change.device.as_deref(),
    ) {
        ("addMember", Some(label), _) => words.root_add_member(label, member),
        ("addDevice", Some(label), _) => words.root_add_device(label, member),
        ("removeDevice", _, Some(device)) => words.root_remove_device(device, member),
        ("renameDevice", Some(label), Some(device)) => {
            words.root_rename_device(device, label, member)
        }
        _ if !change.what.trim().is_empty() => change.what.clone(),
        _ => words.root_unknown_change().to_owned(),
    }
}

/// A failed read's title and, below it, the reason in the app's words. Never the node's own text.
/// An app or node too old for the other is told with the startup notice's words instead.
pub fn failure_lines(words: Words, failure: Failure) -> (&'static str, Option<&'static str>) {
    match failure {
        Failure::Unreachable => (words.failed_title(), Some(words.failed_unreachable())),
        Failure::Refused => (words.failed_title(), Some(words.failed_refused())),
        Failure::Other => (words.failed_title(), Some(words.failed_other())),
        Failure::UpdateApp => (words.update_app(), None),
        Failure::UpdateNode => (words.update_node(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::{failure_lines, root_title};
    use desktop_client::inbox::RootChange;
    use desktop_inbox::Failure;
    use desktop_words::Words;

    fn change(kind: &str, label: Option<&str>, device: Option<&str>, what: &str) -> RootChange {
        RootChange {
            id: "c1".into(),
            org: "acme".into(),
            kind: kind.into(),
            what: what.into(),
            received_at: "2026-01-02T00:00:00Z".into(),
            member: "bob".into(),
            label: label.map(Into::into),
            device: device.map(Into::into),
        }
    }

    #[test]
    fn known_complete_changes_use_the_apps_words_not_the_nodes() {
        let words = Words::Japanese;
        let node = "add device Laptop for bob";
        assert_eq!(
            root_title(words, &change("addMember", Some("Bob"), None, node)),
            words.root_add_member("Bob", "bob")
        );
        assert_eq!(
            root_title(words, &change("addDevice", Some("Laptop"), None, node)),
            words.root_add_device("Laptop", "bob")
        );
        assert_eq!(
            root_title(words, &change("removeDevice", None, Some("d-1"), node)),
            words.root_remove_device("d-1", "bob")
        );
        assert_eq!(
            root_title(
                words,
                &change("renameDevice", Some("Tablet"), Some("d-1"), node)
            ),
            "bob のブラウザやアプリ d-1 の名前を「Tablet」に変える"
        );
    }

    #[test]
    fn unknown_or_incomplete_changes_fall_back_like_the_web() {
        let words = Words::Japanese;
        assert_eq!(
            root_title(
                words,
                &change("addDevice", None, Some("d-1"), "as the node says")
            ),
            "as the node says"
        );
        assert_eq!(
            root_title(
                words,
                &change("renameDevice", None, Some("d-1"), "as the node says")
            ),
            "as the node says"
        );
        assert_eq!(
            root_title(words, &change("rotateKey", None, None, "rotate the key")),
            "rotate the key"
        );
        assert_eq!(
            root_title(words, &change("rotateKey", None, None, " ")),
            words.root_unknown_change()
        );
    }

    #[test]
    fn each_failure_is_told_in_its_own_words() {
        for words in [Words::English, Words::Japanese] {
            assert_eq!(
                failure_lines(words, Failure::Unreachable),
                (words.failed_title(), Some(words.failed_unreachable()))
            );
            assert_eq!(
                failure_lines(words, Failure::Refused),
                (words.failed_title(), Some(words.failed_refused()))
            );
            assert_eq!(
                failure_lines(words, Failure::Other),
                (words.failed_title(), Some(words.failed_other()))
            );
            assert_eq!(
                failure_lines(words, Failure::UpdateApp),
                (words.update_app(), None)
            );
            assert_eq!(
                failure_lines(words, Failure::UpdateNode),
                (words.update_node(), None)
            );
        }
    }
}
